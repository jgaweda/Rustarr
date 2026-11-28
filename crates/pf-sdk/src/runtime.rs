//! `pf_sdk::run` (ARCH 3.2): read the environment the host set, open the module database,
//! run migrations, build `ModuleCtx`, call `start`, serve the module and its reserved
//! `/_hb/*` control routes on the module socket, and shut down cleanly on SIGTERM or
//! `POST /_hb/shutdown` (cancel, wait up to 10 s for tasks, close pools, exit 0).
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path as UrlPath, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::Deserialize;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    ApiError, Clock, CurrentUser, EventBus, Health, Module, ModuleCtx, Paths, PfError,
    RequireAdmin, Settings,
    codes::*,
    db::open_module_db,
    host::{NoHost, RealHost, SharedHost},
    pf_err,
    wire::{self, RuntimeManifest, StaticManifest, headers},
};

const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// The whole `main` of a module.
pub fn run<M: Module>(module: M) -> ExitCode {
    init_logging();
    install_panic_hook();
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            pf_err!(SDK_RT_TOKIO, "build runtime"; source = e).log();
            return ExitCode::FAILURE;
        }
    };
    match rt.block_on(run_async(Arc::new(module))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            e.log();
            ExitCode::FAILURE
        }
    }
}

/// JSON lines on stdout; the host captures them (ARCH 17.2). Filter from `PF_LOG`.
pub fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_env(wire::env::LOG)
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .json()
        .with_env_filter(filter)
        .with_writer(std::io::stdout)
        .try_init();
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        pf_err!(SDK_RT_PANIC, "{info}").log();
        // Exit so the host's supervisor restarts the module from a clean state.
        std::process::exit(101);
    }));
}

struct ModuleEnv {
    socket: PathBuf,
    data: PathBuf,
    host: Option<pf_ipc::Endpoint>,
    module_token: String,
    control_token: Option<String>,
    module_id: Option<String>,
}

impl ModuleEnv {
    fn from_env() -> Result<Self, PfError> {
        let req = |k: &str| {
            std::env::var(k).map_err(|_| pf_err!(SDK_CFG_ENV, "{k} is not set"; variable = k))
        };
        let host = match std::env::var(wire::env::HOST_SOCKET) {
            Ok(s) if !s.is_empty() => Some(s.parse::<pf_ipc::Endpoint>()?),
            _ => None,
        };
        Ok(Self {
            socket: req(wire::env::SOCKET)?.into(),
            data: req(wire::env::MODULE_DATA)?.into(),
            host,
            module_token: std::env::var(wire::env::MODULE_TOKEN).unwrap_or_default(),
            control_token: std::env::var(wire::env::CONTROL_TOKEN)
                .ok()
                .filter(|s| !s.is_empty()),
            module_id: std::env::var(wire::env::MODULE_ID).ok(),
        })
    }
}

/// Parse and check the embedded `module.json`.
pub fn parse_manifest(module: &dyn Module) -> Result<StaticManifest, PfError> {
    serde_json::from_str(module.manifest_json())
        .map_err(|e| pf_err!(SDK_CFG_MANIFEST, "module.json does not parse"; source = e))
}

/// Build a full `ModuleCtx` on the database in `data_dir`. Used by [`run`] and by
/// `pf-testkit`, so module tests run against exactly what production runs.
pub async fn build_ctx(
    module: &dyn Module,
    manifest: &StaticManifest,
    data_dir: &Path,
    host: SharedHost,
    clock: Clock,
) -> Result<ModuleCtx, PfError> {
    std::fs::create_dir_all(data_dir.join("cache"))
        .map_err(|e| pf_err!(SDK_RT_DATA_DIR, "create {}", data_dir.display(); source = e))?;
    let db = open_module_db(
        &data_dir.join("module.db"),
        &manifest.id,
        module.migrations(),
    )
    .await?;
    let cancel = CancellationToken::new();
    let tasks = TaskTracker::new();
    let module_id: Arc<str> = Arc::from(manifest.id.as_str());
    let bus = EventBus::new(&manifest.id, host.clone(), cancel.clone(), &tasks);
    let settings = Settings::new(
        module_id.clone(),
        db.clone(),
        module.settings(),
        bus.clone(),
        clock.clone(),
    );
    let health = Health::new(host.clone(), clock.clone());
    Ok(ModuleCtx {
        module_id,
        version: Arc::from(manifest.version.as_str()),
        db,
        bus,
        cancel,
        settings,
        health,
        clock,
        paths: Paths {
            data: data_dir.to_owned(),
            cache: data_dir.join("cache"),
        },
        host,
        tasks,
    })
}

async fn run_async(module: Arc<dyn Module>) -> Result<(), PfError> {
    let env = ModuleEnv::from_env()?;
    let manifest = parse_manifest(&*module)?;
    if let Some(id) = &env.module_id
        && id != &manifest.id
    {
        return Err(pf_err!(
            SDK_CFG_MANIFEST,
            "installed as {id} but module.json says {}",
            manifest.id
        ));
    }
    let host: SharedHost = match env.host.clone() {
        Some(ep) => Arc::new(RealHost::new(ep, env.module_token.clone())),
        None => Arc::new(NoHost),
    };
    let ctx = build_ctx(&*module, &manifest, &env.data, host, Clock::real()).await?;
    module
        .start(ctx.clone())
        .await
        .map_err(|e| pf_err!(SDK_RT_START, "{} start", manifest.id; source = e))?;

    let app = router_for(module.clone(), &ctx, env.control_token.clone());
    let (listener, endpoint) = pf_ipc::bind_at(&env.socket).await?;
    tracing::info!(module = %manifest.id, version = %manifest.version, %endpoint, "module serving");
    let cancel = ctx.cancel.clone();
    let server = tokio::spawn(pf_ipc::serve(listener, app, async move {
        cancel.cancelled().await
    }));

    tokio::select! {
        () = ctx.cancel.cancelled() => {},
        () = shutdown_signal() => ctx.cancel.cancel(),
    }
    tracing::info!(module = %manifest.id, "shutting down");
    ctx.tasks.close();
    if tokio::time::timeout(SHUTDOWN_GRACE, ctx.tasks.wait())
        .await
        .is_err()
    {
        tracing::warn!("background tasks did not stop within 10 s");
    }
    match tokio::time::timeout(SHUTDOWN_GRACE, server).await {
        Ok(Ok(Err(e))) => pf_err!(SDK_RT_SERVE, "server"; source = e).log(),
        Ok(_) => {}
        Err(_) => tracing::warn!("server did not stop within 10 s"),
    }
    ctx.db.write.close().await;
    ctx.db.read.close().await;
    let _ = std::fs::remove_file(&env.socket);
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term =
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(s) => s,
                Err(_) => return std::future::pending().await,
            };
        tokio::select! {
            _ = term.recv() => {},
            _ = tokio::signal::ctrl_c() => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[derive(Clone)]
struct Control {
    manifest: Arc<RuntimeManifest>,
    ctx: ModuleCtx,
}

/// The module's routes at `/`, plus the reserved control routes under `/_hb/`. With a
/// control token every request must carry it in `X-PF-Control` (docs/DECISIONS.md L3).
pub fn router_for(
    module: Arc<dyn Module>,
    ctx: &ModuleCtx,
    control_token: Option<String>,
) -> Router {
    let manifest = RuntimeManifest {
        id: ctx.module_id.to_string(),
        version: ctx.version.to_string(),
        nav: module.nav(),
        widgets: module.widgets(),
        settings: module.settings(),
        connection_kinds: module.connection_kinds(),
        job_kinds: module.job_kinds(),
    };
    let control = Control {
        manifest: Arc::new(manifest),
        ctx: ctx.clone(),
    };
    let hb = Router::new()
        .route(
            "/manifest",
            get(|State(c): State<Control>| async move { Json((*c.manifest).clone()) }),
        )
        .route(
            "/health",
            get(|State(c): State<Control>| async move { Json(c.ctx.health.report_snapshot()) }),
        )
        .route(
            "/shutdown",
            post(|State(c): State<Control>| async move {
                c.ctx.cancel.cancel();
                StatusCode::ACCEPTED
            }),
        )
        .route("/settings", get(get_settings))
        .route("/settings/{key}", put(put_setting))
        .with_state(control);
    let app = Router::new().merge(module.routes(ctx)).nest("/_hb", hb);
    match control_token {
        Some(token) => {
            let token: Arc<str> = Arc::from(token);
            app.layer(middleware::from_fn(move |req: Request, next: Next| {
                let token = token.clone();
                async move { require_control(&token, req, next).await }
            }))
        }
        None => app,
    }
}

async fn require_control(token: &str, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get(headers::CONTROL_TOKEN)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| constant_time_eq(v.as_bytes(), token.as_bytes()));
    if ok {
        next.run(req).await
    } else {
        ApiError::unauthorized().into_response()
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn get_settings(
    State(c): State<Control>,
    user: CurrentUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mut values = c.ctx.settings.all().await?;
    let specs: Vec<_> = c
        .ctx
        .settings
        .specs()
        .iter()
        .filter(|s| !s.admin_only || user.is_admin())
        .cloned()
        .collect();
    values.retain(|k, _| specs.iter().any(|s| &s.key == k));
    Ok(Json(
        serde_json::json!({ "specs": specs, "values": values }),
    ))
}

#[derive(Deserialize)]
struct SettingBody {
    value: serde_json::Value,
}

async fn put_setting(
    State(c): State<Control>,
    RequireAdmin(_): RequireAdmin,
    UrlPath(key): UrlPath<String>,
    Json(body): Json<SettingBody>,
) -> Result<StatusCode, ApiError> {
    c.ctx.settings.set(&key, &body.value).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }
}
