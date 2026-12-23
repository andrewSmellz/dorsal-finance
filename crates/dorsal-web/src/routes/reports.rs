use super::accounts::require_account;
use crate::{
    dto::{self, MoneyDto},
    error::AppError,
    extract::{ApiPath, ApiQuery},
    state::AppState,
};
use axum::{Json, Router, extract::State, routing::get};
use chrono::NaiveDate;
use dorsal_core::{
    models::{Currency, Holding, Money, Warning},
    portfolio::{account_balance_by_currency, account_holdings, net_worth},
    queries::list_warnings,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/accounts/{id}/balances", get(balances))
        .route("/accounts/{id}/holdings", get(holdings))
        .route("/warnings", get(warnings))
        .route("/net-worth", get(total))
}

#[derive(Serialize)]
struct HoldingDto {
    ticker: String,
    #[serde(with = "rust_decimal::serde::str")]
    quantity: Decimal,
    cost_basis: MoneyDto,
}

impl From<Holding> for HoldingDto {
    fn from(h: Holding) -> Self {
        HoldingDto {
            ticker: h.position.ticker.to_string(),
            quantity: h.position.quantity,
            cost_basis: h.cost_basis.into(),
        }
    }
}

#[derive(Serialize)]
struct WarningDto {
    account_id: Uuid,
    kind: &'static str,
    currency: Option<String>,
    ticker: Option<String>,
    occurred_on: NaiveDate,
    detail: String,
}

impl From<Warning> for WarningDto {
    fn from(w: Warning) -> Self {
        WarningDto {
            account_id: w.account_id,
            kind: w.kind.into(),
            currency: w.currency.map(|c| c.to_string()),
            ticker: w.ticker.map(|t| t.to_string()),
            occurred_on: w.occurred_on,
            detail: w.detail,
        }
    }
}

#[derive(Deserialize)]
struct NetWorthQuery {
    #[serde(with = "dto::currency", default = "dto::default_currency")]
    currency: Currency,
}

/// One entry per currency the account has used.
async fn balances(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<Vec<MoneyDto>>, AppError> {
    require_account(&s.pool, id).await?;
    let balances = account_balance_by_currency(&s.pool, id).await?;
    Ok(Json(
        balances
            .into_iter()
            .map(|(currency, value)| Money::new(value, currency).into())
            .collect(),
    ))
}

async fn holdings(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<Vec<HoldingDto>>, AppError> {
    require_account(&s.pool, id).await?;
    let holdings = account_holdings(&s.pool, id).await?;
    Ok(Json(holdings.into_iter().map(Into::into).collect()))
}

async fn warnings(State(s): State<AppState>) -> Result<Json<Vec<WarningDto>>, AppError> {
    let warnings = list_warnings(&s.pool).await?;
    Ok(Json(warnings.into_iter().map(Into::into).collect()))
}

async fn total(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<NetWorthQuery>,
) -> Result<Json<MoneyDto>, AppError> {
    let value = net_worth(&s.pool, &*s.prices, q.currency).await?;
    Ok(Json(Money::new(value, q.currency).into()))
}
