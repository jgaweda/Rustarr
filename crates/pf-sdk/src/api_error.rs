//! The HTTP error type for module routes (ARCH 7). Renders `{ "error": { ... } }`.
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

use crate::{
    PfError,
    wire::{ErrorBody, ErrorEnvelope},
};

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    /// Boxed so `Result<_, Self>` stays small (clippy::result_large_err).
    pub body: Box<ErrorBody>,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &str, message: &str) -> Self {
        Self {
            status,
            body: Box::new(ErrorBody::simple(code, message)),
        }
    }
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "Not found.")
    }
    pub fn bad_request(code: &str, message: &str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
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
    pub fn conflict(code: &str, message: &str) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }
    pub fn upstream(message: &str) -> Self {
        Self::new(StatusCode::BAD_GATEWAY, "upstream", message)
    }
    pub fn not_supported() -> Self {
        Self::new(
            StatusCode::NOT_IMPLEMENTED,
            "not_supported",
            "This module does not support that.",
        )
    }
    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Something went wrong. See the logs.",
        )
    }
}

/// The route layer is where an error is handled, so this is where it is logged (ARCH 17.2).
impl From<PfError> for ApiError {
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

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(ErrorEnvelope { error: *self.body })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn renders_the_envelope_and_status() {
        let resp = ApiError::bad_request("bad_size", "Size not supported.").into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["error"]["code"], "bad_size");
        assert_eq!(v["error"]["message"], "Size not supported.");
    }

    #[tokio::test]
    async fn pf_error_keeps_its_code_and_status() {
        let e = crate::pf_err!(crate::codes::SDK_CFG_SETTING_INVALID, "x");
        let resp = ApiError::from(e).into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["error"]["code"], "SDK-CFG-004");
        assert_eq!(v["error"]["details"], serde_json::json!({}));
    }
}
