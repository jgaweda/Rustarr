//! HTTP handlers, public at `/api/m/dashboard/...`. Every route needs a signed-in user
//! (`CurrentUser`); each user has their own layout. These routes change only this module's
//! own database, so viewers may edit their own layout and no audit row is written.
//!
//! The widget list comes from the host (`ctx.host.widgets()`) on every call. That is a local
//! host API call, not an upstream, so it does not break decision D6.

use pf_sdk::{
    PfError,
    axum::{extract::rejection::JsonRejection, http::StatusCode},
    pf_err,
    prelude::*,
    wire::WidgetInfo,
};

use crate::{
    codes::*,
    model::{LayoutItem, LayoutResponse, PutLayout, WidgetList},
    normalize, store,
};

#[derive(Clone)]
struct AppState {
    ctx: ModuleCtx,
}

pub fn router(ctx: ModuleCtx) -> Router {
    Router::new()
        .route("/layout", get(get_layout).put(put_layout))
        .route("/layout/reset", post(reset_layout))
        .route("/widgets", get(list_widgets))
        .with_state(AppState { ctx })
}

/// The widgets the caller's role may see, from every running module.
async fn available(ctx: &ModuleCtx, user: &CurrentUser) -> Result<Vec<WidgetInfo>, ApiError> {
    let all = ctx
        .host
        .widgets()
        .await
        .map_err(|e| pf_err!(DASHBOARD_HOST_WIDGETS, "host widget list"; source = e))?;
    Ok(normalize::available_for(&all, user.role))
}

/// The stored list. A damaged row is logged and treated as "nothing stored" so the Home page
/// still renders; the next save or reset replaces it.
async fn stored(ctx: &ModuleCtx, user_id: i64) -> Result<Option<Vec<LayoutItem>>, ApiError> {
    match store::load(&ctx.db, user_id).await {
        Ok(v) => Ok(v),
        Err(e) if e.def.code == DASHBOARD_DB_DECODE.code => {
            e.log();
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

/// A validation error as a 400 whose `details` name the failing item (`index`, `widget_id`).
fn invalid(e: PfError) -> ApiError {
    let details: serde_json::Map<String, serde_json::Value> = e
        .fields
        .iter()
        .map(|(k, v)| ((*k).to_owned(), serde_json::Value::String(v.clone())))
        .collect();
    let mut api = ApiError::from(e);
    api.body.details = serde_json::Value::Object(details);
    api
}

/// `{ items: [{ widget_id, size, config }], is_default }`.
async fn get_layout(
    State(s): State<AppState>,
    user: CurrentUser,
) -> Result<Json<LayoutResponse>, ApiError> {
    let avail = available(&s.ctx, &user).await?;
    let resp = match stored(&s.ctx, user.id).await? {
        Some(items) => LayoutResponse {
            items: normalize::visible(&items, &avail),
            is_default: false,
        },
        None => LayoutResponse {
            items: normalize::default_layout(&avail),
            is_default: true,
        },
    };
    Ok(Json(resp))
}

/// Body `{ items: [...] }`. Validates against the caller's available widgets, keeps the
/// hidden items of unavailable widgets (see `normalize::merge_for_save`), stores, and
/// returns the layout as `GET /layout` would.
async fn put_layout(
    State(s): State<AppState>,
    user: CurrentUser,
    body: Result<Json<PutLayout>, JsonRejection>,
) -> Result<Json<LayoutResponse>, ApiError> {
    let Json(body) = body.map_err(|e| {
        let text = e.body_text();
        invalid(pf_err!(DASHBOARD_RT_BAD_BODY, "{text}"; reason = text))
    })?;
    let avail = available(&s.ctx, &user).await?;
    normalize::validate(&body.items, &avail).map_err(invalid)?;
    let previous = stored(&s.ctx, user.id).await?.unwrap_or_default();
    let merged = normalize::merge_for_save(body.items, &previous, &avail);
    store::save(&s.ctx.db, user.id, &merged, s.ctx.clock.now_ms()).await?;
    Ok(Json(LayoutResponse {
        items: normalize::visible(&merged, &avail),
        is_default: false,
    }))
}

/// Forget the stored layout (including hidden items); the next read is the default. 204.
async fn reset_layout(
    State(s): State<AppState>,
    user: CurrentUser,
) -> Result<StatusCode, ApiError> {
    store::delete(&s.ctx.db, user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `{ items: [WidgetInfo], next_cursor: null }`: the gallery, filtered by the caller's role,
/// sorted by module then id so the page can group by module.
async fn list_widgets(
    State(s): State<AppState>,
    user: CurrentUser,
) -> Result<Json<WidgetList>, ApiError> {
    let mut items = available(&s.ctx, &user).await?;
    items.sort_by(|a, b| (&a.module, &a.spec.id).cmp(&(&b.module, &b.spec.id)));
    Ok(Json(WidgetList {
        items,
        next_cursor: None,
    }))
}
