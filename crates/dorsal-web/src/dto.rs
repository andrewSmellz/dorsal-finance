//! JSON types shared by several routes.

use dorsal_core::models::{Currency, Money};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// `{"value": "12.50", "currency": "CAD"}`. The value is a string because JSON numbers
/// go through floats and lose digits. Currency is CAD when left out.
#[derive(Serialize, Deserialize)]
pub struct MoneyDto {
    #[serde(with = "rust_decimal::serde::str")]
    pub value: Decimal,
    #[serde(with = "currency", default = "default_currency")]
    pub currency: Currency,
}

impl From<MoneyDto> for Money {
    fn from(m: MoneyDto) -> Self {
        Money::new(m.value, m.currency)
    }
}

impl From<Money> for MoneyDto {
    fn from(m: Money) -> Self {
        MoneyDto {
            value: m.value,
            currency: m.currency,
        }
    }
}

pub fn default_currency() -> Currency {
    Currency::CAD
}

/// Reads and writes a Currency as its code. Use with `#[serde(with = "currency")]`.
pub mod currency {
    use super::Currency;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(c: &Currency, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(c)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Currency, D::Error> {
        let code = String::deserialize(d)?;
        code.parse()
            .map_err(|_| D::Error::custom(format!("unknown currency {code:?}")))
    }
}
