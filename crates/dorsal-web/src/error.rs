use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use dorsal_core::error::Error as CoreError;

//can't impl IntoResponse for dorsal_core's Error directly because of orphan rule
pub struct AppError(pub CoreError);

impl<E: Into<CoreError>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            CoreError::AccountNotFound(_) | CoreError::CategoryNotFound(_) => StatusCode::NOT_FOUND,
            CoreError::Db(_) | CoreError::InvalidDecimal(_) => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        };

        // don't leak database internals to clients; log them instead
        if status == StatusCode::INTERNAL_SERVER_ERROR {
            eprintln!("internal error: {}", self.0);
            return (status, "internal error").into_response();
        }

        (status, self.0.to_string()).into_response()
    }
}
