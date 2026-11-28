//! The module contract (ARCH 3.1). Every method except `manifest_json` has a default, so a
//! module implements only what it uses.
use async_trait::async_trait;
use axum::Router;

use crate::{
    ModuleCtx, PfError,
    db::Migration,
    wire::{ConnectionKind, JobKind, NavEntry, SettingSpec, WidgetSpec},
};

#[async_trait]
pub trait Module: Send + Sync + 'static {
    /// The module's `module.json`. Always `pf_sdk::module_json!()`.
    fn manifest_json(&self) -> &'static str;

    /// Forward-only migrations for this module's own tables (`<id>_*`). Versions start at 1
    /// and never change once released. Use `include_str!("migrations/0001_init.sql")`.
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }

    /// Nav entries. Each lists every SPA route it renders (`routes`) with a page key that
    /// exists in the web entry's `pages`.
    fn nav(&self) -> Vec<NavEntry> {
        Vec::new()
    }

    /// Dashboard widgets. Ids are `<module id>.<name>`; `<name>` is a key in the web entry's
    /// `widgets`.
    fn widgets(&self) -> Vec<WidgetSpec> {
        Vec::new()
    }

    /// Settings rendered by the generic settings form. Read them with `ctx.settings`.
    fn settings(&self) -> Vec<SettingSpec> {
        Vec::new()
    }

    /// Upstream connection kinds (Connections are not built yet: task P0.11).
    fn connection_kinds(&self) -> Vec<ConnectionKind> {
        Vec::new()
    }

    /// Durable job kinds (Jobs are not built yet: task P0.13).
    fn job_kinds(&self) -> Vec<JobKind> {
        Vec::new()
    }

    /// Served at the socket root; public as `/api/m/<id>/...`. Handlers serve snapshots and
    /// never await an upstream call (decision D6). Mutating routes take [`crate::RequireAdmin`].
    fn routes(&self, _ctx: &ModuleCtx) -> Router {
        Router::new()
    }

    /// Spawn collectors here with `ctx.spawn` or [`crate::spawn_poller`]. Every task must
    /// stop when `ctx.cancel` fires. Return quickly; do not wait on upstreams here.
    async fn start(&self, _ctx: ModuleCtx) -> Result<(), PfError> {
        Ok(())
    }
}
