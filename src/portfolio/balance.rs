use rust_decimal::Decimal;
use std::collections::BTreeMap;
use uuid::Uuid;

use crate::error::Result;

use crate::models::{Currency, TransactionKind::*};
use crate::queries::get_all_transctions_in_account;

pub async fn account_balance_by_currency<'e, E>(
    exec: E,
    account_id: Uuid,
) -> Result<BTreeMap<Currency, Decimal>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let txs = get_all_transctions_in_account(exec, account_id).await?;
    let mut balances: BTreeMap<Currency, Decimal> = BTreeMap::new();

    for tx in &txs {
        let entry = balances.entry(tx.amount.currency).or_insert(Decimal::ZERO);
        match tx.kind {
            Deposit | Income | Refund | OpeningBalance | Sell | Dividend | Interest
            | TransferIn => *entry += tx.amount.value,
            Withdrawal | Expense | Buy | TransferOut => *entry -= tx.amount.value,
        }
    }

    Ok(balances)
}

pub async fn account_balance<'e, E>(
    exec: E,
    account_id: Uuid,
    currency: Currency,
) -> Result<Decimal>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let balances = account_balance_by_currency(exec, account_id).await?;
    Ok(balances.get(&currency).copied().unwrap_or(Decimal::ZERO))
}
