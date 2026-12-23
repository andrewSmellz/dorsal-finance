use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use dorsal_core::error::Error as CoreError;
use serde::Serialize;

//can't impl IntoResponse for dorsal_core's Error directly because of orphan rule
pub enum AppError {
    Core(CoreError),
    /// the request itself was malformed
    Request(StatusCode, String),
}

impl From<CoreError> for AppError {
    fn from(e: CoreError) -> Self {
        AppError::Core(e)
    }
}

impl From<JsonRejection> for AppError {
    fn from(e: JsonRejection) -> Self {
        AppError::Request(e.status(), e.body_text())
    }
}

impl From<PathRejection> for AppError {
    fn from(e: PathRejection) -> Self {
        AppError::Request(e.status(), e.body_text())
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn status_for(e: &CoreError) -> StatusCode {
    use CoreError::*;
    match e {
        AccountNotFound(_) | CategoryNotFound(_) => StatusCode::NOT_FOUND,
        DuplicateAccount(_)
        | DuplicateCategory(_)
        | DuplicateOpeningBalance(_)
        | CategoryInUse(_)
        | CategoryHasChildren(_) => StatusCode::CONFLICT,
        Price(_) | NoPrice(_) => StatusCode::BAD_GATEWAY,
        Db(_) | InvalidDecimal(_) | InvalidKind(_) => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            AppError::Request(status, message) => (status, message),
            AppError::Core(e) => {
                let status = status_for(&e);
                // don't leak database internals to clients; log them instead
                if status == StatusCode::INTERNAL_SERVER_ERROR {
                    eprintln!("internal error: {e}");
                    (status, "internal error".to_string())
                } else {
                    (status, e.to_string())
                }
            }
        };
        (status, Json(ErrorBody { error })).into_response()
    }
}

impl AppError {
    pub fn not_found(message: String) -> Self {
        AppError::Request(StatusCode::NOT_FOUND, message)
    }
}

impl From<QueryRejection> for AppError {
    fn from(e: QueryRejection) -> Self {
        AppError::Request(e.status(), e.body_text())
    }
}
