//! Wire types: everything that crosses a process boundary (host <-> module) or the language
//! boundary (Rust <-> browser, through ts-rs). ARCH sections 3.4 to 3.6 and 7.
//!
//! Rules: `snake_case` keys, times as Unix milliseconds (`i64`), sizes in bytes. Every type
//! derives `TS` so `cargo xtask gen-types` can export it (decision D7). Adding a field with
//! `#[serde(default)]` is a compatible change; removing or renaming one is a `host_api` or
//! `web_api` major bump.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Product naming. Everything user visible that names the product comes from here and from
/// one web file (`web/packages/sdk/src/brand.ts`). See docs/RENAME.md (task P0.15).
pub mod brand {
    pub const PRODUCT_NAME: &str = "the platform";
    /// Short code prefix used for crates, env vars, headers, cookies and tables.
    pub const CODE_PREFIX: &str = "pf";
    pub const BINARY_NAME: &str = "platform";
}

/// Version of the host API that modules call (ARCH 3.4). Modules declare a range in
/// `module.json` (`host_api`), checked at install.
pub const HOST_API_VERSION: &str = "1.0.0";
/// Version of the browser contract: the host object and the CSS tokens (FE 2.1, 2.2).
pub const WEB_API_VERSION: &str = "1.0.0";

// ---------- identity ----------

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Viewer,
    Admin,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Admin => "admin",
        }
    }
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "admin" => Some(Role::Admin),
            _ => None,
        }
    }
    /// True when this role may see something that requires `min`.
    pub fn allows(self, min: Role) -> bool {
        self >= min
    }
}

/// Headers the host sets on every proxied request after authenticating the caller
/// (ARCH 3.3). Client-supplied copies are stripped by the host.
pub mod headers {
    pub const USER: &str = "x-pf-user";
    pub const USER_ID: &str = "x-pf-user-id";
    pub const ROLE: &str = "x-pf-role";
    pub const REQUEST_ID: &str = "x-pf-request-id";
    /// Host -> module: proves the request came from the host (docs/DECISIONS.md, L3).
    pub const CONTROL_TOKEN: &str = "x-pf-control";
    /// Module -> host API: proves which module is calling (ARCH 3.4).
    pub const MODULE_TOKEN: &str = "x-pf-module-token";
    /// Browser -> host: CSRF marker on every non-GET request (ARCH 8).
    pub const CSRF: &str = "x-pf-request";
}

/// Environment variables the host sets for a module process (ARCH 3.2, section 11).
pub mod env {
    pub const SOCKET: &str = "PF_SOCKET";
    pub const HOST_SOCKET: &str = "PF_HOST_SOCKET";
    pub const MODULE_TOKEN: &str = "PF_MODULE_TOKEN";
    pub const CONTROL_TOKEN: &str = "PF_CONTROL_TOKEN";
    pub const MODULE_DATA: &str = "PF_MODULE_DATA";
    pub const MODULE_KEY: &str = "PF_MODULE_KEY";
    pub const MODULE_ID: &str = "PF_MODULE_ID";
    pub const LOG: &str = "PF_LOG";
    pub const SIDE_EFFECTS: &str = "PF_SIDE_EFFECTS";
    pub const CLOCK_SPEED: &str = "PF_CLOCK_SPEED";
}

// ---------- static manifest (module.json) and catalog ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PackKind {
    /// Binary plus optional web bundle. Has a process.
    #[default]
    Service,
    /// Web bundle only. No process. Nav and widgets are declared in `module.json`.
    View,
    /// External tools only (ARCH 19.3).
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Activation {
    #[default]
    Always,
    /// Started on the first capability call, stopped when idle (ARCH 18.4).
    OnDemand,
}

/// What a module is allowed to receive from the host. Shown before install (ARCH 3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Network,
    DockerSocket,
    HostProc,
    HostFsRead,
    MediaWrite,
    SpawnProcess,
    PublicHttp,
    ShareStore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CapabilityUse {
    pub capability: String,
    /// A semver range on the capability's major version, for example `^1`.
    pub version: String,
    #[serde(default)]
    pub optional: bool,
}

/// `modules/<id>/module.json`. Shipped inside the pack and repeated in the catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct StaticManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub kind: PackKind,
    /// Semver range of host API versions this module works with, for example `^1.0`.
    pub host_api: String,
    /// Semver range of web API versions its bundle needs. Absent when there is no bundle.
    #[serde(default)]
    pub web_api: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub space_hints: Vec<String>,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub provides: Vec<CapabilityUse>,
    #[serde(default)]
    pub consumes: Vec<CapabilityUse>,
    #[serde(default)]
    pub activation: Activation,
    #[serde(default)]
    pub public_routes: Vec<String>,
    /// Test and example packs. Excluded from release catalogs (task P0.4).
    #[serde(default)]
    pub internal: bool,
    /// For `view` packs only: the nav and widgets the pack contributes (no process to ask).
    #[serde(default)]
    pub nav: Vec<NavEntry>,
    #[serde(default)]
    pub widgets: Vec<WidgetSpec>,
}

/// One pack file for one platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PackTarget {
    /// Relative to the catalog base, or absolute.
    pub url: String,
    pub sha256: String,
    #[ts(type = "number")]
    pub size: u64,
}

/// One module in `index.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CatalogEntry {
    #[serde(flatten)]
    pub manifest: StaticManifest,
    /// Keyed by platform, `<arch>-<os>` (for example `x86_64-linux`). See DECISIONS L4.
    pub targets: BTreeMap<String, PackTarget>,
}

/// `index.json`, signed by `index.json.sig` (ARCH 3.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CatalogIndex {
    #[ts(type = "number")]
    pub generated_at: i64,
    pub modules: Vec<CatalogEntry>,
}

// ---------- runtime manifest (GET /_hb/manifest) ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NavView {
    pub id: String,
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RouteSpec {
    /// SPA path pattern, for example `/server/docker/:name`.
    pub pattern: String,
    /// Key in the module web entry's `pages`.
    pub page: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NavEntry {
    /// `home`, `server`, `media`, `tools`, or a new space id.
    pub space: String,
    /// Unique within the space.
    pub section: String,
    pub label: String,
    /// Lucide icon name. Must exist in the shell icon registry.
    pub icon: String,
    /// Absolute SPA path, for example `/server/docker`.
    pub path: String,
    /// Within the space; lower first.
    pub order: i32,
    #[serde(default)]
    pub views: Vec<NavView>,
    #[serde(default)]
    pub routes: Vec<RouteSpec>,
    /// Topic whose payload is `{ count?, tone }`.
    #[serde(default)]
    pub badge_topic: Option<String>,
    #[serde(default)]
    pub min_role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum WidgetSize {
    /// 3 x 2 on the 12 column grid.
    S,
    /// 6 x 2
    M,
    /// 6 x 4
    L,
    /// 12 x 4
    XL,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WidgetSpec {
    /// `<module>.<name>`, for example `system.cpu`. The part after the dot is the key in the
    /// web entry's `widgets`.
    pub id: String,
    pub title: String,
    pub sizes: Vec<WidgetSize>,
    pub default_size: WidgetSize,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub min_role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingKind {
    Bool,
    Int {
        #[ts(type = "number")]
        min: i64,
        #[ts(type = "number")]
        max: i64,
    },
    Text,
    Select {
        options: Vec<SelectOption>,
    },
    /// Milliseconds.
    Duration,
    Path,
}

/// Rendered by the generic settings form (ARCH 3.6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub help: String,
    pub kind: SettingKind,
    pub default: serde_json::Value,
    #[serde(default)]
    pub admin_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectionField {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub placeholder: String,
}

/// Rendered by the generic connection form. `base_url` is implicit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectionKind {
    pub kind: String,
    pub label: String,
    pub icon: String,
    #[serde(default)]
    pub fields: Vec<ConnectionField>,
    #[serde(default)]
    pub multiple: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct JobKind {
    pub kind: String,
    pub label: String,
    pub concurrency: u32,
    #[serde(default)]
    pub resumable: bool,
}

/// What a running module reports about itself on `GET /_hb/manifest`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct RuntimeManifest {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub nav: Vec<NavEntry>,
    #[serde(default)]
    pub widgets: Vec<WidgetSpec>,
    #[serde(default)]
    pub settings: Vec<SettingSpec>,
    #[serde(default)]
    pub connection_kinds: Vec<ConnectionKind>,
    #[serde(default)]
    pub job_kinds: Vec<JobKind>,
}

// ---------- events and health ----------

/// One event on the hub and on the browser SSE stream (ARCH 6.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BusEvent {
    pub topic: String,
    #[ts(type = "number")]
    pub rev: u64,
    pub data: serde_json::Value,
}

/// Module -> host: `POST /v1/publish`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PublishRequest {
    pub topic: String,
    pub data: serde_json::Value,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    #[default]
    Ok,
    Degraded,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HealthComponent {
    pub component: String,
    pub status: HealthStatus,
    #[serde(default)]
    pub message: String,
    #[ts(type = "number")]
    pub at: i64,
}

/// A module's health: the worst component status, and every component.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct HealthReport {
    pub status: HealthStatus,
    pub components: Vec<HealthComponent>,
}

impl HealthReport {
    pub fn from_components(components: Vec<HealthComponent>) -> Self {
        let status = components
            .iter()
            .map(|c| c.status)
            .max()
            .unwrap_or(HealthStatus::Ok);
        Self { status, components }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NotifyLevel {
    Info,
    Success,
    Warning,
    Error,
}

/// Module -> host: `POST /v1/notify`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NotifyRequest {
    pub level: NotifyLevel,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub dedupe_key: Option<String>,
}

/// Module -> host: `POST /v1/audit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct AuditRequest {
    #[serde(default)]
    #[ts(type = "number | null")]
    pub user_id: Option<i64>,
    pub action: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub detail: serde_json::Value,
    pub ok: bool,
}

/// Host -> module: `GET /v1/listeners?prefix=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListenersResponse {
    pub listeners: u32,
}

// ---------- HTTP envelopes (ARCH 7) ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ErrorBody {
    /// Either a catalogue code (`PLEX-UP-001`) or a generic snake_case code (`not_found`).
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(default)]
    pub chain: Vec<String>,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(default)]
    pub details: serde_json::Value,
}

impl ErrorBody {
    pub fn simple(code: &str, message: &str) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
            title: None,
            help: None,
            chain: Vec::new(),
            request_id: None,
            details: serde_json::json!({}),
        }
    }
}

/// `{ "error": { ... } }`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

/// What snapshot GET endpoints return (ARCH 6.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SnapshotResponse<T> {
    pub data: Option<T>,
    #[ts(type = "number | null")]
    pub updated_at: Option<i64>,
    pub stale: bool,
}

// ---------- shell manifest (GET /api/shell/manifest) ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Space {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub order: i32,
    pub accent: String,
}

/// The default space table (ARCH 3.6).
pub fn default_spaces() -> Vec<Space> {
    [
        ("home", "Home", "layout-dashboard", 10, "brass"),
        ("server", "Server", "server", 20, "teal"),
        ("media", "Media", "clapperboard", 30, "coral"),
        ("tools", "Tools", "wrench", 40, "violet"),
    ]
    .into_iter()
    .map(|(id, label, icon, order, accent)| Space {
        id: id.into(),
        label: label.into(),
        icon: icon.into(),
        order,
        accent: accent.into(),
    })
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ModuleState {
    Available,
    Installing,
    Starting,
    Running,
    Degraded,
    Stopping,
    Crashed,
    Failed,
}

impl ModuleState {
    pub fn as_str(self) -> &'static str {
        match self {
            ModuleState::Available => "available",
            ModuleState::Installing => "installing",
            ModuleState::Starting => "starting",
            ModuleState::Running => "running",
            ModuleState::Degraded => "degraded",
            ModuleState::Stopping => "stopping",
            ModuleState::Crashed => "crashed",
            ModuleState::Failed => "failed",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "available" => Self::Available,
            "installing" => Self::Installing,
            "starting" => Self::Starting,
            "running" => Self::Running,
            "degraded" => Self::Degraded,
            "stopping" => Self::Stopping,
            "crashed" => Self::Crashed,
            "failed" => Self::Failed,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UserInfo {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub prefs: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModuleInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: PackKind,
    pub state: ModuleState,
    /// `/m/<id>/<version>/` when the pack has a web bundle.
    pub web_base: Option<String>,
    pub health: HealthStatus,
    pub description: String,
    #[serde(default)]
    pub last_error: Option<String>,
}

/// A nav entry as the shell sees it: the entry plus the module that renders it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NavInfo {
    pub module: String,
    #[serde(flatten)]
    pub entry: NavEntry,
}

/// A widget as the shell sees it: the spec plus the module that serves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WidgetInfo {
    pub module: String,
    #[serde(flatten)]
    pub spec: WidgetSpec,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShellFlags {
    /// `PF_ALLOW_UNSIGNED=1`: the UI shows a permanent warning banner.
    pub allow_unsigned: bool,
    /// `production`, `staging` or `dev`.
    pub env: String,
    /// True until the first admin is created.
    pub needs_setup: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ShellManifest {
    pub app: AppInfo,
    pub user: Option<UserInfo>,
    pub spaces: Vec<Space>,
    pub nav: Vec<NavInfo>,
    pub modules: Vec<ModuleInfo>,
    pub widgets: Vec<WidgetInfo>,
    pub connection_kinds: Vec<ConnectionKind>,
    pub settings: Vec<ModuleSettings>,
    pub flags: ShellFlags,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ModuleSettings {
    pub module: String,
    pub specs: Vec<SettingSpec>,
}

/// `shell.modules` event payload: install progress for the Modules page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ModuleProgress {
    pub id: String,
    pub state: ModuleState,
    /// 0 to 1, when known.
    #[serde(default)]
    pub progress: Option<f32>,
    #[serde(default)]
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug>(v: &T) {
        let s = serde_json::to_string(v).unwrap();
        let back: T = serde_json::from_str(&s).unwrap();
        assert_eq!(&back, v, "{s}");
    }

    #[test]
    fn static_manifest_parses_the_plan_example_and_round_trips() {
        let m: StaticManifest = serde_json::from_str(
            r#"{ "id": "plex", "name": "Plex", "version": "0.1.0",
                 "description": "Playback analytics from Plex Media Server.",
                 "host_api": "^1.0", "web_api": "^1.0", "depends_on": [],
                 "space_hints": ["media"], "icon": "play", "permissions": ["network"] }"#,
        )
        .unwrap();
        assert_eq!(m.kind, PackKind::Service);
        assert_eq!(m.permissions, vec![Permission::Network]);
        round_trip(&m);
    }

    #[test]
    fn unknown_permission_is_rejected() {
        let r: Result<StaticManifest, _> = serde_json::from_str(
            r#"{ "id": "x", "name": "X", "version": "0.1.0", "description": "",
                 "host_api": "^1", "permissions": ["root"] }"#,
        );
        assert!(r.is_err());
    }

    #[test]
    fn runtime_manifest_round_trips() {
        let m = RuntimeManifest {
            id: "demo".into(),
            version: "0.1.0".into(),
            nav: vec![NavEntry {
                space: "server".into(),
                section: "demo".into(),
                label: "Demo".into(),
                icon: "activity".into(),
                path: "/server/demo".into(),
                order: 10,
                views: vec![],
                routes: vec![RouteSpec {
                    pattern: "/server/demo".into(),
                    page: "main".into(),
                }],
                badge_topic: None,
                min_role: Role::Viewer,
            }],
            widgets: vec![WidgetSpec {
                id: "demo.ticks".into(),
                title: "Ticks".into(),
                sizes: vec![WidgetSize::S, WidgetSize::M],
                default_size: WidgetSize::S,
                topic: Some("demo.ticks".into()),
                link: None,
                min_role: Role::Viewer,
            }],
            settings: vec![SettingSpec {
                key: "interval_ms".into(),
                label: "Interval".into(),
                help: String::new(),
                kind: SettingKind::Int {
                    min: 10,
                    max: 60_000,
                },
                default: serde_json::json!(1000),
                admin_only: true,
            }],
            connection_kinds: vec![],
            job_kinds: vec![],
        };
        round_trip(&m);
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["settings"][0]["kind"]["type"], "int");
        assert_eq!(v["widgets"][0]["sizes"][1], "M");
    }

    #[test]
    fn roles_order_and_health_worst_wins() {
        assert!(Role::Admin.allows(Role::Viewer));
        assert!(!Role::Viewer.allows(Role::Admin));
        let r = HealthReport::from_components(vec![
            HealthComponent {
                component: "a".into(),
                status: HealthStatus::Ok,
                message: String::new(),
                at: 0,
            },
            HealthComponent {
                component: "b".into(),
                status: HealthStatus::Degraded,
                message: String::new(),
                at: 0,
            },
        ]);
        assert_eq!(r.status, HealthStatus::Degraded);
        assert_eq!(HealthReport::default().status, HealthStatus::Ok);
    }

    #[test]
    fn catalog_entry_flattens_the_manifest() {
        let v = serde_json::json!({
            "id": "demo", "name": "Demo", "version": "0.1.0", "description": "d",
            "host_api": "^1.0", "targets": { "x86_64-linux": { "url": "demo.tar.gz", "sha256": "ab", "size": 3 } }
        });
        let e: CatalogEntry = serde_json::from_value(v).unwrap();
        assert_eq!(e.manifest.id, "demo");
        round_trip(&e);
    }
}
