//! Application state, the router, and the boot sequence (ARCH 4.6).
use std::{net::SocketAddr, sync::Arc};

use axum::{
    Router, middleware,
    routing::{any, get, post, put},
};
use pf_core::{Clock, PfError, pf_err, wire::NotifyRequest};

use crate::{
    auth::{self, RateLimiter},
    codes::*,
    config::Config,
    db::{self, HostDb, q},
    hostapi,
    hub::{self, Hub},
    keys::MasterKey,
    modules::Manager,
    proxy, shell, static_files,
};

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: HostDb,
    pub hub: Hub,
    pub modules: Manager,
    pub clock: Clock,
    pub rate: RateLimiter,
    pub setup_lock: Arc<tokio::sync::Mutex<()>>,
}

impl AppState {
    /// Open the data directory, database and key; nothing is started yet.
    pub async fn new(cfg: Config, clock: Clock) -> Result<Self, PfError> {
        std::fs::create_dir_all(cfg.modules_dir())
            .map_err(|e| pf_err!(HOST_FS_DATA_DIR, "{}", cfg.data_dir.display(); source = e))?;
        let db = db::open(&cfg.data_dir.join("platform.db")).await?;
        let key = MasterKey::load(&cfg.data_dir, cfg.secret_key.as_deref())?;
        let cfg = Arc::new(cfg);
        let hub = Hub::default();
        let modules = Manager::new(cfg.clone(), db.clone(), hub.clone(), key, clock.clone());
        Ok(Self {
            cfg,
            db,
            hub,
            modules,
            clock,
            rate: RateLimiter::default(),
            setup_lock: Arc::default(),
        })
    }

    /// Append an audit row. Failures are logged, never raised: an action that already
    /// happened must still report its own result.
    pub async fn audit(
        &self,
        user_id: Option<i64>,
        module: &str,
        action: &str,
        target: Option<&str>,
        detail: serde_json::Value,
        ok: bool,
    ) {
        let res = sqlx::query("INSERT INTO pf_audit (at, user_id, module, action, target, detail_json, ok) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(self.clock.now_ms())
            .bind(user_id)
            .bind(module)
            .bind(action)
            .bind(target)
            .bind(detail.to_string())
            .bind(i64::from(ok))
            .execute(&self.db.write)
            .await;
        if let Err(e) = res {
            q("insert audit")(e).log();
        }
    }

    /// Store a notification (deduplicated while unread) and publish the unread count.
    pub async fn notify(&self, module: &str, n: &NotifyRequest) -> Result<(), PfError> {
        let level = serde_json::to_value(n.level)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "info".into());
        sqlx::query("INSERT OR IGNORE INTO pf_notifications (at, module, level, title, body, link, dedupe_key) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(self.clock.now_ms())
            .bind(module)
            .bind(level)
            .bind(&n.title)
            .bind(&n.body)
            .bind(&n.link)
            .bind(&n.dedupe_key)
            .execute(&self.db.write)
            .await
            .map_err(q("insert notification"))?;
        let unread: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM pf_notifications WHERE read_at IS NULL")
                .fetch_one(&self.db.read)
                .await
                .map_err(q("count unread"))?;
        self.hub.publish(
            "shell.notifications",
            serde_json::json!({ "unread": unread }),
        );
        Ok(())
    }
}

/// The public HTTP router.
pub fn router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/api/events", get(hub::events))
        .route("/api/shell/catalog", get(shell::catalog))
        .route(
            "/api/shell/modules/{id}",
            put(shell::enable).delete(shell::disable),
        )
        .route("/api/shell/modules/{id}/restart", post(shell::restart))
        .route("/api/shell/modules/{id}/logs", get(shell::logs))
        .route("/api/shell/health", get(shell::health))
        .route("/api/settings/{module}", get(shell::get_settings))
        .route("/api/settings/{module}/{key}", put(shell::put_setting))
        .route("/api/audit", get(shell::audit_log))
        .route("/api/m/{id}", any(proxy::proxy_root))
        .route("/api/m/{id}/{*rest}", any(proxy::proxy))
        .route("/m/{id}/{version}/{*path}", get(static_files::module_asset))
        .layer(middleware::from_fn(auth::require_user));
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/auth/setup", post(auth::setup))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/me", get(auth::me))
        .route("/api/shell/manifest", get(shell::manifest))
        .merge(protected)
        .fallback(static_files::spa)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::authenticate,
        ))
        .with_state(state)
}

/// Boot (ARCH 4.6): bind the host API socket, start the HTTP server (so `/healthz` answers at
/// once), start installed modules, serve until Ctrl-C or SIGTERM, then stop every module.
pub async fn run(cfg: Config) -> Result<(), PfError> {
    let bind = cfg.bind;
    let state = AppState::new(cfg, Clock::real()).await?;

    let (api_listener, api_ep) = pf_ipc::bind_at(&state.cfg.data_dir.join("host.sock")).await?;
    state.modules.set_host_api(api_ep.clone());
    let shutdown = tokio_util::sync::CancellationToken::new();
    let api_stop = shutdown.clone();
    let api = tokio::spawn(pf_ipc::serve(
        api_listener,
        hostapi::router(state.clone()),
        async move { api_stop.cancelled().await },
    ));

    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|e| pf_err!(HOST_RT_SERVE, "bind {bind}"; source = e))?;
    tracing::info!(%bind, host_api = %api_ep, "listening");
    let http_stop = shutdown.clone();
    let app = router(state.clone()).into_make_service_with_connect_info::<SocketAddr>();
    let http = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move { http_stop.cancelled().await })
            .await
    });

    state.modules.boot().await;
    shutdown_signal().await;
    tracing::info!("shutting down");
    state.modules.shutdown_all().await;
    shutdown.cancel();
    let _ = api.await;
    match http.await {
        Ok(Err(e)) => Err(pf_err!(HOST_RT_SERVE, "http server"; source = e)),
        _ => Ok(()),
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! {
                _ = term.recv() => {},
                _ = tokio::signal::ctrl_c() => {},
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
