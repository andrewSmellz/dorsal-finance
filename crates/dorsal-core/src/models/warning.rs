use super::Currency;
use chrono::NaiveDate;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type, strum::IntoStaticStr)]
#[sqlx(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum WarningKind {
    NegativeCash,
    Oversold,
    CurrencyConflict,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub account_id: Uuid,
    pub kind: WarningKind,
    pub currency: Option<Currency>,
    pub ticker: Option<Arc<str>>,
    pub occurred_on: NaiveDate,
    pub detail: String,
}
