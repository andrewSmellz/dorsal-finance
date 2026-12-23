mod common;

use common::{Flat, account, balance, cad, day, deposit, seed_buy};
use dorsal_core::{
    error::{Error, Result},
    models::{
        CashKind, CategoryId, Currency, Money, Opening, Position, Transaction, TransactionEdit,
        TransactionKind,
    },
    portfolio::account_balance,
    queries::{
        create_category, delete_transaction, get_all_transactions, get_all_transctions_in_account,
        get_transaction_by_id, insert_cash_flow, insert_conversion, insert_opening, insert_sell,
        insert_transfer, list_warnings, set_category_archived, update_transaction,
    },
};
use rust_decimal::{Decimal, dec};
use sqlx::SqlitePool;
use uuid::Uuid;

/// An edit that changes nothing, to adjust from.
fn unchanged(t: &Transaction) -> TransactionEdit {
    TransactionEdit {
        amount: t.amount,
        category: t.category,
        position: t.position.clone(),
        occurred_on: t.occurred_on,
        note: t.note.clone(),
    }
}

async fn load(pool: &SqlitePool, id: Uuid) -> Transaction {
    get_transaction_by_id(pool, id).await.unwrap().unwrap()
}

async fn update(pool: &SqlitePool, id: Uuid, edit: TransactionEdit) -> Result<()> {
    update_transaction(pool, &Flat, id, edit).await
}

async fn find(pool: &SqlitePool, account: Uuid, kind: TransactionKind) -> Transaction {
    let txs = get_all_transctions_in_account(pool, account).await.unwrap();
    txs.into_iter().find(|t| t.kind == kind).unwrap()
}

async fn expense(pool: &SqlitePool, id: Uuid, category: CategoryId, value: Decimal) -> Uuid {
    let kind = CashKind::Expense;
    insert_cash_flow(pool, id, kind, Some(category), cad(value), day(), None)
        .await
        .unwrap()
}

#[sqlx::test]
async fn deleting_removes_the_row_and_its_warning(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let food = create_category(&pool, None, "Trips").await.unwrap().id;
    deposit(&pool, id, dec!(10)).await;
    let spent = expense(&pool, id, food, dec!(50)).await;
    assert_eq!(list_warnings(&pool).await.unwrap().len(), 1);

    delete_transaction(&pool, spent).await.unwrap();

    assert_eq!(balance(&pool, id).await, dec!(10));
    assert!(list_warnings(&pool).await.unwrap().is_empty());
    assert!(matches!(
        delete_transaction(&pool, spent).await,
        Err(Error::TransactionNotFound(_))
    ));
}

#[sqlx::test]
async fn deleting_either_half_of_a_transfer_deletes_both(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    let to = account(&pool, "Savings").await;

    for (owner, kind) in [
        (from, TransactionKind::TransferOut),
        (to, TransactionKind::TransferIn),
    ] {
        insert_transfer(&pool, from, to, cad(dec!(40)), day(), None)
            .await
            .unwrap();
        assert_eq!(list_warnings(&pool).await.unwrap().len(), 1);

        delete_transaction(&pool, find(&pool, owner, kind).await.id)
            .await
            .unwrap();

        assert!(get_all_transactions(&pool).await.unwrap().is_empty());
        assert!(list_warnings(&pool).await.unwrap().is_empty());
    }
}

#[sqlx::test]
async fn editing_replaces_the_fields_and_keeps_the_rest(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let trips = create_category(&pool, None, "Trips").await.unwrap().id;
    let pets = create_category(&pool, None, "Pets").await.unwrap().id;
    let spent = expense(&pool, id, trips, dec!(50)).await;
    let before = load(&pool, spent).await;

    let edit = TransactionEdit {
        amount: cad(dec!(20)),
        category: Some(pets),
        position: None,
        occurred_on: day().succ_opt().unwrap(),
        note: Some(" vet ".into()),
    };
    update(&pool, spent, edit).await.unwrap();

    let expected = Transaction {
        amount: cad(dec!(20)),
        category: Some(pets),
        occurred_on: day().succ_opt().unwrap(),
        note: Some("vet".into()),
        ..before
    };
    assert_eq!(load(&pool, spent).await, expected);
    assert_eq!(balance(&pool, id).await, dec!(-20));
}

#[sqlx::test]
async fn editing_either_half_of_a_transfer_changes_both(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    let to = account(&pool, "Savings").await;
    insert_transfer(&pool, from, to, cad(dec!(40)), day(), None)
        .await
        .unwrap();
    let out = find(&pool, from, TransactionKind::TransferOut).await;
    let into = find(&pool, to, TransactionKind::TransferIn).await;

    for (half, value) in [(&out, dec!(30)), (&into, dec!(25))] {
        let edit = TransactionEdit {
            amount: cad(value),
            occurred_on: day().succ_opt().unwrap(),
            note: Some("rent".into()),
            ..unchanged(half)
        };
        update(&pool, half.id, edit).await.unwrap();

        for id in [out.id, into.id] {
            let t = load(&pool, id).await;
            assert_eq!(t.amount, cad(value));
            assert_eq!(t.occurred_on, day().succ_opt().unwrap());
            assert_eq!(t.note.as_deref(), Some("rent"));
        }
        assert_eq!(balance(&pool, from).await, -value);
        assert_eq!(balance(&pool, to).await, value);
    }
}

#[sqlx::test]
async fn editing_a_conversion_changes_one_amount_but_both_dates(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let usd = |v| Money::new(v, Currency::USD);
    insert_conversion(&pool, id, cad(dec!(100)), usd(dec!(70)), day(), None)
        .await
        .unwrap();
    let into = find(&pool, id, TransactionKind::ConvertIn).await;
    let out = find(&pool, id, TransactionKind::ConvertOut).await;

    let edit = TransactionEdit {
        amount: usd(dec!(72)),
        occurred_on: day().succ_opt().unwrap(),
        ..unchanged(&into)
    };
    update(&pool, into.id, edit).await.unwrap();

    assert_eq!(balance(&pool, id).await, dec!(-100));
    let dollars = account_balance(&pool, id, Currency::USD).await.unwrap();
    assert_eq!(dollars, dec!(72));
    assert_eq!(
        load(&pool, out.id).await.occurred_on,
        day().succ_opt().unwrap()
    );

    let same = TransactionEdit {
        amount: cad(dec!(72)),
        ..unchanged(&into)
    };
    let result = update(&pool, into.id, same).await;
    assert!(matches!(result, Err(Error::SameCurrency)));
}

#[sqlx::test]
async fn edits_refresh_warnings(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;
    deposit(&pool, id, dec!(300)).await;
    sqlx::query("UPDATE accounts SET allow_negative = 1")
        .execute(&pool)
        .await
        .unwrap();
    let position = |q| Position::new("XEQT.TO", q);
    let sold = insert_sell(&pool, id, position(dec!(5)), cad(dec!(150)), day(), None)
        .await
        .unwrap();
    assert!(list_warnings(&pool).await.unwrap().is_empty());

    for (quantity, warnings) in [(dec!(11), 1), (dec!(10), 0)] {
        let edit = TransactionEdit {
            position: Some(position(quantity)),
            ..unchanged(&load(&pool, sold).await)
        };
        update(&pool, sold, edit).await.unwrap();
        assert_eq!(list_warnings(&pool).await.unwrap().len(), warnings);
    }
}

#[sqlx::test]
async fn edits_follow_the_same_rules_as_new_transactions(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    let trips = create_category(&pool, None, "Trips").await.unwrap().id;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;
    deposit(&pool, id, dec!(300)).await;
    let spent = load(&pool, expense(&pool, id, trips, dec!(5)).await).await;
    let bought = find(&pool, id, TransactionKind::Buy).await;
    let paid = find(&pool, id, TransactionKind::Deposit).await;

    let result = |t: &Transaction, edit| {
        let (pool, id) = (pool.clone(), t.id);
        async move { update(&pool, id, edit).await.unwrap_err() }
    };
    let position = |q| Some(Position::new("XEQT.TO", q));

    let edit = TransactionEdit {
        amount: cad(dec!(0)),
        ..unchanged(&paid)
    };
    assert!(matches!(result(&paid, edit).await, Error::InvalidAmount));
    let edit = TransactionEdit {
        amount: cad(Decimal::MAX),
        ..unchanged(&paid)
    };
    assert!(matches!(result(&paid, edit).await, Error::AmountTooLarge));
    let edit = TransactionEdit {
        category: Some(trips),
        ..unchanged(&paid)
    };
    assert!(matches!(
        result(&paid, edit).await,
        Error::UnexpectedCategory
    ));
    let edit = TransactionEdit {
        position: position(dec!(1)),
        ..unchanged(&paid)
    };
    assert!(matches!(
        result(&paid, edit).await,
        Error::UnexpectedPosition
    ));
    let edit = TransactionEdit {
        category: None,
        ..unchanged(&spent)
    };
    assert!(matches!(result(&spent, edit).await, Error::MissingCategory));
    let edit = TransactionEdit {
        position: None,
        ..unchanged(&bought)
    };
    assert!(matches!(
        result(&bought, edit).await,
        Error::MissingPosition
    ));
    let edit = TransactionEdit {
        position: position(dec!(0)),
        ..unchanged(&bought)
    };
    assert!(matches!(result(&bought, edit).await, Error::InvalidAmount));
    let usd = Money::new(dec!(300), Currency::USD);
    let edit = TransactionEdit {
        amount: usd,
        ..unchanged(&bought)
    };
    assert!(matches!(
        result(&bought, edit).await,
        Error::CurrencyMismatch { .. }
    ));

    // nothing was saved by any of those
    for t in [spent, bought, paid] {
        assert_eq!(load(&pool, t.id).await, t);
    }
}

#[sqlx::test]
async fn an_expense_can_keep_an_archived_category_but_not_switch_to_one(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let trips = create_category(&pool, None, "Trips").await.unwrap().id;
    let pets = create_category(&pool, None, "Pets").await.unwrap().id;
    let spent = expense(&pool, id, trips, dec!(5)).await;
    for c in [trips, pets] {
        set_category_archived(&pool, c, true).await.unwrap();
    }
    let t = load(&pool, spent).await;

    let keep = TransactionEdit {
        amount: cad(dec!(6)),
        ..unchanged(&t)
    };
    update(&pool, spent, keep).await.unwrap();

    let switch = TransactionEdit {
        category: Some(pets),
        ..unchanged(&t)
    };
    let result = update(&pool, spent, switch).await;
    assert!(matches!(result, Err(Error::CategoryArchived(_))));
}

#[sqlx::test]
async fn opening_balances_can_be_negative_but_stay_one_per_currency(pool: SqlitePool) {
    let id = account(&pool, "Visa").await;
    let usd = Money::new(dec!(5), Currency::USD);
    let mut ids = Vec::new();
    for amount in [cad(dec!(10)), usd] {
        let opening = Opening::Cash(amount);
        ids.push(
            insert_opening(&pool, &Flat, id, opening, day(), None)
                .await
                .unwrap(),
        );
    }
    let t = load(&pool, ids[0]).await;

    let owed = TransactionEdit {
        amount: cad(dec!(-80)),
        ..unchanged(&t)
    };
    update(&pool, t.id, owed).await.unwrap();
    assert_eq!(balance(&pool, id).await, dec!(-80));

    let clash = TransactionEdit {
        amount: usd,
        ..unchanged(&t)
    };
    let result = update(&pool, t.id, clash).await;
    assert!(matches!(
        result,
        Err(Error::DuplicateOpeningBalance(Currency::USD))
    ));
}
