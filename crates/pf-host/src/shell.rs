//! Shell endpoints (ARCH 7): the per-user manifest, the catalog, module lifecycle actions,
//! module logs, health, and the host fronts for module settings.
use axum::{
    Json,
    extract::{Path, Query, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use pf_core::wire::{
    self, AppInfo, CatalogIndex, ModuleInfo, ModuleSettings, NavInfo, Role, ShellFlags,
    ShellManifest, Space, UserInfo, WidgetInfo, default_spaces,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    auth::{AdminUser, AuthUser},
    error::HostResult,
    modules::Slot,
    proxy,
};

/// Pure assembly of the manifest for one caller (unit tested below).
pub fn assemble(slots: &[Slot], user: Option<&AuthUser>, flags: ShellFlags) -> ShellManifest {
    let app = AppInfo {
        name: wire::brand::PRODUCT_NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
    };
    let Some(user) = user else {
        return ShellManifest {
            app,
            user: None,
            spaces: vec![],
            nav: vec![],
            modules: vec![],
            widgets: vec![],
            connection_kinds: vec![],
            settings: vec![],
            flags,
        };
    };
    let role = user.role;
    let serving: Vec<&Slot> = slots.iter().filter(|s| s.is_serving()).collect();
    let mut nav: Vec<NavInfo> = serving
        .iter()
        .filter_map(|s| s.runtime.as_ref().map(|rt| (s.manifest.id.clone(), rt)))
        .flat_map(|(module, rt)| {
            rt.nav.iter().cloned().map(move |entry| NavInfo {
                module: module.clone(),
                entry,
            })
        })
        .filter(|n| role.allows(n.entry.min_role))
        .collect();

    let mut spaces = default_spaces();
    for n in &nav {
        if !spaces.iter().any(|s| s.id == n.entry.space) {
            // A module may open a new space: its icon, order 90, the neutral accent.
            spaces.push(Space {
                id: n.entry.space.clone(),
                label: title_case(&n.entry.space),
                icon: n.entry.icon.clone(),
                order: 90,
                accent: "neutral".into(),
            });
        }
    }
    spaces.retain(|s| nav.iter().any(|n| n.entry.space == s.id));
    spaces.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    let space_order = |id: &str| spaces.iter().position(|s| s.id == id).unwrap_or(usize::MAX);
    nav.sort_by(|a, b| {
        space_order(&a.entry.space)
            .cmp(&space_order(&b.entry.space))
            .then(a.entry.order.cmp(&b.entry.order))
            .then_with(|| a.entry.section.cmp(&b.entry.section))
    });

    let widgets: Vec<WidgetInfo> = serving
        .iter()
        .filter_map(|s| s.runtime.as_ref().map(|rt| (s, rt)))
        .flat_map(|(s, rt)| {
            rt.widgets
                .iter()
                .filter(|w| role.allows(w.min_role))
                .map(|w| WidgetInfo {
                    module: s.manifest.id.clone(),
                    spec: w.clone(),
                })
        })
        .collect();
    let connection_kinds = serving
        .iter()
        .filter_map(|s| s.runtime.as_ref())
        .flat_map(|rt| rt.connection_kinds.clone())
        .collect();
    let settings = serving
        .iter()
        .filter_map(|s| s.runtime.as_ref())
        .map(|rt| ModuleSettings {
            module: rt.id.clone(),
            specs: rt
                .settings
                .iter()
                .filter(|x| !x.admin_only || role == Role::Admin)
                .cloned()
                .collect(),
        })
        .filter(|m| !m.specs.is_empty())
        .collect();
    let modules = slots
        .iter()
        .map(|s| ModuleInfo {
            id: s.manifest.id.clone(),
            name: s.manifest.name.clone(),
            version: s.manifest.version.clone(),
            kind: s.manifest.kind,
            state: s.state,
            web_base: s.web_base(),
            health: s.health.status,
            description: s.manifest.description.clone(),
            last_error: if role == Role::Admin {
                s.last_error.clone()
            } else {
                None
            },
        })
        .collect();
    ShellManifest {
        app,
        user: Some(UserInfo {
            id: user.id,
            username: user.username.clone(),
            role,
            prefs: serde_json::json!({}),
        }),
        spaces,
        nav,
        modules,
        widgets,
        connection_kinds,
        settings,
        flags,
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// `GET /api/shell/manifest`. Works signed out (returns `user: null` and `flags`) so the
/// shell can choose between the setup and login pages.
pub async fn manifest(
    State(app): State<AppState>,
    user: Option<AuthUser>,
) -> HostResult<Json<ShellManifest>> {
    let flags = ShellFlags {
        allow_unsigned: app.cfg.allow_unsigned,
        env: app.cfg.env.clone(),
        needs_setup: crate::auth::needs_setup(&app).await?,
    };
    Ok(Json(assemble(&app.modules.slots(), user.as_ref(), flags)))
}

/// `GET /api/shell/catalog` (admin): what can be enabled.
pub async fn catalog(State(app): State<AppState>, _a: AdminUser) -> HostResult<Json<CatalogIndex>> {
    Ok(Json(app.modules.catalog(false).await?.0))
}

/// `PUT /api/shell/modules/{id}` (admin): enable.
pub async fn enable(
    State(app): State<AppState>,
    AdminUser(u): AdminUser,
    Path(id): Path<String>,
) -> HostResult<StatusCode> {
    let res = app.modules.enable(&id).await;
    app.audit(
        Some(u.id),
        "host",
        "module.enable",
        Some(&id),
        serde_json::json!({}),
        res.is_ok(),
    )
    .await;
    res?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct DisableQuery {
    #[serde(default)]
    purge: bool,
    /// Also disable modules that depend on this one (after the UI listed them).
    #[serde(default)]
    cascade: bool,
}

/// `DELETE /api/shell/modules/{id}?purge=&cascade=` (admin): disable.
pub async fn disable(
    State(app): State<AppState>,
    AdminUser(u): AdminUser,
    Path(id): Path<String>,
    Query(q): Query<DisableQuery>,
) -> HostResult<Json<serde_json::Value>> {
    let res = app.modules.disable(&id, q.purge, q.cascade).await;
    app.audit(
        Some(u.id),
        "host",
        "module.disable",
        Some(&id),
        serde_json::json!({ "purge": q.purge }),
        res.is_ok(),
    )
    .await;
    Ok(Json(serde_json::json!({ "disabled": res? })))
}

/// `POST /api/shell/modules/{id}/restart` (admin).
pub async fn restart(
    State(app): State<AppState>,
    AdminUser(u): AdminUser,
    Path(id): Path<String>,
) -> HostResult<StatusCode> {
    let res = app.modules.restart(&id).await;
    app.audit(
        Some(u.id),
        "host",
        "module.restart",
        Some(&id),
        serde_json::json!({}),
        res.is_ok(),
    )
    .await;
    res?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/shell/modules/{id}/logs` (admin): the last captured lines.
pub async fn logs(State(app): State<AppState>, _a: AdminUser, Path(id): Path<String>) -> Response {
    match app.modules.slot(&id) {
        Some(s) => Json(serde_json::json!({ "lines": s.tail(2000) })).into_response(),
        None => crate::error::HostError::not_found().into_response(),
    }
}

/// `GET /api/shell/health`: every module's components.
pub async fn health(State(app): State<AppState>, _u: AuthUser) -> Json<serde_json::Value> {
    let v: Vec<_> = app
        .modules
        .slots()
        .into_iter()
        .map(|s| serde_json::json!({ "module": s.manifest.id, "state": s.state, "health": s.health }))
        .collect();
    Json(serde_json::json!({ "modules": v }))
}

/// `GET /api/settings/{module}` -> the module's `/_hb/settings`.
pub async fn get_settings(
    State(app): State<AppState>,
    user: AuthUser,
    Path(module): Path<String>,
    req: Request,
) -> Response {
    proxy::forward(&app, &module, "/_hb/settings", &user, req).await
}

/// `PUT /api/settings/{module}/{key}` -> the module's `/_hb/settings/{key}` (admin check is
/// done again by the module from the forwarded role).
pub async fn put_setting(
    State(app): State<AppState>,
    AdminUser(user): AdminUser,
    Path((module, key)): Path<(String, String)>,
    req: Request,
) -> Response {
    if !key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
    {
        return crate::error::HostError::bad_request("bad_key", "Invalid setting key.")
            .into_response();
    }
    proxy::forward(&app, &module, &format!("/_hb/settings/{key}"), &user, req).await
}

type AuditRow = (
    i64,
    i64,
    Option<i64>,
    String,
    String,
    Option<String>,
    String,
    i64,
);

/// `GET /api/audit` (admin): the latest 200 rows.
pub async fn audit_log(
    State(app): State<AppState>,
    _a: AdminUser,
) -> HostResult<Json<serde_json::Value>> {
    let rows: Vec<AuditRow> = sqlx::query_as(
        "SELECT id, at, user_id, module, action, target, detail_json, ok FROM pf_audit ORDER BY at DESC LIMIT 200",
    )
    .fetch_all(&app.db.read)
    .await
    .map_err(crate::db::q("list audit"))?;
    let items: Vec<_> = rows
        .into_iter()
        .map(|(id, at, user_id, module, action, target, detail, ok)| {
            serde_json::json!({ "id": id, "at": at, "user_id": user_id, "module": module, "action": action,
                "target": target, "detail": serde_json::from_str::<serde_json::Value>(&detail).unwrap_or_default(), "ok": ok == 1 })
        })
        .collect();
    Ok(Json(
        serde_json::json!({ "items": items, "next_cursor": null }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pf_core::wire::{
        ModuleState, NavEntry, PackKind, RouteSpec, RuntimeManifest, StaticManifest, WidgetSize,
        WidgetSpec,
    };

    fn nav(space: &str, section: &str, order: i32, min_role: Role) -> NavEntry {
        NavEntry {
            space: space.into(),
            section: section.into(),
            label: section.into(),
            icon: "box".into(),
            path: format!("/{space}/{section}"),
            order,
            views: vec![],
            routes: vec![RouteSpec {
                pattern: format!("/{space}/{section}"),
                page: "main".into(),
            }],
            badge_topic: None,
            min_role,
        }
    }

    fn slot(id: &str, state: ModuleState, navs: Vec<NavEntry>) -> Slot {
        let manifest = StaticManifest {
            id: id.into(),
            name: id.into(),
            version: "0.1.0".into(),
            description: String::new(),
            kind: PackKind::Service,
            host_api: "^1".into(),
            web_api: None,
            depends_on: vec![],
            space_hints: vec![],
            icon: String::new(),
            permissions: vec![],
            provides: vec![],
            consumes: vec![],
            activation: Default::default(),
            public_routes: vec![],
            internal: false,
            nav: vec![],
            widgets: vec![],
        };
        let mut s = crate::modules::tests_support::slot(manifest, state);
        s.runtime = Some(RuntimeManifest {
            id: id.into(),
            version: "0.1.0".into(),
            nav: navs,
            widgets: vec![WidgetSpec {
                id: format!("{id}.w"),
                title: "W".into(),
                sizes: vec![WidgetSize::S],
                default_size: WidgetSize::S,
                topic: None,
                link: None,
                min_role: Role::Admin,
            }],
            settings: vec![],
            connection_kinds: vec![],
            job_kinds: vec![],
        });
        s
    }

    fn user(role: Role) -> AuthUser {
        AuthUser {
            id: 1,
            username: "u".into(),
            role,
            via_cookie: true,
        }
    }

    fn flags() -> ShellFlags {
        ShellFlags {
            allow_unsigned: false,
            env: "dev".into(),
            needs_setup: false,
        }
    }

    #[test]
    fn signed_out_gets_flags_only() {
        let m = assemble(
            &[slot(
                "a",
                ModuleState::Running,
                vec![nav("server", "a", 1, Role::Viewer)],
            )],
            None,
            flags(),
        );
        assert!(m.user.is_none() && m.nav.is_empty() && m.modules.is_empty());
    }

    #[test]
    fn hides_admin_entries_from_viewers_and_omits_empty_spaces() {
        let slots = vec![
            slot(
                "a",
                ModuleState::Running,
                vec![
                    nav("server", "a", 20, Role::Viewer),
                    nav("tools", "secret", 1, Role::Admin),
                ],
            ),
            slot(
                "b",
                ModuleState::Running,
                vec![nav("server", "b", 10, Role::Viewer)],
            ),
            slot(
                "c",
                ModuleState::Crashed,
                vec![nav("media", "c", 1, Role::Viewer)],
            ),
        ];
        let v = assemble(&slots, Some(&user(Role::Viewer)), flags());
        assert_eq!(
            v.nav
                .iter()
                .map(|n| n.entry.section.as_str())
                .collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        assert_eq!(
            v.spaces.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            vec!["server"]
        );
        assert!(v.widgets.is_empty(), "admin-only widgets hidden");
        assert_eq!(
            v.modules.len(),
            3,
            "every installed module is listed with its state"
        );
        let a = assemble(&slots, Some(&user(Role::Admin)), flags());
        assert_eq!(
            a.spaces.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            vec!["server", "tools"]
        );
        assert_eq!(a.widgets.len(), 2);
    }

    #[test]
    fn a_module_can_open_a_new_space() {
        let slots = vec![slot(
            "p",
            ModuleState::Running,
            vec![nav("private", "p", 1, Role::Viewer)],
        )];
        let m = assemble(&slots, Some(&user(Role::Viewer)), flags());
        assert_eq!(m.spaces[0].id, "private");
        assert_eq!(m.spaces[0].order, 90);
        assert_eq!(m.spaces[0].label, "Private");
    }
}
