//! The `Module` implementation: what the host learns from `/_hb/manifest`, and how the
//! module starts. Nothing in the host or the shell is edited to add a module.
use pf_sdk::prelude::*;

use crate::{
    collector,
    model::{Summary, TOPIC_SUMMARY},
    routes,
};

static MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "init",
    sql: include_str!("migrations/0001_init.sql"),
}];

/// Shared state lives here so routes and collectors see the same snapshot.
#[derive(Default)]
pub struct DemoModule {
    pub summary: Snapshot<Summary>,
}

#[async_trait]
impl Module for DemoModule {
    fn manifest_json(&self) -> &'static str {
        module_json!()
    }

    fn migrations(&self) -> &'static [Migration] {
        MIGRATIONS
    }

    fn nav(&self) -> Vec<NavEntry> {
        vec![NavEntry {
            space: "tools".into(),
            section: "demo".into(),
            label: "Demo".into(),
            icon: "box".into(),
            path: "/tools/demo".into(),
            order: 50,
            views: vec![],
            // Every SPA path this module renders, with the page key in web/src/entry.ts.
            routes: vec![RouteSpec {
                pattern: "/tools/demo".into(),
                page: "main".into(),
            }],
            badge_topic: None,
            min_role: Role::Viewer,
        }]
    }

    fn widgets(&self) -> Vec<WidgetSpec> {
        vec![WidgetSpec {
            // `<module id>.<key in web/src/entry.ts widgets>`
            id: "demo.summary".into(),
            title: "Demo".into(),
            sizes: vec![WidgetSize::S, WidgetSize::M],
            default_size: WidgetSize::S,
            topic: Some(TOPIC_SUMMARY.into()),
            link: Some("/tools/demo".into()),
            min_role: Role::Viewer,
        }]
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![SettingSpec {
            key: collector::SETTING_INTERVAL.into(),
            label: "Sample interval".into(),
            help: "How often a sample is recorded, in milliseconds.".into(),
            kind: SettingKind::Int {
                min: 100,
                max: 3_600_000,
            },
            default: pf_sdk::serde_json::json!(5000),
            admin_only: true,
        }]
    }

    fn routes(&self, ctx: &ModuleCtx) -> Router {
        routes::router(ctx.clone(), self.summary.clone())
    }

    async fn start(&self, ctx: ModuleCtx) -> Result<(), PfError> {
        collector::start(&ctx, self.summary.clone()).await
    }
}
