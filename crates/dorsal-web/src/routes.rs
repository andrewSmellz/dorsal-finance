mod accounts;
mod categories;
mod reports;
mod transactions;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(accounts::router())
        .merge(transactions::router())
        .merge(categories::router())
        .merge(reports::router())
}
