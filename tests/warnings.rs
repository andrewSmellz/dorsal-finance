mod common;

use chrono::NaiveDate;
use common::{account, cad, day, deposit, seed_buy};
use dorsal_finance::{
    error::Result,
    market_data::PriceProvider,
    models::{CashKind, Currency, Money, Position, WarningKind},
    portfolio::{account_holdings, net_worth},
    queries::{insert_buy, insert_cash_flow, insert_sell, insert_transfer, list_warnings},
};
use rust_decimal::{Decimal, dec};
use sqlx::SqlitePool;
use time::OffsetDateTime;
use uuid::Uuid;

/// Every ticker is worth $30 CAD.
struct Flat;

impl PriceProvider for Flat {
    async fn price(&self, _: &str) -> Result<(Money, OffsetDateTime)> {
        Ok((cad(dec!(30)), OffsetDateTime::UNIX_EPOCH))
    }
}

fn date(month: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, d).unwrap()
}

/// Cash in before `seed_buy` spends it.
async fn fund(pool: &SqlitePool, id: Uuid, value: Decimal) {
    let amount = cad(value);
    insert_cash_flow(pool, id, CashKind::Deposit, None, amount, date(1, 1), None)
        .await
        .unwrap();
}

async fn withdraw(pool: &SqlitePool, id: Uuid, value: Decimal, on: NaiveDate) {
    insert_cash_flow(pool, id, CashKind::Withdrawal, None, cad(value), on, None)
        .await
        .unwrap();
}

async fn sell(pool: &SqlitePool, id: Uuid, quantity: Decimal, total: Money, on: NaiveDate) {
    let position = Position::new("XEQT.TO", quantity);
    insert_sell(pool, id, position, total, on, None)
        .await
        .unwrap();
}

async fn kinds(pool: &SqlitePool) -> Vec<WarningKind> {
    let warnings = list_warnings(pool).await.unwrap();
    warnings.iter().map(|w| w.kind).collect()
}

#[sqlx::test]
async fn negative_cash_is_dated_and_clears(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    withdraw(&pool, id, dec!(40), date(3, 1)).await;
    withdraw(&pool, id, dec!(10), date(4, 1)).await;

    let warnings = list_warnings(&pool).await.unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].kind, WarningKind::NegativeCash);
    assert_eq!(warnings[0].currency, Some(Currency::CAD));
    assert_eq!(warnings[0].occurred_on, date(3, 1));

    // a backdated deposit fixes it
    let amount = cad(dec!(50));
    insert_cash_flow(&pool, id, CashKind::Deposit, None, amount, date(2, 1), None)
        .await
        .unwrap();
    assert!(kinds(&pool).await.is_empty());
}

#[sqlx::test]
async fn same_day_entry_order_does_not_matter(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    withdraw(&pool, id, dec!(40), day()).await;
    deposit(&pool, id, dec!(40)).await; // also dated day()

    assert!(kinds(&pool).await.is_empty());
}

#[sqlx::test]
async fn accounts_that_allow_negative_are_not_warned(pool: SqlitePool) {
    let id = account(&pool, "Overdraft").await;
    sqlx::query("UPDATE accounts SET allow_negative = 1")
        .execute(&pool)
        .await
        .unwrap();
    withdraw(&pool, id, dec!(40), day()).await;

    assert!(kinds(&pool).await.is_empty());
}

#[sqlx::test]
async fn oversold_shares_still_value_and_clear(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    fund(&pool, id, dec!(300)).await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;
    sell(&pool, id, dec!(11), cad(dec!(330)), day()).await;

    assert_eq!(kinds(&pool).await, [WarningKind::Oversold]);
    let holdings = account_holdings(&pool, id).await.unwrap();
    assert_eq!(holdings[0].position.quantity, dec!(-1));
    // 330 cash, less the 1 share owed
    let total = net_worth(&pool, &Flat, Currency::CAD).await.unwrap();
    assert_eq!(total, dec!(300));

    // the missing buy, entered late
    seed_buy(&pool, id, "XEQT.TO", "1", "30").await;
    fund(&pool, id, dec!(30)).await; // triggers a refresh; seed_buy doesn't
    assert!(kinds(&pool).await.is_empty());
}

#[sqlx::test]
async fn selling_in_another_currency_is_a_conflict(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    fund(&pool, id, dec!(300)).await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;
    let usd = Money::new(dec!(30), Currency::USD);
    sell(&pool, id, dec!(1), usd, day()).await;

    let warnings = list_warnings(&pool).await.unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].kind, WarningKind::CurrencyConflict);
    assert_eq!(warnings[0].ticker.as_deref(), Some("XEQT.TO"));
}

#[sqlx::test]
async fn transfers_refresh_both_accounts(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    let to = account(&pool, "Savings").await;
    withdraw(&pool, to, dec!(20), date(7, 1)).await;

    insert_transfer(&pool, from, to, cad(dec!(20)), date(6, 1), None)
        .await
        .unwrap();

    let warnings = list_warnings(&pool).await.unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].account_id, from);
}

#[sqlx::test]
async fn same_day_sell_then_buy_is_the_same_as_buy_then_sell(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    fund(&pool, id, dec!(300)).await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;

    // more than is held until the buy that's entered after it
    sell(&pool, id, dec!(15), cad(dec!(450)), day()).await;
    let position = Position::new("XEQT.TO", dec!(10));
    insert_buy(&pool, &Flat, id, position, cad(dec!(200)), day(), None)
        .await
        .unwrap();

    assert!(kinds(&pool).await.is_empty());
    let holdings = account_holdings(&pool, id).await.unwrap();
    assert_eq!(holdings[0].position.quantity, dec!(5));
    // 20 shares for $500, so $25 each
    assert_eq!(holdings[0].cost_basis.value, dec!(125));
}
