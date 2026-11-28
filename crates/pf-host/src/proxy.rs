//! The reverse proxy to module processes (ARCH 3.3, task P0.9). `/api/m/<id>/<rest>` goes to
//! the module socket at `/<rest>`. Client copies of `X-PF-*`, cookies and authorization are
//! stripped; the authenticated identity, the control token and a request id are added.
//! Bodies stream both ways, so SSE from a module passes through unbuffered.
use std::time::Duration;

use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderName, HeaderValue, Uri, header},
    response::{IntoResponse, Response},
};
use pf_core::{pf_err, wire::headers};

use crate::{app::AppState, auth::AuthUser, codes::*, error::HostError};

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(30);

pub fn new_request_id() -> String {
    (0..8)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

/// `ANY /api/m/{id}/{*rest}`
pub async fn proxy(
    State(app): State<AppState>,
    user: AuthUser,
    Path((id, rest)): Path<(String, String)>,
    req: Request,
) -> Response {
    // The control surface is the host's alone (verified in the prototype).
    if rest.starts_with("_hb") {
        return HostError::not_found().into_response();
    }
    let query = req
        .uri()
        .query()
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    forward(&app, &id, &format!("/{rest}{query}"), &user, req).await
}

/// `ANY /api/m/{id}` (the module root).
pub async fn proxy_root(
    State(app): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    req: Request,
) -> Response {
    let query = req
        .uri()
        .query()
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    forward(&app, &id, &format!("/{query}"), &user, req).await
}

/// Send `req` to module `id` at `path_and_query` as `user`. Used by the proxy and by host
/// routes that front a module's `/_hb/*` control routes (settings).
pub async fn forward(
    app: &AppState,
    id: &str,
    path_and_query: &str,
    user: &AuthUser,
    mut req: Request,
) -> Response {
    let (endpoint, control) = match app.modules.route(id) {
        Ok(r) => r,
        Err(None) => {
            return HostError::new(
                axum::http::StatusCode::NOT_FOUND,
                "module_not_installed",
                "This module is not installed.",
            )
            .with_details(serde_json::json!({ "module": id }))
            .into_response();
        }
        Err(Some(state)) => {
            let e = pf_err!(HOST_PROXY_UNAVAILABLE, "{id} is {}", state.as_str(); module = id);
            return HostError::from(e)
                .with_details(serde_json::json!({ "module": id, "state": state }))
                .into_response();
        }
    };
    let Ok(uri) = path_and_query.parse::<Uri>() else {
        return HostError::from(pf_err!(HOST_PROXY_BAD_PATH, "{path_and_query}")).into_response();
    };
    *req.uri_mut() = uri;
    let request_id = new_request_id();
    let h = req.headers_mut();
    let strip: Vec<HeaderName> = h
        .keys()
        .filter(|k| {
            k.as_str().starts_with("x-pf-") || *k == header::COOKIE || *k == header::AUTHORIZATION
        })
        .cloned()
        .collect();
    for k in strip {
        h.remove(k);
    }
    h.insert(header::HOST, HeaderValue::from_static("module"));
    let set = |h: &mut axum::http::HeaderMap, k: &'static str, v: &str| {
        if let Ok(v) = HeaderValue::from_str(v) {
            h.insert(k, v);
        }
    };
    set(h, headers::USER, &user.username);
    set(h, headers::USER_ID, &user.id.to_string());
    set(h, headers::ROLE, user.role.as_str());
    set(h, headers::CONTROL_TOKEN, &control);
    set(h, headers::REQUEST_ID, &request_id);

    // The timeout covers the response head only; a streaming body may run longer.
    let resp = match tokio::time::timeout(UPSTREAM_TIMEOUT, pf_ipc::call(&endpoint, req)).await {
        Ok(Ok(resp)) => resp.map(Body::new),
        Ok(Err(e)) => return HostError::from(e).into_response(),
        Err(_) => {
            return HostError::from(
                pf_err!(HOST_PROXY_TIMEOUT, "{id} {path_and_query}"; module = id),
            )
            .into_response();
        }
    };
    let mut resp = resp.into_response();
    if let Ok(v) = HeaderValue::from_str(&request_id) {
        resp.headers_mut().insert(headers::REQUEST_ID, v);
    }
    resp
}
