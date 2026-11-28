//! The host API that modules call (ARCH 3.4), served on `PF_HOST_SOCKET` only. Every call
//! carries `X-PF-Module-Token`, a random token issued at each module start.
use axum::{
    Extension, Json, Router,
    extract::{Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use pf_core::wire::{
    AuditRequest, HealthReport, ListenersResponse, NotifyRequest, PublishRequest, WidgetInfo,
    headers,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    error::{HostError, HostResult},
};

/// The calling module, resolved from its token.
#[derive(Clone, Debug)]
pub struct CallerModule(pub String);

pub fn router(app: AppState) -> Router {
    Router::new()
        .route("/v1/publish", post(publish))
        .route("/v1/listeners", get(listeners))
        .route("/v1/health", post(health))
        .route("/v1/notify", post(notify))
        .route("/v1/audit", post(audit))
        .route("/v1/widgets", get(widgets))
        .layer(middleware::from_fn_with_state(app.clone(), require_module))
        .with_state(app)
}

async fn require_module(State(app): State<AppState>, mut req: Request, next: Next) -> Response {
    let token = req
        .headers()
        .get(headers::MODULE_TOKEN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    match (!token.is_empty())
        .then(|| app.modules.module_for_token(token))
        .flatten()
    {
        Some(id) => {
            req.extensions_mut().insert(CallerModule(id));
            next.run(req).await
        }
        None => HostError::unauthorized().into_response(),
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(PublishRequest),
    Many(Vec<PublishRequest>),
}

/// Topic must be `<caller>.<something>`. Refusal is all-or-nothing for a batch.
pub fn topic_allowed(module: &str, topic: &str) -> bool {
    topic
        .strip_prefix(module)
        .is_some_and(|r| r.starts_with('.') && r.len() > 1)
}

async fn publish(
    State(app): State<AppState>,
    Extension(CallerModule(module)): Extension<CallerModule>,
    Json(body): Json<OneOrMany>,
) -> HostResult<StatusCode> {
    let events = match body {
        OneOrMany::One(e) => vec![e],
        OneOrMany::Many(v) => v,
    };
    if let Some(bad) = events.iter().find(|e| !topic_allowed(&module, &e.topic)) {
        return Err(HostError::new(
            StatusCode::FORBIDDEN,
            "topic_not_owned",
            "A module may publish only under its own id.",
        )
        .with_details(serde_json::json!({ "topic": bad.topic, "module": module })));
    }
    for e in events {
        app.hub.publish(&e.topic, e.data);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ListenersQuery {
    #[serde(default)]
    prefix: String,
}

async fn listeners(
    State(app): State<AppState>,
    Query(q): Query<ListenersQuery>,
) -> Json<ListenersResponse> {
    Json(ListenersResponse {
        listeners: app.hub.listeners(&q.prefix),
    })
}

async fn health(
    State(app): State<AppState>,
    Extension(CallerModule(module)): Extension<CallerModule>,
    Json(report): Json<HealthReport>,
) -> StatusCode {
    app.modules.set_health(&module, report);
    StatusCode::NO_CONTENT
}

async fn notify(
    State(app): State<AppState>,
    Extension(CallerModule(module)): Extension<CallerModule>,
    Json(n): Json<NotifyRequest>,
) -> HostResult<StatusCode> {
    app.notify(&module, &n).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn audit(
    State(app): State<AppState>,
    Extension(CallerModule(module)): Extension<CallerModule>,
    Json(a): Json<AuditRequest>,
) -> StatusCode {
    app.audit(
        a.user_id,
        &module,
        &a.action,
        a.target.as_deref(),
        a.detail,
        a.ok,
    )
    .await;
    StatusCode::NO_CONTENT
}

async fn widgets(State(app): State<AppState>) -> Json<Vec<WidgetInfo>> {
    Json(app.modules.widgets())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_publish_only_their_own_topics() {
        assert!(topic_allowed("demo", "demo.summary"));
        assert!(!topic_allowed("demo", "demo."));
        assert!(!topic_allowed("demo", "demox.summary"));
        assert!(!topic_allowed("demo", "shell.manifest"));
    }
}
