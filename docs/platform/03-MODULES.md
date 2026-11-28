# 03. Module specifications

Read `01-ARCHITECTURE.md` first. Every module follows the same shape, so this file uses one
template: purpose, data sources, tables, collectors, endpoints, topics, metrics, pages,
widgets, safety, tests, and the prior app code worth reading before starting.

Upstream endpoint lists below are from each project's public API documentation. Treat the
field names inside responses as unknown until a fixture or the upstream documentation
confirms them (`README.md` rule 5). Each module's first task is to collect fixtures.

## Pack decomposition

Sections M1 to M10 below describe **feature areas**: data sources, tables, behaviour, pages.
Each area ships as the packs in this table (ARCH section 18: pack kinds and capabilities).
Every pack is enabled on its own. A `view` pack has no process. Where a section's "Pages"
lists several views, each view is its own `view` pack unless the table says otherwise.

| Area (section)      | Pack                                                                                                                            | Kind               | Provides                                                                                                                                            | Consumes                                                                    |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------- | ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| Host telemetry (M1) | `system`                                                                                                                        | service            | `host.stats`, `search`                                                                                                                              |                                                                             |
| Containers (M2)     | `docker`                                                                                                                        | service            | `containers`, `search`                                                                                                                              |                                                                             |
|                     | `docker-logs`                                                                                                                   | view               |                                                                                                                                                     | `containers`                                                                |
| Unraid (M3)         | `unraid`                                                                                                                        | service            | `unraid.array`, `unraid.shares`, `unraid.vms`, `unraid.alerts`                                                                                      |                                                                             |
|                     | `unraid-array`                                                                                                                  | view               |                                                                                                                                                     | `unraid.array`                                                              |
|                     | `unraid-shares`                                                                                                                 | view               |                                                                                                                                                     | `unraid.shares`                                                             |
|                     | `unraid-vms`                                                                                                                    | view               |                                                                                                                                                     | `unraid.vms`                                                                |
|                     | `unraid-alerts`                                                                                                                 | view               |                                                                                                                                                     | `unraid.alerts`                                                             |
| Dashboard (M4)      | `dashboard`                                                                                                                     | service            |                                                                                                                                                     | widgets of every installed pack                                             |
| Playback (M5)       | `plex-core`                                                                                                                     | service            | `media.playback`                                                                                                                                    |                                                                             |
|                     | `playback-analytics`                                                                                                            | service            | `playback.stats`                                                                                                                                    | `media.playback` (any provider)                                             |
|                     | `playback-now`                                                                                                                  | view               |                                                                                                                                                     | `media.playback`                                                            |
|                     | `playback-history`, `playback-users`, `playback-libraries`, `playback-quality`                                                  | view               |                                                                                                                                                     | `playback.stats`                                                            |
| Downloads (M6)      | `dl-sabnzbd`, `dl-nzbget`, `dl-qbittorrent`, `dl-transmission`, `dl-deluge`                                                     | service            | `download.client`                                                                                                                                   |                                                                             |
|                     | `downloads` (hub)                                                                                                               | service            | `download.stats`, `settings.section` (the Download clients section, targets: movies, tv, music, books)                                              | `download.client` (any providers)                                           |
|                     | `downloads-queue`, `downloads-usenet`, `downloads-torrents`, `downloads-history` (optional raw views, not installed by default) | view               |                                                                                                                                                     | `download.stats`, `download.client`                                         |
| Starr modules (M7)  | `movies`, `tv`, `music`, `books`                                                                                                | service            | `media.queue`, `media.calendar`, `media.wanted`, `media.history`, `media.library`, `media.catalog` (each for its own kind), `settings.section` host | `settings.section`, optional `download.client`                              |
|                     | `indexers`                                                                                                                      | service            | `indexer.stats`, `release.search`                                                                                                                   |                                                                             |
| Games (M14)         | `games`                                                                                                                         | service            | `game.library`                                                                                                                                      | optional `game.metadata`                                                    |
|                     | `games-meta-<provider>`                                                                                                         | service, on demand | `game.metadata`                                                                                                                                     |                                                                             |
| Flows (05-CONVERT)  | `convert`                                                                                                                       | service            | `flow.run`                                                                                                                                          | optional `media.playback`, `download.client`, `host.stats`, `flow.elements` |
|                     | `convert-audio`, `convert-images`, `convert-books`, `convert-meta`, `convert-integrations`                                      | service            | `flow.elements`                                                                                                                                     |                                                                             |
|                     | `convert-scripts`                                                                                                               | service            | `flow.elements` (Function, Script), script store                                                                                                    |                                                                             |
|                     | `convert-reports`                                                                                                               | view               |                                                                                                                                                     | `flow.run`                                                                  |
|                     | `convert-workers`                                                                                                               | service            | remote worker gateway                                                                                                                               | `flow.run`                                                                  |
|                     | `tool-ffmpeg`, `tool-ffmpeg-<variant>`, `tool-unrar` (ARCH 19.3)                                                                | tool               |                                                                                                                                                     |                                                                             |
| Launcher (M9)       | `links`                                                                                                                         | service            |                                                                                                                                                     | optional `containers`                                                       |
| Subtitles (M11)     | `subtitles`                                                                                                                     | service            | `subtitle.status`                                                                                                                                   | `subtitle.provider`, optional `media.library`                               |
|                     | `subs-opensubtitles`, `subs-subdl`, `subs-podnapisi`, and one per provider                                                      | service, on demand | `subtitle.provider`                                                                                                                                 |                                                                             |
|                     | `subs-sync`                                                                                                                     | service, on demand | `subtitle.sync`                                                                                                                                     |                                                                             |
|                     | `subtitles-wanted`, `subtitles-history`                                                                                         | view               |                                                                                                                                                     | `subtitle.status`                                                           |
| Audio tracks (M12)  | `audio-tracks`                                                                                                                  | service            | `audio.status`                                                                                                                                      | `flow.run`, optional `media.library`, `release.search`                      |
|                     | `audio-tracks-wanted`                                                                                                           | view               |                                                                                                                                                     | `audio.status`                                                              |
| File sharing (M13)  | `share`                                                                                                                         | service            | public short links                                                                                                                                  |                                                                             |
| Private (M10)       | `private`                                                                                                                       | service            | its own, not shared (privacy)                                                                                                                       |                                                                             |
| Notifications       | `notify-ntfy`, `notify-discord`, `notify-telegram`, `notify-email`, `notify-webhook`                                            | service            | `notify.channel`                                                                                                                                    |                                                                             |

Notes:

- The media managers are one module per kind: `movies`, `tv`, `music`, `books`. Each
  connects to its source application over its API (Radarr, Sonarr, Lidarr, Readarr; several
  instances allowed) and owns its own views, menu and settings (`02-FRONTEND.md` 4.4, 4.5).
  They share one pure client crate (`pf-arr-client`) and one web package of shared components
  (`web/packages/media-ui`), compiled into each module; they never depend on each other. In
  the catalog an entry reads "Movies (Radarr)"; when the native stack replaces the source
  (`08-NATIVE-MEDIA-STACK.md`), the module id, data and settings stay and only the source
  changes. `indexers` does the same for Prowlarr.
- The capabilities are named for the feature, not for arr. When native feature modules are
  built later (roadmap, README section 6), each provides the same capability and the views do
  not change. Planned native packs, one feature set each: `indexers` (search and definitions),
  `release-parser`, `custom-formats` and `quality-profiles`, `grabber` (decide and send to a
  download client), `importer`, `renamer`, `movies`, `tv`, `music`,
  `library-books`, `lists`, `subtitles`, `requests`, `blocklist`, `calendar-feed`.
- Acquiring things for existing media is always its own feature set: subtitles (M11) and
  alternative audio tracks (M12) are separate packs, and so is anything similar later
  (artwork, trailers, extras, lyrics, chapter data). None of them is part of `arr` or
  `convert`. They write to a library only through `pf-media-safety`, or hand the work to a
  `convert` flow.
- A download client adapter is a service because it holds a session and polls. Enable only
  the ones in use.
- The dashboard, the command palette and alert rules work across all packs without knowing
  them: widgets, `search` and metrics are declared in manifests.
- Installing a view offers to enable a provider when none is installed. Bundles ("Media
  starter", "Server basics") are catalog entries that enable a list of packs in one action;
  they contain no code.

## Shared patterns

### Module layout

```
modules/<id>/
  Cargo.toml              package pf-mod-<id>, one binary target
  module.json             static manifest: id, version, permissions, host_api, web_api (ARCH 3.5)
  src/
    main.rs               fn main() { pf_sdk::run(Module::new()) }
    module.rs             the Module impl: manifest, nav, widgets, settings, routes, start
    model.rs              domain types (Serialize, TS). The wire contract
    upstream/             one file per upstream API: DTOs (Deserialize) and a client
    normalize.rs          pure: upstream DTOs -> model types
    collector.rs          pollers: client -> normalize -> snapshot, metrics, store
    store.rs              SQL for this module's tables
    routes.rs             axum handlers
    migrations/           0001_init.sql ... included with include_str!
  tests/
    normalize.rs  collector.rs  routes.rs
  web/                    the module's front-end package (02-FRONTEND.md section 2)
```

Every module is a separate executable with its own database file. Nothing of it exists on
the server until it is enabled (ARCH sections 1 and 4). The `permissions` each `module.json`
declares:

| Module      | Permissions                                                               |
| ----------- | ------------------------------------------------------------------------- |
| `system`    | `host_proc`, `host_fs_read`                                               |
| `docker`    | `docker_socket`                                                           |
| `unraid`    | `network`                                                                 |
| `dashboard` | none                                                                      |
| `plex`      | `network`                                                                 |
| `downloads` | `network`                                                                 |
| `arr`       | `network`                                                                 |
| `convert`   | `media_write`, `spawn_process`, `network`                                 |
| `private`   | `network`                                                                 |
| `share`     | `public_http`, `share_store`, `host_fs_read` (browsable roots, read-only) |
| `links`     | `network` (only for optional status checks)                               |

### Connection-driven modules

`plex`, `downloads` and `arr` have zero or more connections. On `start` and on every
`<module>.connections` event, the module reconciles: one collector set per enabled
connection, each with a child `CancellationToken`. With no connection, pages show the
"Add a connection" empty state with the generic `ConnectionForm`.

Each connection has an entry in the module's snapshot map keyed by connection id, and its own
health component `"<module>:<connection name>"`.

### Standard endpoints every module with connections exposes

| Method | Path                      | Returns                                         |
| ------ | ------------------------- | ----------------------------------------------- |
| GET    | `/api/m/<id>/summary`     | Small cross-connection summary used by widgets  |
| GET    | `/api/m/<id>/connections` | Connections with status (wraps the kernel list) |

---

## M1. `system` (host telemetry)

**Purpose.** The server dashboard: CPU, memory, load, network, disk IO, filesystems,
temperatures, uptime. Works on any Linux host, not only Unraid.

**Data sources.** Text files under `PF_HOST_PROC` and `PF_HOST_SYS`, parsed by `pf-procfs`:

| File                                                    | Gives                                                                |
| ------------------------------------------------------- | -------------------------------------------------------------------- |
| `stat`                                                  | CPU time per core (delta between samples)                            |
| `meminfo`                                               | total, available, buffers, cached, swap, ZFS ARC is separate (below) |
| `loadavg`, `uptime`                                     | load 1/5/15, uptime                                                  |
| `net/dev`                                               | bytes and packets per interface (delta)                              |
| `diskstats`                                             | read and write bytes per block device (delta)                        |
| `mounts` plus `statvfs` under `PF_HOST_ROOT`            | filesystem usage                                                     |
| `cpuinfo`                                               | model name, core count                                               |
| `/sys/class/hwmon/*/temp*_input`, `name`, `temp*_label` | temperatures                                                         |
| `/sys/class/thermal/thermal_zone*/temp`                 | fallback temperatures                                                |
| `spl/kstat/zfs/arcstats` (if present)                   | ZFS ARC size, reported separately from "used"                        |

`pf-procfs` functions take `&str` and return structs. Rates are computed by a pure
`fn rates(prev: &Sample, next: &Sample) -> Rates`. Counter wrap and device removal are handled.

Filters (settings): ignore interfaces matching `lo`, `veth*`, `br-*`, `docker*`, `virbr*` by
default; ignore filesystems of type `tmpfs`, `overlay`, `squashfs`, `proc`, `sysfs`, `devtmpfs`.

**Tables.** None. History goes to kernel metrics.

**Collector.** One poller, active 2s, idle 15s, topic `system.stats`.

**Endpoints.** `GET /api/m/system/stats` (snapshot), `GET /api/m/system/info` (static: CPU
model, cores, kernel, hostname, total memory).

**Metrics.** `system.cpu` (percent), `system.cpu_core{core}`, `system.mem_used` (bytes),
`system.load1`, `system.net_rx{iface}` and `net_tx` (counters, bytes), `system.disk_read{dev}`
and `disk_write` (counters), `system.fs_used{mount}` (bytes), `system.temp{sensor}` (celsius).
To bound storage, per-core and per-device series are written every 10s, not every sample.

**Health.** `degraded` when procfs is unreadable, with a message that names the mount to add.

**Page.** Server, Overview: four `StatTile`s (CPU, memory, network, load) each with a ticker
and a 5 minute sparkline; per-core bars; memory breakdown; a `TimeSeries` chart with range
1h/6h/24h/7d/30d and a metric selector; filesystems as `Meter` rows; temperatures as a list
with thresholds. On Unraid the `unraid` module adds its own cards to this page through the
dashboard widget host (the Overview page is a fixed widget layout: `system.*` then `unraid.*`).

**Widgets.** `system.cpu` (S, M), `system.memory` (S, M), `system.network` (S, M),
`system.load` (S), `system.temps` (S, M), `system.filesystems` (M, L), `system.uptime` (S).

**Alerts (settings, defaults).** Notify when CPU temp is above 85C for 2 minutes, a
filesystem is above 90%, memory available is below 5% for 5 minutes.

**Tests.** Parser tests on fixture text for each file, including a 128 core `stat`, a missing
`MemAvailable`, a wrapped 32 bit counter and a vanished interface. Rate maths. Threshold
alerts with a fake clock (fires once, clears, fires again).

---

## M2. `docker` (containers)

**Purpose.** List, inspect and (when allowed) control containers. Feeds the app launcher.

**Data source.** The Docker Engine API through `bollard` at `PF_DOCKER_HOST`.

| Call                                                                      | Use                                                      |
| ------------------------------------------------------------------------- | -------------------------------------------------------- |
| list containers (all)                                                     | id, names, image, state, status, ports, labels, created  |
| container stats (one shot, no stream, per running container, 8 at a time) | CPU percent, memory, network, block IO                   |
| events stream (filtered to container events)                              | immediate refresh on start, stop, die, health            |
| inspect (on demand)                                                       | mounts, env keys (values hidden), restart policy, health |
| logs (follow, tail N)                                                     | log viewer                                               |
| start, stop, restart, pause, unpause                                      | actions                                                  |
| image inspect and distribution inspect (later)                            | update available                                         |

Unraid labels read when present: `net.unraid.docker.webui`, `net.unraid.docker.icon`,
`net.unraid.docker.managed`. `[IP]` and `[PORT:n]` placeholders in the WebUI label are
resolved against the request host and the container's published port.

CPU percent uses the standard Docker preset from two samples
(`cpu_delta / system_delta * online_cpus * 100`). Put it in a pure function with tests.

**Tables.** `docker_seen (name TEXT PRIMARY KEY, first_seen INTEGER, last_state TEXT,
last_change INTEGER, restarts_24h INTEGER)` to detect restart loops.

**Collectors.** List: active 5s, idle 30s, plus event-driven refresh. Stats: active 5s, idle
60s. Topics `docker.containers`, `docker.stats`, `docker.badge` (`count` of unhealthy or
restarting containers, tone `warn` or `error`).

**Endpoints.**

| Method | Path                                         | Role   | Notes                                          |
| ------ | -------------------------------------------- | ------ | ---------------------------------------------- |
| GET    | `/api/m/docker/containers`                   | viewer | snapshot with latest stats merged              |
| GET    | `/api/m/docker/containers/{name}`            | viewer | inspect; env values are never returned         |
| GET    | `/api/m/docker/containers/{name}/logs?tail=` | admin  | SSE stream of lines; logs can contain secrets  |
| POST   | `/api/m/docker/containers/{name}/{action}`   | admin  | `start`, `stop`, `restart`, `pause`, `unpause` |

**Safety.** Setting `allow_control` (default off). When off, action routes return 403
`control_disabled` and the UI hides the buttons. Stop and restart ask for confirmation.
The platform's own container cannot be stopped from the UI. Every action is audited.

**Metrics.** `docker.cpu{container}`, `docker.mem{container}` every 30s; `docker.running`
(count).

**Pages.** Server, Docker. View Containers: `DataTable` with icon, name, image, state dot,
uptime, CPU and memory mini bars, ports, a WebUI link, row actions. Filter chips: running,
stopped, unhealthy. Clicking a row opens a `Sheet` with details, a 1h CPU/memory chart, and a
log tail. View Stats: sortable resource table and a stacked area chart of the top 8.

**Widgets.** `docker.summary` (S: running, stopped, unhealthy), `docker.top` (M, L: top
containers by CPU or memory), `docker.container` (S, configured with one container: state,
CPU, memory, quick restart).

**Tests.** `bollard` is hidden behind a small trait `DockerApi` with a fake implementation
fed from `fixtures/docker/*.json`. Tests: normalize, CPU preset, label resolution, restart
loop detection, action guard (viewer 403, `allow_control` off 403, self-stop refused), audit
row written.

---

## M3. `unraid`

**Purpose.** Array, parity, disks, pools, shares, VMs and Unraid notifications.

**Data source.** The official Unraid GraphQL API at `<base>/graphql`, header `x-api-key`.
Built into Unraid 7.2 and later; earlier versions need the Unraid Connect plugin. One
connection kind `unraid` (`multiple: false`), field `api_key` (secret).

**The schema is not specified in this plan on purpose.** It differs between Unraid versions.
The first task (P2.5) is:

1. The owner runs `cargo xtask capture-fixtures unraid`, which sends the standard GraphQL
   introspection query and a set of read queries, and saves `fixtures/unraid/schema.json`
   plus one response file per query.
2. Until that exists, write queries against the published schema in the `unraid/api`
   repository on GitHub, and mark fixtures `_synthetic`.
3. Queries are plain `.graphql` files in `modules/unraid/src/queries/`, loaded with
   `include_str!`. A test parses each query and checks every field against
   `fixtures/unraid/schema.json`, so a schema change is caught by a test, not at runtime.
4. At connect time the module runs a small capability probe (which root fields exist) and
   stores it. Pages hide sections the server does not support instead of erroring.

**Domain model (what the pages need; map whatever the schema provides onto this).**

```rust
pub struct UnraidOverview { pub version: String, pub hostname: String, pub uptime_s: u64,
    pub array: ArrayState, pub parity: ParityStatus, pub capacity: Capacity,
    pub pools: Vec<PoolSummary>, pub ups: Option<UpsStatus>, pub unread_alerts: u32 }
pub enum ArrayState { Started, Stopped, Starting, Stopping, Unknown }
pub struct ParityStatus { pub running: bool, pub paused: bool, pub progress: Option<f32>,
    pub speed_bytes_s: Option<u64>, pub eta_s: Option<u64>, pub errors: Option<u64>,
    pub last_check_at: Option<i64>, pub last_duration_s: Option<u64>, pub last_errors: Option<u64> }
pub struct Disk { pub id: String, pub name: String, pub role: DiskRole /* Parity|Data|Cache|Flash|Unassigned */,
    pub device: Option<String>, pub model: Option<String>, pub serial_masked: Option<String>,
    pub size: u64, pub used: Option<u64>, pub free: Option<u64>, pub fs: Option<String>,
    pub temp_c: Option<f32>, pub spun_down: Option<bool>, pub status: DiskStatus /* Ok|Warning|Error|Disabled|Missing */,
    pub errors: u64, pub smart_ok: Option<bool>, pub read_bytes: Option<u64>, pub write_bytes: Option<u64> }
pub struct Share { pub name: String, pub comment: Option<String>, pub size: Option<u64>, pub used: Option<u64>,
    pub free: Option<u64>, pub cache_mode: Option<String>, pub exported: Option<bool> }
pub struct Vm { pub id: String, pub name: String, pub state: VmState }
pub struct UnraidAlert { pub id: String, pub at: i64, pub level: Level, pub subject: String, pub description: String }
```

**Collectors.** Overview and array: active 5s, idle 30s (`unraid.overview`, `unraid.disks`).
Shares: 60s/300s (`unraid.shares`). VMs: 10s/60s (`unraid.vms`). Alerts: 30s/120s
(`unraid.alerts`, `unraid.badge`). New Unraid alerts are mirrored into the platform notifications
with `dedupe_key = "unraid:<id>"`. A later task may replace polling with GraphQL
subscriptions over WebSocket; the snapshot interface stays the same.

Reading disk temperature must not spin up a sleeping disk. Use only what the API reports and
show "asleep" when a disk is spun down.

**Metrics.** `unraid.array_used` (bytes), `unraid.disk_temp{disk}`, `unraid.disk_used{disk}`,
`unraid.pool_used{pool}`, `unraid.parity_speed`, `unraid.ups_load`, `unraid.ups_runtime`.

**Endpoints.** `GET overview`, `disks`, `shares`, `vms`, `alerts`, `capabilities`.
`POST vms/{id}/{start|stop|pause|resume}` (admin, setting `allow_vm_control`, default off).
`POST alerts/{id}/archive` (admin). Array start/stop and parity check control are **not**
built in this plan: they are destructive or long running and need the owner's explicit go.

**Tables.** `unraid_parity_history (id, started_at, finished_at, duration_s, speed_bytes_s,
errors, status)` filled when a check finishes (state machine over `ParityStatus`).

**Pages.**

- Server, Array. View Disks: a table grouped by role with status dot, temperature (coloured
  by thresholds 45C warn, 55C error; configurable), usage `Meter`, errors, spin state. Row
  click opens a `Sheet` with a 30 day temperature and usage chart. View Pools: a card per
  pool. View Parity: current status with a transform-based progress bar, history table, a
  duration trend chart.
- Server, Shares: table with usage meters, sorted by used.
- Server, VMs: cards with state and actions.
- Server, Alerts: list with level filter, archive action.
- Cards added to Server, Overview: array capacity donut, parity status, UPS.

**Widgets.** `unraid.array` (S, M: state, capacity, disk status counts), `unraid.parity` (S,
M), `unraid.disks_temp` (M, L: heat strip, one cell per disk), `unraid.pools` (S, M),
`unraid.ups` (S), `unraid.alerts` (M).

**Alerts (settings).** Disk status changes to Warning or Error; disk temperature thresholds;
parity check finished with errors; array not Started; pool above 90%.

**Tests.** Query files validate against the schema fixture. Normalize tests from response
fixtures, including a stopped array, a missing disk, a spun-down disk, a running parity check
and no UPS. Parity state machine. Alert mirroring is idempotent. Capability probe hides VMs
when the field is absent.

---

## M4. `dashboard`

**Purpose.** The Home page. Hosts widgets from every enabled module.

**Tables.** `dashboard_layouts (user_id INTEGER PRIMARY KEY, layout_json TEXT NOT NULL,
updated_at INTEGER NOT NULL)`.

**Endpoints.** `GET /api/m/dashboard/layout` (returns the stored layout with unknown or
disabled widgets filtered, or a generated default), `PUT layout` (validates widget ids and
sizes against the manifest), `POST layout/reset`.

**Default layout.** Built from enabled modules in this order: `unraid.array`, `system.cpu`,
`system.memory`, `system.network`, `docker.summary`, `unraid.parity`, `unraid.disks_temp`,
`plex.now_playing`, `downloads.speed`, `movies.queue`, `movies.calendar`, `tv.calendar`, `convert.queue`,
`links.apps`. Missing ones are skipped.

**Page.** `02-FRONTEND.md` section 8. The module has no collector and no upstream.

**Tests.** Default layout generation for several module sets. Validation rejects unknown ids
and unsupported sizes. A disabled module's widgets are filtered on read and kept in storage.

---

## M5. `plex` (analytics)

**Purpose.** Tautulli-style analytics from Plex, kept in the platform's own tables.

**Data source.** Plex Media Server HTTP API. Header `X-Plex-Token`, `Accept: application/json`,
plus `X-Plex-Client-Identifier` (a UUID stored in settings) and `X-Plex-Product: the platform`.
Connection kind `plex` (`multiple: true`), field `token` (secret).

| Endpoint                                                                          | Use                                         |
| --------------------------------------------------------------------------------- | ------------------------------------------- |
| `GET /identity`                                                                   | connection test: machine id, version        |
| `GET /status/sessions`                                                            | live sessions (the core input)              |
| `GET /library/sections`                                                           | libraries                                   |
| `GET /library/sections/{id}/all?X-Plex-Container-Start=0&X-Plex-Container-Size=0` | item counts (total in the container header) |
| `GET /status/sessions/history/all?sort=viewedAt:desc` (paged)                     | optional one-time backfill of history       |
| `GET /statistics/bandwidth?timespan=6`                                            | LAN and WAN bandwidth                       |
| `GET /statistics/resources?timespan=6`                                            | Plex process CPU and memory                 |
| `GET /accounts`                                                                   | account id to name                          |
| `GET /photo/:/transcode?...`                                                      | posters, through the kernel image proxy     |

**The session state machine (pure, the heart of the module).**

```rust
pub struct Observation { pub at: i64, pub sessions: Vec<LiveSession> }   // one poll
pub enum Effect { PlayStarted(Play), PlayUpdated(PlayPatch), PlayEnded { key: PlayKey, at: i64, watched_ms: u64, paused_ms: u64 } }
pub fn step(state: Tracker, obs: Observation) -> (Tracker, Vec<Effect>);
```

Rules: a play is identified by `(server, session_key, rating_key)`. A new key starts a play.
While a session is `playing`, add the elapsed time since the previous observation to
`watched_ms` (cap one step at 3 poll intervals to survive gaps). While `paused`, add to
`paused_ms`. A key absent for two consecutive observations ends the play at the last time it
was seen. A change of `rating_key` under the same `session_key` ends one play and starts
another (next episode). A play with `watched_ms` under 60s is stored with `counted = 0`. On
start-up, open plays left in the table from a previous run are closed at their `last_seen_at`.

Read the prior app's `src/lib/server/plex/sessions.ts`, `transcodes.ts` and their tests and
`__fixtures__` first; port the normalisation of stream decisions and reuse the fixtures.

**Tables.**

```sql
CREATE TABLE plex_plays (
  id INTEGER PRIMARY KEY, connection_id INTEGER NOT NULL, session_key TEXT NOT NULL, rating_key TEXT NOT NULL,
  account_id TEXT, user TEXT NOT NULL, media_type TEXT NOT NULL,          -- movie | episode | track | other
  title TEXT NOT NULL, parent_title TEXT, grandparent_title TEXT, year INTEGER, library TEXT,
  thumb TEXT, duration_ms INTEGER,
  started_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, ended_at INTEGER,
  watched_ms INTEGER NOT NULL DEFAULT 0, paused_ms INTEGER NOT NULL DEFAULT 0, progress_pct REAL,
  counted INTEGER NOT NULL DEFAULT 1,
  player TEXT, platform TEXT, product TEXT, device TEXT, location TEXT,   -- lan | wan
  decision TEXT NOT NULL,                -- direct_play | direct_stream | transcode
  video_decision TEXT, audio_decision TEXT, subtitle_decision TEXT, transcode_reason TEXT, hw_transcode INTEGER,
  source_resolution TEXT, stream_resolution TEXT, source_video_codec TEXT, stream_video_codec TEXT,
  source_audio_codec TEXT, stream_audio_codec TEXT, source_audio_channels INTEGER, hdr TEXT,
  bitrate_kbps INTEGER, bandwidth_kbps INTEGER, container TEXT);
CREATE INDEX plex_plays_started ON plex_plays (started_at DESC);
CREATE INDEX plex_plays_user ON plex_plays (user, started_at DESC);
CREATE INDEX plex_plays_open ON plex_plays (connection_id, ended_at) WHERE ended_at IS NULL;
CREATE TABLE plex_library_stats (connection_id INTEGER NOT NULL, section_id TEXT NOT NULL, at INTEGER NOT NULL,
  title TEXT NOT NULL, kind TEXT NOT NULL, items INTEGER NOT NULL, child_items INTEGER,
  PRIMARY KEY (connection_id, section_id, at)) WITHOUT ROWID;
```

**Collectors.** Sessions: active 5s, idle 20s (must run while idle too, history depends on
it), topics `plex.sessions`, `plex.badge` (`count` of streams). Libraries: hourly, one stats
row per section per day. Bandwidth and resources: 60s into metrics.

**Metrics.** `plex.streams`, `plex.transcodes`, `plex.bandwidth_lan`, `plex.bandwidth_wan`,
`plex.cpu`, `plex.mem`.

**Endpoints.** All take `?connection=&from=&to=` where relevant.

| Path                              | Returns                                                                                                                                    |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `GET sessions`                    | live sessions snapshot (enriched with the open play row)                                                                                   |
| `GET history?user=&type=&cursor=` | plays, newest first                                                                                                                        |
| `GET stats/overview`              | plays, hours, unique users, peak concurrent, direct play share, vs previous period                                                         |
| `GET stats/by_day`                | per day: plays, hours, split by media type                                                                                                 |
| `GET stats/by_hour_weekday`       | 7x24 heat map of hours watched                                                                                                             |
| `GET stats/top?by=user            | title                                                                                                                                      | show | platform | player | library&limit=` | ranked rows with plays and hours |
| `GET stats/quality`               | decision split, transcode reasons, source vs stream resolution matrix, HDR, audio                                                          |
| `GET libraries`                   | sections with counts and 90 day growth                                                                                                     |
| `POST backfill` (admin)           | enqueues job `plex.backfill` (imports Plex's own history, `counted` by Plex's rules, de-duplicated on `(account, rating_key, started_at)`) |

Aggregations run in SQL on `plex_plays` with `counted = 1`. Day boundaries use the server's
configured timezone (kernel setting `timezone`, default from `TZ`).

**Pages.** Media, Plex. Now Playing: session cards (poster, title, user, player, progress
bar that moves with ticks, a decision badge, bitrate, LAN or WAN). History: virtualized table
with filters. Users: ranked list, click for a user sheet. Libraries: cards with growth
sparklines. Quality: decision donut, transcode reasons `BarList`, resolution matrix.
An overview strip (four `StatTile`s with deltas against the previous period) sits above every
view, with a range picker (24h, 7d, 30d, 90d, 1y).

**Widgets.** `plex.now_playing` (M, L), `plex.streams` (S: count and transcodes),
`plex.activity` (M: 30 day bars), `plex.top_users` (S, M), `plex.recent` (M).

**Privacy setting.** `mask_usernames` (default off) replaces names with "User 1..n" for
viewers.

**Tests.** State machine sequences: start, pause and resume, stop, next episode, a poll gap,
a restart with open plays, a short play, two users on the same item. Normalize from session
fixtures: direct play, direct stream, software and hardware transcode, audio only transcode,
a music track, a live TV session (stored as `other`). Aggregation queries on a seeded table
with known answers, including a timezone boundary.

---

## M6. `downloads` (usenet and torrent analytics)

**Purpose.** Read every download client (Usenet and torrent) and provide live item details and
analytics to the media modules. **The owner does not interact with this module directly** (owner
requirement, `02-FRONTEND.md` 4.6): there is no Downloads entry in the sidebar by default. Its
data surfaces in the Activity view of Movies, TV Shows, Music and Books, and its client
connections appear in their Settings under "Download clients".

**Adapters.** One trait, one file per client under `upstream/`.

```rust
#[async_trait]
pub trait DownloadClient: Send + Sync {
    fn protocol(&self) -> Protocol;                       // Usenet | Torrent
    async fn test(&self) -> Result<ClientInfo, ApiError>; // version, name
    async fn snapshot(&self) -> anyhow::Result<ClientSnapshot>;
    async fn completed_since(&self, cursor: Option<String>) -> anyhow::Result<(Vec<Completed>, Option<String>)>;
    async fn act(&self, action: ClientAction) -> Result<(), ApiError>;   // PauseAll | ResumeAll | Pause(id) | Resume(id) | SetSpeedLimit
}
pub struct ClientSnapshot { pub down_bps: u64, pub up_bps: u64, pub paused: bool, pub speed_limit_bps: Option<u64>,
    pub total_down: Option<u64>, pub total_up: Option<u64>,      // lifetime counters when the client has them
    pub free_space: Option<u64>, pub items: Vec<QueueItem>, pub servers: Vec<ServerVolume>, pub trackers: Vec<TrackerStat> }
pub struct QueueItem { pub id: String, pub name: String, pub category: Option<String>, pub state: ItemState,
    pub size: u64, pub done: u64, pub down_bps: u64, pub up_bps: u64, pub eta_s: Option<u64>,
    pub ratio: Option<f32>, pub seeds: Option<u32>, pub peers: Option<u32>, pub tracker: Option<String>,
    pub added_at: Option<i64>, pub message: Option<String> }
pub enum ItemState { Queued, Downloading, Paused, Verifying, Repairing, Extracting, Seeding, Completed, Stalled, Failed }
```

| Kind           | API                                                                                                                                           | Notes                                                                                           |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `sabnzbd`      | `GET /api?output=json&apikey=&mode=queue`, `history`, `server_stats`, `fullstatus`, `version`                                                 | `server_stats` gives per-server totals for the usenet server view                               |
| `nzbget`       | JSON-RPC at `/jsonrpc` with basic auth: `status`, `listgroups`, `history`, `servervolumes`, `version`                                         | sizes arrive as Lo/Hi pairs or MB fields; combine in normalize                                  |
| `qbittorrent`  | `POST /api/v2/auth/login` (cookie), `GET /api/v2/sync/maindata?rid=`, `/api/v2/transfer/info`, `/api/v2/torrents/info`, `/api/v2/app/version` | keep the session cookie; re-login on 403; `sync/maindata` is incremental, keep the merged state |
| `transmission` | `POST /transmission/rpc`: `session-get`, `session-stats`, `torrent-get`                                                                       | first call returns 409 with `X-Transmission-Session-Id`; resend with it                         |
| `deluge`       | JSON-RPC at `/json`: `auth.login`, `web.update_ui`                                                                                            | build last; skip if the owner does not use it                                                   |

Read the prior app's `src/lib/server/download-usage/` (`nzbget.ts`, `report.ts`, `snapshot.test.ts`)
and `src/lib/server/downloadClients/` for field handling and edge cases already solved.

**Completion detection (pure).** Prefer the client's history API (`completed_since`). For
torrent clients without one, a pure tracker compares consecutive snapshots: an item whose
`done` reaches `size`, or whose state moves to `Seeding` or `Completed`, emits `Completed`
once (remembered in `downloads_seen`).

**Tables.**

```sql
CREATE TABLE downloads_completed (
  id INTEGER PRIMARY KEY, connection_id INTEGER NOT NULL, protocol TEXT NOT NULL, client_item_id TEXT NOT NULL,
  name TEXT NOT NULL, category TEXT, size INTEGER NOT NULL, completed_at INTEGER NOT NULL,
  duration_s INTEGER, avg_bps INTEGER, status TEXT NOT NULL,        -- completed | failed
  fail_reason TEXT, source TEXT,                                    -- indexer (usenet) or tracker host (torrent)
  UNIQUE (connection_id, client_item_id));
CREATE INDEX downloads_completed_at ON downloads_completed (completed_at DESC);
CREATE TABLE downloads_seen (connection_id INTEGER NOT NULL, client_item_id TEXT NOT NULL, first_seen INTEGER NOT NULL,
  completed INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (connection_id, client_item_id)) WITHOUT ROWID;
CREATE TABLE downloads_torrent_daily (connection_id INTEGER NOT NULL, day INTEGER NOT NULL, tracker TEXT NOT NULL,
  uploaded INTEGER NOT NULL, downloaded INTEGER NOT NULL, torrents INTEGER NOT NULL, seeding_size INTEGER NOT NULL,
  PRIMARY KEY (connection_id, day, tracker)) WITHOUT ROWID;
CREATE TABLE downloads_usenet_daily (connection_id INTEGER NOT NULL, day INTEGER NOT NULL, server TEXT NOT NULL,
  bytes INTEGER NOT NULL, articles_ok INTEGER, articles_failed INTEGER,
  PRIMARY KEY (connection_id, day, server)) WITHOUT ROWID;
```

**Collectors.** Snapshot per connection: active 2s, idle 30s (`downloads.queue`,
`downloads.badge` with the active count; tone `warn` when any item is `Failed` or `Stalled`).
History per connection: 60s. Daily rollups: every 15 minutes, upsert today's row from
lifetime counters (delta maths as in kernel counters).

**Metrics.** `downloads.down{conn}`, `downloads.up{conn}` (bytes_per_sec gauges),
`downloads.bytes_down{conn}`, `downloads.bytes_up{conn}` (counters), `downloads.queue_size{conn}`,
`downloads.queue_bytes{conn}`, `downloads.free_space{conn}`.

**Endpoints.** `GET queue` (merged snapshot, filter by protocol and connection),
`GET history`, `GET stats/overview?from=&to=` (volume, count, success rate, average speed,
peak speed, split by protocol), `GET stats/by_day`, `GET stats/by_category`,
`GET stats/usenet/servers`, `GET stats/torrents/trackers` (uploaded, downloaded, ratio,
seeding size, torrent count), `GET stats/torrents/ratio` (overall ratio trend),
`POST connections/{id}/{pause|resume}` and `POST items/{conn}/{id}/{pause|resume}` (admin,
audited).

**Pages.** None by default. The queue detail and the analytics are components in
`web/packages/media-ui`, used by the Activity view of each media module (Queue, History and
Analytics, `02-FRONTEND.md` 4.6): speed tiles with tickers and a flowing sparkline, a 30 day
volume chart split by protocol, free space meters, per-server and per-tracker tables, ratio and
seeding trends, stalled and failed lists. The optional view packs `downloads-queue`,
`downloads-usenet`, `downloads-torrents` and `downloads-history` render the same components as
standalone pages for an admin who wants them.

**Scoping.** Every queue item and every completed download carries its download id and category.
The API takes a `scope` (module id, or all) and the hub resolves it by joining the source
application's queue and history on download id, falling back to the category mapped in
Settings. Analytics queries accept the same scope.

**Settings (contributed to each media module's Settings view).** Client connections with test
buttons, the category for each module, and "Detect from the source application"

**Widgets.** `downloads.speed` (S, M), `downloads.queue` (M, L), `downloads.volume` (M),
`downloads.ratio` (S), `downloads.free_space` (S).

**Tests.** Per adapter: fixture-driven `snapshot` and `completed_since` against `wiremock`,
including auth flows (qBittorrent re-login, Transmission 409 handshake, NZBGet Lo/Hi sizes,
SABnzbd paused queue). Completion tracker sequences. Daily rollup with a counter reset.
Action guard and audit.

---

## M7. `movies`, `tv`, `music`, `books`, `indexers` (the starr modules)

**Purpose.** One module per kind of media, each shown in the sidebar under its own name
(Movies, TV Shows, Music, Books) with the menu Library, Activity, Wanted, Settings
(`02-FRONTEND.md` 4.4), and each keeping its own settings (4.5). Installing the module gives
the sidebar entry. `indexers` is the same for Prowlarr: Indexers, Activity, Settings.

**Structure.** One module template and one pure client crate serve all four kinds. What differs
per kind is a small adapter: `movies` (Radarr, API `/api/v3`), `tv` (Sonarr, `/api/v3`),
`music` (Lidarr, `/api/v1`), `books` (Readarr, `/api/v1`). Each module:

- connects to one or more instances of its source (a connection per instance; instances show
  as chips, not separate sidebar entries);
- provides the `media.*` capabilities for its own kind, so the dashboard widgets, the
  command palette and other modules work with it, and later with the native source;
- contributes Settings sections (Connections, Display, Alerts, Source, About) and accepts
  more from other packs through `settings.section`;
- exposes its own settings, saved filters and view preferences only in its own Settings view.

The rest of this section describes the shared behaviour; where it says "arr" read "the
module's source application".

**Data source.** The arr HTTP APIs, header `X-Api-Key`. Connection kinds `sonarr`, `radarr`
(API base `/api/v3`), `lidarr`, `prowlarr` (API base `/api/v1`). All `multiple: true`.

The prior app serves compatible APIs. To add it, create a `sonarr` connection with base URL
`<prior-app>/api/sonarr` and a `radarr` connection with `<prior-app>/api/radarr` (routes are
in `src/routes/api/sonarr/api/v3` and `src/routes/api/radarr`; enable "arr compatibility" in
The prior app settings first). The `test_connection` step must tolerate endpoints the compat layer
does not implement: treat 404 or 501 on an optional endpoint as "capability absent".

| Endpoint (relative to the API base)                                  | Use                     | Kinds                  |
| -------------------------------------------------------------------- | ----------------------- | ---------------------- |
| `GET /system/status`                                                 | test, version, app name | all                    |
| `GET /health`                                                        | health messages         | all                    |
| `GET /diskspace`, `GET /rootfolder`                                  | free space              | sonarr, radarr, lidarr |
| `GET /queue?page=&pageSize=&includeUnknown...=true`                  | queue                   | sonarr, radarr, lidarr |
| `GET /calendar?start=&end=&unmonitored=false`                        | upcoming                | sonarr, radarr, lidarr |
| `GET /wanted/missing?page=&pageSize=&sortKey=`                       | missing                 | sonarr, radarr, lidarr |
| `GET /wanted/cutoff?page=&pageSize=`                                 | cutoff unmet            | sonarr, radarr, lidarr |
| `GET /history?page=&pageSize=&sortKey=date&sortDirection=descending` | history                 | sonarr, radarr, lidarr |
| `GET /series`, `GET /movie`, `GET /artist`                           | library statistics      | per kind               |
| `GET /qualityprofile`                                                | profile names           | sonarr, radarr, lidarr |
| `POST /command` with `{ "name": ... }`                               | actions                 | sonarr, radarr, lidarr |
| `DELETE /queue/{id}?removeFromClient=&blocklist=`                    | remove a queue item     | sonarr, radarr, lidarr |
| `GET /indexer`, `GET /indexerstats`, `GET /indexerstatus`            | indexer statistics      | prowlarr               |

Command names (verify against each app's documentation before use): Sonarr `MissingEpisodeSearch`,
`SeriesSearch`, `EpisodeSearch`, `RefreshSeries`, `RssSync`; Radarr `MissingMoviesSearch`,
`MoviesSearch`, `RefreshMovie`, `RssSync`; Lidarr `MissingAlbumSearch`, `AlbumSearch`,
`RefreshArtist`, `RssSync`.

**Design.** One `ArrClient` with a `Kind` and per-kind DTOs. `normalize.rs` maps them to a
unified model:

```rust
pub enum MediaKind { Movie, Episode, Album }
pub struct QueueEntry { pub connection_id: i64, pub id: i64, pub kind: MediaKind, pub title: String, pub subtitle: Option<String>,
    pub quality: Option<String>, pub size: u64, pub size_left: u64, pub status: QueueStatus, pub tracked_state: Option<String>,
    pub protocol: Option<String>, pub client: Option<String>, pub indexer: Option<String>, pub eta: Option<i64>,
    pub warnings: Vec<String>, pub poster: Option<String> }
pub struct CalendarEntry { pub connection_id: i64, pub kind: MediaKind, pub title: String, pub subtitle: Option<String>,
    pub at: i64, pub has_file: bool, pub monitored: bool, pub release_type: Option<String>, pub poster: Option<String> }
pub struct MissingEntry { /* title, subtitle, aired_at, monitored, connection_id, item ids for the search command */ }
pub struct HistoryEntry { /* at, event (grabbed|imported|failed|deleted|renamed), title, quality, source, connection_id */ }
pub struct LibraryStats { pub connection_id: i64, pub kind: MediaKind, pub items: u32, pub monitored: u32,
    pub files: u32, pub missing: u32, pub size_on_disk: u64, pub by_quality: Vec<(String, u32)>, pub by_root: Vec<(String, u64)> }
```

Read the prior app's `src/lib/server/arr/` (`queue.ts`, `queueStatus.ts`, `calendar.ts`, `wanted.ts`,
`history.ts`, `seriesShape.ts`, `movieShape.ts`) for the exact upstream field meanings, and
reuse `src/lib/server/migration/fixtures/sonarr/*.json` as fixtures.

**Tables.** `<module>_library_daily (connection_id, day, items, monitored, files, missing,
size_on_disk, PRIMARY KEY (connection_id, day))` for growth charts. Everything else is
snapshots in memory.

**Collectors (per connection).** Queue: active 5s, idle 60s (`<module>.queue`, `<module>.badge` with the
queue count; tone `warn` when any entry has warnings). Health: 60s/300s, mirrored into kernel
health as component `arr:<name>`. Calendar (next 14 days and previous 2): 5 min. Missing
(first 200) and cutoff counts: 10 min. History (last 200): 60s/300s. Library stats: 30 min
(the full `/series` or `/movie` list can be tens of megabytes: stream-parse into counters with
`serde_json::Deserializer`, do not keep the list). Disk space: 5 min. Prowlarr stats: 10 min.

**Metrics.** `<module>.queue_size{conn}`, `<module>.missing{conn}`, `<module>.library_size{conn}`
(bytes). `indexers`: `indexers.grabs{indexer}`, `indexers.failures{indexer}`,
`indexers.response_ms{indexer}`.

**Endpoints.** `GET queue`, `calendar?from=&to=`, `missing`, `history`, `stats`, `health`,
`diskspace`, `indexers`. Actions (admin, audited): `POST connections/{id}/search-missing`,
`POST connections/{id}/rss-sync`, `POST missing/search` (body: connection id and item ids),
`DELETE queue/{conn}/{id}?blocklist=`.

**Pages.** Each module follows the module menu (`02-FRONTEND.md` 4.4):

- **Library** (named Movies, TV Shows, Artists or Books). Poster grid and table modes, plus a
  calendar mode (upcoming and recent, coloured by "have file"); filters (monitored, missing,
  quality, instance, year, genre), sort, search; "Add new" opens a sheet that searches the
  source's lookup, shows whether an item already exists, and adds it with root folder,
  quality profile and monitor options. Item detail by drill-in with files, history and actions
  (search, refresh, monitor, delete with confirmation). Library statistics (items, missing,
  size, quality distribution, growth, disk space) sit in a collapsible header.
- **Activity.** Queue (progress, status, warnings, remove with blocklist option), History
  (event filter) and Blocklist.
- **Wanted.** Missing and Cutoff unmet, select and "Search selected", "Search all".
- **Settings.** The module's own Settings view (`02-FRONTEND.md` 4.5): Connections, Display,
  Alerts, Source, About.
- `indexers`: Indexers (per-indexer grabs, queries, failure rate, average response time,
  status), Activity (history of searches), Settings.

**Widgets** (each module declares its own, prefixed with its id): `<module>.queue` (M, L),
`<module>.calendar` (M, L: next 7 days), `<module>.missing` (S), `<module>.library` (S, M:
totals and size), `<module>.health` (S).

**Tests.** Normalize per kind from fixtures (season pack, a movie with no file, an album; a
queue item with `trackedDownloadStatus` warning; a paged response). Streaming library stats on
a large generated fixture stays under a memory bound. The prior app compat: optional endpoints
returning 404 do not degrade health. Actions: correct command body per kind, guard, audit.

---

## M8. `convert`

Superseded by `05-CONVERT.md`, which is the specification for flow-based file processing with
The reference product parity and the media safety contract.

---

## M9. `links` (app launcher)

**Purpose.** Tools, Apps: a launcher for every other web app on the server.

**Sources.** Manual entries, and automatic entries from containers that carry a WebUI label.
The module does not depend on `docker`: it subscribes to the `docker.containers` topic through
the host API. The hub keeps the last event per topic and replays it to a new subscriber. With `docker` off, only manual entries show.

**Tables.** `links_items (id INTEGER PRIMARY KEY, title TEXT NOT NULL, url TEXT NOT NULL,
icon TEXT, grp TEXT, sort INTEGER NOT NULL, open_mode TEXT NOT NULL CHECK (open_mode IN
('tab','frame')), source TEXT NOT NULL CHECK (source IN ('manual','docker')), source_key TEXT,
hidden INTEGER NOT NULL DEFAULT 0, UNIQUE (source, source_key))`.

**Endpoints.** `GET items`, `POST`, `PUT {id}`, `DELETE {id}`, `POST reorder`,
`GET status` (optional reachability: a HEAD request every 60s per link when the setting
`check_status` is on).

**Page.** A grid of app tiles with icon, title, status dot, grouped. `tab` opens a new tab.
`frame` opens `/tools/apps/{id}` with the app in an iframe under the platform top bar; if the
frame fails to load (the app forbids framing), show a clear message with an "Open in new tab"
button. Edit mode to add, hide, regroup and reorder.

**Widgets.** `links.apps` (M, L, XL: icon grid), `links.favorites` (S, M).

**Tests.** Docker label sync adds, updates and removes automatic entries and never touches
manual ones or user edits to title, group and hidden. URL validation (http and https only).

---

## M10. `private` (Whisparr, browse and download)

**Purpose.** A separate, locked space for an adult library: browse and search scenes, movies,
performers and studios; add items for download through Whisparr; follow the queue and history;
optionally browse the organised library through Stash. The module is a client of the owner's
own Whisparr and Stash. It does not scrape sites or download anything itself.

**Privacy rules (each has a test).**

1. Admin only, and adults only by intent: the pack is hidden from the catalog until an admin
   turns on "Show private modules" in Settings, and its routes require the `admin` role plus
   the space lock.
2. Space lock: the Private space requires re-authentication (password or passkey, or a PIN
   set for this purpose) on entry and again after 5 minutes of inactivity. The lock state is
   server side, per session.
3. Nothing leaves the space. Its items never appear on the dashboard, in global search, in the
   command palette, in notifications, in the Activity page, in other modules' widgets or in
   shared or kiosk dashboards. It provides no capability to other modules and publishes no
   topic readable outside its own pages (role-filtered topics under `private.*`).
4. Neutral naming outside the space: the nav label, the module name in logs and error codes
   (`PRIV-...`), and the browser tab title are "Private". Log events never contain titles,
   performer names or file names from this module; they carry internal ids only.
5. Discreet mode (default on): images are blurred until hovered or tapped, and a keyboard
   shortcut hides the space instantly and locks it.
6. Images are fetched through the host image proxy with `Cache-Control: no-store` and are
   excluded from the service worker cache.
7. Its own database and its own connections, as with every module. "Delete data" removes
   everything.

**Data sources.**

Whisparr comes in two generations with different models. Confirmed from the Whisparr source
on GitHub: version 2 is based on Sonarr and focuses on studios (series and episodes; routes
under `series`, lookup at `series/lookup?term=`); version 3 (repository `Whisparr-Eros`) is
based on Radarr and focuses on scenes while also supporting movies. Version 3 API facts read
from source:

| Route (relative to the API base)                                                                                                                                                                                               | Use                                                      |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------- |
| `GET movie/lookup?term=&itemType=`                                                                                                                                                                                             | search metadata to add; `itemType` is `movie` or `scene` |
| `GET movie/lookup/tmdb?tmdbId=`, `/tpdb?tpdbId=`, `/imdb?imdbId=`                                                                                                                                                              | lookup by id                                             |
| `GET movie?tmdbId=&tpdbId=&stashId=&excludeLocalCovers=`                                                                                                                                                                       | library list                                             |
| `POST movie/paged` (Page, PageSize up to 1000, SortKey, SortDirection, Filters)                                                                                                                                                | paged library                                            |
| `GET movie/search?query=&limit=`                                                                                                                                                                                               | search the local library                                 |
| `GET movie/stats?itemType=`                                                                                                                                                                                                    | counts                                                   |
| `GET movie/{id}`, `POST movie`, `PUT movie`, `PATCH movie/{id}`, `DELETE movie/{id}?deleteFiles=&addImportExclusion=`                                                                                                          | item CRUD                                                |
| `PATCH movie/bulk/monitor`                                                                                                                                                                                                     | bulk monitor                                             |
| `GET movie/listByPerformerForeignId`, `GET movie/listByStudioForeignId`                                                                                                                                                        | items by performer or studio                             |
| Controllers present, routes not yet read: `Performers`, `Studios`, `Queue`, `Calendar`, `Wanted`, `History`, `Commands`, `System`, `Health`, `RootFolders`, `Profiles`, `MediaCovers`, `Statistics`, `Search`, `LibrarySearch` | as in `arr`                                              |

Item fields seen in source: `ForeignId` (for example `tmdb-…` or `stash-…`), `TmdbId`,
`Title`, `ItemType`, `Path`, `RootFolderPath`, `QualityProfileId`, `Monitored`, `HasFile`,
`SizeOnDisk`, `RemotePoster`, `PerformerForeignIds`, `Statistics`.

**Not confirmed, to settle from fixtures in the first task:** the API base path (the source
folder is `Whisparr.Api.V3`, which suggests `/api/v3`), the auth header (other arr apps use
`X-Api-Key`), the default port, command names, and every route of the controllers not read.
Do not assume them; capture them.

Stash (optional, confirmed from its GraphQL schema): default port 9999; queries `findScenes`,
`findPerformers`, `findStudios`, `findTags` taking a `FindFilterType` (`q`, `page`,
`per_page` default 25, `sort`, `direction`), `findScene`, `stats`, `version`, `systemStatus`,
`sceneStreams`. Not confirmed: the endpoint path and the API key header for Stash itself
(stash-box, the server behind StashDB, documents `/graphql` and an `ApiKey` header), and how
image URLs are authenticated.

**Owner's setup (decided 2026-11-28): Whisparr version 3.** Build and verify the version 3
adapter (scenes and movies, performers, studios) first and treat it as the supported path.
The version 2 adapter is optional later work behind the same trait and must not delay or
complicate version 3.

**Design.** Connection kinds `whisparr` (with a `generation` option, auto-detected from
`system/status`) and `stash`. Shared arr plumbing comes from the pure library crate
`pf-arr-client` (also used by the `movies`, `tv`, `music` and `books` modules), not from another module. A small trait hides the
generation difference:

```rust
#[async_trait]
pub trait PrivateSource: Send + Sync {
    async fn search_catalog(&self, q: &CatalogQuery) -> Result<Vec<CatalogItem>, PfError>;   // lookup to add
    async fn add(&self, item: &CatalogItem, opts: &AddOptions) -> Result<LibraryItem, PfError>;
    async fn library(&self, page: &PageRequest) -> Result<Page<LibraryItem>, PfError>;
    async fn performers(&self, page: &PageRequest) -> Result<Page<Performer>, PfError>;
    async fn studios(&self, page: &PageRequest) -> Result<Page<Studio>, PfError>;
    async fn queue(&self) -> Result<Vec<QueueEntry>, PfError>;
    async fn history(&self, page: &PageRequest) -> Result<Page<HistoryEntry>, PfError>;
    async fn wanted(&self, page: &PageRequest) -> Result<Page<LibraryItem>, PfError>;
    async fn command(&self, cmd: SourceCommand) -> Result<(), PfError>;   // search item, search missing, refresh
}
```

**Collectors.** Queue 5s active, 60s idle. History, wanted, statistics on the `arr` intervals.
The library is paged on demand and cached, not mirrored.

**Tables.** `private_cache` (keyed pages with expiry), `private_favorites` (performers,
studios, tags the owner follows), `private_recent_searches` (optional, off by default).

**Endpoints** (under `/api/m/private`, all admin and lock checked): `catalog/search`,
`catalog/add`, `library`, `library/{id}`, `performers`, `performers/{id}`, `studios`,
`studios/{id}`, `queue`, `history`, `wanted`, `stats`, `favorites`, `commands`, `lock`,
`unlock`, and with Stash: `stash/scenes`, `stash/performers`, `stash/studios`, `stash/tags`.

**Pages** (space "Private", icon `lock`, order 80, neutral accent).

| View       | Contents                                                                                                                                                                                                                                                  |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Browse     | Search and filter the metadata catalogue (scenes or movies, performer, studio, date, tags when the source supports them). Each result shows whether it is already in the library. "Add" opens a sheet: root folder, quality profile, monitor, search now. |
| Library    | A virtualized poster grid and a table view: filter by studio, performer, has file, monitored, quality, date added. Item sheet with file details and actions (search, refresh, monitor, remove with confirmation).                                         |
| Performers | Grid, follow, per-performer items and "add all missing" with a count confirmation.                                                                                                                                                                        |
| Studios    | The same for studios.                                                                                                                                                                                                                                     |
| Downloads  | Queue with progress, wanted list with search, history.                                                                                                                                                                                                    |
| Stats      | Counts, size on disk, growth, quality breakdown.                                                                                                                                                                                                          |

Playback is out of scope for the first version: items link to Stash or the file path. A
later optional pack may add an in-space player.

**Widgets.** None on the shared dashboard (privacy rule 3). The space has its own small
overview page.

**Tests.** Each privacy rule: a viewer and an unlocked-elsewhere session get 403; the lock
expires with the fake clock; no `private.*` topic reaches a subscriber outside the space; a
log capture during a full browse and add contains no title or name from the fixtures; the
manifest lists no widget, search or capability for this pack; proxied images are `no-store`.
Normalize per generation from fixtures. Add flow sends the correct body per generation.
Bulk add asks for confirmation with the count.

---

## M11. `subtitles` (find and download subtitles)

**Purpose.** Know which items lack subtitles in the languages the owner wants, find them,
download them, and place them safely. Its own feature set, independent of `arr` and `convert`.

**Read first.** the prior app `src/lib/server/subtitles/` and `docs/subtitles/PARITY.md`. Port,
with tests: `language.ts`, `requirement-matcher.ts`, `release-match.ts`, `embedded-streams.ts`,
`subtitle-naming.ts`, `subtitle-paths.ts`, `subtitle-content.ts`, `encoding.ts`,
`post-process.ts`, `subtitle-search-state.ts`, `providers/rate-limiter`, and the provider
implementations.

**Packs.**

| Pack                                    | Kind               | Provides            | Consumes                                            |
| --------------------------------------- | ------------------ | ------------------- | --------------------------------------------------- |
| `subtitles`                             | service            | `subtitle.status`   | `subtitle.provider` (any), optional `media.library` |
| `subs-<provider>`                       | service, on demand | `subtitle.provider` |                                                     |
| `subs-sync`                             | service, on demand | `subtitle.sync`     |                                                     |
| `subtitles-wanted`, `subtitles-history` | view               |                     | `subtitle.status`                                   |

One provider pack per source, ported from the prior app's list: `opensubtitles` (the .com API),
`opensubtitlesorg`, `subdl`, `podnapisi`, `addic7ed`, `gestdown`, `betaseries`, `assrt`,
`legendasdivx`, `napiprojekt`, `subf2m`, `supersubtitles`, `yifysubtitles`. Each is a few
megabytes and runs only while a search is in progress (ARCH 18.4). The owner enables only the
providers they have accounts for.

`subtitle.provider` contract: `GET info` (languages, needs credentials, rate limits),
`POST search` (title, year, season and episode, ids, file hash, size, release name, languages,
hearing impaired and forced preferences) returning candidates with provider score inputs, and
`POST download` returning the subtitle bytes and detected format. Credentials are connections
of the provider pack.

**Behaviour.**

- Sources of items: library roots granted to this module, scanned with `pf-mediainfo`; and,
  when available, `media.library` providers for titles, ids and release names.
- Language profiles: ordered wanted languages, per profile options for forced, hearing
  impaired, "skip when embedded exists", "skip when audio is already in this language",
  minimum score, upgrade window (days during which a better match replaces an earlier one).
  A profile is assigned per root, per folder, or per item.
- Missing detection counts embedded streams and sidecar files (pure, ported).
- Search: providers in priority order with per-provider rate limits and daily quotas, a
  scoring function (hash match, release group, source, resolution, season and episode, year;
  ported and table tested), a backoff schedule for items with no result (ported search state).
- Post-processing (pure where possible): detect and convert encoding to UTF-8, normalise line
  endings, strip advertising lines by pattern, fix common OCR errors (optional), convert
  between SRT, ASS and VTT, remove hearing-impaired cues (optional).
- Sync check: compare subtitle cue timing against the file's duration and, with `subs-sync`,
  align to the audio track by voice activity. A subtitle whose offset or drift cannot be
  brought within tolerance is rejected, not written.

**Writing to the library (through `pf-media-safety` only).**

- Subtitles are written as **new sidecar files** next to the media, named by the ported
  naming rules (`<name>.<lang>[.forced|.hi].srt`). An original media file is never opened for
  writing by this module.
- An existing sidecar is never overwritten in place. An upgrade moves the old one to the
  trash and writes the new one, journaled, with the same retention and restore as media.
- Embedding a downloaded subtitle into the container is **not** done here. It is offered as
  an action that hands the file and the sidecar to a `convert` flow ("Mux external
  subtitles") through the `flow.run` capability, so the media safety contract applies.
- Sidecars follow renames: the module listens for `convert.replaced` and `media.library`
  rename events and renames its sidecars to match (ported `subtitle-rename-sync`).

**Tables.** `subtitles_roots`, `subtitles_profiles`, `subtitles_items` (path, ids, embedded
and sidecar languages, profile, state, next search time), `subtitles_downloads` (provider,
score, language, flags, path, hash, replaced-by), `subtitles_provider_stats`,
`subtitles_blocklist` (a rejected candidate is not offered again).

**Endpoints.** Profiles and roots CRUD; `items` with filters; `items/{id}/search` (manual,
returns scored candidates); `items/{id}/download`; `items/{id}/subtitles/{sid}` delete (to
trash), blocklist, sync, convert, embed (hands to convert); `wanted`; `history`;
`providers` (status, quota, success rate); `search-all` (job, admin).

**Jobs.** `subtitles.scan`, `subtitles.search` (bounded concurrency, respects quotas),
`subtitles.upgrade`.

**Pages.** Media, Subtitles. Wanted: items missing a language, with search and bulk search.
Library: coverage per language, filters, the item sheet with embedded and sidecar tracks and
manual search results with scores and the reasons for each score. History: downloads,
upgrades, rejections with reasons. Providers: status, quota used, success rate, average
score. Profiles.

**Widgets.** `subtitles.coverage` (S, M), `subtitles.wanted` (S), `subtitles.recent` (M).

**Tests.** Ported pure tests. One fixture-driven test per provider pack (search and
download, auth failure, rate limit). Scoring table. Naming and path rules. Encoding
detection on fixtures in several encodings. Never-overwrite and upgrade-to-trash through the
safety crate, with crash injection. A subtitle that fails the sync check is not written.

---

## M12. `audio-tracks` (alternative audio tracks)

**Purpose.** Find items whose audio falls short of what the owner wants (a language, a
channel layout, Atmos), obtain a better or additional track from another copy of the same
title, and add it to the existing file. Its own feature set.

**Read first.** the prior app `src/lib/server/audio/audio-shortfall.ts` and its test,
`docs/audio/ATMOS.md` (how Atmos is verified from the file, not the release name).

**Packs.** `audio-tracks` (service; provides `audio.status`; consumes `flow.run`, optional
`media.library`, optional `release.search`), `audio-tracks-wanted` (view).

**Behaviour.**

- Audio profiles: wanted languages, minimum channel layout, preferred codecs in order,
  "Atmos required" (verified from the stream profile), commentary handling.
- Shortfall detection (pure, ported): compare each item's audio streams with its profile and
  produce a reason ("no English track", "stereo only, 5.1 wanted", "no Atmos").
- Donor sources, in order of availability:
  1. A file the owner points at (another release of the same title already on disk).
  2. Another copy found in the granted roots (same ids, different file).
  3. A release found through a `release.search` provider and fetched through a
     `download.client` provider into the module's work directory. `release.search` is provided
     later by a native `indexers` pack or through the `indexers` module (Prowlarr); until a provider is
     enabled, only sources 1 and 2 are offered. The donor file is a work file and is deleted
     after use unless the owner keeps it.
- Extraction: the wanted track is copied out of the donor without re-encoding.

**Alignment is the risk. It is checked, never assumed.**

| Check             | Rule                                                                                                                                                                                |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Same cut          | Durations within 0.5 s after offset; otherwise the donor is a different cut and is rejected.                                                                                        |
| Frame rate family | Donor and target must share a frame rate family. A 25 fps donor for a 23.976 fps target (PAL speed-up) is rejected by default. Time stretching is lossy and needs a named override. |
| Offset            | Measured by cross-correlating the donor track with an existing track of the target (downmixed, band limited) at the start.                                                          |
| Drift             | The same measurement at 25%, 50%, 75% and the end. Any pair differing by more than 40 ms means drift: rejected.                                                                     |
| No reference      | If the target has no audio to correlate against, or correlation confidence is under the threshold, the candidate is rejected. There is no "trust the file" path.                    |

- Muxing is done by a `convert` flow through `flow.run` ("Add external audio track" with the
  measured offset). The original track stays, and stays default, unless the owner chooses
  otherwise. All of `05-CONVERT.md` section 1 applies: pre-flight, verification (including the
  sync gate against the new track), journaled replace, trash, restore.
- Manual review: every result first lands as "Awaiting approval" with a short A/B preview
  clip (old and new track at three points). Automatic approval can be enabled per profile
  after the owner has approved a number of results.

**Tables.** `audiotracks_profiles`, `audiotracks_items` (shortfall, state),
`audiotracks_candidates` (donor, track, offset, drift samples, confidence, verdict),
`audiotracks_history`.

**Endpoints.** Profiles CRUD; `items` and `wanted`; `items/{id}/candidates` (list, add a
donor path, search); `candidates/{id}/analyze` (job); `candidates/{id}/apply` (admin; hands
to convert); `history`.

**Pages.** Media, Audio. Wanted: items with their shortfall reason. Item sheet: current
tracks, candidates with offset, drift chart and confidence, preview, apply. History.
Profiles.

**Widgets.** `audio.wanted` (S), `audio.recent` (M).

**Tests.** Ported shortfall tests. Alignment maths as pure functions over sample buffers:
known offsets recovered within 5 ms on generated signals; drift detected; low confidence
rejected; different-cut and frame-rate-family rejection. An end-to-end test with generated
clips: a donor with a 480 ms offset is added in sync; a donor with drift is refused and the
target file's hash is unchanged.

---

## M13. `share` (temporary file sharing by short link)

**Purpose.** Copy a file in, get a short link, and have the file removed automatically after
a set time. It shares files; it does not process them.

**Packs.** `share` (service; permissions `public_http`, `share_store`, and `host_fs_read` for
the shares the admin makes browsable). No capability is
needed from other packs.

**Ways to copy a file in.**

| Way          | How                                                                                                                                                                                                                                                                                          |
| ------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Browser      | Drag and drop, file picker or paste onto the Share page or the dashboard widget. Several files at once become one link (served as a zip) or one link each.                                                                                                                                   |
| Drop folder  | A folder on a share (for example `/mnt/user/share-drop`). A file copied there is taken in once it has been stable for the hold time (default 30 s), a link is created with the default expiry, and a notification carries the link. Subfolders named `1h`, `1d`, `7d`, `30d` set the expiry. |
| Command line | `curl -T file https://host/api/m/share/upload -H "Authorization: Bearer pf_..."` prints the link. Query options: `expires`, `max_downloads`, `password`.                                                                                                                                     |
| Text         | Paste text to share a note or snippet the same way.                                                                                                                                                                                                                                          |
| From a share | "Choose from server" in the same interface opens a file browser over the connected shares the admin has made browsable. Pick one or more files or a folder and share them with the same expiry and options. Nothing is uploaded; see "Sharing from connected shares" below.                  |

Uploads are chunked and resumable (chunks of 8 MB, each with a checksum, an upload session
that survives a reload), so large files work over a poor connection.

**Links.**

- Form: `<public base URL>/s/<code>`. The code is 10 characters of base 58 from the system
  random generator (about 58 bits), length configurable from 8 to 24. Codes are never
  sequential and never reused.
- Options per link: expiry (presets 1 hour, 1 day, 7 days, 30 days, or a date; a maximum set
  by the admin, default 30 days; no "never"), maximum download count, optional password,
  optional "delete after first download", a note for the owner.
- Actions: copy link, show QR code, extend, shorten, revoke now, change options.
- The link page shows the file name, size, expiry and a download button. With a password it
  asks first. The download itself is a direct URL (`/s/<code>/download`) so `curl` and `wget`
  work.

**Expiry and removal.**

- A sweeper runs every minute. When a link has expired, reached its download limit or been
  revoked, the stored file is deleted and the row is kept as history (name, size, counts,
  times) for the retention period (default 30 days), then removed.
- A download in progress when the link expires is allowed to finish; the file is deleted
  afterwards.
- On start, any stored file with no live link is deleted, and any live link whose file is
  missing is marked broken.
- **The module only ever deletes files inside its own store.** A file taken from the drop
  folder is moved into the store first. A file shared from a connected share is never deleted,
  moved or modified by this module under any circumstance: expiry removes the link only.

**Sharing from connected shares.**

- The admin lists which roots are browsable (for example `/mnt/user/media`,
  `/mnt/user/documents`) and who may browse each. They are mounted **read-only** into the
  module, so it cannot change them even through a bug. Nothing is browsable by default.
- The browser shows folders and files under those roots with name, size and modified time,
  breadcrumb navigation, search within the current folder, sort, multi-select, and the same
  expiry and option controls as the drop zone. Hidden files are not shown unless the admin
  allows it. Paths are canonicalised and confined to the root; symbolic links that leave a
  root are not followed and not listed.
- Two modes. The default is **Automatic**, because the feature is for ad-hoc sharing of
  anything from a document to a film: files up to the copy threshold (setting, default
  500 MB) are copied, larger files are referenced. A copied document keeps working if the
  original is edited or moved; a referenced film costs no extra space and is ready at once.
  If the store has no room for a copy, the link falls back to reference and says so. The
  mode can be overridden per link, and the default can be fixed to Reference or Copy:

  | Mode      | What happens                                                                                                    | When the original changes or moves                                 |
  | --------- | --------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
  | Reference | No copy. The link serves the file straight from the share. Instant, uses no extra space, suited to large media. | The link is marked "Source changed" and stops serving (see below). |
  | Copy      | The file is copied into the store first (with progress), and the link serves the copy. The store quota applies. | No effect. The link keeps serving the copy until it expires.       |

- Reference links record the file's size, modified time and a hash of its first and last
  megabyte. Each download re-checks them. If they differ, or the file is gone, the link stops
  serving and the owner is notified, so a link can never hand out different content than the
  one that was shared.
- A shared folder, or several selected files, becomes one link that streams a zip built on
  the fly (reference mode) or stored (copy mode), with a limit on total size and file count.
- Structural guarantee, enforced in code and tests: the delete function takes a store file
  name, never a path, and reference links have no store file name. There is no code path
  from a link to deleting anything under a share.
- The share page lists for each link whether it is an upload, a copy or a reference, and for
  references the source path (visible to the owner only, never on the public page).

**Security (each line has a test).**

1. Public routes are the only unauthenticated routes in the product. They are declared in
   `module.json` (`public_routes: ["/s/"]`), need the `public_http` permission the admin sees
   at install, and are limited to GET and HEAD plus one POST for the password form.
2. Unknown, expired and revoked codes return the same 404 page with the same timing.
3. Rate limits per client address: 30 link lookups per minute, 5 password attempts per link
   per 15 minutes, then a temporary block. Lookups use a constant-time comparison.
4. Downloads are always sent as attachments with the original file name sanitised,
   `X-Content-Type-Options: nosniff`, `Content-Security-Policy: sandbox`, and a generic
   content type for anything that a browser could render as a page (HTML, SVG, XML). Nothing
   uploaded is ever rendered inline on the platform origin.
5. Range requests are supported for resume. Reads stream from disk; memory use does not grow
   with file size.
6. Stored files have random names; the original name lives only in the database. The store
   directory is not served directly.
7. Passwords are stored as Argon2 hashes. A password-protected link never reveals the file
   name or size before the password is given.
8. Quotas: maximum file size, total store size, files per day. Uploads that would exceed
   them are refused before any data is written. Free space on the store's filesystem is
   checked the same way.
9. Uploading needs a signed-in user with the `share` permission (admins by default) or an API
   token with the `share` scope. Viewers cannot upload unless allowed.
10. Optional separate listener: `PF_PUBLIC_BIND` (for example `0.0.0.0:8485`) serves only
    declared public routes. A reverse proxy can then expose share links to the internet
    without exposing the dashboard. When it is set, public routes are not served on the main
    port unless `share.serve_on_main` is on.
11. The download log records time, bytes sent and completion; client address and user agent
    only when `log_clients` is on (default on, retained with the history).

**Tables.**

```sql
CREATE TABLE share_links (
  id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, kind TEXT NOT NULL CHECK (kind IN ('file','bundle','text')),
  name TEXT NOT NULL, size INTEGER NOT NULL, sha256 TEXT, store_name TEXT,
  ref_root TEXT, ref_path TEXT, ref_size INTEGER, ref_mtime INTEGER, ref_edge_hash TEXT,   -- reference links only
  created_at INTEGER NOT NULL, created_by INTEGER, source TEXT NOT NULL CHECK (source IN ('upload','drop','api','text','share_copy','share_ref')),
  expires_at INTEGER NOT NULL, max_downloads INTEGER, downloads INTEGER NOT NULL DEFAULT 0,
  delete_after_first INTEGER NOT NULL DEFAULT 0, password_hash TEXT, note TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','expired','revoked','exhausted','broken','source_changed')), ended_at INTEGER);
CREATE INDEX share_links_active ON share_links (state, expires_at);
CREATE TABLE share_bundle_files (link_id INTEGER NOT NULL REFERENCES share_links(id) ON DELETE CASCADE,
  name TEXT NOT NULL, size INTEGER NOT NULL, store_name TEXT NOT NULL);
CREATE TABLE share_downloads (id INTEGER PRIMARY KEY, link_id INTEGER NOT NULL, at INTEGER NOT NULL,
  bytes INTEGER NOT NULL, completed INTEGER NOT NULL, client TEXT, user_agent TEXT);
CREATE TABLE share_uploads (id TEXT PRIMARY KEY, name TEXT NOT NULL, size INTEGER NOT NULL, received INTEGER NOT NULL,
  created_at INTEGER NOT NULL, created_by INTEGER, options_json TEXT NOT NULL);
```

**Settings.** Browsable roots (path, label, who may browse, show hidden), default mode for
shares from a root (automatic, reference or copy) and the copy threshold, zip limits. Store path (default the module data directory; may be a share), public base
URL, default expiry, maximum expiry, maximum file size, total quota, daily limit, code
length, drop folder path and hold time, history retention, `log_clients`, `serve_on_main`,
who may upload.

**Endpoints.** Authenticated, under `/api/m/share`: `browse?root=&path=&q=` (list a folder),
`links/from-share` (root, paths, mode, options), `upload` (single PUT), `uploads` (create
session, PATCH chunk, complete, cancel), `links` (list with filters, create text link),
`links/{id}` (get, patch options, delete to revoke), `links/{id}/downloads`, `stats`,
`settings`. Public: `GET /s/{code}`, `POST /s/{code}/unlock`, `GET|HEAD /s/{code}/download`.

**Topics and metrics.** `share.links`, `share.badge` (active link count). Metrics:
`share.store_bytes`, `share.active_links`, `share.downloads`, `share.bytes_served`.

**Pages.** Tools, Share. A large drop zone with expiry and option controls, and next to it
"Choose from server", which opens the share browser in a sheet; upload rows with
real progress; on completion the link is shown with a copy button, a QR code and the Beacon.
Active links: name, size, expires in (a live countdown), downloads, state, actions. History.
A storage meter. The public link page uses the shell's tokens but none of its navigation and
loads no module code other than its own small bundle.

**Widgets.** `share.drop` (M, L: drop target plus the three most recent links),
`share.active` (S: active links and store size).

**Tests.** Every security line. Sharing from shares: the browser cannot list or resolve
anything outside a browsable root (`..`, absolute paths, symbolic links, encoded separators);
a user without access to a root gets 403; a reference link serves the file with range
support; after the link expires the source file still exists with an unchanged hash; a
source that changed or vanished stops serving and notifies; copy mode respects the quota and
keeps serving after the source is deleted; automatic mode picks copy below the threshold and reference above it, and falls back to
reference when the store is full; a property test over generated links shows the
sweeper never calls delete with anything but a store name; the roots are opened read-only. Expiry with the fake clock: file gone, row kept, then row
gone after retention. Download limit and delete-after-first under concurrent requests (the
count is never exceeded). An expiry during a download lets it finish and then deletes.
Resumable upload across a simulated reload, with a corrupted chunk rejected. Drop folder: a
file still being written is not taken until stable; expiry subfolders. Quota and free-space
refusal before writing. Start-up reconciliation of orphans and broken links. Range requests.
File names with path separators, control characters and very long names are sanitised.

---

## M14. `games` (browse the whole game library)

Owner requirement (2026-11-28): the games module lets the owner browse **every part** of the
library, not only the games. It follows the module menu (`02-FRONTEND.md` 4.4): Games,
Activity, Wanted, Settings, with module-scoped settings (4.5). Pack `games`, permissions
`host_fs_read`, `media_write` (only for the guarded copy action below).

**Read first.** The prior app's `src/lib/server/roms/` (scanner, archive, `dat`, `bios`,
`emulators`, `catalog`, `matching`, `hashing`, `shelf`, `collections`, `discovery`, `media`,
`manuals`, `missing`) and its `docs/roms/` (`COLLECTIONS.md`, `DISCOVER.md`, `OVERVIEW.md`,
`EXPORT.md`, `PLAY.md`) for behaviour, and its fixtures and tests as test vectors. Rewrite in
Rust; do not wrap it.

**What the library contains, and how each part is browsed.** The Games view has a "Browse by"
control. Each part has its own list, filters and detail page.

| Part                    | What it is                                                                                        | Browse view                                                                                                        |
| ----------------------- | ------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| Systems                 | Consoles, handhelds, arcade, computers: counts, size, region mix, completion against the DAT      | Grid of systems with art; open one to see its games                                                                |
| Games                   | One entry per game, grouping its files, regions, languages, revisions, disc sets, patches         | Filterable grid and table: system, region, language, genre, year, players, favourite, has art, verified, duplicate |
| BIOS and firmware       | Files that emulators need, per system, required or optional                                       | Per system: required file list with status (present and verified, wrong hash, missing), which emulators need it    |
| Emulators and cores     | Emulator programs, cores and their configuration found in the library folders                     | List by system and platform with version and the systems it covers; read only                                      |
| Media                   | Box art, screenshots, videos, marquees, manuals, music                                            | Gallery per game and per system; "missing art" filter                                                              |
| Frontend data           | Playlists, game lists and metadata files used by emulation frontends                              | List of detected frontends and their data with the number of entries and any that point at missing files           |
| DATs and verification   | Reference lists that say what a complete set contains, and how the library compares               | Per DAT: matched, unmatched, missing, extra; click through to the games                                            |
| Collections and sources | Separate roots (for example a master drive and the server's own folders) compared with each other | Side by side comparison: what each has, what the other lacks; the guarded copy action below                        |
| Folders                 | The raw tree of the configured roots                                                              | A file browser with name, size, hash state and which game or part each file belongs to                             |
| Duplicates and versions | Same game in several files or revisions, same file in several places                              | Groups with the recommended keeper and the reasons                                                                 |

**Sources and scanning.**

- Roots are folders the admin lists in the module's Settings (a name, a path, a purpose:
  games, BIOS, emulators, media, frontend data, mixed). They are mounted **read-only** by
  default. Scanning never writes to a root.
- Two passes as in the prior app: a quick pass (walk, group files into games, read archive and
  disc image headers, write the catalog at once) and a hashing pass (CRC32 and SHA-1, MD5 for
  BIOS), resumable, cached by path, size and modified time, with a per-root hash size limit.
  Progress is shown in Activity with real counts.
- Archives: read zip and 7z contents in Rust (`zip`, a pure-Rust 7z reader). Disc images: read
  the CHD header and ISO, CUE and BIN structures in Rust, read only. **No conversion tools run**
  (the prior app called an external CHD tool; this module does not, per the Rust-only rule).
  Formats that need an external tool to read inside are listed as "not inspected".
- System detection from folder name and extension tables, then confirmed by DAT match and
  header sniffing. The tables are data files in the module, not code.
- DAT files are supplied by the owner (a folder or upload). The module ships none.
- Metadata and art come from the files already present, the DAT, and optional provider packs
  (`games-meta-<provider>`, on demand, capability `game.metadata`, credentials as connections of
  that pack). Candidate providers, to be verified for terms and availability before use:
  ScreenScraper, IGDB, TheGamesDB, libretro thumbnails. Art is stored in the module's data
  directory, never beside the games, unless the owner turns on sidecar writing.
- Nothing is sent to a provider except identifiers and hashes of the owner's own files, and
  only when a provider pack is enabled.

**Safety.** The module is read only everywhere except one action.

- **Copy missing** (Collections view): copies files a target root lacks from a source root. It
  never deletes, moves or overwrites. It runs through `pf-media-safety` (new files only,
  journaled, hash verified after copy, the target must be a granted writable root). With no
  writable root granted, the action is absent and the UI says which mount to change.
- Rename, organise and delete are not provided in the first version.
- A file changing during a scan is re-read; a vanished file is marked missing, never removed
  from disk.

**Tables.** `games_roots`, `games_systems`, `games_games`, `games_files` (path, size, mtime,
crc32, sha1, md5, game_id, state), `games_bios` (system, file, requirement, hash, status),
`games_emulators`, `games_media`, `games_frontend_items`, `games_dats`, `games_dat_entries`,
`games_collections`, `games_user_prefs`, `games_runs`.

**Capabilities.** Provides `game.library` (systems, games, counts) and `search` for the command
palette. Consumes optional `game.metadata`.

**Collectors and jobs.** Jobs: `games.scan` (quick), `games.hash`, `games.match_dats`,
`games.fetch_art` (only with a provider), `games.copy` (guarded). A change watcher on roots
where the file system supports it, with the scan interval as the fallback.

**Pages.**

- **Games.** Browse by Systems, Games, BIOS, Emulators, Media, Frontend data, DATs, Sources,
  Folders, Duplicates. Virtualised lists (libraries reach hundreds of thousands of files).
  Game detail: files and hashes, regions and revisions, art, DAT status, which BIOS it needs,
  which emulators cover its system.
- **Activity.** Scans, hashing, DAT matching, art fetching and copies with progress, errors
  and history.
- **Wanted.** Games missing against each DAT, missing required BIOS files, games without art,
  with bulk actions that apply (fetch art, copy missing).
- **Settings.** Roots, scan options and hash limits, DAT folders, providers, display options,
  the copy target. All stored with the module.

**Widgets.** `games.summary` (S, M: systems, games, size), `games.recent` (M),
`games.missing` (S: BIOS and DAT gaps).

**Tests.** Scanner over generated fixture trees (tiny files, zips, a 7z, nested archives,
multi-disc sets, odd names); hashing and caching; DAT matching with the prior app's vectors;
system detection tables; BIOS requirement status; a 200,000-file generated tree stays within a
memory bound and lists page in under 50 ms; the module never opens a file under a root for
writing except through `pf-media-safety` (a test mounts roots read-only and runs every action);
copy missing never overwrites (hash of an existing target file is unchanged) and survives crash
injection.

---

## Adding a module later (checklist)

1. `just new-module <id>` scaffolds `modules/<id>` (crate, `module.json`, web package) with a
   passing smoke test. Nothing in the host or the shell is edited.
2. Fill in the manifest, `nav()` with its `routes`, `connection_kinds()` and `settings()`.
3. Collect fixtures. Write `upstream` DTOs and `normalize` with tests first.
4. Add the collector with `spawn_poller`, snapshot, topics and metrics.
5. Add routes, then `just gen` for TypeScript types.
6. Build pages and widgets with `pnpm -C modules/<id>/web dev`.
7. `just test-mod <id>`, then `cargo run -p pf-dev -- --module <id> --seed` and check by hand.
8. Add a row to the navigation map in `02-FRONTEND.md` section 4.3 and a section to this file.
9. A release publishes the pack. It then appears under Settings, Modules as "Available".

No host or shell change should be needed. If one is, the backbone is missing a general
capability: add it to the SDK or the host API (and bump `host_api` or `web_api`), not as a
special case.
