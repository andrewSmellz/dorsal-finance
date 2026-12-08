use crate::error::{Error, Result};
use crate::models::Currency;
use crate::queries::account::get_account_by_id;
use crate::queries::category::ensure_category;
use crate::{
    market_data::get_price_by_ticker,
    models::{
        AccountKind, CashKind, CategoryId, Money, Position, Transaction,
        TransactionKind::{self, Buy, Sell, TransferIn, TransferOut},
    },
    portfolio::account_balance,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use uuid::Uuid;
use yahoo_finance_api as yahoo;

async fn insert_transaction<'e, E>(exec: E, tx: Transaction) -> Result<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let amount = tx.amount.value.to_string();
    let currency = tx.amount.currency.to_string();

    let ticker = tx.position.as_ref().map(|p| &*p.ticker);
    let quantity = tx.position.as_ref().map(|p| p.quantity.to_string());

    sqlx::query!("
        INSERT INTO transactions
     (id, transfer_id, account_id, kind, category_id, amount, currency, ticker, quantity, occurred_on, created_at, note)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        tx.id, tx.transfer_id, tx.account_id, tx.kind, tx.category, amount, currency,
        ticker, quantity, tx.occurred_on, tx.created_at, tx.note
    )
    .execute(exec)
    .await?;
    Ok(())
}

fn parse_decimal(s: &str) -> Result<Decimal> {
    Ok(s.parse::<Decimal>()?)
}

fn parse_position(ticker: Option<String>, quantity: Option<&str>) -> Result<Option<Position>> {
    match (ticker, quantity) {
        (Some(ticker), Some(q)) => Ok(Some(Position::new(ticker, parse_decimal(q)?))),
        _ => Ok(None),
    }
}

pub async fn get_transaction_by_id<'e, E>(
    exec: E,
    transaction_id: Uuid,
) -> Result<Option<Transaction>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let row = sqlx::query!(
        r#"SELECT id as "id!: Uuid",
                  transfer_id as "transfer_id: Uuid",
                  account_id as "account_id!: Uuid",
                  kind as "kind!: TransactionKind",
                  category_id as "category_id: CategoryId",
                  amount as "amount!",
                  currency as "currency!: Currency",
                  ticker,
                  quantity,
                  occurred_on as "occurred_on!: NaiveDate",
                  created_at as "created_at!: DateTime<Utc>",
                  note
           FROM transactions
           WHERE id = ?"#,
        transaction_id
    )
    .fetch_optional(exec)
    .await?;

    row.map(|t| {
        Ok(Transaction {
            id: t.id,
            transfer_id: t.transfer_id,
            account_id: t.account_id,
            kind: t.kind,
            category: t.category_id,
            amount: Money::new(parse_decimal(&t.amount)?, t.currency),
            position: parse_position(t.ticker, t.quantity.as_deref())?,
            occurred_on: t.occurred_on,
            created_at: t.created_at,
            note: t.note,
        })
    })
    .transpose()
}

async fn ensure_funds(
    connection: &mut sqlx::SqliteConnection,
    account_id: Uuid,
    amount: Money,
) -> Result<()> {
    let account = get_account_by_id(&mut *connection, account_id)
        .await?
        .ok_or(Error::AccountNotFound(account_id))?;
    if !account.allow_negative
        && account_balance(connection, account_id, amount.currency).await? < amount.value
    {
        return Err(Error::InsufficientFunds);
    }
    Ok(())
}

pub async fn get_all_transctions_in_account<'e, E>(
    exec: E,
    account_id: Uuid,
) -> Result<Vec<Transaction>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let rows = sqlx::query!(
        r#"SELECT id as "id!: Uuid",
                  transfer_id as "transfer_id: Uuid",
                  account_id as "account_id!: Uuid",
                  kind as "kind!: TransactionKind",
                  category_id as "category_id: CategoryId",
                  amount as "amount!",
                  currency as "currency!: Currency",
                  ticker,
                  quantity,
                  occurred_on as "occurred_on!: NaiveDate",
                  created_at as "created_at!: DateTime<Utc>",
                  note
           FROM transactions
           WHERE account_id = ?
           ORDER BY occurred_on DESC, created_at DESC"#,
        account_id
    )
    .fetch_all(exec)
    .await?;

    rows.into_iter()
        .map(|t| {
            Ok(Transaction {
                id: t.id,
                transfer_id: t.transfer_id,
                account_id: t.account_id,
                kind: t.kind,
                category: t.category_id,
                amount: Money::new(parse_decimal(&t.amount)?, t.currency),
                position: parse_position(t.ticker, t.quantity.as_deref())?,
                occurred_on: t.occurred_on,
                created_at: t.created_at,
                note: t.note,
            })
        })
        .collect()
}

pub async fn get_all_transactions<'e, E>(exec: E) -> Result<Vec<Transaction>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let rows = sqlx::query!(
        r#"SELECT
            id as "id!: Uuid",
            transfer_id as "transfer_id: Uuid",
            account_id as "account_id!: Uuid",
            kind as "kind!: TransactionKind",
            category_id as "category_id: CategoryId",
            amount as "amount!",
            currency as "currency!: Currency",
            ticker,
            quantity,
            occurred_on as "occurred_on!: NaiveDate",
            created_at as "created_at!: DateTime<Utc>",
            note
        FROM transactions
        ORDER BY occurred_on DESC, created_at DESC"#
    )
    .fetch_all(exec)
    .await?;

    rows.into_iter()
        .map(|t| {
            Ok(Transaction {
                id: t.id,
                transfer_id: t.transfer_id,
                account_id: t.account_id,
                kind: t.kind,
                category: t.category_id,
                amount: Money::new(parse_decimal(&t.amount)?, t.currency),
                position: parse_position(t.ticker, t.quantity.as_deref())?,
                occurred_on: t.occurred_on,
                created_at: t.created_at,
                note: t.note,
            })
        })
        .collect()
}

pub async fn insert_transfer(
    pool: &SqlitePool,
    from: Uuid,
    to: Uuid,
    amount: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if to == from {
        return Err(Error::SameAccount);
    }
    if amount.value <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    ensure_funds(&mut tx, from, amount).await?;

    let transfer_id = Uuid::new_v4();
    let from_tx = Transaction::new(from, TransferOut, amount)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let to_tx = Transaction::new(to, TransferIn, amount)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);

    insert_transaction(&mut *tx, from_tx).await?;
    insert_transaction(&mut *tx, to_tx).await?;

    tx.commit().await?;
    Ok(transfer_id)
}

pub async fn insert_conversion(
    pool: &SqlitePool,
    account_id: Uuid,
    from: Money,
    to: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if from.value <= Decimal::ZERO || to.value <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }
    if from.currency == to.currency {
        return Err(Error::SameCurrency);
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    ensure_funds(&mut tx, account_id, from).await?;
    let transfer_id = Uuid::new_v4();
    let from_tx = Transaction::new(account_id, TransferOut, from)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let to_tx = Transaction::new(account_id, TransferIn, to)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);

    insert_transaction(&mut *tx, from_tx).await?;
    insert_transaction(&mut *tx, to_tx).await?;

    tx.commit().await?;
    Ok(transfer_id)
}

async fn insert_physical_cash_movement(
    pool: &SqlitePool,
    from: Uuid,
    to: Uuid,
    amount: Money,
    from_is_cash: bool,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if amount.value <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    for (id, should_be_cash) in [(from, from_is_cash), (to, !from_is_cash)] {
        let account = get_account_by_id(&mut *tx, id)
            .await?
            .ok_or(Error::AccountNotFound(id))?;
        if matches!(account.kind, AccountKind::Cash) != should_be_cash {
            return Err(Error::WrongAccountKind(id));
        }
    }
    ensure_funds(&mut tx, from, amount).await?;

    let transfer_id = Uuid::new_v4();
    let from_tx = Transaction::new(from, TransactionKind::Withdrawal, amount)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let to_tx = Transaction::new(to, TransactionKind::Deposit, amount)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);

    insert_transaction(&mut *tx, from_tx).await?;
    insert_transaction(&mut *tx, to_tx).await?;

    tx.commit().await?;
    Ok(transfer_id)
}

pub async fn insert_physical_cash_withdrawal(
    pool: &SqlitePool,
    from: Uuid,
    cash: Uuid,
    amount: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    insert_physical_cash_movement(pool, from, cash, amount, false, occurred_on, note).await
}

pub async fn insert_physical_cash_deposit(
    pool: &SqlitePool,
    cash: Uuid,
    to: Uuid,
    amount: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    insert_physical_cash_movement(pool, cash, to, amount, true, occurred_on, note).await
}

/// What an account held when tracking started. Negative means money owed,
/// which only accounts that allow going negative can have.
pub async fn insert_opening_balance(
    pool: &SqlitePool,
    account_id: Uuid,
    amount: Money,
    as_of: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if amount.value.is_zero() {
        return Err(Error::InvalidAmount);
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    let account = get_account_by_id(&mut *tx, account_id)
        .await?
        .ok_or(Error::AccountNotFound(account_id))?;
    if amount.value < Decimal::ZERO && !account.allow_negative {
        return Err(Error::InsufficientFunds);
    }

    let t = Transaction::new(account_id, TransactionKind::OpeningBalance, amount)
        .with_occurred_on(as_of)
        .with_optional_note(note);
    let id = t.id;
    match insert_transaction(&mut *tx, t).await {
        Err(Error::Db(sqlx::Error::Database(e))) if e.is_unique_violation() => {
            return Err(Error::DuplicateOpeningBalance(amount.currency));
        }
        other => other?,
    }

    tx.commit().await?;
    Ok(id)
}

pub async fn insert_cash_flow(
    pool: &SqlitePool,
    account_id: Uuid,
    kind: CashKind,
    category: Option<CategoryId>,
    amount: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if amount.value <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }

    match (kind.takes_category(), category) {
        (true, None) => return Err(Error::MissingCategory),
        (false, Some(_)) => return Err(Error::UnexpectedCategory),
        _ => {}
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    if let Some(c) = category {
        // a refund may point at a category that has since been archived
        ensure_category(&mut *tx, c, matches!(kind, CashKind::Refund)).await?;
    }

    if kind.is_outflow() {
        ensure_funds(&mut tx, account_id, amount).await?;
    }

    let mut t = Transaction::new(account_id, kind.into(), amount)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    if let Some(c) = category {
        t = t.with_category(c);
    }
    let id = t.id;
    insert_transaction(&mut *tx, t).await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn insert_buy(
    pool: &SqlitePool,
    provider: &yahoo::YahooConnector,
    account_id: Uuid,
    position: Position,
    total_cost: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if position.quantity <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }
    if total_cost.value <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }

    let ticker: &str = &position.ticker;

    // only look up the currency if its not known
    let maybe_cached_currency = sqlx::query_scalar!(
        r#"SELECT currency as "currency!: Currency"
           FROM transactions
           WHERE ticker = ? AND kind = 'buy'
           LIMIT 1"#,
        ticker
    )
    .fetch_optional(pool)
    .await?;

    let listing = match maybe_cached_currency {
        Some(currency) => currency,
        None => {
            get_price_by_ticker(provider, &position.ticker)
                .await?
                .0
                .currency
        }
    };
    if listing != total_cost.currency {
        return Err(Error::CurrencyMismatch {
            expected: listing,
            found: total_cost.currency,
        });
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    ensure_funds(&mut tx, account_id, total_cost).await?;

    let t = Transaction::new(account_id, Buy, total_cost)
        .with_position(position)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let id = t.id;
    insert_transaction(&mut *tx, t).await?;
    tx.commit().await?;
    Ok(id)
}

/// Shares that can be sold on `date` without leaving that sale or any later one short.
async fn sellable_quantity<'e, E>(
    exec: E,
    account_id: Uuid,
    ticker: &str,
    date: NaiveDate,
) -> Result<Decimal>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    // same order that account_holdings replays in
    let rows = sqlx::query!(
        r#"SELECT kind as "kind!: TransactionKind",
                  quantity,
                  occurred_on as "occurred_on!: NaiveDate"
           FROM transactions
           WHERE account_id = ? AND ticker = ? AND kind IN ('buy', 'sell')
           ORDER BY occurred_on, created_at"#,
        account_id,
        ticker
    )
    .fetch_all(exec)
    .await?;

    let mut held = Decimal::ZERO;
    let mut sellable = Decimal::ZERO;

    for row in rows.iter() {
        let quantity = parse_decimal(
            row.quantity
                .as_deref()
                .ok_or_else(|| sqlx::Error::Protocol("buy/sell row missing quantity".into()))?,
        )?;

        match row.kind {
            Buy => held += quantity,
            Sell => held -= quantity,
            _ => {}
        }

        if row.occurred_on <= date {
            sellable = held;
        } else {
            sellable = sellable.min(held);
        }
    }
    Ok(sellable)
}

pub async fn insert_sell(
    pool: &SqlitePool,
    account_id: Uuid,
    position: Position,
    total_return: Money,
    occurred_on: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    if position.quantity <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }
    if total_return.value <= Decimal::ZERO {
        return Err(Error::InvalidAmount);
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    let held = sellable_quantity(&mut *tx, account_id, &position.ticker, occurred_on).await?;
    if held < position.quantity {
        return Err(Error::InsufficientShares {
            ticker: position.ticker,
            requested: position.quantity,
            held,
        });
    }

    let t = Transaction::new(account_id, Sell, total_return)
        .with_position(position)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let id = t.id;
    insert_transaction(&mut *tx, t).await?;
    tx.commit().await?;
    Ok(id)
}