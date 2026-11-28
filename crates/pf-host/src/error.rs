//! The host's HTTP error: same envelope as modules (`{ "error": { ... } }`, ARCH 7).
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use pf_core::{
    PfError,
    wire::{ErrorBody, ErrorEnvelope},
};

#[derive(Debug)]
pub struct HostError {
    pub status: StatusCode,
    /// Boxed so `Result<_, Self>` stays small (clippy::result_large_err).
    pub body: Box<ErrorBody>,
}

impl HostError {
    pub fn new(status: StatusCode, code: &str, message: &str) -> Self {
        Self {
            status,
            body: Box::new(ErrorBody::simple(code, message)),
        }
    }
    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", "Sign in first.")
    }
    pub fn forbidden() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "This needs the admin role.",
        )
    }
    pub fn bad_request(code: &str, message: &str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "Not found.")
    }
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.body.details = details;
        self
    }
}

/// Where a coded error is handled, it is logged once (ARCH 17.2).
impl From<PfError> for HostError {
    fn from(e: PfError) -> Self {
        e.log();
        let status =
            StatusCode::from_u16(e.def.http_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        Self {
            status,
            body: Box::new(e.to_body(None, false)),
        }
    }
}

impl IntoResponse for HostError {
    fn into_response(self) -> Response {
        (self.status, Json(ErrorEnvelope { error: *self.body })).into_response()
    }
}

pub type HostResult<T> = Result<T, HostError>;
