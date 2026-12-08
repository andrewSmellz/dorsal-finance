// each test file compiles this separately and may not use every helper
#![allow(dead_code)]

use chrono::NaiveDate;
use dorsal_finance::{
    models::{Account, AccountKind, CashKind, Currency, Money},
    portfolio::account_balance,
    queries::{insert_account, insert_cash_flow},
};
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use uuid::Uuid;

/// A fixed date after the one `seed_buy` uses.
pub fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 1).unwrap()
}

pub fn cad(value: Decimal) -> Money {
    Money::new(value, Currency::CAD)
}

pub async fn account(pool: &SqlitePool, name: &str) -> Uuid {
    let account = Account::new(name.into(), AccountKind::Chequing);
    let id = account.id;
    insert_account(pool, account).await.unwrap();
    id
}

pub async fn deposit(pool: &SqlitePool, id: Uuid, value: Decimal) {
    insert_cash_flow(pool, id, CashKind::Deposit, None, cad(value), day(), None)
        .await
        .unwrap();
}

pub async fn balance(pool: &SqlitePool, id: Uuid) -> Decimal {
    account_balance(pool, id, Currency::CAD).await.unwrap()
}

/// Inserts a buy directly, because `buy` asks Yahoo for a new ticker's currency.
pub async fn seed_buy(pool: &SqlitePool, id: Uuid, ticker: &str, quantity: &str, cost: &str) {
    sqlx::query(
        "INSERT INTO transactions
         (id, account_id, kind, amount, currency, ticker, quantity, occurred_on, created_at)
         VALUES (?, ?, 'buy', ?, 'CAD', ?, ?, '2026-01-01', '2026-01-01T00:00:00Z')",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind(cost)
    .bind(ticker)
    .bind(quantity)
    .execute(pool)
    .await
    .unwrap();
}
