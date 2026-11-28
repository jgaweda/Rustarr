//! The module manager (ARCH 4), grown from `reference/host_proto`.
//!
//! **A module that is not enabled is not installed** (decision D3). Enable = read the signed
//! catalog, check compatibility, copy the pack, verify its SHA-256, unpack it safely, start
//! it as its own process with a cleared environment, wait until `/_hb/manifest` answers.
//! Disable = graceful shutdown, then remove its code; its data stays unless purged.
//!
//! Supervision: an unexpected exit restarts after 1 s, 5 s, 30 s; five crashes within 10
//! minutes mark it `failed` with the last 50 log lines. On host boot every installed module
//! is started again from its version directory, with no network needed.
//!
//! Disk layout under `$PF_DATA_DIR/modules/<id>/`:
//! `versions/<version>/` (code, removed on disable), `data/` (kept), `module.sock`,
//! `.incoming/` (download staging).
//!
//! Not built yet: http(s) catalog sources (needs pf-http), update with rollback, on-demand
//! activation, capabilities (P0.7 rest, P0.17).
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, RwLock},
    time::Duration,
};

use pf_core::{
    Clock, PfError, pf_err,
    wire::{
        self, CatalogEntry, CatalogIndex, HealthReport, ModuleProgress, ModuleState, PackKind,
        Permission, RuntimeManifest, StaticManifest, WidgetInfo,
    },
};
use pf_ipc::Endpoint;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::oneshot,
};

use crate::{
    codes::*,
    config::Config,
    db::{HostDb, q},
    hub::Hub,
    keys::MasterKey,
};

const LOG_LINES: usize = 2000;
const READY_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_GRACE: Duration = Duration::from_secs(10);
const CRASH_WINDOW_MS: i64 = 10 * 60 * 1000;
const MAX_CRASHES: usize = 5;
const CATALOG_TTL_MS: i64 = 15 * 60 * 1000;
const MAX_UNPACKED: u64 = 512 * 1024 * 1024;

/// The Ed25519 key that signs the catalog (first non-comment line of keys/catalog.pub).
pub fn compiled_public_key() -> Option<&'static str> {
    include_str!("../keys/catalog.pub")
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Crash restart delays (ARCH 4.4).
pub fn restart_delay(crash_count: usize) -> Duration {
    match crash_count {
        0 | 1 => Duration::from_secs(1),
        2 => Duration::from_secs(5),
        _ => Duration::from_secs(30),
    }
}

/// One installed module as the host sees it.
#[derive(Clone, Debug)]
pub struct Slot {
    pub manifest: StaticManifest,
    pub state: ModuleState,
    pub runtime: Option<RuntimeManifest>,
    pub endpoint: Option<Endpoint>,
    pub control_token: String,
    pub module_token: String,
    pub health: HealthReport,
    pub last_error: Option<String>,
    pub has_web: bool,
    pub logs: Arc<Mutex<VecDeque<String>>>,
    crashes: Vec<i64>,
    generation: u64,
}

impl Slot {
    fn new(manifest: StaticManifest, has_web: bool) -> Self {
        Self {
            manifest,
            state: ModuleState::Starting,
            runtime: None,
            endpoint: None,
            control_token: String::new(),
            module_token: String::new(),
            health: HealthReport::default(),
            last_error: None,
            has_web,
            logs: Arc::default(),
            crashes: Vec::new(),
            generation: 0,
        }
    }
    pub fn is_serving(&self) -> bool {
        matches!(self.state, ModuleState::Running | ModuleState::Degraded)
    }
    pub fn web_base(&self) -> Option<String> {
        self.has_web
            .then(|| format!("/m/{}/{}/", self.manifest.id, self.manifest.version))
    }
    pub fn tail(&self, n: usize) -> Vec<String> {
        let l = self.logs.lock().unwrap_or_else(|p| p.into_inner());
        l.iter().skip(l.len().saturating_sub(n)).cloned().collect()
    }
}

type StopReply = oneshot::Sender<()>;

#[derive(Clone)]
pub struct Manager {
    inner: Arc<Inner>,
}

struct Inner {
    cfg: Arc<Config>,
    db: HostDb,
    hub: Hub,
    key: MasterKey,
    clock: Clock,
    host_api: RwLock<Option<Endpoint>>,
    slots: RwLock<HashMap<String, Slot>>,
    stops: Mutex<HashMap<String, oneshot::Sender<StopReply>>>,
    ops: tokio::sync::Mutex<()>,
    catalog: Mutex<Option<(i64, CatalogIndex, PathBuf)>>,
}

fn r<T>(l: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    l.read().unwrap_or_else(|p| p.into_inner())
}
fn w<T>(l: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    l.write().unwrap_or_else(|p| p.into_inner())
}
fn m<T>(l: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    l.lock().unwrap_or_else(|p| p.into_inner())
}

fn rand_hex(bytes: usize) -> String {
    (0..bytes)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

/// `file:///C:/x` and `file://C:\x` on Windows, `file:///x` elsewhere.
pub fn file_source_dir(source: &str) -> Option<PathBuf> {
    let rest = source.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let rest = if bytes.len() > 3 && bytes[0] == b'/' && bytes[2] == b':' {
        &rest[1..]
    } else {
        rest
    };
    Some(PathBuf::from(rest))
}

impl Manager {
    pub fn new(cfg: Arc<Config>, db: HostDb, hub: Hub, key: MasterKey, clock: Clock) -> Self {
        Self {
            inner: Arc::new(Inner {
                cfg,
                db,
                hub,
                key,
                clock,
                host_api: RwLock::new(None),
                slots: RwLock::new(HashMap::new()),
                stops: Mutex::new(HashMap::new()),
                ops: tokio::sync::Mutex::new(()),
                catalog: Mutex::new(None),
            }),
        }
    }

    /// Set once the host API socket is bound; passed to modules as `PF_HOST_SOCKET`.
    pub fn set_host_api(&self, ep: Endpoint) {
        *w(&self.inner.host_api) = Some(ep);
    }

    fn dir(&self, id: &str) -> PathBuf {
        self.inner.cfg.modules_dir().join(id)
    }
    fn version_dir(&self, id: &str, version: &str) -> PathBuf {
        self.dir(id).join("versions").join(version)
    }
    pub fn web_dir(&self, id: &str, version: &str) -> Option<PathBuf> {
        let s = self.slot(id)?;
        (s.manifest.version == version && s.has_web)
            .then(|| self.version_dir(id, version).join("web"))
    }

    pub fn slot(&self, id: &str) -> Option<Slot> {
        r(&self.inner.slots).get(id).cloned()
    }
    pub fn slots(&self) -> Vec<Slot> {
        let mut v: Vec<Slot> = r(&self.inner.slots).values().cloned().collect();
        v.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        v
    }
    pub fn is_installed(&self, id: &str) -> bool {
        self.dir(id).join("versions").exists()
    }
    /// The module that owns a host-API token.
    pub fn module_for_token(&self, token: &str) -> Option<String> {
        r(&self.inner.slots)
            .iter()
            .find(|(_, s)| !s.module_token.is_empty() && s.module_token == token)
            .map(|(id, _)| id.clone())
    }

    /// Where to send a proxied request, if the module is serving.
    pub fn route(&self, id: &str) -> Result<(Endpoint, String), Option<ModuleState>> {
        let slots = r(&self.inner.slots);
        match slots.get(id) {
            Some(s) if s.is_serving() => match &s.endpoint {
                Some(ep) => Ok((ep.clone(), s.control_token.clone())),
                None => Err(Some(s.state)),
            },
            Some(s) => Err(Some(s.state)),
            None => Err(None),
        }
    }

    pub fn widgets(&self) -> Vec<WidgetInfo> {
        let mut out: Vec<WidgetInfo> = r(&self.inner.slots)
            .values()
            .filter(|s| s.is_serving())
            .filter_map(|s| {
                s.runtime
                    .as_ref()
                    .map(|rt| (s.manifest.id.clone(), rt.widgets.clone()))
            })
            .flat_map(|(module, ws)| {
                ws.into_iter().map(move |spec| WidgetInfo {
                    module: module.clone(),
                    spec,
                })
            })
            .collect();
        out.sort_by(|a, b| a.spec.id.cmp(&b.spec.id));
        out
    }

    pub fn set_health(&self, id: &str, report: HealthReport) {
        let status = report.status;
        if let Some(s) = w(&self.inner.slots).get_mut(id) {
            s.health = report;
        }
        self.inner.hub.publish(
            "shell.health",
            serde_json::json!({ "module": id, "status": status }),
        );
    }

    fn progress(&self, id: &str, state: ModuleState, message: Option<String>) {
        let p = ModuleProgress {
            id: id.to_owned(),
            state,
            progress: None,
            message,
        };
        self.inner
            .hub
            .publish("shell.modules", serde_json::to_value(p).unwrap_or_default());
    }

    fn manifest_changed(&self) {
        self.inner
            .hub
            .publish("shell.manifest", serde_json::json!({}));
    }

    async fn persist(&self, id: &str, version: &str, state: ModuleState, last_error: Option<&str>) {
        let res = sqlx::query(
            "INSERT INTO pf_installed (id, version, state, enabled_at, last_error, data_kept) VALUES (?, ?, ?, ?, ?, 1)
             ON CONFLICT (id) DO UPDATE SET version = excluded.version, state = excluded.state, last_error = excluded.last_error, data_kept = 1",
        )
        .bind(id)
        .bind(version)
        .bind(state.as_str())
        .bind(self.inner.clock.now_ms())
        .bind(last_error)
        .execute(&self.inner.db.write)
        .await;
        if let Err(e) = res {
            q("persist module state")(e).log();
        }
    }

    // ---------- catalog ----------

    /// The verified catalog and the directory its pack URLs are relative to. Cached 15 min.
    pub async fn catalog(&self, force: bool) -> Result<(CatalogIndex, PathBuf), PfError> {
        let now = self.inner.clock.now_ms();
        if !force
            && let Some((at, idx, base)) = m(&self.inner.catalog).clone()
            && now - at < CATALOG_TTL_MS
        {
            return Ok((idx, base));
        }
        let source = self
            .inner
            .cfg
            .module_source
            .clone()
            .ok_or_else(|| pf_err!(HOST_MOD_SOURCE, "PF_MODULE_SOURCE is not set"))?;
        let base = file_source_dir(&source)
            .ok_or_else(|| pf_err!(HOST_MOD_SOURCE, "unsupported source {source}"))?;
        let bytes = tokio::fs::read(base.join("index.json")).await.map_err(
            |e| pf_err!(HOST_MOD_SOURCE, "read {}/index.json", base.display(); source = e),
        )?;
        if !self.inner.cfg.allow_unsigned {
            let sig = tokio::fs::read_to_string(base.join("index.json.sig"))
                .await
                .ok();
            match (sig, compiled_public_key()) {
                (Some(sig), Some(key)) => pf_pack::verify(&bytes, &sig, key)?,
                (None, _) => return Err(pf_err!(HOST_MOD_UNSIGNED, "index.json.sig missing")),
                (Some(_), None) => {
                    return Err(pf_err!(
                        HOST_MOD_UNSIGNED,
                        "this host has no catalog public key compiled in"
                    ));
                }
            }
        }
        let idx = pf_pack::parse_index(&bytes)?;
        *m(&self.inner.catalog) = Some((now, idx.clone(), base.clone()));
        Ok((idx, base))
    }

    // ---------- enable ----------

    pub async fn enable(&self, id: &str) -> Result<(), PfError> {
        let _op = self.inner.ops.lock().await;
        if self.slot(id).is_some_and(|s| s.is_serving()) {
            return Ok(());
        }
        let (idx, base) = self.catalog(false).await?;
        let entry = idx
            .modules
            .iter()
            .find(|e| e.manifest.id == id)
            .cloned()
            .ok_or_else(|| pf_err!(HOST_MOD_UNKNOWN, "{id} is not in the catalog"; module = id))?;
        self.check_compatible(&entry)?;
        self.progress(id, ModuleState::Installing, None);
        match self.install_and_start(&entry, &base).await {
            Ok(()) => {
                self.persist(id, &entry.manifest.version, ModuleState::Running, None)
                    .await;
                self.progress(id, ModuleState::Running, None);
                self.manifest_changed();
                tracing::info!(module = id, version = %entry.manifest.version, "module enabled");
                Ok(())
            }
            Err(e) => {
                // Leave nothing but data behind: the module stays "available".
                w(&self.inner.slots).remove(id);
                let _ = tokio::fs::remove_dir_all(self.dir(id).join("versions")).await;
                let _ = tokio::fs::remove_dir_all(self.dir(id).join(".incoming")).await;
                if !self.dir(id).join("data").exists() {
                    let _ = tokio::fs::remove_dir_all(self.dir(id)).await;
                }
                self.progress(
                    id,
                    ModuleState::Available,
                    Some(format!("{}: {}", e.code(), e.def.title)),
                );
                Err(e)
            }
        }
    }

    fn check_compatible(&self, entry: &CatalogEntry) -> Result<(), PfError> {
        let mf = &entry.manifest;
        let ok = pf_pack::satisfies(&mf.host_api, wire::HOST_API_VERSION)?
            && match &mf.web_api {
                Some(w) => pf_pack::satisfies(w, wire::WEB_API_VERSION)?,
                None => true,
            };
        if !ok {
            return Err(pf_err!(
                HOST_MOD_HOST_API,
                "{} wants host_api {} web_api {:?}; this host is {} / {}",
                mf.id,
                mf.host_api,
                mf.web_api,
                wire::HOST_API_VERSION,
                wire::WEB_API_VERSION
            ));
        }
        let missing: Vec<&String> = mf
            .depends_on
            .iter()
            .filter(|d| !self.slot(d).is_some_and(|s| s.is_serving()))
            .collect();
        if !missing.is_empty() {
            return Err(
                pf_err!(HOST_MOD_DEPENDS, "{} needs {:?} running first", mf.id, missing; module = mf.id),
            );
        }
        Ok(())
    }

    async fn install_and_start(&self, entry: &CatalogEntry, base: &Path) -> Result<(), PfError> {
        let mf = &entry.manifest;
        let platform = pf_pack::current_platform();
        let target = entry
            .targets
            .get(&platform)
            .ok_or_else(|| pf_err!(HOST_MOD_PLATFORM, "{} has no pack for {platform}", mf.id))?;
        let rel = Path::new(&target.url);
        if !pf_pack::safe_relative(rel) {
            return Err(pf_err!(
                HOST_MOD_DOWNLOAD,
                "pack url {} must be relative to the catalog",
                target.url
            ));
        }
        let fsx = |e: std::io::Error| pf_err!(HOST_MOD_FS, "{}", mf.id; source = e);
        let incoming = self.dir(&mf.id).join(".incoming");
        tokio::fs::create_dir_all(&incoming).await.map_err(fsx)?;
        let staged = incoming.join(rel.file_name().unwrap_or_default());
        tokio::fs::copy(base.join(rel), &staged)
            .await
            .map_err(|e| pf_err!(HOST_MOD_DOWNLOAD, "copy {}", target.url; source = e))?;
        pf_pack::verify_pack_file(&staged, target)?;
        let vdir = self.version_dir(&mf.id, &mf.version);
        let _ = tokio::fs::remove_dir_all(&vdir).await;
        let (staged2, vdir2) = (staged.clone(), vdir.clone());
        let packed =
            tokio::task::spawn_blocking(move || pf_pack::extract(&staged2, &vdir2, MAX_UNPACKED))
                .await
                .map_err(|e| pf_err!(HOST_MOD_FS, "join"; source = e))??;
        let _ = tokio::fs::remove_dir_all(&incoming).await;
        if packed.id != mf.id || packed.version != mf.version || packed.kind != mf.kind {
            return Err(pf_err!(
                HOST_MOD_MISMATCH,
                "catalog says {} {} but the pack says {} {}",
                mf.id,
                mf.version,
                packed.id,
                packed.version
            ));
        }
        tokio::fs::create_dir_all(self.dir(&mf.id).join("data"))
            .await
            .map_err(fsx)?;
        self.start_installed(packed).await
    }

    /// Start an unpacked module from its version directory (enable and boot share this).
    async fn start_installed(&self, manifest: StaticManifest) -> Result<(), PfError> {
        let id = manifest.id.clone();
        let has_web = self
            .version_dir(&id, &manifest.version)
            .join("web/entry.js")
            .is_file();
        let kind = manifest.kind;
        let mut slot = Slot::new(manifest, has_web);
        if kind != PackKind::Service {
            // View and tool packs have no process: their nav and widgets are static.
            slot.runtime = Some(RuntimeManifest {
                id: id.clone(),
                version: slot.manifest.version.clone(),
                nav: slot.manifest.nav.clone(),
                widgets: slot.manifest.widgets.clone(),
                settings: vec![],
                connection_kinds: vec![],
                job_kinds: vec![],
            });
            slot.state = ModuleState::Running;
            w(&self.inner.slots).insert(id, slot);
            return Ok(());
        }
        w(&self.inner.slots).insert(id.clone(), slot);
        self.spawn_process(&id).await
    }

    fn child_env(&self, slot: &Slot, socket: &Path) -> Vec<(String, String)> {
        let id = &slot.manifest.id;
        let mut env = vec![
            (wire::env::SOCKET.into(), socket.display().to_string()),
            (wire::env::MODULE_ID.into(), id.clone()),
            (
                wire::env::MODULE_DATA.into(),
                self.dir(id).join("data").display().to_string(),
            ),
            (wire::env::MODULE_TOKEN.into(), slot.module_token.clone()),
            (wire::env::CONTROL_TOKEN.into(), slot.control_token.clone()),
            (wire::env::MODULE_KEY.into(), self.inner.key.module_key(id)),
            (wire::env::LOG.into(), self.inner.cfg.log.clone()),
        ];
        if let Some(ep) = r(&self.inner.host_api).clone() {
            env.push((wire::env::HOST_SOCKET.into(), ep.to_string()));
        }
        if self.inner.cfg.env == "staging" {
            env.push((wire::env::SIDE_EFFECTS.into(), "off".into()));
        }
        // Least configuration: a module receives only what its permissions name (ARCH 3.5).
        let has = |p: Permission| slot.manifest.permissions.contains(&p);
        let cfg = &self.inner.cfg;
        if has(Permission::DockerSocket) {
            env.push(("PF_DOCKER_HOST".into(), cfg.docker_host.clone()));
        }
        if has(Permission::HostProc) {
            env.push(("PF_HOST_PROC".into(), cfg.host_proc.clone()));
            env.push(("PF_HOST_SYS".into(), cfg.host_sys.clone()));
        }
        if has(Permission::HostFsRead)
            && let Some(root) = &cfg.host_root
        {
            env.push(("PF_HOST_ROOT".into(), root.clone()));
        }
        // Windows processes need these to load system libraries (sockets in particular).
        #[cfg(windows)]
        for k in ["SystemRoot", "windir", "TEMP", "TMP"] {
            if let Ok(v) = std::env::var(k) {
                env.push((k.into(), v));
            }
        }
        env
    }

    /// Spawn the module binary, capture its logs, wait until it answers its manifest, and
    /// hand the child to a supervisor task.
    async fn spawn_process(&self, id: &str) -> Result<(), PfError> {
        let socket = self.dir(id).join("module.sock");
        let (env, bin, vdir, logs) = {
            let mut slots = w(&self.inner.slots);
            let slot = slots
                .get_mut(id)
                .ok_or_else(|| pf_err!(HOST_MOD_NOT_INSTALLED, "{id}"))?;
            slot.control_token = rand_hex(32);
            slot.module_token = rand_hex(32);
            slot.state = ModuleState::Starting;
            slot.endpoint = None;
            let vdir = self.version_dir(id, &slot.manifest.version);
            let bin = vdir.join("bin").join(pf_pack::binary_name(id));
            (self.child_env(slot, &socket), bin, vdir, slot.logs.clone())
        };
        let _ = std::fs::remove_file(&socket);
        let mut child = Command::new(&bin)
            .env_clear()
            .envs(env)
            .current_dir(&vdir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| pf_err!(HOST_MOD_SPAWN, "spawn {}", bin.display(); source = e))?;
        capture(id, child.stdout.take(), logs.clone());
        capture(id, child.stderr.take(), logs.clone());

        let control = self.slot(id).map(|s| s.control_token).unwrap_or_default();
        let started = tokio::time::Instant::now();
        let (endpoint, runtime) = loop {
            if let Ok(Some(status)) = child.try_wait() {
                let tail = self
                    .slot(id)
                    .map(|s| s.tail(20).join("\n"))
                    .unwrap_or_default();
                return Err(
                    pf_err!(HOST_MOD_EXITED, "{id} exited with {status} while starting:\n{tail}"; module = id),
                );
            }
            if let Some(ep) = pf_ipc::resolve_at(&socket)
                && let Ok(rt) = pf_ipc::call_json::<(), RuntimeManifest>(
                    &ep,
                    "GET",
                    "/_hb/manifest",
                    &[(wire::headers::CONTROL_TOKEN, &control)],
                    None,
                )
                .await
            {
                break (ep, rt);
            }
            if started.elapsed() > READY_TIMEOUT {
                let _ = child.kill().await;
                return Err(
                    pf_err!(HOST_MOD_READY, "{id} did not answer /_hb/manifest within 10 s"; module = id),
                );
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let generation = {
            let mut slots = w(&self.inner.slots);
            let Some(slot) = slots.get_mut(id) else {
                return Err(pf_err!(
                    HOST_MOD_NOT_INSTALLED,
                    "{id} was removed while starting"
                ));
            };
            slot.endpoint = Some(endpoint.clone());
            slot.runtime = Some(runtime);
            slot.state = ModuleState::Running;
            slot.last_error = None;
            slot.generation += 1;
            slot.generation
        };
        let (stop_tx, stop_rx) = oneshot::channel();
        m(&self.inner.stops).insert(id.to_owned(), stop_tx);
        tokio::spawn(self.clone().supervise(
            id.to_owned(),
            generation,
            child,
            stop_rx,
            endpoint,
            control,
        ));
        tracing::info!(module = id, "module running");
        Ok(())
    }

    async fn supervise(
        self,
        id: String,
        generation: u64,
        mut child: Child,
        stop_rx: oneshot::Receiver<StopReply>,
        ep: Endpoint,
        control: String,
    ) {
        tokio::select! {
            status = child.wait() => {
                let still_ours = self.slot(&id).is_some_and(|s| s.generation == generation);
                if still_ours {
                    let why = status.map(|s| s.to_string()).unwrap_or_else(|e| e.to_string());
                    tracing::warn!(module = %id, %why, "module exited unexpectedly");
                    self.handle_crash(&id, &why);
                }
            }
            reply = stop_rx => {
                let _ = pf_ipc::call_raw::<()>(&ep, "POST", "/_hb/shutdown", &[(wire::headers::CONTROL_TOKEN, &control)], None).await;
                if tokio::time::timeout(STOP_GRACE, child.wait()).await.is_err() {
                    tracing::warn!(module = %id, "module ignored shutdown; killing");
                    let _ = child.kill().await;
                }
                if let Ok(reply) = reply {
                    let _ = reply.send(());
                }
            }
        }
    }

    /// Record a crash; restart with backoff, or mark failed after five in ten minutes.
    fn handle_crash(&self, id: &str, why: &str) {
        let now = self.inner.clock.now_ms();
        let (count, failed, version, tail) = {
            let mut slots = w(&self.inner.slots);
            let Some(s) = slots.get_mut(id) else { return };
            s.crashes.retain(|t| now - t < CRASH_WINDOW_MS);
            s.crashes.push(now);
            s.endpoint = None;
            let failed = s.crashes.len() >= MAX_CRASHES;
            let tail = s.tail(50).join("\n");
            s.state = if failed {
                ModuleState::Failed
            } else {
                ModuleState::Crashed
            };
            s.last_error = Some(if failed {
                format!("{why}\n{tail}")
            } else {
                why.to_owned()
            });
            (s.crashes.len(), failed, s.manifest.version.clone(), tail)
        };
        m(&self.inner.stops).remove(id);
        self.manifest_changed();
        let mgr = self.clone();
        let id = id.to_owned();
        let why = why.to_owned();
        tokio::spawn(async move {
            if failed {
                mgr.persist(
                    &id,
                    &version,
                    ModuleState::Failed,
                    Some(&format!("{why}\n{tail}")),
                )
                .await;
                mgr.progress(&id, ModuleState::Failed, Some(why));
                return;
            }
            mgr.persist(&id, &version, ModuleState::Crashed, Some(&why))
                .await;
            tokio::time::sleep(restart_delay(count)).await;
            if mgr
                .slot(&id)
                .is_some_and(|s| s.state == ModuleState::Crashed)
            {
                match mgr.spawn_process(&id).await {
                    Ok(()) => {
                        mgr.persist(&id, &version, ModuleState::Running, None).await;
                        mgr.manifest_changed();
                    }
                    Err(e) => {
                        e.log();
                        mgr.handle_crash(&id, e.def.title);
                    }
                }
            }
        });
    }

    async fn stop_process(&self, id: &str) {
        let tx = m(&self.inner.stops).remove(id);
        if let Some(s) = w(&self.inner.slots).get_mut(id) {
            s.state = ModuleState::Stopping;
            s.generation += 1; // the supervisor must not treat this exit as a crash
        }
        if let Some(tx) = tx {
            let (done_tx, done_rx) = oneshot::channel();
            if tx.send(done_tx).is_ok() {
                let _ = tokio::time::timeout(STOP_GRACE + Duration::from_secs(2), done_rx).await;
            }
        }
    }

    // ---------- disable ----------

    pub async fn disable(
        &self,
        id: &str,
        purge: bool,
        cascade: bool,
    ) -> Result<Vec<String>, PfError> {
        let _op = self.inner.ops.lock().await;
        self.disable_locked(id, purge, cascade).await
    }

    /// Returns every module that was disabled (dependents first, then `id`).
    async fn disable_locked(
        &self,
        id: &str,
        purge: bool,
        cascade: bool,
    ) -> Result<Vec<String>, PfError> {
        let dependents: Vec<String> = self
            .slots()
            .into_iter()
            .filter(|s| s.manifest.depends_on.iter().any(|d| d == id))
            .map(|s| s.manifest.id)
            .collect();
        if !dependents.is_empty() && !cascade {
            return Err(
                pf_err!(HOST_MOD_DEPENDENTS, "{id} is needed by {}", dependents.join(", "); dependents = dependents.join(",")),
            );
        }
        let mut done = Vec::new();
        for d in dependents {
            done.extend(Box::pin(self.disable_locked(&d, false, true)).await?);
        }
        let had_slot = self.slot(id).is_some();
        if !had_slot && !self.dir(id).exists() {
            return Err(pf_err!(HOST_MOD_NOT_INSTALLED, "{id}"));
        }
        if had_slot {
            self.progress(id, ModuleState::Stopping, None);
            self.stop_process(id).await;
            w(&self.inner.slots).remove(id);
        }
        let fsx = |e: std::io::Error| pf_err!(HOST_MOD_FS, "remove {id}"; source = e);
        let versions = self.dir(id).join("versions");
        if versions.exists() {
            tokio::fs::remove_dir_all(&versions).await.map_err(fsx)?;
        }
        let _ = tokio::fs::remove_file(self.dir(id).join("module.sock")).await;
        self.inner.hub.forget_module(id);
        if purge {
            if self.dir(id).exists() {
                tokio::fs::remove_dir_all(self.dir(id)).await.map_err(fsx)?;
            }
            sqlx::query("DELETE FROM pf_installed WHERE id = ?")
                .bind(id)
                .execute(&self.inner.db.write)
                .await
                .map_err(q("delete installed"))?;
        } else {
            sqlx::query("UPDATE pf_installed SET state = 'available', data_kept = 1 WHERE id = ?")
                .bind(id)
                .execute(&self.inner.db.write)
                .await
                .map_err(q("mark available"))?;
        }
        self.progress(id, ModuleState::Available, None);
        self.manifest_changed();
        tracing::info!(module = id, purge, "module disabled");
        done.push(id.to_owned());
        Ok(done)
    }

    pub async fn restart(&self, id: &str) -> Result<(), PfError> {
        let _op = self.inner.ops.lock().await;
        let slot = self
            .slot(id)
            .ok_or_else(|| pf_err!(HOST_MOD_NOT_INSTALLED, "{id}"))?;
        if slot.manifest.kind != PackKind::Service {
            return Ok(());
        }
        self.stop_process(id).await;
        if let Some(s) = w(&self.inner.slots).get_mut(id) {
            s.crashes.clear();
        }
        let res = self.spawn_process(id).await;
        let state = if res.is_ok() {
            ModuleState::Running
        } else {
            ModuleState::Failed
        };
        self.persist(
            id,
            &slot.manifest.version,
            state,
            res.as_ref().err().map(|e| e.def.title),
        )
        .await;
        self.manifest_changed();
        res
    }

    // ---------- boot and shutdown ----------

    /// Start every installed module again from disk (ARCH 4.4). Failures are recorded and
    /// do not stop the others. Dependencies start before their dependents.
    pub async fn boot(&self) {
        let rows: Vec<(String, String, String)> =
            match sqlx::query_as("SELECT id, version, state FROM pf_installed")
                .fetch_all(&self.inner.db.read)
                .await
            {
                Ok(r) => r,
                Err(e) => return q("list installed")(e).log(),
            };
        let mut pending: Vec<StaticManifest> = Vec::new();
        for (id, version, state) in rows {
            let wanted = matches!(
                ModuleState::parse(&state),
                Some(
                    ModuleState::Running
                        | ModuleState::Degraded
                        | ModuleState::Crashed
                        | ModuleState::Starting
                )
            );
            if !wanted {
                continue;
            }
            if self.inner.cfg.disable_modules.contains(&id) {
                tracing::warn!(module = %id, "not started: listed in PF_DISABLE_MODULES");
                continue;
            }
            let path = self.version_dir(&id, &version).join("module.json");
            match std::fs::read_to_string(&path)
                .map_err(|e| pf_err!(HOST_MOD_INSTALLED_MANIFEST, "{}", path.display(); source = e))
                .and_then(|t| pf_pack::parse_manifest(&t))
            {
                Ok(mf) => pending.push(mf),
                Err(e) => e.log(),
            }
        }
        // Simple dependency ordering: repeatedly start what has its dependencies satisfied.
        while !pending.is_empty() {
            let ready: Vec<StaticManifest> = pending
                .iter()
                .filter(|mf| {
                    mf.depends_on.iter().all(|d| {
                        self.slot(d).is_some_and(|s| s.is_serving())
                            || !pending.iter().any(|p| &p.id == d)
                    })
                })
                .cloned()
                .collect();
            if ready.is_empty() {
                tracing::warn!(modules = ?pending.iter().map(|p| &p.id).collect::<Vec<_>>(), "dependency cycle; not started");
                break;
            }
            pending.retain(|p| !ready.iter().any(|r| r.id == p.id));
            let starts = ready.into_iter().map(|mf| {
                let mgr = self.clone();
                async move {
                    let (id, version) = (mf.id.clone(), mf.version.clone());
                    match mgr.start_installed(mf).await {
                        Ok(()) => mgr.persist(&id, &version, ModuleState::Running, None).await,
                        Err(e) => {
                            e.log();
                            if let Some(s) = w(&mgr.inner.slots).get_mut(&id) {
                                s.state = ModuleState::Failed;
                                s.last_error = Some(format!("{}: {}", e.code(), e.detail));
                            }
                            mgr.persist(&id, &version, ModuleState::Failed, Some(e.def.title))
                                .await;
                        }
                    }
                }
            });
            futures::future::join_all(starts).await;
        }
        self.manifest_changed();
    }

    /// Stop every module in parallel (host shutdown).
    pub async fn shutdown_all(&self) {
        let ids: Vec<String> = self.slots().into_iter().map(|s| s.manifest.id).collect();
        futures::future::join_all(ids.iter().map(|id| self.stop_process(id))).await;
    }
}

/// Keep the last 2,000 lines per module in memory and mirror them into the host log.
fn capture<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    id: &str,
    stream: Option<R>,
    logs: Arc<Mutex<VecDeque<String>>>,
) {
    let Some(stream) = stream else { return };
    let id = id.to_owned();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tracing::debug!(module = %id, "{line}");
            let mut l = m(&logs);
            if l.len() >= LOG_LINES {
                l.pop_front();
            }
            l.push_back(line);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_delays_follow_the_plan() {
        assert_eq!(restart_delay(1), Duration::from_secs(1));
        assert_eq!(restart_delay(2), Duration::from_secs(5));
        assert_eq!(restart_delay(4), Duration::from_secs(30));
    }

    #[test]
    fn file_sources_parse_on_every_platform() {
        assert_eq!(
            file_source_dir("file:///opt/packs"),
            Some(PathBuf::from("/opt/packs"))
        );
        assert_eq!(
            file_source_dir("file:///C:/packs"),
            Some(PathBuf::from("C:/packs"))
        );
        assert_eq!(
            file_source_dir("file://C:\\packs"),
            Some(PathBuf::from("C:\\packs"))
        );
        assert_eq!(file_source_dir("https://x"), None);
    }
}

#[cfg(test)]
pub mod tests_support {
    use super::*;

    pub fn slot(manifest: StaticManifest, state: ModuleState) -> Slot {
        let mut s = Slot::new(manifest, false);
        s.state = state;
        s
    }
}
