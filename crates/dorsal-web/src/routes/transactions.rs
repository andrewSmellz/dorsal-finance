use super::accounts::require_account;
use crate::{
    dto::MoneyDto,
    error::AppError,
    extract::{ApiJson, ApiPath, ApiQuery},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use dorsal_core::{
    error::Error as CoreError,
    models::{CashKind, CategoryId, Opening, Position, Transaction, TransactionEdit},
    queries::{
        delete_transaction, get_all_transactions, get_all_transctions_in_account,
        get_transaction_by_id, insert_buy, insert_cash_flow, insert_conversion, insert_opening,
        insert_physical_cash_deposit, insert_physical_cash_withdrawal, insert_sell,
        insert_transfer, update_transaction,
    },
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/transactions", get(list))
        .route(
            "/transactions/{id}",
            get(get_one).put(update).delete(remove),
        )
        .route("/transactions/cash-flow", post(cash_flow))
        .route("/transactions/transfer", post(transfer))
        .route("/transactions/conversion", post(conversion))
        .route("/transactions/withdrawal", post(withdrawal))
        .route("/transactions/deposit", post(deposit))
        .route("/transactions/buy", post(buy))
        .route("/transactions/sell", post(sell))
        .route("/transactions/opening", post(opening))
}

// ---- responses ----

#[derive(Serialize)]
struct TransactionDto {
    id: Uuid,
    transfer_id: Option<Uuid>,
    account_id: Uuid,
    kind: &'static str,
    category_id: Option<Uuid>,
    amount: MoneyDto,
    position: Option<PositionDto>,
    occurred_on: NaiveDate,
    created_at: DateTime<Utc>,
    note: Option<String>,
}

impl From<Transaction> for TransactionDto {
    fn from(t: Transaction) -> Self {
        TransactionDto {
            id: t.id,
            transfer_id: t.transfer_id,
            account_id: t.account_id,
            kind: t.kind.into(),
            category_id: t.category.map(|c| c.0),
            amount: t.amount.into(),
            position: t.position.map(Into::into),
            occurred_on: t.occurred_on,
            created_at: t.created_at,
            note: t.note,
        }
    }
}

/// One row was written.
#[derive(Serialize)]
struct Created {
    id: Uuid,
}

/// Two rows were written, linked by this ID.
#[derive(Serialize)]
struct CreatedPair {
    transfer_id: Uuid,
}

type CreatedResponse<T> = Result<(StatusCode, Json<T>), AppError>;

fn created(id: Uuid) -> CreatedResponse<Created> {
    Ok((StatusCode::CREATED, Json(Created { id })))
}

fn created_pair(transfer_id: Uuid) -> CreatedResponse<CreatedPair> {
    Ok((StatusCode::CREATED, Json(CreatedPair { transfer_id })))
}

// ---- requests ----

#[derive(Serialize, Deserialize)]
struct PositionDto {
    ticker: String,
    #[serde(with = "rust_decimal::serde::str")]
    quantity: Decimal,
}

impl From<PositionDto> for Position {
    fn from(p: PositionDto) -> Self {
        Position::new(p.ticker, p.quantity)
    }
}

impl From<Position> for PositionDto {
    fn from(p: Position) -> Self {
        PositionDto {
            ticker: p.ticker.to_string(),
            quantity: p.quantity,
        }
    }
}

/// No deposit or withdrawal: those move physical cash between two accounts,
/// so they have their own routes.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum CashFlowKind {
    Income,
    Expense,
    Refund,
    Dividend,
    Interest,
}

impl From<CashFlowKind> for CashKind {
    fn from(k: CashFlowKind) -> Self {
        match k {
            CashFlowKind::Income => CashKind::Income,
            CashFlowKind::Expense => CashKind::Expense,
            CashFlowKind::Refund => CashKind::Refund,
            CashFlowKind::Dividend => CashKind::Dividend,
            CashFlowKind::Interest => CashKind::Interest,
        }
    }
}

#[derive(Deserialize)]
struct ListQuery {
    account_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct NewCashFlow {
    account_id: Uuid,
    kind: CashFlowKind,
    category_id: Option<Uuid>,
    amount: MoneyDto,
    occurred_on: NaiveDate,
    note: Option<String>,
}

/// Used by transfer, withdrawal and deposit.
#[derive(Deserialize)]
struct NewTransfer {
    from_account_id: Uuid,
    to_account_id: Uuid,
    amount: MoneyDto,
    occurred_on: NaiveDate,
    note: Option<String>,
}

#[derive(Deserialize)]
struct NewConversion {
    account_id: Uuid,
    from: MoneyDto,
    to: MoneyDto,
    occurred_on: NaiveDate,
    note: Option<String>,
}

/// Used by buy and sell. `total` is the whole trade, not the price per share.
#[derive(Deserialize)]
struct NewTrade {
    account_id: Uuid,
    position: PositionDto,
    total: MoneyDto,
    occurred_on: NaiveDate,
    note: Option<String>,
}

/// `{"cash": {...}}` or `{"shares": {...}}`
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum OpeningDto {
    Cash(MoneyDto),
    Shares {
        position: PositionDto,
        cost_basis: MoneyDto,
    },
}

impl From<OpeningDto> for Opening {
    fn from(o: OpeningDto) -> Self {
        match o {
            OpeningDto::Cash(amount) => Opening::Cash(amount.into()),
            OpeningDto::Shares {
                position,
                cost_basis,
            } => Opening::Shares {
                position: position.into(),
                cost_basis: cost_basis.into(),
            },
        }
    }
}

#[derive(Deserialize)]
struct NewOpening {
    account_id: Uuid,
    opening: OpeningDto,
    occurred_on: NaiveDate,
    note: Option<String>,
}

/// The whole transaction as it should be afterwards, not only what changed.
#[derive(Deserialize)]
struct EditBody {
    amount: MoneyDto,
    category_id: Option<Uuid>,
    position: Option<PositionDto>,
    occurred_on: NaiveDate,
    // null clears it. Must be sent, so leaving it out can't erase a note.
    #[serde(deserialize_with = "Option::deserialize")]
    note: Option<String>,
}

impl From<EditBody> for TransactionEdit {
    fn from(b: EditBody) -> Self {
        TransactionEdit {
            amount: b.amount.into(),
            category: b.category_id.map(CategoryId),
            position: b.position.map(Into::into),
            occurred_on: b.occurred_on,
            note: b.note,
        }
    }
}

// ---- handlers ----

async fn list(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> Result<Json<Vec<TransactionDto>>, AppError> {
    let transactions = match q.account_id {
        Some(id) => {
            require_account(&s.pool, id).await?;
            get_all_transctions_in_account(&s.pool, id).await?
        }
        None => get_all_transactions(&s.pool).await?,
    };
    Ok(Json(transactions.into_iter().map(Into::into).collect()))
}

async fn get_one(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<TransactionDto>, AppError> {
    let transaction = get_transaction_by_id(&s.pool, id)
        .await?
        .ok_or(CoreError::TransactionNotFound(id))?;
    Ok(Json(transaction.into()))
}

async fn update(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(b): ApiJson<EditBody>,
) -> Result<Json<TransactionDto>, AppError> {
    update_transaction(&s.pool, &*s.prices, id, b.into()).await?;
    get_one(State(s), ApiPath(id)).await
}

async fn remove(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, AppError> {
    delete_transaction(&s.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn cash_flow(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewCashFlow>,
) -> CreatedResponse<Created> {
    let id = insert_cash_flow(
        &s.pool,
        b.account_id,
        b.kind.into(),
        b.category_id.map(CategoryId),
        b.amount.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created(id)
}

async fn transfer(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewTransfer>,
) -> CreatedResponse<CreatedPair> {
    let id = insert_transfer(
        &s.pool,
        b.from_account_id,
        b.to_account_id,
        b.amount.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created_pair(id)
}

async fn conversion(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewConversion>,
) -> CreatedResponse<CreatedPair> {
    let id = insert_conversion(
        &s.pool,
        b.account_id,
        b.from.into(),
        b.to.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created_pair(id)
}

/// Bank account to physical cash account.
async fn withdrawal(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewTransfer>,
) -> CreatedResponse<CreatedPair> {
    let id = insert_physical_cash_withdrawal(
        &s.pool,
        b.from_account_id,
        b.to_account_id,
        b.amount.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created_pair(id)
}

/// Physical cash account to bank account.
async fn deposit(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewTransfer>,
) -> CreatedResponse<CreatedPair> {
    let id = insert_physical_cash_deposit(
        &s.pool,
        b.from_account_id,
        b.to_account_id,
        b.amount.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created_pair(id)
}

async fn buy(State(s): State<AppState>, ApiJson(b): ApiJson<NewTrade>) -> CreatedResponse<Created> {
    // before the Yahoo lookup that a new ticker needs
    require_account(&s.pool, b.account_id).await?;
    let id = insert_buy(
        &s.pool,
        &*s.prices,
        b.account_id,
        b.position.into(),
        b.total.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created(id)
}

async fn sell(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewTrade>,
) -> CreatedResponse<Created> {
    let id = insert_sell(
        &s.pool,
        b.account_id,
        b.position.into(),
        b.total.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created(id)
}

async fn opening(
    State(s): State<AppState>,
    ApiJson(b): ApiJson<NewOpening>,
) -> CreatedResponse<Created> {
    require_account(&s.pool, b.account_id).await?;
    let id = insert_opening(
        &s.pool,
        &*s.prices,
        b.account_id,
        b.opening.into(),
        b.occurred_on,
        b.note.as_deref(),
    )
    .await?;
    created(id)
}
