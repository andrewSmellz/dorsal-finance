use crate::error::{Error, Result};
use crate::models::{Account, Currency, Transaction, TransactionKind, Warning, WarningKind};
use crate::queries::{get_account_by_id, get_all_transctions_in_account};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use uuid::Uuid;

fn find_warnings(account: &Account, txs: &[Transaction]) -> Vec<Warning> {
    // a ticker's currency is the one it was first bought in
    let mut listed: BTreeMap<&str, Currency> = BTreeMap::new();
    for tx in txs.iter().filter(|t| t.kind == TransactionKind::Buy) {
        if let Some(position) = &tx.position {
            listed.entry(&position.ticker).or_insert(tx.amount.currency);
        }
    }

    let mut cash: BTreeMap<Currency, Decimal> = BTreeMap::new();
    let mut shares: BTreeMap<Arc<str>, Decimal> = BTreeMap::new();

    let mut negative: BTreeSet<Currency> = BTreeSet::new();
    let mut oversold: BTreeSet<Arc<str>> = BTreeSet::new();
    let mut conflicted: BTreeSet<Arc<str>> = BTreeSet::new();
    let mut warnings = Vec::new();

    let warning = |kind, currency, ticker, occurred_on: NaiveDate, detail| Warning {
        account_id: account.id,
        kind,
        currency,
        ticker,
        occurred_on,
        detail,
    };

    for day in txs.chunk_by(|a, b| a.occurred_on == b.occurred_on) {
        let date = day[0].occurred_on;

        for tx in day {
            use TransactionKind::*;

            let balance = cash.entry(tx.amount.currency).or_default();
            match tx.kind {
                Deposit | Income | Refund | OpeningBalance | Sell | Dividend | Interest
                | TransferIn => *balance += tx.amount.value,
                Withdrawal | Expense | Buy | TransferOut => *balance -= tx.amount.value,
            }

            let Some(position) = &tx.position else {
                continue;
            };
            let ticker = &position.ticker;

            match tx.kind {
                Buy => *shares.entry(Arc::clone(ticker)).or_default() += position.quantity,
                Sell => *shares.entry(Arc::clone(ticker)).or_default() -= position.quantity,
                _ => continue,
            }

            if let Some(&expected) = listed.get(&**ticker)
                && expected != tx.amount.currency
                && conflicted.insert(Arc::clone(ticker))
            {
                let found = tx.amount.currency;
                warnings.push(warning(
                    WarningKind::CurrencyConflict,
                    Some(found),
                    Some(Arc::clone(ticker)),
                    date,
                    format!("{ticker} was bought in {expected} but has a transaction in {found}"),
                ));
            }
        }

        if !account.allow_negative {
            for (&currency, &balance) in &cash {
                if balance < Decimal::ZERO && negative.insert(currency) {
                    warnings.push(warning(
                        WarningKind::NegativeCash,
                        Some(currency),
                        None,
                        date,
                        format!("cash is {balance} {currency}"),
                    ));
                }
            }
        }

        for (ticker, &quantity) in &shares {
            if quantity < Decimal::ZERO && oversold.insert(Arc::clone(ticker)) {
                let short = -quantity;
                warnings.push(warning(
                    WarningKind::Oversold,
                    None,
                    Some(Arc::clone(ticker)),
                    date,
                    format!("sold {short} more {ticker} than held"),
                ));
            }
        }
    }

    warnings
}

pub async fn refresh_warnings(conn: &mut SqliteConnection, account_id: Uuid) -> Result<()> {
    let account = get_account_by_id(&mut *conn, account_id)
        .await?
        .ok_or(Error::AccountNotFound(account_id))?;
    let mut txs = get_all_transctions_in_account(&mut *conn, account_id).await?;
    txs.reverse(); // the query returns newest first

    sqlx::query!("DELETE FROM warnings WHERE account_id = ?", account_id)
        .execute(&mut *conn)
        .await?;

    for warning in find_warnings(&account, &txs) {
        let currency = warning.currency.map(|c| c.to_string());
        let ticker = warning.ticker.as_deref();

        sqlx::query!(
            "INSERT INTO warnings (account_id, kind, currency, ticker, occurred_on, detail)
             VALUES (?, ?, ?, ?, ?, ?)",
            warning.account_id,
            warning.kind,
            currency,
            ticker,
            warning.occurred_on,
            warning.detail,
        )
        .execute(&mut *conn)
        .await?;
    }

    Ok(())
}

pub async fn list_warnings<'e, E>(exec: E) -> Result<Vec<Warning>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let rows = sqlx::query!(
        r#"SELECT account_id as "account_id!: Uuid",
                  kind as "kind!: WarningKind",
                  currency as "currency: Currency",
                  ticker,
                  occurred_on as "occurred_on!: NaiveDate",
                  detail as "detail!"
           FROM warnings
           ORDER BY occurred_on, account_id, kind, ticker, currency"#
    )
    .fetch_all(exec)
    .await?;

    Ok(rows
        .into_iter()
        .map(|w| Warning {
            account_id: w.account_id,
            kind: w.kind,
            currency: w.currency,
            ticker: w.ticker.map(Arc::from),
            occurred_on: w.occurred_on,
            detail: w.detail,
        })
        .collect())
}
