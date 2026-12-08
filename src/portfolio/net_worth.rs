use super::{account_balance_by_currency, account_holdings};
use crate::error::Result;
use crate::market_data::{PriceProvider, get_fx_rate};
use crate::models::Currency;
use crate::queries::get_all_accounts;
use rust_decimal::Decimal;
use sqlx::SqlitePool;

pub async fn net_worth(
    pool: &SqlitePool,
    provider: &impl PriceProvider,
    base: Currency,
) -> Result<Decimal> {
    let accounts = get_all_accounts(pool).await?;

    let mut networth = Decimal::ZERO;
    for account in &accounts {
        println!("account name:{}", account.name);
        let balances = account_balance_by_currency(pool, account.id).await?;
        for (currency, amount) in &balances {
            let rate = get_fx_rate(provider, *currency, base).await?;
            let converted = amount * rate;
            println!(
                "  cash {} {} -> {} {} (rate {})",
                amount, currency, converted, base, rate
            );
            networth += converted;
        }

        let holdings = account_holdings(pool, account.id).await?;
        for holding in &holdings {
            println!(
                "holding {} of quantity {}",
                holding.position.ticker, holding.position.quantity
            );

            let (price, timestamp) = provider.price(holding.position.ticker.as_ref()).await?;
            println!(
                "at {}, the price of {} was {} {}",
                timestamp, holding.position.ticker, price.value, price.currency
            );

            let rate = get_fx_rate(provider, price.currency, base).await?;
            let total_value = holding.position.quantity * price.value * rate;
            println!("total value {} {} (rate {})", total_value, base, rate);
            networth += total_value;
        }
    }
    println!("{} {}", base, networth);
    Ok(networth)
}
