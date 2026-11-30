# 01. Architecture

Read `README.md` first. This file specifies the backbone. Two prototypes were compiled and
tested: `reference/host_proto/` (install, run, proxy and uninstall a module as a separate
process) and `reference/sdk_proto/` (the in-process pieces of the SDK). Blocks marked
**to build** are specifications.

## 1. Process model

The platform is one small **host** process plus one process per enabled module.

```
browser ── HTTP/SSE ──> platform (host)
                          │  auth, sessions, static shell, module manager, event hub,
                          │  notifications, audit, reverse proxy
                          ├── unix socket ──> pf-mod-system    (own process, own SQLite file)
                          ├── unix socket ──> pf-mod-docker
                          └── unix socket ──> pf-mod-plex
```

The rule that shapes everything (decision D3): **a module that is not enabled is not
installed.** Before a module is enabled, its binary, its web assets and its process do not
exist on the machine. Enabling a module downloads its pack, verifies it, unpacks it and starts
it. Disabling a module stops it and deletes its code. Its data is kept unless the user also
chooses "Delete data".

Both halves of this were built and tested in `reference/host_proto/`
(`tests/lifecycle.rs::enable_installs_and_disable_removes`): nothing on disk before enable;
after enable the module is installed, running, proxied and in the nav; after disable the
process and code are gone, data remains, routes return 404; a pack with a wrong checksum is
refused.

Consequences, accepted:

| Consequence                                                   | Why it is acceptable                                                                     |
| ------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Each module is a separate binary of roughly 8 to 15 MB        | Only enabled modules cost disk and memory. The base image holds none of them.            |
| Each running module uses its own memory (budget 30 MB idle)   | A crash or leak in one module cannot take down the host or another module.               |
| A request to a module crosses a Unix socket (well under 1 ms) | Handlers serve in-memory snapshots, so the hop does not matter.                          |
| Host and modules can be different versions                    | A versioned host API (`host_api` in the manifest) with a compatibility check at install. |
| Module packs are code that the host downloads and runs        | Packs are checksummed and signed. Unsigned packs are refused unless explicitly allowed.  |

## 2. Repository layout

```
platform/
  Cargo.toml                 workspace, shared dependency versions, lints
  pnpm-workspace.yaml        web workspace: web/shell, web/packages/*, modules/*/web
  justfile                   every developer and CI command
  crates/
    pf-host/                 the host binary `platform`
    pf-sdk/                  the module SDK: contract, service handles, runtime (`pf_sdk::run`)
    pf-http/                 outbound HTTP client with timeouts, retry, circuit breaker
    pf-procfs/               pure parsers for /proc and /sys text (no IO)
    pf-pack/                 pack format, catalog, checksum and signature (used by host and xtask)
    pf-testkit/              test helpers: temp database, ModuleCtx builder, fixtures, wiremock
    pf-dev/                  dev harness: host plus chosen modules from the workspace, seed data
  modules/
    <id>/
      Cargo.toml             package pf-mod-<id>, one binary
      module.json            static manifest (section 3.4)
      src/                   Rust code (03-MODULES.md, "Crate layout")
      web/                   the module's front-end package (02-FRONTEND.md section 2)
  web/
    shell/                   the SvelteKit shell, embedded in the host binary
    packages/ui/             @platform/ui component library (compiled into shell and each module)
    packages/sdk/            @platform/web-sdk: typed access to the host object, mount helpers
  fixtures/                  recorded upstream responses, shared by Rust tests and web mocks
  xtask/                     boundaries check, new-module scaffold, type generation, pack, sign
  deploy/                    Dockerfile, compose file, Unraid template
  docs/platform/             this plan
```

Dependency rules, enforced by `cargo xtask boundaries` (reads `cargo metadata`):

> **As built** (`docs/DECISIONS.md` L1, L2): the wire types, error macros and `Clock` are the
> crate `pf-core` (no runtime), and the host/module transport is the crate `pf-ipc`. `pf-sdk`
> depends on both and re-exports them. `pf-host` depends on `pf-core`, `pf-ipc`, `pf-pack`
> and `pf-http`, never on `pf-sdk`.

| Crate                                              | May depend on                                                             |
| -------------------------------------------------- | ------------------------------------------------------------------------- |
| `pf-sdk`                                           | external crates only                                                      |
| `pf-http`                                          | external crates only                                                      |
| `pf-procfs`                                        | `serde` only (pure functions over `&str`)                                 |
| `pf-pack`                                          | external crates only                                                      |
| `pf-media-safety`, `pf-mediainfo`, `pf-arr-client` | external crates only (pure or self-contained libraries shared by modules) |
| `pf-testkit`                                       | `pf-sdk`                                                                  |
| `modules/*`                                        | `pf-sdk`, `pf-http`, pure helper crates; dev: `pf-testkit`                |
| `pf-host`                                          | `pf-pack`, `pf-http`. **Never a module, never `pf-sdk`'s runtime half**   |
| `pf-dev`                                           | `pf-host`, `pf-pack`                                                      |

The host has no compile-time knowledge of any module. That is what guarantees a disabled
module contributes nothing. The wire types the host and SDK share (manifest, host API
payloads) live in `pf-sdk::wire`, a module with no runtime dependencies, which `pf-host`
may import.

## 3. The module contract

### 3.1 What a module author writes

```rust
// modules/demo/src/main.rs: the whole entry point
fn main() -> anyhow::Result<()> {
    pf_sdk::run(DemoModule::new())
}
```

```rust
// to build, in pf-sdk
#[async_trait]
pub trait Module: Send + Sync + 'static {
    fn manifest(&self) -> &'static ModuleManifest;
    fn migrations(&self) -> &'static [Migration] { &[] }
    fn nav(&self) -> Vec<NavEntry> { Vec::new() }
    fn widgets(&self) -> Vec<WidgetSpec> { Vec::new() }
    fn settings(&self) -> Vec<SettingSpec> { Vec::new() }
    fn connection_kinds(&self) -> Vec<ConnectionKind> { Vec::new() }
    fn job_kinds(&self) -> Vec<JobKind> { Vec::new() }
    /// Served at the module socket root; public as /api/m/<id>/...
    fn routes(&self, _ctx: &ModuleCtx) -> Router { Router::new() }
    /// Spawn collectors here. Every task must stop when ctx.cancel fires.
    async fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<()> { Ok(()) }
    async fn test_connection(&self, _ctx: &ModuleCtx, _conn: &Connection) -> Result<ConnectionInfo, ApiError> {
        Err(ApiError::not_supported())
    }
    async fn run_job(&self, _ctx: &ModuleCtx, _job: JobHandle) -> anyhow::Result<serde_json::Value> {
        anyhow::bail!("module has no jobs")
    }
}

#[derive(Clone)]
pub struct ModuleCtx {
    pub module_id: &'static str,
    pub db: Db,                      // this module's own SQLite file: { read, write } pools
    pub bus: EventBus,               // publishes to the host hub; subscribes through it
    pub cancel: CancellationToken,   // fires on shutdown
    pub settings: Settings,          // typed get/set, stored in the module database
    pub secrets: Secrets,            // encrypted with the per-module key the host passes in
    pub connections: Connections,    // this module's upstream instances
    pub metrics: Metrics,            // time series writer, rollup and reader
    pub jobs: Jobs,                  // durable queue in the module database
    pub health: Health,              // report ok / degraded / down; pushed to the host
    pub notify: Notifier,            // host notifications
    pub audit: Audit,                // host audit log
    pub http: pf_http::Client,       // outbound client factory
    pub paths: Paths,                // module data dir, cache dir, host mounts
    pub clock: Clock,                // now(); tests inject a fake
}
```

`reference/sdk_proto/` holds compiled and tested code for the in-process parts the SDK needs:
the `Module` trait core, per-module migrations (`run_migrations`), the two-pool SQLite setup
(`open_db`), `EventBus`, the SSE handler, and the cancel-token pattern for background tasks.
Its `Registry` (in-process toggling) is **not** used; `reference/host_proto/` replaces it.

### 3.2 What `pf_sdk::run` does

> **As built** (L8, L9): modules implement `fn manifest_json(&self) -> &'static str {
pf_sdk::module_json!() }` instead of `manifest()`, `start` returns `Result<(), PfError>`,
> and `main` is `fn main() -> ExitCode { pf_sdk::run(M::default()) }`. A module crate is a lib
> plus a bin. Every host-to-module request also carries `X-PF-Control` (L3).

1. Reads the environment the host set: `PF_SOCKET`, `PF_HOST_SOCKET`, `PF_MODULE_TOKEN`,
   `PF_MODULE_DATA`, `PF_MODULE_KEY`, `PF_LOG`, plus the host mount variables (section 11).
2. Opens `$PF_MODULE_DATA/module.db` (section 5), runs SDK migrations then the module's own.
3. Builds `ModuleCtx`. Connects to the host socket.
4. Builds the router: the module's `routes()` at `/`, and the SDK's reserved control routes
   under `/_hb/` (section 3.3). Binds the Unix socket with mode 0600.
5. Calls `start`. Starts SDK schedulers: metrics flush and rollup, job runner, retention.
6. Serves until SIGTERM or `POST /_hb/shutdown`, then cancels the token, waits up to 10s for
   tasks, closes pools, exits 0.

Logs go to stdout as JSON lines. The host captures them, prefixes the module id, and keeps the
last 2,000 lines per module in memory for the Settings, Modules, Logs view.

### 3.3 Reserved control routes (served by the SDK, callable by the host only)

The host's proxy refuses any public path that starts with `_hb` (verified in the prototype).

| Route                                                  | Purpose                                                          |
| ------------------------------------------------------ | ---------------------------------------------------------------- |
| `GET /_hb/manifest`                                    | Runtime manifest: nav, widgets, settings, connection kinds, jobs |
| `GET /_hb/health`                                      | Components and status (also pushed to the host on change)        |
| `GET/PUT /_hb/settings[/{key}]`                        | Generic settings form backend                                    |
| `GET/POST/PUT/DELETE /_hb/connections`                 | Connection CRUD, `POST .../test`                                 |
| `GET /_hb/metrics/query`                               | Time series query for this module's series                       |
| `GET /_hb/jobs`, `POST /_hb/jobs/{id}/{cancel\|retry}` | Job list and control                                             |
| `POST /_hb/shutdown`                                   | Graceful stop                                                    |

The host exposes these under stable public routes so the shell does not care which process
answers (section 7): `/api/settings/{module}` to `/_hb/settings`, `/api/connections?module=`
to `/_hb/connections`, `/api/metrics/query?series=<module>.<key>` to that module,
`/api/jobs` as a fan-out over running modules.

Every proxied request carries `X-PF-User`, `X-PF-User-Id` and `X-PF-Role`, set by the host
after it authenticates the caller. Client-supplied copies of these headers are stripped. The
SDK turns them into the `CurrentUser` and `RequireAdmin` extractors. A module trusts them
because only the host can reach its socket.

### 3.4 Host API (served by the host on `PF_HOST_SOCKET`, called by the SDK)

Authenticated with `X-PF-Module-Token` (random per start). Versioned as `host_api` (semver).

| Route                       | Purpose                                                           |
| --------------------------- | ----------------------------------------------------------------- |
| `POST /v1/publish`          | Publish `{topic, data}` to the hub. Topic must start with `<id>.` |
| `GET /v1/subscribe?topics=` | SSE of hub events (lets `links` listen to `docker.containers`)    |
| `POST /v1/health`           | Push a health change                                              |
| `POST /v1/notify`           | Create a notification                                             |
| `POST /v1/audit`            | Append an audit row                                               |
| `GET /v1/listeners?prefix=` | How many browser clients want a topic (drives active polling)     |

| `GET /v1/cap/<capability>/<provider>/...`, `GET /v1/cap/demand` | Capability calls and demand (section 18) |

`EventBus::publish_if_changed` batches publishes (one request per 100 ms at most).

> **As built** (L5, L6): `POST /v1/publish` takes one event or an array. `GET /v1/widgets`
> returns the widgets of every running module (used by the dashboard).

### 3.5 Static manifest and pack format

`modules/<id>/module.json` is shipped inside the pack and repeated in the catalog:

```json
{
	"id": "plex",
	"name": "Plex",
	"version": "0.1.0",
	"description": "Playback analytics from Plex Media Server.",
	"host_api": "^1.0",
	"web_api": "^1.0",
	"depends_on": [],
	"space_hints": ["media"],
	"icon": "play",
	"license": "GPL-3.0-or-later", // SPDX id of the pack, shown on the Modules page
	"permissions": ["network"],
	"provides_tools": []
}
```

`permissions` is shown to the user before install: `network`, `docker_socket`, `host_proc`,
`host_fs_read`, `media_write`, `spawn_process`, `public_http`, `share_store`. The host passes only the matching environment
variables and mounts' paths to the module (a module without `docker_socket` never receives
`PF_DOCKER_HOST`). This is informed consent and least configuration, not a sandbox.

A pack is `pf-mod-<id>-<version>-<target>.tar.gz`:

```
module.json
bin/pf-mod-<id>            the module binary (absent in `view` and `tool` packs, section 18)
bin/...                    optional bundled tools (the convert pack carries ffmpeg and ffprobe)
web/entry.js               front-end entry (02-FRONTEND.md section 2)
web/assets/*               hashed chunks and style.css
```

The catalog is `index.json`:

```json
{
	"generated_at": 1764288000000,
	"modules": [
		{
			"id": "plex",
			"name": "Plex",
			"version": "0.1.0",
			"description": "...",
			"host_api": "^1.0",
			"web_api": "^1.0",
			"permissions": ["network"],
			"icon": "play",
			"targets": {
				"x86_64-unknown-linux-musl": {
					"url": "plex-0.1.0-x86_64.tar.gz",
					"sha256": "...",
					"size": 9123456
				}
			}
		}
	]
}
```

`index.json.sig` is an Ed25519 signature of `index.json` (`ed25519-dalek`). The public key is
compiled into the host. Because the index carries each pack's SHA-256, one signature covers
every pack. `PF_MODULE_SOURCE` is the base URL or a `file://` directory. `PF_ALLOW_UNSIGNED=1`
skips the signature check and is meant for local development only; the UI shows a permanent
warning banner while it is set.

Build the module binaries for `x86_64-unknown-linux-musl` (static), so a pack runs in the
base image regardless of its libc. Add `aarch64` later by adding a target entry.

> **As built** (L4): catalog target keys are `<arch>-<os>` (`x86_64-linux`), and pack files
> are `pf-mod-<id>-<version>-<arch>-<os>.tar.gz`. On non-Unix development machines modules
> serve on loopback TCP with the address written at the socket path (L3).

### 3.6 Declarative types (to build)

All derive `Serialize`, `Deserialize`, `Clone`, `ts_rs::TS` and live in `pf-sdk::wire`.

```rust
pub struct NavEntry {
    pub space: String,         // "home" | "server" | "media" | "tools" | a new one
    pub section: String,       // unique within the space
    pub label: String,
    pub icon: String,          // lucide icon name, must exist in the shell icon registry
    pub path: String,          // absolute SPA path, e.g. "/server/docker"
    pub order: i32,            // within the space; lower first
    pub views: Vec<NavView>,   // level 3 sub-tabs; empty means none
    pub routes: Vec<RouteSpec>,        // every SPA path this module renders, with its page name
    pub badge_topic: Option<String>,   // topic whose payload has { count, tone }
    pub min_role: Role,        // Viewer or Admin
}
pub struct NavView {
    pub id: String, pub label: String, pub path: String,
    pub standard: Option<StandardView>,   // Library | Activity | Wanted | Settings (FE 4.4)
}
pub enum StandardView { Library, Activity, Wanted, Settings }
pub struct RouteSpec { pub pattern: String /* "/server/docker/:name" */, pub page: String /* key in the web entry */ }

pub struct WidgetSpec {
    pub id: String,            // "<module>.<name>", e.g. "system.cpu"
    pub title: String,
    pub sizes: Vec<WidgetSize>,        // S (3x2), M (6x2), L (6x4), XL (12x4) on a 12 column grid
    pub default_size: WidgetSize,
    pub topic: Option<String>,
    pub link: Option<String>,
}

pub struct SettingSpec {               // rendered by the shell's module Settings view (FE 4.5)
    pub key: String, pub label: String, pub help: String,
    pub section: String,               // heading it appears under
    pub scope: SettingScope,           // Module (shared, admin only by default) | User (per user)
    pub kind: SettingKind,             // Bool | Int{min,max} | Text | Select{options} | Duration | Path
    pub default: serde_json::Value,
    pub admin_only: bool,
}

pub struct ConnectionKind {            // rendered by the generic connections form
    pub kind: String, pub label: String, pub icon: String,
    pub fields: Vec<ConnectionField>,  // base_url is implicit; these are the extra fields
    pub multiple: bool,
}
pub struct ConnectionField { pub key: String, pub label: String, pub secret: bool, pub required: bool, pub placeholder: String }

pub struct JobKind { pub kind: String, pub label: String, pub concurrency: u32, pub resumable: bool }
```

Spaces are a static table in the host (id, label, icon, order, accent). A module may name a
new space in `NavEntry.space`; the host then creates it with the module's `icon`, order 90
and the neutral accent. The default table:

| Space id | Label  | Icon               | Order | Accent |
| -------- | ------ | ------------------ | ----- | ------ |
| `home`   | Home   | `layout-dashboard` | 10    | brass  |
| `server` | Server | `server`           | 20    | teal   |
| `media`  | Media  | `clapperboard`     | 30    | coral  |
| `tools`  | Tools  | `wrench`           | 40    | violet |

## 4. Module lifecycle (the host's module manager)

### 4.1 States

```
available ──enable──> installing ──> starting ──> running <──> degraded
                          │              │           │
                          └── failed <───┴── crashed ┘ (restart with backoff)
running ──disable──> stopping ──> available          (code removed, data kept)
running ──update───> stopping ──> installing ...     (rollback to the previous version on failure)
```

Stored in the host table `pf_installed (id, version, state, enabled_at, last_error,
data_kept)`. `available` modules have no row unless their data was kept.

### 4.2 Enable

1. Fetch `index.json` and its signature (cached 15 minutes), verify.
2. Check `host_api` and `web_api` ranges against the host, check `depends_on` are running,
   check free disk space (3 times the pack size).
3. Show the permissions to the admin and require confirmation (first install only).
4. Download the pack to `$PF_DATA_DIR/modules/<id>/.incoming`, streaming, with a size cap from
   the index. Verify SHA-256.
5. Unpack into `$PF_DATA_DIR/modules/<id>/versions/<version>/`. Reject any archive entry that
   is absolute, contains `..`, or is a link. Mark `bin/*` executable.
6. Start: spawn `bin/pf-mod-<id>` with a cleared environment plus the variables in section
   3.2, working directory the version directory, stdout and stderr piped, `kill_on_drop`.
7. Ready when `GET /_hb/manifest` answers (poll every 50 ms, give up after 10s). Cache the
   manifest, register web assets at `/m/<id>/<version>/` (section 10), publish `shell.manifest`.

Progress is published on `shell.modules` (`{id, state, progress}`) for the install UI.

### 4.3 Disable

1. `POST /_hb/shutdown`, wait up to 10s, then SIGKILL.
2. Remove `versions/`, the socket and the web asset registration. Publish `shell.manifest`.
3. Keep `$PF_DATA_DIR/modules/<id>/data/` unless the admin ticked "Delete data". With data
   kept, re-enabling restores everything, including history.
4. Modules that depend on it are disabled first, after a confirmation that lists them.

### 4.4 Supervision

- A module that exits unexpectedly is restarted after 1s, 5s, 30s. After 5 crashes in 10
  minutes its state is `failed` with the last 50 log lines as `last_error`, and a notification
  is raised. It stays installed so the admin can read the logs, retry, or disable it.
- While a module is not `running`, its public routes return 503 `module_unavailable`, its nav
  entries stay visible with an error dot, and its widgets show an error tile.
- On host start: every row in `pf_installed` with state `running` is started again from its
  installed version directory. No network access is needed to boot.
- `PF_DISABLE_MODULES` (comma list) skips starting those modules, for recovery.
- Host shutdown: shut down all modules in parallel, then exit.

### 4.5 Update

The catalog version is compared with the installed one. Settings, Modules shows "Update
available". Update = stop, install the new version next to the old one, start; on a failed
start, start the old version again and report. Old version directories are removed after a
successful start. Module database migrations are forward only, so the SDK refuses to start
against a database from a newer module version and the host reports it clearly.

### 4.6 Host boot sequence

1. Read configuration (section 11). Create the data directory. Open the host database
   (section 5), run host migrations. Load or create the secret key.
2. Start the event hub, the host API socket, and the HTTP server with the embedded shell.
3. Start installed modules (4.4) in dependency order, in parallel where possible. A module
   that fails does not delay or stop the others.
4. Serve. `GET /healthz` is 200 as soon as step 2 is done.

## 5. Database

There is one SQLite file per process. Nothing is shared.

| Database        | Path                                       | Owner       | Holds                                                                                                                             |
| --------------- | ------------------------------------------ | ----------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Host database   | `$PF_DATA_DIR/platform.db`                 | `pf-host`   | `pf_installed`, `pf_users`, `pf_sessions`, `pf_api_tokens`, `pf_audit`, `pf_notifications`, host `pf_settings`                    |
| Module database | `$PF_DATA_DIR/modules/<id>/data/module.db` | that module | SDK tables (`pf_migrations`, `pf_settings`, `pf_secrets`, `pf_connections`, `pf_jobs`, `pf_metric_*`) and the module's own tables |

This is what makes "Delete data" exact (remove one directory) and keeps a module's history
intact across disable and enable. It also means no two processes ever write the same file.

Rules for every database:

- WAL mode, `synchronous=NORMAL`, foreign keys on, `busy_timeout=5000`. Verified in
  `reference/sdk_proto` (`open_db`).
- Two pools: `write` with exactly one connection, `read` with four read-only connections.
  All writes go through `db.write`.
- sqlx runtime queries only (`sqlx::query`, `query_as` with `FromRow`). Do not use the
  compile-time `query!` macros; they need a live database at build time.
- Table naming: SDK and host tables are `pf_*`. A module's own tables start with
  `<module id>_`.
- Times are stored as integer Unix milliseconds in UTC (`INTEGER NOT NULL`). Durations in ms.
  Sizes in bytes. Booleans as `INTEGER` 0 or 1. JSON columns end in `_json`.
- Every list endpoint is backed by an index that matches its `ORDER BY`. A test asserts this
  with `EXPLAIN QUERY PLAN` for the hot queries (helper in `pf-testkit`).

### 5.1 Table definitions

The definitions below are split across the host database and the SDK migration set as the
table above says. In a module database the `module` column is kept and always holds that
module's id, so the SQL is identical everywhere. `pf_modules` below is replaced in the host
by `pf_installed (id TEXT PRIMARY KEY, version TEXT NOT NULL, state TEXT NOT NULL, enabled_at
INTEGER NOT NULL, last_error TEXT, data_kept INTEGER NOT NULL DEFAULT 0)`.

```sql
CREATE TABLE pf_migrations (module TEXT NOT NULL, version INTEGER NOT NULL, name TEXT NOT NULL,
  applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY (module, version));

CREATE TABLE pf_modules (id TEXT PRIMARY KEY, enabled INTEGER NOT NULL, updated_at INTEGER NOT NULL);

CREATE TABLE pf_settings (module TEXT NOT NULL, key TEXT NOT NULL, value_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL, PRIMARY KEY (module, key)) WITHOUT ROWID;

CREATE TABLE pf_secrets (module TEXT NOT NULL, key TEXT NOT NULL, nonce BLOB NOT NULL,
  ciphertext BLOB NOT NULL, updated_at INTEGER NOT NULL, PRIMARY KEY (module, key)) WITHOUT ROWID;

CREATE TABLE pf_connections (
  id INTEGER PRIMARY KEY, module TEXT NOT NULL, kind TEXT NOT NULL, name TEXT NOT NULL,
  base_url TEXT NOT NULL, options_json TEXT NOT NULL DEFAULT '{}', enabled INTEGER NOT NULL DEFAULT 1,
  last_ok_at INTEGER, last_error TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
  UNIQUE (module, name));
-- secret fields of a connection live in pf_secrets under key "conn:<id>:<field>"

CREATE TABLE pf_users (id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE COLLATE NOCASE,
  password_hash TEXT NOT NULL, role TEXT NOT NULL CHECK (role IN ('admin','viewer')),
  prefs_json TEXT NOT NULL DEFAULT '{}', created_at INTEGER NOT NULL);

CREATE TABLE pf_sessions (id_hash BLOB PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES pf_users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL,
  user_agent TEXT, ip TEXT) WITHOUT ROWID;

CREATE TABLE pf_api_tokens (id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES pf_users(id) ON DELETE CASCADE,
  name TEXT NOT NULL, token_hash BLOB NOT NULL UNIQUE, created_at INTEGER NOT NULL, last_used_at INTEGER);

CREATE TABLE pf_audit (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, user_id INTEGER, module TEXT NOT NULL,
  action TEXT NOT NULL, target TEXT, detail_json TEXT NOT NULL DEFAULT '{}', ok INTEGER NOT NULL);
CREATE INDEX pf_audit_at ON pf_audit (at DESC);

CREATE TABLE pf_notifications (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, module TEXT NOT NULL,
  level TEXT NOT NULL CHECK (level IN ('info','success','warning','error')),
  title TEXT NOT NULL, body TEXT, link TEXT, dedupe_key TEXT, read_at INTEGER);
CREATE INDEX pf_notifications_at ON pf_notifications (at DESC);
CREATE UNIQUE INDEX pf_notifications_dedupe ON pf_notifications (module, dedupe_key) WHERE dedupe_key IS NOT NULL AND read_at IS NULL;

CREATE TABLE pf_jobs (id INTEGER PRIMARY KEY, module TEXT NOT NULL, kind TEXT NOT NULL,
  payload_json TEXT NOT NULL, state TEXT NOT NULL CHECK (state IN ('queued','running','succeeded','failed','cancelled')),
  progress REAL NOT NULL DEFAULT 0, message TEXT, attempts INTEGER NOT NULL DEFAULT 0, max_attempts INTEGER NOT NULL DEFAULT 1,
  run_after INTEGER NOT NULL, created_at INTEGER NOT NULL, started_at INTEGER, finished_at INTEGER,
  error TEXT, result_json TEXT, created_by INTEGER);
CREATE INDEX pf_jobs_pick ON pf_jobs (module, kind, state, run_after);
CREATE INDEX pf_jobs_recent ON pf_jobs (module, created_at DESC);

CREATE TABLE pf_metric_series (id INTEGER PRIMARY KEY, module TEXT NOT NULL, key TEXT NOT NULL,
  labels_json TEXT NOT NULL DEFAULT '{}', unit TEXT NOT NULL, kind TEXT NOT NULL CHECK (kind IN ('gauge','counter')),
  UNIQUE (module, key, labels_json));
CREATE TABLE pf_metric_raw (series_id INTEGER NOT NULL, ts INTEGER NOT NULL, value REAL NOT NULL,
  PRIMARY KEY (series_id, ts)) WITHOUT ROWID;
CREATE TABLE pf_metric_1m  (series_id INTEGER NOT NULL, ts INTEGER NOT NULL, min REAL NOT NULL, max REAL NOT NULL,
  sum REAL NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (series_id, ts)) WITHOUT ROWID;
CREATE TABLE pf_metric_15m (series_id INTEGER NOT NULL, ts INTEGER NOT NULL, min REAL NOT NULL, max REAL NOT NULL,
  sum REAL NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (series_id, ts)) WITHOUT ROWID;
```

## 6. Kernel services

"Kernel" means the host plus the SDK. Where each service runs:

| Service                        | Runs in                                 | Storage         |
| ------------------------------ | --------------------------------------- | --------------- |
| Event hub, SSE to browsers     | host                                    | memory          |
| `EventBus` handle              | SDK, talks to the hub over the host API | none            |
| Poller and snapshots           | SDK (inside each module)                | memory          |
| Metrics (write, rollup, query) | SDK                                     | module database |
| Settings, secrets, connections | SDK                                     | module database |
| Jobs (queue and runner)        | SDK                                     | module database |
| Health                         | SDK reports, host aggregates            | host memory     |
| Notifications, audit           | host, called through the host API       | host database   |
| Auth, users, sessions          | host                                    | host database   |

The sections below describe behaviour. Read "the kernel" as "the SDK" for services the table
places in the SDK. Public routes are always on the host, which forwards to the module's
`/_hb/*` control routes (section 3.3).

### 6.1 Event bus and SSE

- `EventBus` is a `tokio::sync::broadcast` channel of `BusEvent { topic, rev, data }` with a
  global monotonically increasing `rev`. Verified in the prototype.
- Add `publish_if_changed(topic, &value)`: hash the serialized value, skip when identical to
  the last one for that topic. Collectors use this so idle systems send nothing.
- Add interest tracking: `bus.listeners(topic_prefix) -> usize`, updated when SSE clients
  connect and disconnect. Collectors use it to poll fast only while someone is watching.
- `GET /api/events?topics=a.b,c.*` is a Server-Sent Events stream. `event:` is the topic, `id:`
  is `rev`, data is `{topic, rev, data}`. A `*` suffix matches a prefix. The server sends a
  comment keep-alive every 15s. Topics a user's role may not see are filtered out.
- There is no replay of history. The hub keeps only the last event per topic and sends it to
  a new subscriber of that topic. After a reconnect the client refetches its active queries.
- Slow clients: when a receiver lags, send one `event: resync` and continue. The client refetches.

Topic naming: `<module>.<noun>[.<id>]`. Kernel topics: `shell.manifest`, `shell.health`,
`shell.notifications`, `jobs.<module>`.

### 6.2 Snapshots and the poller

Every collector uses one helper so behaviour is uniform:

```rust
// to build, in pf-sdk
pub struct PollSpec {
    pub name: &'static str,
    pub active: Duration,      // interval while bus.listeners(topic) > 0
    pub idle: Duration,        // interval otherwise
    pub topic: &'static str,
    pub timeout: Duration,
}
pub fn spawn_poller<T, F, Fut>(ctx: &ModuleCtx, spec: PollSpec, snapshot: Snapshot<T>, f: F)
where T: Serialize + Send + Sync + 'static, F: Fn(ModuleCtx) -> Fut + Send + Sync + 'static,
      Fut: Future<Output = anyhow::Result<T>> + Send;
```

Behaviour: run `f` under `timeout`; on success store into `Snapshot<T>` (an `Arc<ArcSwapOption<T>>`
plus `updated_at`), `publish_if_changed`, report health ok; on error keep the old snapshot,
report health degraded with the error text, back off exponentially up to 5 minutes with 20%
jitter; exit when `ctx.cancel` fires. First run happens immediately on start.

GET handlers return `snapshot.get()` wrapped as `{ "data": ..., "updated_at": ms, "stale": bool }`.
`stale` is true when the last success is older than three idle intervals. A handler never
awaits an upstream call (decision D6). The only exceptions are action endpoints and
`test_connection`.

### 6.3 Metrics

```rust
// to build
impl Metrics {
    pub fn gauge(&self, key: &str, labels: &[(&str, &str)], unit: Unit, value: f64);
    pub fn counter_total(&self, key: &str, labels: &[(&str, &str)], unit: Unit, total: f64);
    pub async fn query(&self, q: MetricQuery) -> Result<Vec<SeriesData>>;
}
```

- Writes are buffered in memory and flushed in one transaction every 10 seconds.
- `counter_total` takes the upstream's running total. The kernel stores the delta from the
  previous total. A total that goes down (restart) is treated as a reset: delta is the new total.
- Rollup job, every minute: fold `raw` rows older than 2 minutes into `1m` buckets; fold `1m`
  rows older than 30 minutes into `15m`. Retention: raw 6 hours, `1m` 14 days, `15m` 800 days.
- `GET /api/metrics/query?series=<module>.<key>&labels=k:v&from=&to=&points=240` picks the
  coarsest table that still gives at least `points` buckets, then buckets in SQL. Response:
  `{ series: [{ key, labels, unit, kind, points: [[ts, avg, min, max]] }] }`. For counters `avg`
  is the per-second rate and a `total` field carries the sum over the range.
- Units: `percent`, `bytes`, `bytes_per_sec`, `celsius`, `count`, `ms`, `watts`, `ratio`.

### 6.4 Settings, secrets, connections

- `Settings::get::<T>(key)`, `set(key, &T)`. Module scoped. `SettingSpec` drives a generic form
  at Settings, so most modules need no settings UI of their own. Changes publish
  `<module>.settings`.
- `Secrets`: XChaCha20-Poly1305. The host owns the master key, from `PF_SECRET_KEY` (base64,
  32 bytes) or `$PF_DATA_DIR/secret.key`, created on first boot with mode 0600. Each module
  receives its own key in `PF_MODULE_KEY`, derived as HKDF-SHA256(master, module id), so one
  module cannot decrypt another's secrets. `get(key) -> Option<SecretString>`,
  `set`, `delete`. `SecretString` does not implement `Display` or `Serialize` and prints
  `"***"` in `Debug`.
- `Connections`: CRUD on `pf_connections` for the calling module. Kernel endpoints:
  `GET/POST /api/connections`, `PUT/DELETE /api/connections/{id}`, `POST /api/connections/{id}/test`,
  `POST /api/connections/test` (test before saving). Secret fields are write-only: responses
  carry `{ "api_key": { "set": true } }`. A change publishes `<module>.connections`, and the
  module restarts the affected collector.
- Base URL validation: must parse, scheme http or https, no credentials in the URL. Private
  and loopback addresses are allowed (this is a LAN tool).

### 6.5 Jobs

- `Jobs::enqueue(kind, payload, opts) -> JobId`, `cancel(id)`, `get(id)`, `list(filter)`.
- The kernel runner keeps `JobKind.concurrency` workers per `(module, kind)`. It picks the
  oldest `queued` row with `run_after <= now`, marks it `running`, calls `Module::run_job`.
- `JobHandle` gives the job `payload()`, `progress(f32, message)` (throttled to 2 per second,
  published on `jobs.<module>`), and `cancelled()` (a future).
- On boot: `running` rows of resumable kinds go back to `queued`; others become `failed` with
  error `interrupted by restart`.
- Jobs of a disabled module stay queued and are not picked.
- Kernel endpoints: `GET /api/jobs?module=&state=`, `GET /api/jobs/{id}`, `POST /api/jobs/{id}/cancel`,
  `POST /api/jobs/{id}/retry`.

### 6.6 Health, notifications, audit

- `Health::report(component, Status, message)`. `GET /api/shell/health` lists every module's
  components. The worst status per module is in the manifest and drives the nav status dot.
  Status change to `down` raises a notification with `dedupe_key = "health:<component>"`.
- `Notifier::send(level, title, body, link, dedupe_key)`. Endpoints: list, mark read, mark all
  read. Topic `shell.notifications` carries `{ unread }`.
- `Audit::record(user, action, target, detail, ok)`. Endpoint `GET /api/audit` (admin).

## 7. HTTP conventions

| Area          | Rule                                                                                                                       |
| ------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Kernel routes | `/api/shell/*`, `/api/auth/*`, `/api/events`, `/api/metrics/*`, `/api/connections*`, `/api/jobs*`, `/api/settings/*`       |
| Module routes | `/api/m/<module id>/...`                                                                                                   |
| Format        | JSON, `snake_case` keys, times as Unix ms integers                                                                         |
| Success       | Snapshot endpoints: `{ data, updated_at, stale }`. Lists: `{ items, next_cursor }`. Actions: 202 with `{ job_id }` or 204. |
| Errors        | `{ "error": { "code": "snake_case", "message": "Human text", "details": {} } }` with a correct status code                 |
| Pagination    | Cursor based (`?cursor=&limit=`), `limit` default 50, max 500                                                              |
| Caching       | Snapshot GETs send a weak `ETag` from the snapshot hash and honour `If-None-Match`                                         |
| Compression   | `tower-http` compression (br, gzip) for API responses above 1 KB                                                           |
| Health probe  | `GET /healthz` returns 200 `ok` without auth, for Docker                                                                   |

`ApiError` lives in `pf-sdk`, implements `IntoResponse`, and has constructors `not_found`,
`bad_request(code, msg)`, `forbidden`, `unauthorized`, `conflict`, `upstream(msg)` (502),
`not_supported` (501), `internal` (500, logs the source, returns a generic message).

`GET /api/shell/manifest` returns, for the current user:

```json
{
	"app": { "name": "the platform", "version": "0.1.0" },
	"user": { "id": 1, "username": "owner", "role": "admin", "prefs": {} },
	"spaces": [
		{ "id": "server", "label": "Server", "icon": "server", "order": 20, "accent": "teal" }
	],
	"nav": [
		{
			"space": "server",
			"section": "docker",
			"label": "Docker",
			"icon": "container",
			"path": "/server/docker",
			"order": 30,
			"views": [],
			"badge_topic": "docker.badge",
			"min_role": "viewer"
		}
	],
	"modules": [
		{
			"id": "docker",
			"name": "Docker",
			"version": "0.1.0",
			"state": "running",
			"web_base": "/m/docker/0.1.0/",
			"health": "ok",
			"description": "..."
		}
	],
	"widgets": [
		{
			"id": "system.cpu",
			"title": "CPU",
			"sizes": ["S", "M"],
			"default_size": "S",
			"topic": "system.stats",
			"link": "/server"
		}
	],
	"connection_kinds": [],
	"settings": []
}
```

Only installed, running modules contribute `nav`, `widgets`, `connection_kinds` and
`settings`. Only spaces that have at least one visible nav entry are returned. The catalog of
modules that are available but not installed is a separate admin call, `GET /api/shell/catalog`.

## 8. Authentication and authorization

- First run: when `pf_users` is empty, every route except `/api/auth/setup` and static assets
  redirects to the setup page, which creates the admin.
- Passwords: Argon2id (`argon2` crate defaults). Login is rate limited: 5 failures per 15
  minutes per username and per IP.
- Session: 32 random bytes, sent as cookie `pf_session` (`HttpOnly`, `SameSite=Lax`, `Secure`
  when the request is HTTPS, 30 day sliding expiry). The database stores the SHA-256 of it.
- API tokens: `Authorization: Bearer pf_<43 chars>`, SHA-256 stored. For scripts and widgets.
- CSRF: every non-GET request authenticated by cookie must carry the header `X-PF-Request: 1`
  and, when an `Origin` header is present, it must match the request host. The web client adds
  the header in one place.
- Roles: `admin` and `viewer`. An axum extractor `RequireAdmin` guards mutating routes.
  `CurrentUser` is available to every handler.
- Optional reverse-proxy auth: when `PF_TRUSTED_PROXY_HEADER` is set and the peer address is
  in `PF_TRUSTED_PROXIES`, the named header's value is the username. Off by default.
- Security headers on every response: a strict CSP (`default-src 'self'; img-src 'self' data:
blob: https:; style-src 'self' 'unsafe-inline'; frame-src *` only on the links iframe route),
  `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin`, `X-Frame-Options: DENY`.

## 9. Outbound HTTP (`pf-http`)

- One `reqwest` client builder: rustls, connect timeout 5s, request timeout 20s, gzip, a
  `the platform/<version>` user agent, no redirects to a different host.
- `Client::for_connection(&Connection)` gives a per-connection handle with base URL joining,
  default headers, and a circuit breaker: after 5 consecutive failures it opens for 30s and
  calls fail immediately with `ApiError::upstream`.
- GET requests retry twice on connect errors and 502/503/504 with 250ms and 1s backoff.
  Non-GET requests never retry.
- Option per connection: `accept_invalid_certs` (many LAN services use self-signed certs).
  Off by default, shown as a checkbox with a warning.
- Every adapter takes the base URL from the connection, so tests point it at `wiremock`.

## 10. Static assets and the SPA

- `web/shell/build/` is embedded in the host with `rust-embed` in release builds and read
  from disk in debug.
- `/_app/immutable/*` is served with `Cache-Control: public, max-age=31536000, immutable`.
  Everything else `no-cache`. Pre-compressed `.br` and `.gz` siblings are served when accepted.
- Module assets are served from disk at `/m/<id>/<version>/*`, from the installed pack's
  `web/` directory, immutable (the version is in the path). The route exists only while the
  module is installed. Path traversal is rejected.
- Any GET that is not `/api/*`, `/m/*`, `/healthz` or an existing file returns `index.html`.
- In development the Vite server on 5173 proxies `/api` and `/m` to the host on 8484.

## 11. Configuration

Environment only. No config file.

| Variable                  | Default                       | Meaning                                                                   |
| ------------------------- | ----------------------------- | ------------------------------------------------------------------------- |
| `PF_BIND`                 | `0.0.0.0:8484`                | Listen address                                                            |
| `PF_DATA_DIR`             | `/config`                     | Database, secret key, caches                                              |
| `PF_LOG`                  | `info`                        | `tracing` filter. `PF_LOG_FORMAT=json` for JSON lines                     |
| `PF_SECRET_KEY`           | unset                         | Overrides the key file                                                    |
| `PF_HOST_PROC`            | `/proc`                       | Host procfs mount (`/host/proc` in the container)                         |
| `PF_HOST_SYS`             | `/sys`                        | Host sysfs mount                                                          |
| `PF_HOST_ROOT`            | unset                         | Host filesystem mount for disk usage                                      |
| `PF_DOCKER_HOST`          | `unix:///var/run/docker.sock` | Docker endpoint, or a socket proxy `tcp://`                               |
| `PF_TRUSTED_PROXY_HEADER` | unset                         | See section 8                                                             |
| `PF_TRUSTED_PROXIES`      | unset                         | CIDR list                                                                 |
| `PF_DISABLE_MODULES`      | unset                         | Comma list not started at boot, for recovery                              |
| `PF_PUBLIC_BIND`          | unset                         | Optional second listener that serves only modules' declared public routes |
| `PF_MODULE_SOURCE`        | the project's release URL     | Catalog base URL, or a `file://` directory                                |
| `PF_ALLOW_UNSIGNED`       | unset                         | `1` skips catalog signature checks. Development only                      |
| `PF_AUTO_UPDATE_MODULES`  | unset                         | `1` installs module updates nightly                                       |

## 12. Approved crates

`tokio`, `axum`, `tower`, `tower-http`, `hyper`, `serde`, `serde_json`, `sqlx` (sqlite,
runtime-tokio, migrate off), `anyhow`, `thiserror`, `async-trait`, `tracing`,
`tracing-subscriber`, `tokio-util`, `tokio-stream`, `futures`, `arc-swap`, `reqwest` (rustls),
`url`, `time`, `argon2`, `rand`, `sha2`, `base64`, `chacha20poly1305`, `rust-embed`,
`mime_guess`, `ts-rs`, `bollard`, `quick-xml`, `regex`, `bytes`, `ipnet`, `clap` (dev binaries),
`croner`, `ed25519-dalek`, `hkdf`, `tar`, `flate2`, `semver`, `http-body-util`, `hyper-util`. Dev: `wiremock`, `insta`, `tempfile`, `pretty_assertions`, `rstest`, `cargo-nextest`,
`cargo-hack`, `cargo-deny`, `cargo-chef`.

## 13. Testing strategy

| Layer          | What                                                                                                                                | Tooling                                         |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| Pure logic     | Parsers, normalizers, planners, command builders, state machines. No IO, no tokio.                                                  | plain `#[test]`, `rstest`, `insta` snapshots    |
| Adapter        | One upstream client against `wiremock` serving `fixtures/<service>/*.json`.                                                         | `pf_testkit::mock_server`                       |
| Module         | Real `ModuleCtx` on a temp database, real router, fake clock, mocked upstream. Asserts tables, snapshots, events, health.           | `pf_testkit::ctx`, `tower::ServiceExt::oneshot` |
| Kernel         | Install, enable, disable, supervision, proxy, auth, CSRF, hub filtering.                                                            | same                                            |
| Contract       | Generated TypeScript types are current. Every nav icon exists in the web registry. Every nav path has a route file.                 | `cargo xtask check-contract`                    |
| Web unit       | Stores, formatters, components.                                                                                                     | Vitest, Testing Library                         |
| Web end to end | The built SPA served by the real binary with `pf-dev --seed`. Navigation, enabling and disabling a module, widgets, reduced motion. | Playwright (Chromium is preinstalled)           |
| Performance    | Budgets in `02-FRONTEND.md` section 9 and section 14 below.                                                                         | Playwright traces, a Rust bench test            |

Rules:

- Design each module as `collector -> normalize (pure) -> store/snapshot -> routes`. The
  `normalize` step takes upstream DTOs and returns domain types. It holds the logic and is
  tested without IO. Aim for at least 80% of a module's logic in pure functions.
- State machines (Plex sessions, download completion detection) are pure:
  `fn step(state, observation, now) -> (state, Vec<Effect>)`. Tests feed sequences.
- Time comes from `ctx.clock`. Tests never sleep on real time longer than 50ms.
- Fixtures are shared: `fixtures/<service>/<case>.json`. The web mock layer serves the same
  files, so front-end and back-end tests agree.

### The dev harness

`cargo run -p pf-dev -- --module plex --seed` builds that module's pack from the workspace
into `target/packs/`, starts the host with `PF_MODULE_SOURCE=file://target/packs` and
`PF_ALLOW_UNSIGNED=1`, enables only that module, points it at a built-in `wiremock` upstream
replaying fixtures on a loop, logs in an admin, and seeds 30 days of metrics. This is how a
bug is isolated: reproduce it with one module and canned upstream data. `--all` enables every
module. `--port`, `--data-dir` and `--speed 60` (time compression for the fake clock, passed
to modules as `PF_CLOCK_SPEED`) are available.

Module tests do not need the host. `pf_testkit::ctx("plex")` builds a real `ModuleCtx` on a
temp database with an in-memory fake of the host API that records publishes, notifications,
health and audit calls for assertions.

## 14. Backend performance budgets

Checked by `cargo test -p pf-dev --test budgets -- --ignored` in the release profile in CI.

| Budget                                                                   | Limit    |
| ------------------------------------------------------------------------ | -------- |
| Host: time from process start to listening, no modules                   | 200 ms   |
| Host: resident memory after 60s idle, no modules                         | 35 MB    |
| Host: release binary size with the shell embedded                        | 20 MB    |
| Module: time from spawn to manifest answered                             | 300 ms   |
| Module: resident memory after 60s idle, mocked upstream                  | 30 MB    |
| Module: pack size (convert excluded, it carries ffmpeg)                  | 12 MB    |
| p95 latency of any snapshot GET through the proxy, 50 concurrent clients | 10 ms    |
| p95 latency of `/api/metrics/query` over 30 days, one series             | 30 ms    |
| CPU with no SSE clients connected, all modules (idle polling only)       | under 1% |
| Enable a module from a local source, click to running                    | 3 s      |

## 15. Tooling and CI

`justfile` targets (all must exist after P0.2):

| Target              | Runs                                                                                        |
| ------------------- | ------------------------------------------------------------------------------------------- |
| `just dev`          | `pf-dev --all --seed` plus `pnpm -C web/shell dev`                                          |
| `just fmt`          | `cargo fmt --all`, `pnpm -r format`                                                         |
| `just lint`         | `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask boundaries`, web lint |
| `just test`         | `cargo nextest run --workspace`, `pnpm -r test`                                             |
| `just test-mod X`   | `cargo nextest run -p pf-mod-X`, `pnpm -C modules/X/web test`                               |
| `just gen`          | regenerate TypeScript types (`cargo xtask gen-types`)                                       |
| `just check-gen`    | `just gen` then `git diff --exit-code` on the generated folders                             |
| `just pack [X]`     | `cargo xtask pack` builds one or all packs and `index.json` into `target/packs/`            |
| `just isolation`    | checks the host binary contains no module (see below)                                       |
| `just e2e`          | build web, build `pf-dev`, run Playwright                                                   |
| `just verify`       | `fmt --check`, `lint`, `check-gen`, `test`, web type check, web build                       |
| `just new-module X` | `cargo xtask new-module X` scaffolds the crate, `module.json`, the web package and a test   |

Workspace lints in the root `Cargo.toml`: `unsafe_code = "forbid"`, clippy `unwrap_used`,
`expect_used`, `panic`, `dbg_macro`, `todo` as `deny` outside tests.

CI (GitHub Actions), on every push:

1. `verify`: `just verify` with `sccache`.
2. `isolation`: `just isolation`. It builds the host alone (`cargo build -p pf-host`), asserts
   through `cargo metadata` that no `pf-mod-*` crate is in its dependency tree, and greps the
   embedded shell bundle for each module id's page names to prove no module UI is included.
   Then each module builds alone (`cargo build -p pf-mod-X`).
3. `e2e`: `just e2e`, uploads traces on failure.
4. `deny`: `cargo deny check`.
5. `image`: multi-stage Docker build (`cargo-chef` for dependency caching), runs the container
   and curls `/healthz`. Final step prints diagnostics on failure.
6. `packs`: on a release tag, builds every pack for the release targets, generates and signs
   `index.json` with the key in the repository secret `PF_SIGNING_KEY`, and uploads all of it
   as release assets. The catalog URL points at the latest release.

Keep the two-branch flow from the prior app: work lands on `dev`, a workflow fast-forwards `main`
after `verify`, `e2e` and `image` are green on that commit.

## 16. Deployment

- Image: `debian:trixie-slim` runtime with `ca-certificates` and `tini`. It contains the host
  binary and nothing else: no module, no ffmpeg. Runs as a non-root user with `PUID`/`PGID`
  support (reuse the approach in the prior app `docker-entrypoint.sh`). `HEALTHCHECK` on `/healthz`.
- Modules are installed into `/config/modules` when enabled, so they survive image updates
  and are not re-downloaded on restart.
- Offline use: a second image tag `:bundled` adds `/opt/platform/packs` with every pack and
  sets `PF_MODULE_SOURCE=file:///opt/platform/packs`. The packs are still not installed or run
  until enabled.
- Unraid template (`deploy/unraid/platform.xml`, modelled on the prior app `ca_profile.xml`):
  port 8484; `/config`; optional read-only mounts `/proc -> /host/proc`, `/sys -> /host/sys`,
  `/ -> /host/root` (for `system`); the Docker socket (for `docker`); media paths (for
  `convert`). Each is labelled with the module that needs it.
- A module whose required mount or variable is missing reports `down` health with the exact
  mount to add. Document the security meaning of the Docker socket and offer a socket-proxy
  compose example.

## 17. Logging and error codes

Goal: any failure can be traced to the function that raised it from a single code, without
reading a stack trace. `reference/errors_proto/` holds the compiled and tested core
(`define_errors!`, `pf_err!`, `function_name!`, `PfError`, `code_chain`). It lives in
`pf-sdk::errors` and is used by the host, the SDK and every module.

### 17.1 Error codes

- Format `<OWNER>-<AREA>-<NNN>`: `PLEX-UP-001`. `OWNER` is the module id in upper case, or
  `HOST`, `SDK`, `PACK`, `HTTP`, `WEB`. `AREA` is a fixed short list per crate: `UP` upstream
  call, `NORM` normalize, `COL` collector, `DB` storage, `RT` routes, `JOB` jobs, `CFG`
  settings and connections, `AUTH`, `PROXY`, `MOD` module manager, `FS` file system, plus the
  convert areas `SAFE`, `PLAN`, `FF` (ffmpeg), `VER` (verify), `FLOW`, `EL` (element).
- **One code per failure site.** A code is raised from exactly one function. Two functions
  that can fail in the same way get two codes. `cargo xtask errors check` enforces it by
  scanning for `pf_err!(NAME` uses: every defined code is used exactly once, every use names
  a defined code, codes are unique across the workspace and well formed, and numbers are
  never reused after removal (a `RETIRED` list per crate).
- Each code is declared once with a title, a help text (what the owner should check), a
  severity and an HTTP status:

  ```rust
  define_errors! {
      PLEX_UP_TIMEOUT = ("PLEX-UP-001", "Plex did not answer in time",
          "Check the Plex URL and that the server is running.", Warn, 502);
  }
  // at the single failure site:
  return Err(pf_err!(PLEX_UP_TIMEOUT, "no response after {} ms", ms; url = url, attempt = n; source = e));
  ```

- `pf_err!` records the code, the enclosing function's full path (resolved at compile time),
  file, line, a detail message, key and value fields, and the source error. Wrapping an error
  in a higher-level one keeps the chain: `code_chain()` returns
  `["PLEX-COL-001", "PLEX-UP-001"]`, outermost first.
- **Rules.** Every `Result` that crosses a function boundary in non-test code carries
  `PfError`. `anyhow` is allowed only inside a function body and must be converted with a
  code before returning. `unwrap`, `expect` and `panic!` are already denied by lint. Secrets
  never go into `detail` or fields (`SecretString` has no `Display`). A panic hook logs
  `<OWNER>-PANIC-000` with the location and the module exits so the supervisor restarts it.
- `ApiError` is built from `PfError`: the response envelope carries `code`, `title`, `help`,
  `chain` and `request_id`, never the internal detail unless the caller is an admin.
- `cargo xtask errors docs` generates `docs/ERRORS.md`: every code with title, help,
  severity, crate, function and file. `just verify` fails when it is out of date. The same
  catalogue is served at `GET /api/shell/errors` and shown in the UI when a code is clicked.

### 17.2 Structured logging

- `tracing` everywhere, JSON lines. Every event has: `ts`, `level`, `module`, `target` (the
  Rust module path), `function`, `msg`, and when present `code`, `chain`, `request_id`,
  `run_id`, `job_id`, `connection_id`, `user_id`, `duration_ms`.
- Every public async function in collectors, clients, stores, routes, job handlers and the
  safety core has `#[tracing::instrument(skip_all, fields(...), err)]`, so each log line
  carries the span stack of functions it happened in. An xtask check lists public functions
  in those files without it.
- **Correlation.** The host creates `request_id` (a ULID) for each incoming request, returns
  it in `X-PF-Request-Id`, forwards it to the module, and the SDK attaches it to the request
  span. Peer calls (section 18) and host API calls forward it too, so one id follows a click
  through host, module and provider. Jobs and convert runs carry `job_id` and `run_id` the
  same way.
- **One error, one event.** An error is logged once, where it is handled (the route layer,
  the poller, the job runner), by `PfError::log()`. Intermediate layers wrap, they do not log.
- Levels: `error` needs attention; `warn` is a degraded but handled condition; `info` is a
  state change (module started, connection added, run finished); `debug` is per-poll detail;
  `trace` is payload sizes and timings. The level can be changed per module at runtime from
  Settings, Logs (admin), and reverts after one hour.
- Outbound HTTP logs method, host, path template, status and duration at `debug`. Never
  query strings, headers or bodies.
- **Storage.** Each process writes `logs/<process>.jsonl` under its data directory, rotated
  at 20 MB, 5 files kept, and keeps the last 5,000 events in memory. The host tails module
  logs for the UI. Warn and error events are additionally indexed in a small table
  (`pf_log_index`: ts, module, code, function, request_id, run_id, file offset) for 30 days,
  so searching by code is instant.

### 17.3 Seeing it

- Settings, Logs: live tail and search across the host and all modules. Filters: module,
  level, code, function, request id, run id, time range. Clicking a code opens its catalogue
  entry. Clicking a request id shows every event for that request in order, across processes.
- An "Errors" summary: codes ranked by count over 24 hours and 7 days, first and last seen,
  the function each comes from, and a sparkline. A new code that never occurred before raises
  a notification once.
- Every error state in the UI shows the title, the help text and the code, with "Copy
  details" (code chain, request id, module versions, time) and "Open in logs".
- Metrics: `errors{module, code}` counter, so alert rules can watch a code.
- A diagnostics bundle (admin): logs of the last 24 hours, the error summary, versions,
  health and redacted settings as one archive.

### 17.4 Front end

- `@platform/web-sdk` has the same idea in TypeScript: `defineErrors` and `pfError(def, detail,
fields)` with codes `WEB-<AREA>-<NNN>` for the shell and `<MODULE>W-<AREA>-<NNN>` for module
  bundles, checked for uniqueness by a script in `just verify`.
- The shell's error boundaries, `ModuleHost` and the API client report client errors to
  `POST /api/shell/client-log` (rate limited, size capped) with the code, the route, the
  module and version, and the last `request_id`. They appear in the same Logs page.
- An API error keeps the server's code and chain; the UI never invents a new code for it.

### 17.5 Tests

- The prototype's tests, ported. `xtask errors check` with fixtures for each violation.
- For every module: a test that each declared code can be produced (drive the failure with a
  mock) and that the resulting log event has `code`, `function` and `request_id`.
- Redaction tests: a secret placed in a connection never appears in any log sink.
- Correlation test: one request through host, a consumer module and a provider module yields
  events in three processes with one `request_id`.

## 18. Capabilities, pack kinds and module-to-module calls

Goal: modules as small as they can usefully be. A feature set is a module. Modules stay
independent at compile time (section 2) and compose at runtime through named capabilities.

### 18.1 Pack kinds

| Kind      | Contains                    | Process | Use                                                                                             |
| --------- | --------------------------- | ------- | ----------------------------------------------------------------------------------------------- |
| `service` | binary, optional web bundle | yes     | Anything that polls, stores, or acts: adapters, collectors, engines.                            |
| `view`    | web bundle only             | no      | A page or widget set over capabilities that services provide. Costs no memory when idle.        |
| `tool`    | external tools only         | no      | ffmpeg builds and the few other tools section 19.3 allows: installed files another module uses. |

`module.json` gains `kind`, `provides` and `consumes`:

```json
{
	"id": "agenda",
	"kind": "view",
	"version": "0.1.0",
	"consumes": [{ "capability": "media.calendar", "version": "^1", "optional": false }],
	"provides": []
}
```

A `view` pack declares its nav, routes and widgets statically in `module.json` (there is no
process to ask). The host serves its web assets and nothing else.

### 18.2 Capabilities

A capability is a named, versioned HTTP contract that a service module serves under
`/_cap/<capability>/v<major>/...`, with its types in `pf-sdk::caps::<name>` (ts-rs exported).
Several modules may provide the same capability. Consumers ask for the capability, never for
a module id.

| Capability         | Contract (summary)                                                      | Providers now and later                                                                    |
| ------------------ | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `host.stats`       | CPU, memory, load, temperatures snapshot                                | `system`                                                                                   |
| `containers`       | list, stats, actions                                                    | `docker`                                                                                   |
| `download.client`  | snapshot, completed since, actions (the `DownloadClient` trait as HTTP) | `dl-sabnzbd`, `dl-nzbget`, `dl-qbittorrent`, `dl-transmission`, `dl-deluge`                |
| `media.playback`   | live sessions with file paths, session events                           | `plex-core`; later `jellyfin-core`                                                         |
| `media.queue`      | queue entries, remove                                                   | `movies`, `tv`, `music`, `books`; later native `grabber`                                   |
| `media.calendar`   | calendar entries in a range                                             | `movies`, `tv`, `music`, `books`; later native libraries                                   |
| `media.wanted`     | missing and cutoff-unmet entries, search action                         | `movies`, `tv`, `music`, `books`; later native libraries                                   |
| `media.history`    | grab, import, failure events                                            | `movies`, `tv`, `music`, `books`; later native                                             |
| `media.library`    | library statistics, item lookup, rescan a path                          | `movies`, `tv`, `music`, `books`; later native libraries                                   |
| `media.catalog`    | search external metadata and add an item                                | `movies`, `tv`, `music`, `books`; later native                                             |
| `indexer.stats`    | per-indexer grabs, queries, failures                                    | `indexers` (Prowlarr); later native `indexers`                                             |
| `flow.elements`    | element catalogue and `run` for one element on a working file           | `convert-audio`, `convert-images`, `convert-books`, `convert-meta`, `convert-integrations` |
| `notify.channel`   | deliver a notification                                                  | `notify-ntfy`, `notify-discord`, and so on                                                 |
| `settings.section` | a section contributed to a module's Settings view: title, route, role   | `profiles`, `indexers`, `renamer` and others, later                                        |
| `search`           | search this module's objects for the command palette                    | any module                                                                                 |

Rules:

- Calls go through the host: `ctx.caps.get::<T>("media.calendar")` returns one client per
  running provider; each call is `GET /v1/cap/<capability>/<provider>/<path>` on the host API
  socket. The host checks the caller declared the capability in `consumes`, forwards identity
  and `request_id`, and applies a 10 s timeout. The browser reaches the same contracts at
  `/api/cap/<capability>/...`, where the host fans out to all providers and merges list
  results (each item tagged with its provider).
- A consumer must work with zero, one or many providers. Zero providers of a required
  capability is a clear empty state ("Enable a module that provides Calendar data"), with the
  catalog entries that provide it listed and one click to enable.
- Enabling a pack whose required capability has no provider offers to enable one. Disabling
  the last provider of a capability a running pack requires warns and lists the affected packs.
- Capability contracts are versioned by major. A provider may serve several majors. Breaking
  a contract means a new major, never a silent change.
- Events complement capabilities: a provider publishes `cap.<capability>.changed` so
  consumers refresh.
- A provider only collects what someone consumes. The host tells a provider which of its
  capabilities currently have consumers installed (`GET /v1/cap/demand`); `movies` does not
  poll calendars when no calendar consumer is installed.

### 18.3 What is a module: the rule

Split when a piece (a) talks to a different upstream, (b) is useful without the rest, or
(c) is something an owner might reasonably not want. Do not split a pure function out of the
thing that owns its data. Prefer `view` packs for presentation: they are free at runtime.
Pure logic that several modules need is a library crate (`pf-arr-client`, `pf-procfs`,
`pf-mediainfo`), compiled into each, never a runtime dependency.

The full pack list is in `03-MODULES.md`, "Pack decomposition".

### 18.4 On-demand services

A service that only answers requests and has nothing to poll (a subtitle provider, a
notification channel, an element pack) sets `"activation": "on_demand"` in `module.json`. It
is installed when enabled but not running. The host starts it when the first capability call
for it arrives (the caller waits for readiness, budget 300 ms), and stops it after 5 minutes
without calls. It costs disk, not memory. On-demand services must not own schedules or
collectors; the manifest check rejects one that declares pollers or job kinds with schedules.

### 18.5 Library writes: one crate

`pf-media-safety` is a library crate holding the safety core of `05-CONVERT.md` section 1:
path confinement, the journal, new-file writes, replace, trash, restore, recovery. **It is the
only code allowed to create, rename, move or delete anything under a library root.** Every
module with the `media_write` permission (`convert`, `subtitles`, and any later one) links it
and keeps its own journal table through it. Enforcement: those crates deny
`std::fs` and `tokio::fs` mutating functions through clippy `disallowed_methods`, and
`cargo xtask boundaries` fails if a `media_write` module does not depend on the crate. Modules
without the permission are never given library paths as writable mounts in their environment.

### 18.6 Public routes

By default nothing is reachable without signing in. A service pack may declare
`"public_routes": ["/s/"]` in `module.json`. That requires the `public_http` permission,
which the admin confirms at install with the exact prefixes shown. The host then forwards GET
and HEAD (and POST where the manifest lists it) under those prefixes to the module without
authentication and without identity headers, applies its own per-address rate limit before
the module sees the request, and adds the security headers of section 8. Prefixes are short,
fixed and may not overlap `/api`, `/m`, `/_app` or another pack's prefix. With `PF_PUBLIC_BIND`
set, a second listener serves only public routes, so they can be exposed through a reverse
proxy without exposing the rest of the product.

## 19. Language rule: every module is Rust

README decision D14. All module code, host code and tooling is written in Rust. Logic taken
from the prior app (TypeScript) or matched from other products is **rewritten** in Rust, not
wrapped, embedded or called as a service.

### 19.1 What is not allowed

- No module embeds or starts another language runtime: no Python, Node.js, .NET, JVM, Ruby
  or shell interpreters, in the pack or as a tool pack.
- No module is a thin wrapper around a helper program written in another language when the
  function can be written in Rust. "It already exists in Python" is not a reason.
- No build step of a module's backend needs another language toolchain. Prefer pure-Rust
  crates over bindings to C or C++ libraries; a binding is allowed only where 19.3 lists it.
- Developer tooling follows the same rule: scripts in `scripts/` are replaced by `xtask`
  subcommands (`cargo xtask capture-fixtures <service>` replaces `capture-fixtures.sh`).

### 19.2 Rust-native replacements for tools other products shell out to

Crate names are candidates. Confirm each is maintained, pure Rust and licence-compatible
before adopting it; if one is not, pick another pure-Rust crate or write the piece.

| Function (who needs it)                                           | Elsewhere done with      | Here                                                                                                  |
| ----------------------------------------------------------------- | ------------------------ | ----------------------------------------------------------------------------------------------------- |
| Subtitle to audio alignment (`subs-sync`, `convert-assist`)       | ffsubsync (Python)       | Own Rust implementation: voice activity detection plus FFT cross-correlation (`rustfft`)              |
| Audio track alignment (`audio-tracks`)                            | ad hoc scripts           | Own Rust implementation, same primitives, in a shared pure crate `pf-align`                           |
| Speech to text (`convert-assist`)                                 | Faster-Whisper (Python)  | Whisper models run through a pure-Rust inference crate (`candle`)                                     |
| OCR of image subtitles (`convert-assist`)                         | OCR services, LLMs       | A pure-Rust OCR engine (`ocrs`), with an optional model server connection for hard cases              |
| Image convert, resize, crop, rotate (`convert-images`)            | ImageMagick              | `image`, `fast_image_resize`, and pure-Rust encoders for WebP and AVIF                                |
| Image and media metadata (`convert-images`, `convert-meta`)       | ExifTool (Perl)          | Pure-Rust EXIF and tag crates                                                                         |
| Archives: zip, 7z, tar (`convert`, `convert-books`)               | 7-Zip, unzip             | `zip`, `sevenz-rust`, `tar`, `flate2`                                                                 |
| PDF read, split, images (`convert-books`)                         | external PDF tools       | Pure-Rust PDF crates for structure and extraction                                                     |
| Subtitle parse, convert, clean (`subtitles`, `convert`)           | assorted libraries       | Own Rust code ported from the prior app (SRT, ASS, VTT), encoding detection with `chardetng`          |
| Loudness measurement (`convert-audio`)                            | ffmpeg filters, scripts  | ffmpeg's loudness filter for the transform, a Rust EBU R128 crate for verification                    |
| Checksums, hashing                                                | system tools             | `sha2`, `md-5`, `sha1`, `blake3`                                                                      |
| Docker control (`docker`)                                         | docker CLI               | `bollard`                                                                                             |
| Flow scripts in JavaScript (`convert-scripts`)                    | embedded JS engines in C | `boa_engine`, a JavaScript engine written in Rust. The C-based fallback is removed from the plan.     |
| Host statistics (`system`)                                        | sysinfo tools            | `pf-procfs`                                                                                           |
| Captcha solving, headless browsing (the prior app uses a browser) | Camoufox, Playwright     | Not carried over. No module in this plan needs it. If a later module does, it is a separate decision. |

### 19.3 The stated exceptions

These are not modules and cannot reasonably be rewritten. Each is isolated and explicit.

| Exception                      | Why                                                                                                   | How it is contained                                                                                                  |
| ------------------------------ | ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `ffmpeg` and `ffprobe`         | No Rust implementation exists of their codecs, containers and hardware encoders.                      | A `tool-ffmpeg` pack. Run only as a child process with an argument vector by Rust code that owns every decision.     |
| Hardware and codec libraries   | Vendor drivers and encoders (NVENC, Quick Sync, VAAPI) are reached through ffmpeg.                    | Inside the ffmpeg tool pack. No module links them.                                                                   |
| SQLite                         | `sqlx` links the C library.                                                                           | A library, not a runtime. Accepted.                                                                                  |
| RAR extraction                 | The format's licence forbids a free reimplementation; only the official C++ `unrar` code may be used. | An optional `tool-unrar` pack. Without it, RAR and CBR inputs get a clear "enable the RAR tool" status.              |
| Commercial detection (comskip) | A large C program with years of tuning.                                                               | Tier C. First choice: a Rust implementation of the needed detection. Otherwise an optional tool pack. Owner decides. |
| User-written flow scripts      | The reference product parity requires JavaScript scripts.                                             | The scripts are user content. The engine that runs them is Rust.                                                     |
| The front end                  | See decision D2. Browser code is TypeScript and Svelte unless the owner changes D2.                   | `web/` and each pack's `web/` folder. No server-side JavaScript exists anywhere.                                     |

### 19.4 Enforcement

- `cargo xtask boundaries` fails when a pack contains a file with an interpreter line or an
  extension of another language outside `web/` (`.py`, `.sh`, `.js`, `.ps1`, `.rb`), or when
  a `tool` pack is not on the list in 19.3.
- `cargo deny` bans crates that embed another runtime (`pyo3`, `rquickjs`, `mlua`, `deno_core`,
  `v8`, and similar). The list is in `deny.toml`.
- A CI check runs each module binary under a process tracer in its end-to-end test and fails
  if it starts any child process other than the tools in 19.3.

## 20. Environments, channels and promotion

Goal: a change moves from a developer's machine to the owner's production server through
fixed, tested steps, and can always be taken back. This applies to the host and every pack.

### 20.1 Environments

| Environment | What it is                                                                                                                            | Data                                                            | May write to libraries and upstream services |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------- | -------------------------------------------- |
| Dev         | `pf-dev` on the build machine with fixture upstreams and a fake clock                                                                 | Seeded                                                          | No (fixtures only)                           |
| CI          | The same, headless, plus image and pack builds                                                                                        | Seeded                                                          | No                                           |
| Staging     | A second the platform container on the owner's server (`platform-staging`, its own port and `/config`), started with `PF_ENV=staging` | A nightly snapshot of production's `/config`, restored on start | No: see 20.2                                 |
| Production  | The owner's the platform                                                                                                              | Real                                                            | Yes                                          |

### 20.2 Staging guard (the reason staging is safe to run next to production)

With `PF_ENV=staging` the host passes `PF_SIDE_EFFECTS=off` to every module and the SDK
enforces it in one place each:

- `pf-http` refuses every non-GET request to a connection unless that connection is marked
  "staging target", and logs what it would have sent (`SDK-HTTP-0xx`, level info).
- `pf-media-safety` runs every operation as a dry run: it validates, journals the plan and
  reports the outcome it would have had, and writes nothing under a library root. Library
  mounts for staging are read-only in the container template as a second barrier.
- Notifications are delivered in-app only. Public routes are disabled. Schedulers run.
- The shell shows a permanent "Staging" bar and a different accent so it cannot be mistaken.

So staging exercises real code against real data shapes and real upstream reads, and proves
migrations on a copy of production data, without being able to change anything.

### 20.3 Release channels

The catalog (section 3.5) exists in three channels. A host follows one channel; a single
pack may be pinned to another.

| Channel  | Fed by                                                              | Who runs it |
| -------- | ------------------------------------------------------------------- | ----------- |
| `dev`    | Every green build of the main branch                                | Dev and CI  |
| `beta`   | A `dev` build that passed the full end-to-end suite and the budgets | Staging     |
| `stable` | A `beta` build promoted by the owner after the staging checks pass  | Production  |

Promotion never rebuilds: the same signed pack files move from one channel index to the
next, so what ran in staging is byte for byte what runs in production.

### 20.4 Promotion checklist (automated as `cargo xtask promote <pack> <version>`)

A pack version is offered for promotion to `stable` only when all of these hold on staging:

1. Installed from `beta` and ran for at least 72 hours (24 for a patch release) with no
   restart by the supervisor.
2. Its database migration ran against the latest production snapshot without error, and the
   post-migration consistency checks passed.
3. No new error code appeared, and no error code's rate rose above its production baseline.
4. Memory, CPU and latency stayed inside the budgets (section 14).
5. The dry-run journal of `pf-media-safety` contains no operation that the same pack version
   would not be allowed to do in production (no policy guard overrides, no path outside a root).
6. For packs with a maturity stage (see `08-NATIVE-MEDIA-STACK.md`), the stage's gate
   criteria are met.

The Settings, Modules page shows this checklist per pack with pass or fail and the evidence,
and a "Promote to stable" button for the owner. Nothing reaches production without that click.

### 20.5 Updating production and going back

- Before a pack update, the host takes a snapshot of that pack's data directory (SQLite
  online backup plus files), keeps the previous version's code, then stops, installs, starts.
- A failed start rolls back automatically (section 4.5). A manual "Roll back" stays available
  for 14 days: it restores the previous version, and offers either "keep current data" or
  "restore the pre-update snapshot".
- To make "keep current data" safe, migrations follow expand and contract: a release may add
  tables and columns and must keep reading and writing the old shape; removing or
  repurposing a column happens only in a later release, after the previous one is no longer
  a rollback target. A test runs version N-1 against a database migrated by version N.
- Host updates follow the same pattern with an image tag per channel and a snapshot of the
  host database.
- Kill switches, in the top bar for admins: "Pause automation" per pack (collectors keep
  reading, nothing acts) and a global "Read-only mode" that turns on the staging guard in
  production until switched off.

### 20.6 Configuration promotion

Connections, settings, flows, profiles and rules export from one environment and import into
another as a signed archive, without secrets (they are re-entered or mapped by name). An
import shows a diff and applies atomically per pack. This is how something tuned on staging
(a flow, a quality profile) reaches production unchanged.

## 21. Branding rule: nothing of the reference product leaks

README decision D16. The Flows area matches another product's capabilities. That product is
named only in the private reference material. Everything the owner or a user can see, install,
download or read from this product is our own.

### 21.1 What must never contain the reference product's name or coined terms

Source code and comments, crate and pack names, binaries (including embedded strings),
web bundles, element ids and labels, variable names, setting names, file names and
extensions the product reads or writes, environment variables, error codes and log lines,
the catalog, shipped documentation, commit messages and issue text in the product repository,
screenshots, templates, default names of flows and libraries, and the public link pages.

### 21.2 What we do instead

- **Own vocabulary.** Every concept, element, field, option and variable gets a name chosen
  for this product. A name may coincide with the reference product's only when it is the
  plain, generic word for the thing ("Copy File", "Video Encode", "Library"). Coined product
  and feature names are never reused. The private mapping from their terms to ours is
  `reference-private/07-REFERENCE-PARITY.md` section 8.
- **Own identifiers.** Element ids are `<group>.<name>` in our scheme. Variables follow one
  consistent scheme of our own (`file.name`, `video.codec`), documented from the code.
- **Own text.** Every label, description, help text, template and example is written fresh.
  Nothing is copied or paraphrased sentence by sentence.
- **Own formats.** The product reads and writes only its own flow, preset and script
  formats, and its own ignore file (`.pfignore`). It does not read the reference product's
  files, honour its file conventions, or browse its repositories.
- **No in-product importer.** Converting a flow exported from the reference product is a
  private, offline developer tool kept with the reference material. It outputs our format.
  The product never contains the foreign identifiers the tool maps from.
- **Separate repositories.** The product repository is created without the reference
  material: copy the plan files except `reference-private/07-REFERENCE-PARITY.md` and `reference-private/`. The parity
  table (`reference-private/PARITY.md`) lives with the reference material and refers to our features by
  our names. The product repository has its own neutral `docs/FEATURES.md`.

### 21.3 Enforcement

- `cargo xtask brand-check` scans the product repository (all files and the full commit
  history of the branch being pushed), every built binary and pack (strings), every web
  bundle, the catalog and generated documentation for a deny list of terms, case-insensitive,
  including common prefixes and file extensions. The deny list is **not** stored in the
  product repository (that would itself be a leak): CI reads it from a secret, and developers
  read it from a local file outside the repository. Without the list the check fails closed.
- It runs in `just verify`, in CI on every push, and again on the release artifacts.
- A hit fails the build and prints the location, not the term.
- Review rule: any name proposed for a new element, field or variable is checked against the
  private mapping before it is used.
