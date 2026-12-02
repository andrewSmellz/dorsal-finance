use crate::error::Result;
use crate::models::Holding;
use crate::models::TransactionKind::*;
use crate::queries::get_all_transctions_in_account;
use rust_decimal::Decimal;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

pub async fn account_holdings<'e, E>(exec: E, account_id: Uuid) -> Result<Vec<Holding>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let mut txs = get_all_transctions_in_account(exec, account_id).await?;
    txs.reverse();

    //key is ticker, the value is the total holdings of that ticket
    //loop through all the transactions and calculate how many of whatever ticker fund is owned
    let mut map: BTreeMap<Arc<str>, Holding> = BTreeMap::new();

    for tx in &txs {
        let Some(position) = &tx.position else {
            continue;
        };
        let holding = map
            .entry(Arc::clone(&position.ticker))
            .or_insert_with(|| Holding::new(Arc::clone(&position.ticker), tx.amount.currency));
        match tx.kind {
            Buy => {
                holding.apply_buy(position.quantity, tx.amount)?;
            }
            Sell => {
                holding.apply_sell(position.quantity)?;
            }
            _ => {}
        }
    }

    Ok(map
        .into_values()
        .filter(|h| h.position.quantity > Decimal::ZERO)
        .collect())
}
