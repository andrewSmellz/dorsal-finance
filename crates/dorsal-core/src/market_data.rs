use crate::error::{Error, Result};
use crate::models::{Currency, Money};
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use time::OffsetDateTime;
use yahoo_finance_api::{self as yahoo, YahooError};

pub use yahoo_finance_api::YahooConnector;
pub trait PriceProvider: Send + Sync {
    fn price(&self, ticker: &str) -> impl Future<Output = Result<(Money, OffsetDateTime)>> + Send;
}

impl PriceProvider for yahoo::YahooConnector {
    async fn price(&self, ticker: &str) -> Result<(Money, OffsetDateTime)> {
        get_price_by_ticker(self, ticker).await
    }
}

pub async fn get_price_by_ticker(
    provider: &yahoo::YahooConnector,
    ticker: &str,
) -> Result<(Money, OffsetDateTime)> {
    if ticker.is_empty() {
        return Err(Error::UnknownTicker(String::new()));
    }
    let map_err = |e| match e {
        YahooError::ApiError(_) | YahooError::NoResult | YahooError::NoQuotes => {
            Error::UnknownTicker(ticker.into())
        }
        // how the crate reports Yahoo's 404 for a symbol that doesn't exist
        YahooError::FetchFailed(ref m) if m.starts_with("404") => {
            Error::UnknownTicker(ticker.into())
        }
        other => other.into(),
    };

    let response = provider
        .get_latest_quotes(ticker, "1d")
        .await
        .map_err(map_err)?;
    let quote = response.last_quote().map_err(map_err)?;
    let time = OffsetDateTime::from_unix_timestamp(quote.timestamp)
        .map_err(|_| Error::NoPrice(ticker.into()))?;

    let price = Decimal::from_f64(quote.close).ok_or_else(|| Error::NoPrice(ticker.into()))?;

    let raw = response
        .metadata()?
        .currency
        .ok_or_else(|| Error::NoPrice(ticker.into()))?;

    // Yahoo quotes some markets in subunits; convert to the main currency
    let (code, divisor) = match raw.as_str() {
        "GBp" | "GBX" => ("GBP", Decimal::from(100)), // UK pence
        "ZAc" => ("ZAR", Decimal::from(100)),         // South African cents
        "ILA" => ("ILS", Decimal::from(100)),         // Israeli agorot
        other => (other, Decimal::ONE),
    };

    let currency = code
        .parse::<Currency>()
        .map_err(|_| Error::UnknownCurrency {
            code: raw.clone(),
            ticker: ticker.into(),
        })?;

    Ok((Money::new(price / divisor, currency), time))
}

pub async fn get_fx_rate(
    provider: &impl PriceProvider,
    from: Currency,
    to: Currency,
) -> Result<Decimal> {
    if from == to {
        return Ok(Decimal::ONE);
    }
    let usd_to = usd_rate(provider, to).await?;
    let usd_from = usd_rate(provider, from).await?;
    if usd_from.is_zero() {
        return Err(Error::NoPrice(format!("USD{}=X", from)));
    }
    Ok(usd_to / usd_from)
}

async fn usd_rate(provider: &impl PriceProvider, c: Currency) -> Result<Decimal> {
    // how many `c` you get for 1 USD
    if c == Currency::USD {
        return Ok(Decimal::ONE);
    }
    let (price, _) = provider.price(&format!("USD{}=X", c)).await?;
    Ok(price.value)
}
