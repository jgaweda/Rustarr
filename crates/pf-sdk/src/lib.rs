//! `pf-sdk`: everything a module links. A module is an ordinary executable whose `main` is
//!
//! ```ignore
//! fn main() -> std::process::ExitCode {
//!     pf_sdk::run(MyModule::default())
//! }
//! ```
//!
//! and whose behaviour is a [`Module`] implementation. Start from `templates/module/`
//! (`cargo xtask new-module <id>`) and read `docs/MODULES-GUIDE.md`.
//!
//! What lives here (ARCH 3 and 6): the [`Module`] trait, [`ModuleCtx`] and its service
//! handles (database, event bus, settings, health, clock, host calls), snapshots and the
//! poller, identity extractors, [`ApiError`], and [`run`], which reads the environment the
//! host sets, opens the module database, runs migrations, serves the module on its socket
//! and shuts down cleanly.
//!
//! Not built yet (see docs/STATUS.md): secrets, connections, metrics, jobs, capabilities.

pub mod api_error;
pub mod bus;
pub mod clock;
pub mod codes;
pub mod ctx;
pub mod db;
pub mod health;
pub mod host;
pub mod identity;
pub mod module;
pub mod poller;
pub mod runtime;
pub mod settings;
pub mod snapshot;

pub use pf_core::{PfError, define_errors, errors, function_name, pf_err, wire};

pub use api_error::ApiError;
pub use bus::EventBus;
pub use clock::Clock;
pub use ctx::{ModuleCtx, Paths};
pub use db::{Db, Migration};
pub use health::Health;
pub use host::HostClient;
pub use identity::{CurrentUser, RequireAdmin};
pub use module::Module;
pub use poller::{PollSpec, spawn_poller};
pub use runtime::{router_for, run};
pub use settings::Settings;
pub use snapshot::Snapshot;

// Re-exported so modules use exactly the versions the SDK was built with.
pub use async_trait::async_trait;
pub use axum;
pub use serde_json;
pub use sqlx;
pub use tokio;
pub use tokio_util::sync::CancellationToken;
pub use tracing;

/// Embed the module's `module.json` at compile time. Use it in [`Module::manifest_json`].
#[macro_export]
macro_rules! module_json {
    () => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/module.json"))
    };
}

/// Everything a typical module file needs.
pub mod prelude {
    pub use crate::wire::{
        ConnectionKind, HealthStatus, JobKind, NavEntry, NavView, Role, RouteSpec, SettingKind,
        SettingSpec, WidgetSize, WidgetSpec,
    };
    pub use crate::{
        ApiError, CurrentUser, Db, EventBus, Migration, Module, ModuleCtx, PfError, PollSpec,
        RequireAdmin, Snapshot, async_trait, define_errors, module_json, pf_err, spawn_poller,
    };
    pub use axum::{
        Json, Router,
        extract::{Path, Query, State},
        routing::{delete, get, post, put},
    };
}
