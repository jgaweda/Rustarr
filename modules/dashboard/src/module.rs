//! The `Module` implementation: what the host learns from `/_hb/manifest`. The dashboard
//! has one nav entry (the Home page at `/`), no widgets of its own, no settings, no
//! collector and no upstream.
use pf_sdk::prelude::*;

use crate::routes;

static MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "init",
    sql: include_str!("migrations/0001_init.sql"),
}];

#[derive(Default)]
pub struct DashboardModule;

#[async_trait]
impl Module for DashboardModule {
    fn manifest_json(&self) -> &'static str {
        module_json!()
    }

    fn migrations(&self) -> &'static [Migration] {
        MIGRATIONS
    }

    fn nav(&self) -> Vec<NavEntry> {
        vec![NavEntry {
            space: "home".into(),
            section: "dashboard".into(),
            label: "Dashboard".into(),
            icon: "layout-dashboard".into(),
            path: "/".into(),
            order: 10,
            views: vec![],
            // Page key in web/src/entry.ts.
            routes: vec![RouteSpec {
                pattern: "/".into(),
                page: "home".into(),
            }],
            badge_topic: None,
            min_role: Role::Viewer,
        }]
    }

    fn routes(&self, ctx: &ModuleCtx) -> Router {
        routes::router(ctx.clone())
    }
}
