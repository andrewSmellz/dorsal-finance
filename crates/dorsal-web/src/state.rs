use dorsal_core::market_data::YahooConnector;
use sqlx::SqlitePool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub prices: Arc<YahooConnector>,
}
