//! `pf-host`: the host process (ARCH 1). It has no compile-time knowledge of any module:
//! it depends on pf-core, pf-ipc and pf-pack only (docs/DECISIONS.md L1).
//!
//! | File              | What                                                          |
//! | ----------------- | ------------------------------------------------------------- |
//! | `config.rs`       | environment configuration (ARCH 11)                           |
//! | `db.rs`           | host database and migrations (ARCH 5)                         |
//! | `keys.rs`         | master secret, per-module keys (ARCH 6.4)                     |
//! | `auth.rs`         | setup, login, sessions, CSRF, roles (ARCH 8)                  |
//! | `hub.rs`          | event hub and `/api/events` SSE (ARCH 6.1)                    |
//! | `modules.rs`      | module manager: enable, disable, supervise, boot (ARCH 4)     |
//! | `proxy.rs`        | `/api/m/<id>/*` reverse proxy (ARCH 3.3)                      |
//! | `hostapi.rs`      | the API modules call on `PF_HOST_SOCKET` (ARCH 3.4)           |
//! | `shell.rs`        | manifest, catalog, lifecycle and settings endpoints (ARCH 7)  |
//! | `static_files.rs` | SPA and module assets (ARCH 10)                               |
//! | `app.rs`          | state, router, boot sequence (ARCH 4.6)                       |
pub mod app;
pub mod auth;
pub mod codes;
pub mod config;
pub mod db;
pub mod error;
pub mod hostapi;
pub mod hub;
pub mod keys;
pub mod modules;
pub mod proxy;
pub mod shell;
pub mod static_files;

pub use app::{AppState, router, run};
pub use config::Config;

/// Text logs by default, JSON lines with `PF_LOG_FORMAT=json`.
pub fn init_logging(cfg: &Config) {
    let filter = tracing_subscriber::EnvFilter::try_new(&cfg.log)
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let b = tracing_subscriber::fmt().with_env_filter(filter);
    let _ = if cfg.log_json {
        b.json().try_init()
    } else {
        b.try_init()
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalogue_is_valid() {
        pf_core::errors::check_catalogue(crate::codes::ALL).unwrap();
    }
}
