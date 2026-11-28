//! Who is calling. The host authenticates the browser and forwards identity in `X-PF-*`
//! headers (ARCH 3.3); a module trusts them because only the host can reach its socket and
//! every request carries the control token.
use axum::{extract::FromRequestParts, http::request::Parts};

use crate::{
    ApiError,
    wire::{Role, headers},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentUser {
    pub id: i64,
    pub username: String,
    pub role: Role,
}

impl CurrentUser {
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }

    /// Pure mapping from forwarded headers. `None` when the request carries no identity.
    pub fn from_headers(h: &axum::http::HeaderMap) -> Option<Self> {
        let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok());
        Some(Self {
            id: get(headers::USER_ID)?.parse().ok()?,
            username: get(headers::USER)?.to_owned(),
            role: Role::parse(get(headers::ROLE)?)?,
        })
    }
}

impl<S: Send + Sync> FromRequestParts<S> for CurrentUser {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        Self::from_headers(&parts.headers).ok_or_else(ApiError::unauthorized)
    }
}

/// Guards a mutating route: 401 without identity, 403 for a viewer.
#[derive(Debug, Clone)]
pub struct RequireAdmin(pub CurrentUser);

impl<S: Send + Sync> FromRequestParts<S> for RequireAdmin {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, s: &S) -> Result<Self, ApiError> {
        let u = CurrentUser::from_request_parts(parts, s).await?;
        if u.is_admin() {
            Ok(Self(u))
        } else {
            Err(ApiError::forbidden())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, HeaderValue};

    #[test]
    fn identity_headers_map_to_roles() {
        let mut h = HeaderMap::new();
        assert_eq!(CurrentUser::from_headers(&h), None);
        h.insert(headers::USER_ID, HeaderValue::from_static("7"));
        h.insert(headers::USER, HeaderValue::from_static("owner"));
        h.insert(headers::ROLE, HeaderValue::from_static("admin"));
        let u = CurrentUser::from_headers(&h).unwrap();
        assert!(u.is_admin());
        h.insert(headers::ROLE, HeaderValue::from_static("viewer"));
        assert_eq!(CurrentUser::from_headers(&h).unwrap().role, Role::Viewer);
        h.insert(headers::ROLE, HeaderValue::from_static("root"));
        assert_eq!(CurrentUser::from_headers(&h), None);
    }
}
