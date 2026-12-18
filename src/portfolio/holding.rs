use crate::error::Result;
use crate::models::Holding;
use crate::models::TransactionKind::*;
use crate::queries::get_all_transctions_in_account;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

pub async fn account_holdings<'e, E>(exec: E, account_id: Uuid) -> Result<Vec<Holding>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let mut txs = get_all_transctions_in_account(exec, account_id).await?;
    txs.reverse();
    // Dates have no time, so only a day's net matters. Applying its buys first keeps
    // entry order from changing the cost basis.
    txs.sort_by_key(|t| (t.occurred_on, !t.kind.adds_shares()));

    //key is ticker, the value is the total holdings of that ticket
    //loop through all the transactions and calculate how many of whatever ticker fund is owned
    let mut map: BTreeMap<Arc<str>, Holding> = BTreeMap::new();

    for tx in &txs {
        let Some(position) = &tx.position else {
            continue;
        };
        let holding = map.entry(Arc::clone(&position.ticker)).or_insert_with(|| {
            // the first buy sets the currency, even if a sell is dated before it
            let currency = txs
                .iter()
                .find(|t| {
                    t.kind.adds_shares()
                        && t.position.as_ref().map(|p| &p.ticker) == Some(&position.ticker)
                })
                .map_or(tx.amount.currency, |t| t.amount.currency);
            Holding::new(Arc::clone(&position.ticker), currency)
        });
        match tx.kind {
            Buy | OpeningPosition => {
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
        .filter(|h| !h.position.quantity.is_zero())
        .collect())
}
