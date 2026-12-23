use crate::error::{Error, Result};
use crate::models::Currency;
use crate::queries::account::get_account_by_id;
use crate::queries::category::ensure_category;
use crate::queries::warning::refresh_warnings;
use crate::{
    market_data::PriceProvider,
    models::{
        AccountKind, CashKind, CategoryId, Money, Opening, Position, Transaction, TransactionEdit,
        TransactionKind::{
            self, Buy, ConvertIn, ConvertOut, OpeningBalance, OpeningPosition, Sell, TransferIn,
            TransferOut,
        },
    },
};

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::{Decimal, dec};
use sqlx::{SqliteConnection, SqlitePool};
use uuid::Uuid;

const MAX_AMOUNT: Decimal = dec!(1_000_000_000_000);

fn check_limits(tx: &Transaction) -> Result<()> {
    if tx.amount.value.abs() > MAX_AMOUNT
        || tx
            .position
            .as_ref()
            .is_some_and(|p| p.quantity > MAX_AMOUNT)
    {
        return Err(Error::AmountTooLarge);
    }
    if tx.position.as_ref().is_some_and(|p| p.ticker.is_empty()) {
        return Err(Error::UnknownTicker(String::new()));
    }
    Ok(())
}

async fn insert_transaction<'e, E>(exec: E, tx: Transaction) -> Result<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    check_limits(&tx)?;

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
    .await
    .map_err(|e| match e {
        // categories are checked before this, so only the account can be missing
        sqlx::Error::Database(ref d) if d.is_foreign_key_violation() => {
            Error::AccountNotFound(tx.account_id)
        }
        other => other.into(),
    })?;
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
    refresh_warnings(&mut tx, from).await?;
    refresh_warnings(&mut tx, to).await?;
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
    let transfer_id = Uuid::new_v4();
    let from_tx = Transaction::new(account_id, ConvertOut, from)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let to_tx = Transaction::new(account_id, ConvertIn, to)
        .with_transfer_id(transfer_id)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);

    insert_transaction(&mut *tx, from_tx).await?;
    insert_transaction(&mut *tx, to_tx).await?;

    refresh_warnings(&mut tx, account_id).await?;
    tx.commit().await?;
    Ok(transfer_id)
}

pub async fn insert_physical_cash_movement(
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

    refresh_warnings(&mut tx, from).await?;
    refresh_warnings(&mut tx, to).await?;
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

async fn check_listing_currency(
    pool: &SqlitePool,
    provider: &impl PriceProvider,
    ticker: &str,
    currency: Currency,
) -> Result<()> {
    let known = sqlx::query_scalar!(
        r#"SELECT currency as "currency!: Currency"
           FROM transactions
           WHERE ticker = ? AND kind IN ('buy', 'opening_position')
           LIMIT 1"#,
        ticker
    )
    .fetch_optional(pool)
    .await?;

    let listing = match known {
        Some(c) => c,
        None => provider.price(ticker).await?.0.currency,
    };
    if listing != currency {
        return Err(Error::CurrencyMismatch {
            expected: listing,
            found: currency,
        });
    }
    Ok(())
}

pub async fn insert_opening(
    pool: &SqlitePool,
    provider: &impl PriceProvider,
    account_id: Uuid,
    opening: Opening,
    as_of: NaiveDate,
    note: Option<&str>,
) -> Result<Uuid> {
    let is_cash = matches!(opening, Opening::Cash(_));
    let t = match opening {
        Opening::Cash(amount) => {
            if amount.value.is_zero() {
                return Err(Error::InvalidAmount);
            }
            Transaction::new(account_id, OpeningBalance, amount)
        }
        Opening::Shares {
            position,
            cost_basis,
        } => {
            if position.quantity <= Decimal::ZERO || cost_basis.value < Decimal::ZERO {
                return Err(Error::InvalidAmount);
            }
            check_listing_currency(pool, provider, &position.ticker, cost_basis.currency).await?;
            Transaction::new(account_id, OpeningPosition, cost_basis).with_position(position)
        }
    }
    .with_occurred_on(as_of)
    .with_optional_note(note);
    let id = t.id;
    let currency = t.amount.currency;

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    get_account_by_id(&mut *tx, account_id)
        .await?
        .ok_or(Error::AccountNotFound(account_id))?;

    match insert_transaction(&mut *tx, t).await {
        Err(Error::Db(sqlx::Error::Database(e))) if is_cash && e.is_unique_violation() => {
            return Err(Error::DuplicateOpeningBalance(currency));
        }
        other => other?,
    }
    refresh_warnings(&mut tx, account_id).await?;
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

    let mut t = Transaction::new(account_id, kind.into(), amount)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    if let Some(c) = category {
        t = t.with_category(c);
    }
    let id = t.id;
    insert_transaction(&mut *tx, t).await?;
    refresh_warnings(&mut tx, account_id).await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn insert_buy(
    pool: &SqlitePool,
    provider: &impl PriceProvider,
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

    check_listing_currency(pool, provider, &position.ticker, total_cost.currency).await?;

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    let t = Transaction::new(account_id, Buy, total_cost)
        .with_position(position)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let id = t.id;
    insert_transaction(&mut *tx, t).await?;
    refresh_warnings(&mut tx, account_id).await?;
    tx.commit().await?;
    Ok(id)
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

    let t = Transaction::new(account_id, Sell, total_return)
        .with_position(position)
        .with_occurred_on(occurred_on)
        .with_optional_note(note);
    let id = t.id;
    insert_transaction(&mut *tx, t).await?;
    refresh_warnings(&mut tx, account_id).await?;
    tx.commit().await?;
    Ok(id)
}

/// The other row of a transfer, conversion, withdrawal or deposit.
async fn other_half(conn: &mut SqliteConnection, t: &Transaction) -> Result<Option<Transaction>> {
    let Some(transfer_id) = t.transfer_id else {
        return Ok(None);
    };
    let other = sqlx::query_scalar!(
        r#"SELECT id as "id!: Uuid" FROM transactions WHERE transfer_id = ? AND id <> ?"#,
        transfer_id,
        t.id
    )
    .fetch_optional(&mut *conn)
    .await?;

    match other {
        Some(id) => get_transaction_by_id(&mut *conn, id).await,
        None => Ok(None),
    }
}

/// Deletes a transaction. If it is half of a pair, both halves are deleted.
pub async fn delete_transaction(pool: &SqlitePool, id: Uuid) -> Result<()> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    let t = get_transaction_by_id(&mut *tx, id)
        .await?
        .ok_or(Error::TransactionNotFound(id))?;
    let other = other_half(&mut tx, &t).await?;

    for row in std::iter::once(t).chain(other) {
        sqlx::query!("DELETE FROM transactions WHERE id = ?", row.id)
            .execute(&mut *tx)
            .await?;
        refresh_warnings(&mut tx, row.account_id).await?;
    }
    tx.commit().await?;
    Ok(())
}

fn check_edit(kind: TransactionKind, edit: &TransactionEdit) -> Result<()> {
    let value = edit.amount.value;
    let amount_ok = match kind {
        OpeningBalance => !value.is_zero(), // negative = money owed
        OpeningPosition => value >= Decimal::ZERO,
        _ => value > Decimal::ZERO,
    };
    if !amount_ok {
        return Err(Error::InvalidAmount);
    }

    match (kind.takes_category(), edit.category) {
        (true, None) => return Err(Error::MissingCategory),
        (false, Some(_)) => return Err(Error::UnexpectedCategory),
        _ => {}
    }
    match (kind.takes_position(), &edit.position) {
        (true, None) => Err(Error::MissingPosition),
        (false, Some(_)) => Err(Error::UnexpectedPosition),
        (true, Some(p)) if p.quantity <= Decimal::ZERO => Err(Error::InvalidAmount),
        _ => Ok(()),
    }
}

async fn update_row(conn: &mut SqliteConnection, t: &Transaction) -> Result<()> {
    check_limits(t)?;

    let amount = t.amount.value.to_string();
    let currency = t.amount.currency.to_string();
    let ticker = t.position.as_ref().map(|p| &*p.ticker);
    let quantity = t.position.as_ref().map(|p| p.quantity.to_string());

    sqlx::query!(
        "UPDATE transactions
         SET category_id = ?, amount = ?, currency = ?, ticker = ?, quantity = ?,
             occurred_on = ?, note = ?
         WHERE id = ?",
        t.category,
        amount,
        currency,
        ticker,
        quantity,
        t.occurred_on,
        t.note,
        t.id
    )
    .execute(conn)
    .await
    .map_err(|e| match e {
        // the only unique index an edit can hit is one opening balance per currency
        sqlx::Error::Database(ref d) if d.is_unique_violation() => {
            Error::DuplicateOpeningBalance(t.amount.currency)
        }
        other => other.into(),
    })?;
    Ok(())
}

/// Replaces the editable fields of a transaction. If it is half of a pair, the date and
/// note change on both halves. So does the amount, except in a conversion, where each
/// half has its own.
pub async fn update_transaction(
    pool: &SqlitePool,
    provider: &impl PriceProvider,
    id: Uuid,
    edit: TransactionEdit,
) -> Result<()> {
    let kind = get_transaction_by_id(pool, id)
        .await?
        .ok_or(Error::TransactionNotFound(id))?
        .kind;
    check_edit(kind, &edit)?;
    // may ask Yahoo, so it runs before the write lock is taken
    if let Some(position) = &edit.position
        && kind.adds_shares()
    {
        check_listing_currency(pool, provider, &position.ticker, edit.amount.currency).await?;
    }

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    // read again: it may have changed before the lock was taken
    let old = get_transaction_by_id(&mut *tx, id)
        .await?
        .ok_or(Error::TransactionNotFound(id))?;
    if let Some(c) = edit.category {
        // keeping an archived category is fine, switching an expense to one isn't
        let allow_archived = old.category == Some(c) || kind == TransactionKind::Refund;
        ensure_category(&mut *tx, c, allow_archived).await?;
    }

    if let Some(other) = other_half(&mut tx, &old).await? {
        let amount = match kind {
            ConvertIn | ConvertOut if other.amount.currency == edit.amount.currency => {
                return Err(Error::SameCurrency);
            }
            ConvertIn | ConvertOut => other.amount,
            _ => edit.amount,
        };
        let other = Transaction { amount, ..other }
            .with_occurred_on(edit.occurred_on)
            .with_optional_note(edit.note.as_deref());
        update_row(&mut tx, &other).await?;
        refresh_warnings(&mut tx, other.account_id).await?;
    }

    let new = Transaction {
        amount: edit.amount,
        category: edit.category,
        position: edit.position,
        ..old
    }
    .with_occurred_on(edit.occurred_on)
    .with_optional_note(edit.note.as_deref());
    update_row(&mut tx, &new).await?;
    refresh_warnings(&mut tx, new.account_id).await?;

    tx.commit().await?;
    Ok(())
}
