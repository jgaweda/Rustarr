use std::{collections::HashMap, convert::Infallible, sync::Arc};

use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response, sse::{Event, KeepAlive, Sse}},
    routing::{get, put},
};
use futures::Stream;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::{RwLock, broadcast};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};
use tokio_util::sync::CancellationToken;

// ---------- pf-core ----------
#[derive(Debug, Clone, Serialize)]
pub struct ModuleManifest {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub depends_on: &'static [&'static str],
    pub default_enabled: bool,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct NavEntry {
    pub space: String,
    pub space_label: String,
    pub space_icon: String,
    pub space_order: i32,
    pub section: String,
    pub label: String,
    pub icon: String,
    pub path: String,
    pub order: i32,
    pub badge_topic: Option<String>,
}

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusEvent {
    pub topic: String,
    pub rev: u64,
    pub data: serde_json::Value,
}

#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<BusEvent>,
    rev: Arc<std::sync::atomic::AtomicU64>,
}
impl EventBus {
    pub fn new() -> Self {
        Self { tx: broadcast::channel(1024).0, rev: Arc::default() }
    }
    pub fn publish(&self, topic: impl Into<String>, data: impl Serialize) {
        let rev = self.rev.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let data = serde_json::to_value(data).unwrap_or(serde_json::Value::Null);
        let _ = self.tx.send(BusEvent { topic: topic.into(), rev, data });
    }
    pub fn subscribe(&self) -> broadcast::Receiver<BusEvent> {
        self.tx.subscribe()
    }
}

#[derive(Clone)]
pub struct Db {
    pub read: SqlitePool,
    pub write: SqlitePool,
}

/// Everything a module may touch. Cloned per module; `cancel` is that module's own token.
#[derive(Clone)]
pub struct ModuleCtx {
    pub module_id: &'static str,
    pub db: Db,
    pub bus: EventBus,
    pub cancel: CancellationToken,
}

#[async_trait]
pub trait Module: Send + Sync + 'static {
    fn manifest(&self) -> &'static ModuleManifest;
    fn migrations(&self) -> &'static [Migration] { &[] }
    fn nav(&self) -> Vec<NavEntry> { Vec::new() }
    /// Mounted at /api/m/<id>. Built once at boot, gated at request time.
    fn routes(&self, _ctx: &ModuleCtx) -> Router { Router::new() }
    /// Spawn background work here; every task must stop when ctx.cancel fires.
    async fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<()> { Ok(()) }
}

// ---------- pf-kernel ----------
struct Slot {
    module: Arc<dyn Module>,
    enabled: bool,
    cancel: CancellationToken,
}

#[derive(Clone)]
pub struct Registry {
    slots: Arc<RwLock<HashMap<&'static str, Slot>>>,
    order: Arc<Vec<&'static str>>,
    db: Db,
    bus: EventBus,
}

impl Registry {
    pub async fn boot(modules: Vec<Arc<dyn Module>>, db: Db, bus: EventBus) -> anyhow::Result<(Self, Router)> {
        let mut slots = HashMap::new();
        let mut order = Vec::new();
        let mut api = Router::new();
        for m in modules {
            let man = m.manifest();
            for dep in man.depends_on {
                anyhow::ensure!(slots.contains_key(dep), "module {} needs {dep} registered before it", man.id);
            }
            run_migrations(&db.write, man.id, m.migrations()).await?;
            let ctx = ModuleCtx { module_id: man.id, db: db.clone(), bus: bus.clone(), cancel: CancellationToken::new() };
            api = api.nest(&format!("/api/m/{}", man.id), m.routes(&ctx));
            order.push(man.id);
            slots.insert(man.id, Slot { module: m, enabled: false, cancel: ctx.cancel });
        }
        let reg = Self { slots: Arc::new(RwLock::new(slots)), order: Arc::new(order), db, bus };
        for id in reg.order.iter() {
            let on = reg.slots.read().await[id].module.manifest().default_enabled;
            if on { reg.set_enabled(id, true).await?; }
        }
        let api = api.layer(middleware::from_fn_with_state(reg.clone(), module_gate));
        Ok((reg, api))
    }

    pub async fn set_enabled(&self, id: &str, on: bool) -> anyhow::Result<()> {
        let mut slots = self.slots.write().await;
        let slot = slots.get_mut(id).ok_or_else(|| anyhow::anyhow!("unknown module {id}"))?;
        if slot.enabled == on { return Ok(()); }
        slot.cancel.cancel();
        slot.cancel = CancellationToken::new();
        slot.enabled = on;
        if on {
            let ctx = ModuleCtx {
                module_id: slot.module.manifest().id,
                db: self.db.clone(),
                bus: self.bus.clone(),
                cancel: slot.cancel.clone(),
            };
            slot.module.start(ctx).await?;
        }
        self.bus.publish("shell.manifest", serde_json::json!({ "module": id, "enabled": on }));
        Ok(())
    }

    pub async fn is_enabled(&self, id: &str) -> bool {
        self.slots.read().await.get(id).is_some_and(|s| s.enabled)
    }

    pub async fn nav(&self) -> Vec<NavEntry> {
        let slots = self.slots.read().await;
        let mut out: Vec<NavEntry> = self.order.iter().filter_map(|id| slots.get(id))
            .filter(|s| s.enabled).flat_map(|s| s.module.nav()).collect();
        out.sort_by_key(|n| (n.space_order, n.space.clone(), n.order));
        out
    }
}

async fn module_gate(State(reg): State<Registry>, req: Request, next: Next) -> Response {
    // path is /api/m/<id>/...
    let id = req.uri().path().split('/').nth(3).unwrap_or("").to_owned();
    if reg.is_enabled(&id).await {
        next.run(req).await
    } else {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": { "code": "module_disabled", "module": id } }))).into_response()
    }
}

async fn run_migrations(pool: &SqlitePool, module: &str, migs: &[Migration]) -> anyhow::Result<()> {
    sqlx::query("CREATE TABLE IF NOT EXISTS pf_migrations (module TEXT NOT NULL, version INTEGER NOT NULL, name TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY (module, version))")
        .execute(pool).await?;
    for m in migs {
        let done: Option<i64> = sqlx::query_scalar("SELECT version FROM pf_migrations WHERE module = ? AND version = ?")
            .bind(module).bind(m.version).fetch_optional(pool).await?;
        if done.is_some() { continue; }
        let mut tx = pool.begin().await?;
        sqlx::raw_sql(m.sql).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO pf_migrations (module, version, name) VALUES (?, ?, ?)")
            .bind(module).bind(m.version).bind(m.name).execute(&mut *tx).await?;
        tx.commit().await?;
    }
    Ok(())
}

// ---------- shell routes ----------
async fn manifest(State(reg): State<Registry>) -> Json<Vec<NavEntry>> { Json(reg.nav().await) }

#[derive(Deserialize)]
struct Toggle { enabled: bool }
async fn toggle(State(reg): State<Registry>, Path(id): Path<String>, Json(t): Json<Toggle>) -> Result<StatusCode, (StatusCode, String)> {
    reg.set_enabled(&id, t.enabled).await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn events(State(reg): State<Registry>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(reg.bus.subscribe()).filter_map(|e| e.ok())
        .map(|e| Ok(Event::default().event(e.topic.clone()).id(e.rev.to_string()).json_data(&e).unwrap_or_default()));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

// ---------- a sample module ----------
struct Demo;
static DEMO: ModuleManifest = ModuleManifest { id: "demo", name: "Demo", version: "0.1.0", description: "Sample", depends_on: &[], default_enabled: true };
#[async_trait]
impl Module for Demo {
    fn manifest(&self) -> &'static ModuleManifest { &DEMO }
    fn migrations(&self) -> &'static [Migration] {
        &[Migration { version: 1, name: "init", sql: "CREATE TABLE demo_ticks (id INTEGER PRIMARY KEY, at TEXT NOT NULL);" }]
    }
    fn nav(&self) -> Vec<NavEntry> {
        vec![NavEntry { space: "server".into(), space_label: "Server".into(), space_icon: "server".into(), space_order: 20,
            section: "demo".into(), label: "Demo".into(), icon: "activity".into(), path: "/server/demo".into(), order: 10, badge_topic: None }]
    }
    fn routes(&self, ctx: &ModuleCtx) -> Router {
        async fn count(State(ctx): State<ModuleCtx>) -> Result<Json<i64>, StatusCode> {
            sqlx::query_scalar("SELECT COUNT(*) FROM demo_ticks").fetch_one(&ctx.db.read).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
        }
        Router::new().route("/count", get(count)).with_state(ctx.clone())
    }
    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(std::time::Duration::from_millis(50));
            loop {
                tokio::select! {
                    _ = ctx.cancel.cancelled() => break,
                    _ = tick.tick() => {
                        let _ = sqlx::query("INSERT INTO demo_ticks (at) VALUES (datetime('now'))").execute(&ctx.db.write).await;
                        ctx.bus.publish("demo.tick", serde_json::json!({}));
                    }
                }
            }
        });
        Ok(())
    }
}

pub async fn open_db(url: &str) -> anyhow::Result<Db> {
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
    use std::str::FromStr;
    let opts = SqliteConnectOptions::from_str(url)?.create_if_missing(true).journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal).foreign_keys(true).busy_timeout(std::time::Duration::from_secs(5));
    let write = SqlitePoolOptions::new().max_connections(1).connect_with(opts.clone()).await?;
    let read = SqlitePoolOptions::new().max_connections(8).connect_with(opts.read_only(true)).await?;
    Ok(Db { read, write })
}

pub async fn app(db_url: &str) -> anyhow::Result<(Registry, Router)> {
    let db = open_db(db_url).await?;
    let (reg, api) = Registry::boot(vec![Arc::new(Demo)], db, EventBus::new()).await?;
    let shell = Router::new().route("/api/shell/manifest", get(manifest)).route("/api/shell/modules/{id}", put(toggle))
        .route("/api/events", get(events)).with_state(reg.clone());
    Ok((reg, shell.merge(api)))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let (_reg, router) = app("sqlite://proto.db").await?;
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    axum::serve(l, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    async fn get_status(r: &Router, uri: &str) -> StatusCode {
        r.clone().oneshot(axum::http::Request::get(uri).body(Body::empty()).unwrap()).await.unwrap().status()
    }

    #[tokio::test]
    async fn toggle_gates_routes_nav_and_jobs() {
        let dir = std::env::temp_dir().join(format!("pf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let url = format!("sqlite://{}/t.db", dir.display());
        let (reg, r) = app(&url).await.unwrap();
        assert_eq!(get_status(&r, "/api/m/demo/count").await, StatusCode::OK);
        assert_eq!(reg.nav().await.len(), 1);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        reg.set_enabled("demo", false).await.unwrap();
        assert_eq!(get_status(&r, "/api/m/demo/count").await, StatusCode::NOT_FOUND);
        assert!(reg.nav().await.is_empty());
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let a: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_ticks").fetch_one(&reg.db.read).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let b: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_ticks").fetch_one(&reg.db.read).await.unwrap();
        assert!(a > 0 && a == b, "job must stop when module is off: {a} {b}");
        reg.set_enabled("demo", true).await.unwrap();
        assert_eq!(get_status(&r, "/api/m/demo/count").await, StatusCode::OK);
    }
}
