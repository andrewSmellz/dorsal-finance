use dorsal_core::{db, market_data::YahooConnector};
use dorsal_web::{app, state::AppState};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());

    let pool = db::connect(&url)
        .await
        .expect("failed to connect to database");
    let prices = YahooConnector::new().expect("failed to create yahoo client");
    let state = AppState {
        pool,
        prices: Arc::new(prices),
    };

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));
    println!("listening on http://{addr}");
    axum::serve(listener, app(state))
        .await
        .expect("server error");
}
