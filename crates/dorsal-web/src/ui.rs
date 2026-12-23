//! Serves the built frontend (`frontend/dist`).

use axum::{
    Router,
    http::{HeaderValue, header},
};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

/// Serves the files in `dir` at any path the API doesn't use. They're read from disk on
/// each request, so a new frontend build shows up without restarting the server.
pub fn router(dir: &str) -> Router {
    let header =
        |name, value| SetResponseHeaderLayer::overriding(name, HeaderValue::from_static(value));
    Router::new()
        .fallback_service(ServeDir::new(dir))
        // makes the browser check for a newer build instead of reusing an old page
        .layer(header(header::CACHE_CONTROL, "no-cache"))
        // only run and load what this server sends
        .layer(header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'",
        ))
}
