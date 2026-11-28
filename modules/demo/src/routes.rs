//! HTTP handlers, public at `/api/m/demo/...`. GET handlers serve the snapshot; they never
//! call an upstream. Mutating handlers take `RequireAdmin` and write an audit row when they
//! change anything outside this module's own database (README rule 8).
use pf_sdk::{
    axum::{
        http::{HeaderMap, StatusCode},
        response::Response,
    },
    prelude::*,
};

use crate::{
    model::{Summary, TOPIC_SUMMARY},
    normalize, store,
};

#[derive(Clone)]
struct AppState {
    ctx: ModuleCtx,
    summary: Snapshot<Summary>,
}

pub fn router(ctx: ModuleCtx, summary: Snapshot<Summary>) -> Router {
    Router::new()
        .route("/summary", get(get_summary))
        .route("/reset", post(reset))
        .with_state(AppState { ctx, summary })
}

/// `{ data: Summary | null, updated_at, stale }`, with ETag and 304 support.
async fn get_summary(State(s): State<AppState>, headers: HeaderMap) -> Response {
    s.summary.respond(&headers, &s.ctx.clock)
}

/// Admin only. Clears the samples and publishes the empty summary at once. (This only
/// touches the module's own database, so the audit row is an example of the pattern.)
async fn reset(
    State(s): State<AppState>,
    RequireAdmin(user): RequireAdmin,
) -> Result<StatusCode, ApiError> {
    let removed = store::reset(&s.ctx.db).await?;
    s.ctx
        .audit(
            Some(user.id),
            "demo.reset",
            None,
            pf_sdk::serde_json::json!({ "removed": removed }),
            true,
        )
        .await?;
    let now = s.ctx.clock.now_ms();
    let empty = normalize::summarize(&[], 0, now);
    s.ctx.bus.publish_if_changed(TOPIC_SUMMARY, &empty);
    s.summary.set(empty, now);
    Ok(StatusCode::NO_CONTENT)
}
