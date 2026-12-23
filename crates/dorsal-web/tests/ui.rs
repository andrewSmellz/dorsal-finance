use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use dorsal_core::market_data::YahooConnector;
use dorsal_web::{app, state::AppState, ui};
use sqlx::SqlitePool;
use std::sync::Arc;
use tower::ServiceExt;

#[sqlx::test(migrations = "../dorsal-core/migrations")]
async fn the_page_is_served_next_to_the_api(pool: SqlitePool) {
    let state = AppState {
        pool,
        prices: Arc::new(YahooConnector::new().unwrap()),
    };
    // the unbuilt page is enough here, and it's always in the repo
    let app = app(state).merge(ui::router("../../frontend"));

    for (uri, status, kind) in [
        ("/", StatusCode::OK, "text/html"),
        ("/api/accounts", StatusCode::OK, "application/json"),
        ("/missing.js", StatusCode::NOT_FOUND, ""),
    ] {
        let req = Request::get(uri).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();

        assert_eq!(res.status(), status, "{uri}");
        let sent = res.headers().get(header::CONTENT_TYPE);
        let sent = sent.map_or("", |v| v.to_str().unwrap());
        assert!(sent.starts_with(kind), "{uri} was sent as {sent}");
    }
}
