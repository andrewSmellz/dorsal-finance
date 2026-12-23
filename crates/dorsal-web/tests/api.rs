use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use dorsal_core::market_data::YahooConnector;
use dorsal_web::{app, state::AppState};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::sync::Arc;
use tower::ServiceExt;

// Nothing here may reach Yahoo: only trade tickers that `seed_ticker` has added,
// and only ask for net worth in CAD with no holdings.

const MISSING: &str = "00000000-0000-0000-0000-000000000000";
const DAY: &str = "2026-06-01";

async fn send(pool: &SqlitePool, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
    let state = AppState {
        pool: pool.clone(),
        prices: Arc::new(YahooConnector::new().unwrap()),
    };
    let req = Request::builder()
        .method(method)
        .uri(format!("/api{uri}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app(state).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    if bytes.is_empty() {
        return (status, Value::Null);
    }
    // fails if a response, including an error, isn't JSON
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn get(pool: &SqlitePool, uri: &str) -> (StatusCode, Value) {
    send(pool, Method::GET, uri, Value::Null).await
}

async fn post(pool: &SqlitePool, uri: &str, body: Value) -> (StatusCode, Value) {
    send(pool, Method::POST, uri, body).await
}

async fn put(pool: &SqlitePool, uri: &str, body: Value) -> (StatusCode, Value) {
    send(pool, Method::PUT, uri, body).await
}

/// Posts something that must succeed.
async fn add(pool: &SqlitePool, uri: &str, body: Value) -> Value {
    let (status, res) = post(pool, uri, body).await;
    assert_eq!(status, StatusCode::CREATED, "{uri}: {res}");
    res
}

async fn account(pool: &SqlitePool, name: &str, kind: &str) -> String {
    let res = add(pool, "/accounts", json!({"name": name, "kind": kind})).await;
    res["id"].as_str().unwrap().to_string()
}

async fn category(pool: &SqlitePool, name: &str, parent: Option<&str>) -> String {
    let res = add(
        pool,
        "/categories",
        json!({"name": name, "parent_id": parent}),
    )
    .await;
    res["id"].as_str().unwrap().to_string()
}

async fn income(pool: &SqlitePool, account: &str, value: &str) -> Value {
    add(
        pool,
        "/transactions/cash-flow",
        json!({"account_id": account, "kind": "income", "amount": {"value": value}, "occurred_on": DAY}),
    )
    .await
}

/// Makes a ticker's currency known, so buying it doesn't ask Yahoo.
async fn seed_ticker(pool: &SqlitePool, ticker: &str) {
    let other = account(pool, "Seed", "tfsa").await;
    sqlx::query(
        "INSERT INTO transactions
         (id, account_id, kind, amount, currency, ticker, quantity, occurred_on, created_at)
         VALUES (randomblob(16), ?, 'opening_position', '1', 'CAD', ?, '1', '2026-01-01', '2026-01-01T00:00:00Z')",
    )
    .bind(other.parse::<uuid::Uuid>().unwrap())
    .bind(ticker)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn account_kinds_come_back_as_sent(pool: SqlitePool) {
    let kinds = [
        "tfsa",
        "rrsp",
        "fhsa",
        "unregistered",
        "chequing",
        "saving",
        "credit_card",
        "loan",
        "cash",
    ];
    for kind in kinds {
        let id = account(&pool, kind, kind).await;
        let (_, fetched) = get(&pool, &format!("/accounts/{id}")).await;
        assert_eq!(fetched["kind"], kind);
    }
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn bad_accounts_are_rejected(pool: SqlitePool) {
    account(&pool, "TD", "chequing").await;

    let cases = [
        (
            json!({"name": "td", "kind": "saving"}),
            StatusCode::CONFLICT,
        ),
        (
            json!({"name": " ", "kind": "cash"}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({"name": "x", "kind": "nope"}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ];
    for (body, expected) in cases {
        let (status, res) = post(&pool, "/accounts", body.clone()).await;
        assert_eq!(status, expected, "{body}");
        assert!(res["error"].is_string(), "{body}");
    }
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn missing_things_are_404_and_bad_ids_are_400(pool: SqlitePool) {
    for uri in [
        format!("/accounts/{MISSING}"),
        format!("/accounts/{MISSING}/balances"),
        format!("/accounts/{MISSING}/holdings"),
        format!("/categories/{MISSING}"),
        format!("/transactions/{MISSING}"),
        format!("/transactions?account_id={MISSING}"),
    ] {
        assert_eq!(get(&pool, &uri).await.0, StatusCode::NOT_FOUND, "{uri}");
    }
    for uri in [
        "/accounts/x",
        "/transactions?account_id=x",
        "/net-worth?currency=x",
    ] {
        assert_eq!(get(&pool, uri).await.0, StatusCode::BAD_REQUEST, "{uri}");
    }
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn categories_can_be_edited(pool: SqlitePool) {
    let trips = category(&pool, "Trips", None).await;
    let hotels = category(&pool, "Hotels", Some(&trips)).await;
    let uri = format!("/categories/{hotels}");

    let (_, res) = put(&pool, &format!("{uri}/name"), json!({"name": "Stays"})).await;
    assert_eq!(res["name"], "Stays");
    assert_eq!(res["parent_id"], trips);

    let (status, _) = put(&pool, &format!("{uri}/parent"), json!({"parent": null})).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a mistyped key must not move it"
    );
    let (_, res) = put(&pool, &format!("{uri}/parent"), json!({"parent_id": null})).await;
    assert_eq!(res["parent_id"], Value::Null);

    let (_, res) = put(&pool, &format!("{uri}/archived"), json!({"archived": true})).await;
    assert_eq!(res["archived"], true);
    let listed = |all: Value| all.as_array().unwrap().iter().any(|c| c["id"] == *hotels);
    assert!(!listed(get(&pool, "/categories").await.1));
    assert!(listed(
        get(&pool, "/categories?include_archived=true").await.1
    ));

    let (status, _) = send(&pool, Method::DELETE, &uri, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(get(&pool, &uri).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn a_category_in_use_cannot_be_deleted(pool: SqlitePool) {
    let chequing = account(&pool, "Chequing", "chequing").await;
    let trips = category(&pool, "Trips", None).await;
    add(
        &pool,
        "/transactions/cash-flow",
        json!({"account_id": chequing, "kind": "expense", "category_id": trips,
               "amount": {"value": "5"}, "occurred_on": DAY}),
    )
    .await;

    let (status, _) = send(
        &pool,
        Method::DELETE,
        &format!("/categories/{trips}"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn a_cash_flow_can_be_read_back_exactly(pool: SqlitePool) {
    let id = account(&pool, "Chequing", "chequing").await;
    // more digits than a float can hold
    let created = income(&pool, &id, "123456789012.123456789").await;
    let uri = format!("/transactions/{}", created["id"].as_str().unwrap());
    let (status, tx) = get(&pool, &uri).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(tx["kind"], "income");
    assert_eq!(tx["occurred_on"], DAY);
    assert_eq!(
        tx["amount"],
        json!({"value": "123456789012.123456789", "currency": "CAD"})
    );

    let (_, list) = get(&pool, &format!("/transactions?account_id={id}")).await;
    assert_eq!(list, json!([tx]));
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn bad_cash_flows_are_rejected(pool: SqlitePool) {
    let id = account(&pool, "Chequing", "chequing").await;
    let good =
        json!({"account_id": id, "kind": "income", "amount": {"value": "5"}, "occurred_on": DAY});

    let cases = [
        ("account_id", json!(MISSING), StatusCode::NOT_FOUND),
        ("kind", json!("deposit"), StatusCode::UNPROCESSABLE_ENTITY),
        ("kind", json!("expense"), StatusCode::UNPROCESSABLE_ENTITY), // no category
        (
            "amount",
            json!({"value": 5}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ), // not a string
        (
            "amount",
            json!({"value": "0"}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "amount",
            json!({"value": "1000000000001"}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "amount",
            json!({"value": "5", "currency": "XXX"}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        ("occurred_on", Value::Null, StatusCode::UNPROCESSABLE_ENTITY),
    ];
    for (key, value, expected) in cases {
        let mut body = good.clone();
        body[key] = value;
        let (status, res) = post(&pool, "/transactions/cash-flow", body.clone()).await;
        assert_eq!(status, expected, "{body}: {res}");
    }
    assert_eq!(get(&pool, "/transactions").await.1, json!([]));
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn moving_money_updates_both_balances_but_not_net_worth(pool: SqlitePool) {
    let chequing = account(&pool, "Chequing", "chequing").await;
    let saving = account(&pool, "Saving", "saving").await;
    let wallet = account(&pool, "Wallet", "cash").await;
    income(&pool, &chequing, "100").await;

    let moves = [
        ("transfer", &chequing, &saving, "40"),
        ("withdrawal", &chequing, &wallet, "20"),
        ("deposit", &wallet, &chequing, "5"),
    ];
    for (route, from, to, value) in moves {
        let body = json!({"from_account_id": from, "to_account_id": to,
                          "amount": {"value": value}, "occurred_on": DAY});
        let res = add(&pool, &format!("/transactions/{route}"), body).await;
        assert!(res["transfer_id"].is_string());
    }

    for (id, expected) in [(&chequing, "45"), (&saving, "40"), (&wallet, "15")] {
        let (_, res) = get(&pool, &format!("/accounts/{id}/balances")).await;
        assert_eq!(res, json!([{"value": expected, "currency": "CAD"}]));
    }
    let (_, res) = get(&pool, "/net-worth").await;
    assert_eq!(res, json!({"value": "100", "currency": "CAD"}));

    // a withdrawal has to end in a cash account
    let body = json!({"from_account_id": chequing, "to_account_id": saving,
                      "amount": {"value": "1"}, "occurred_on": DAY});
    let (status, _) = post(&pool, "/transactions/withdrawal", body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn conversion_moves_money_between_currencies(pool: SqlitePool) {
    let id = account(&pool, "Chequing", "chequing").await;
    income(&pool, &id, "100").await;
    let body = json!({"account_id": id, "from": {"value": "70"},
                      "to": {"value": "50", "currency": "USD"}, "occurred_on": DAY});
    add(&pool, "/transactions/conversion", body).await;

    let (_, res) = get(&pool, &format!("/accounts/{id}/balances")).await;
    assert_eq!(
        res,
        json!([{"value": "30", "currency": "CAD"}, {"value": "50", "currency": "USD"}])
    );
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn trades_change_holdings_and_overselling_warns(pool: SqlitePool) {
    seed_ticker(&pool, "XEQT.TO").await;
    let id = account(&pool, "TFSA", "tfsa").await;
    let trade = |quantity: &str, total: &str| {
        json!({"account_id": id, "position": {"ticker": "xeqt.to", "quantity": quantity},
               "total": {"value": total}, "occurred_on": DAY})
    };

    let cash =
        json!({"account_id": id, "opening": {"cash": {"value": "1000"}}, "occurred_on": DAY});
    add(&pool, "/transactions/opening", cash.clone()).await;
    let (status, _) = post(&pool, "/transactions/opening", cash).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let shares = json!({"account_id": id, "occurred_on": DAY, "opening": {"shares": {
        "position": {"ticker": "XEQT.TO", "quantity": "5"}, "cost_basis": {"value": "100"}}}});
    add(&pool, "/transactions/opening", shares).await;
    add(&pool, "/transactions/buy", trade("5", "200")).await;
    add(&pool, "/transactions/sell", trade("4", "150")).await;

    let (_, res) = get(&pool, &format!("/accounts/{id}/holdings")).await;
    assert_eq!(res[0]["ticker"], "XEQT.TO");
    assert_eq!(res[0]["quantity"], "6");
    assert_eq!(
        res[0]["cost_basis"]["value"]
            .as_str()
            .unwrap()
            .parse::<f64>()
            .unwrap(),
        180.0
    );
    assert_eq!(get(&pool, "/warnings").await.1, json!([]));

    add(&pool, "/transactions/sell", trade("10", "400")).await;
    let (_, res) = get(&pool, "/warnings").await;
    assert_eq!(res[0]["kind"], "oversold");
    assert_eq!(res[0]["account_id"], *id);
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn bad_trades_are_rejected(pool: SqlitePool) {
    seed_ticker(&pool, "XEQT.TO").await;
    let id = account(&pool, "TFSA", "tfsa").await;

    let cases = [
        (MISSING, "XEQT.TO", "CAD", StatusCode::NOT_FOUND),
        (
            id.as_str(),
            "XEQT.TO",
            "USD",
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (id.as_str(), " ", "CAD", StatusCode::UNPROCESSABLE_ENTITY),
    ];
    for (account, ticker, currency, expected) in cases {
        let body = json!({"account_id": account, "position": {"ticker": ticker, "quantity": "1"},
                          "total": {"value": "30", "currency": currency}, "occurred_on": DAY});
        let (status, res) = post(&pool, "/transactions/buy", body.clone()).await;
        assert_eq!(status, expected, "{body}: {res}");
    }
}

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn a_transaction_can_be_edited_and_deleted(pool: SqlitePool) {
    let id = account(&pool, "Chequing", "chequing").await;
    let created = income(&pool, &id, "100").await;
    let uri = format!("/transactions/{}", created["id"].as_str().unwrap());

    let edit = json!({"amount": {"value": "80"}, "occurred_on": "2026-06-02", "note": "pay"});
    let (status, res) = put(&pool, &uri, edit.clone()).await;
    assert_eq!(status, StatusCode::OK, "{res}");
    assert_eq!(res["amount"]["value"], "80");
    assert_eq!(res["occurred_on"], "2026-06-02");
    assert_eq!(res["note"], "pay");

    let no_note = json!({"amount": {"value": "80"}, "occurred_on": DAY});
    let (status, _) = put(&pool, &uri, no_note).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "must not erase the note"
    );

    let (status, _) = send(&pool, Method::DELETE, &uri, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(get(&pool, &uri).await.0, StatusCode::NOT_FOUND);
    assert_eq!(put(&pool, &uri, edit).await.0, StatusCode::NOT_FOUND);
    let (status, _) = send(&pool, Method::DELETE, &uri, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
