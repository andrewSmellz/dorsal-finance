pub mod dto;
pub mod error;
pub mod extract;
pub mod routes;
pub mod state;
pub mod ui;

use axum::{Router, routing::get};
use state::AppState;

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .nest("/api", routes::router())
        .with_state(state)
}
