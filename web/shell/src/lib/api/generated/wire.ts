// Hand-written mirror of crates/pf-core/src/wire.rs, in the shape ts-rs 10 emits
// (Option<T> is `T | null`, serde_json::Value is JsonValue, flatten is an intersection).
// It will be replaced by `cargo xtask gen-types` output (decision D7). Do not edit one
// without the other; once the generator runs, do not edit this directory at all.

export type JsonValue =
	| number
	| string
	| boolean
	| null
	| Array<JsonValue>
	| { [key in string]?: JsonValue };

// ---------- identity ----------

export type Role = 'viewer' | 'admin';

// ---------- static manifest (module.json) and catalog ----------

export type PackKind = 'service' | 'view' | 'tool';

export type Activation = 'always' | 'on_demand';

export type Permission =
	| 'network'
	| 'docker_socket'
	| 'host_proc'
	| 'host_fs_read'
	| 'media_write'
	| 'spawn_process'
	| 'public_http'
	| 'share_store';

export type CapabilityUse = {
	capability: string;
	/** A semver range on the capability's major version, for example `^1`. */
	version: string;
	optional: boolean;
};

export type StaticManifest = {
	id: string;
	name: string;
	version: string;
	description: string;
	kind: PackKind;
	host_api: string;
	web_api: string | null;
	depends_on: Array<string>;
	space_hints: Array<string>;
	icon: string;
	permissions: Array<Permission>;
	provides: Array<CapabilityUse>;
	consumes: Array<CapabilityUse>;
	activation: Activation;
	public_routes: Array<string>;
	internal: boolean;
	nav: Array<NavEntry>;
	widgets: Array<WidgetSpec>;
};

export type PackTarget = {
	url: string;
	sha256: string;
	size: number;
};

export type CatalogEntry = StaticManifest & {
	/** Keyed by platform, `<arch>-<os>`, for example `x86_64-linux`. */
	targets: { [key in string]?: PackTarget };
};

export type CatalogIndex = {
	generated_at: number;
	modules: Array<CatalogEntry>;
};

// ---------- runtime manifest ----------

export type NavView = {
	id: string;
	label: string;
	path: string;
};

export type RouteSpec = {
	/** SPA path pattern, for example `/server/docker/:name`. */
	pattern: string;
	/** Key in the module web entry's `pages`. */
	page: string;
};

export type NavEntry = {
	space: string;
	section: string;
	label: string;
	/** Lucide icon name. */
	icon: string;
	path: string;
	order: number;
	views: Array<NavView>;
	routes: Array<RouteSpec>;
	/** Topic whose payload is `{ count?, tone }`. */
	badge_topic: string | null;
	min_role: Role;
};

export type WidgetSize = 'S' | 'M' | 'L' | 'XL';

export type WidgetSpec = {
	/** `<module>.<name>`. The part after the dot is the key in the web entry's `widgets`. */
	id: string;
	title: string;
	sizes: Array<WidgetSize>;
	default_size: WidgetSize;
	topic: string | null;
	link: string | null;
	min_role: Role;
};

export type SelectOption = {
	value: string;
	label: string;
};

export type SettingKind =
	| { type: 'bool' }
	| { type: 'int'; min: number; max: number }
	| { type: 'text' }
	| { type: 'select'; options: Array<SelectOption> }
	| { type: 'duration' }
	| { type: 'path' };

export type SettingSpec = {
	key: string;
	label: string;
	help: string;
	kind: SettingKind;
	default: JsonValue;
	admin_only: boolean;
};

export type ConnectionField = {
	key: string;
	label: string;
	secret: boolean;
	required: boolean;
	placeholder: string;
};

export type ConnectionKind = {
	kind: string;
	label: string;
	icon: string;
	fields: Array<ConnectionField>;
	multiple: boolean;
};

export type JobKind = {
	kind: string;
	label: string;
	concurrency: number;
	resumable: boolean;
};

export type RuntimeManifest = {
	id: string;
	version: string;
	nav: Array<NavEntry>;
	widgets: Array<WidgetSpec>;
	settings: Array<SettingSpec>;
	connection_kinds: Array<ConnectionKind>;
	job_kinds: Array<JobKind>;
};

// ---------- events and health ----------

export type BusEvent = {
	topic: string;
	rev: number;
	data: JsonValue;
};

export type HealthStatus = 'ok' | 'degraded' | 'down';

export type HealthComponent = {
	component: string;
	status: HealthStatus;
	message: string;
	at: number;
};

export type HealthReport = {
	status: HealthStatus;
	components: Array<HealthComponent>;
};

export type NotifyLevel = 'info' | 'success' | 'warning' | 'error';

// ---------- HTTP envelopes ----------

export type ErrorBody = {
	/** Either a catalogue code (`PLEX-UP-001`) or a generic snake_case code (`not_found`). */
	code: string;
	message: string;
	title: string | null;
	help: string | null;
	chain: Array<string>;
	request_id: string | null;
	details: JsonValue;
};

export type ErrorEnvelope = {
	error: ErrorBody;
};

export type SnapshotResponse<T> = {
	data: T | null;
	updated_at: number | null;
	stale: boolean;
};

// ---------- shell manifest (GET /api/shell/manifest) ----------

export type Space = {
	id: string;
	label: string;
	icon: string;
	order: number;
	accent: string;
};

export type ModuleState =
	| 'available'
	| 'installing'
	| 'starting'
	| 'running'
	| 'degraded'
	| 'stopping'
	| 'crashed'
	| 'failed';

export type AppInfo = {
	name: string;
	version: string;
};

export type UserInfo = {
	id: number;
	username: string;
	role: Role;
	prefs: JsonValue;
};

export type ModuleInfo = {
	id: string;
	name: string;
	version: string;
	kind: PackKind;
	state: ModuleState;
	/** `/m/<id>/<version>/` when the pack has a web bundle. */
	web_base: string | null;
	health: HealthStatus;
	description: string;
	last_error: string | null;
};

export type WidgetInfo = WidgetSpec & {
	module: string;
};

export type ShellFlags = {
	allow_unsigned: boolean;
	/** `production`, `staging` or `dev`. */
	env: string;
	/** True until the first admin is created. */
	needs_setup: boolean;
};

export type ModuleSettings = {
	module: string;
	specs: Array<SettingSpec>;
};

/** A nav entry plus the module that renders it (pf-core NavInfo). */
export type NavInfo = { module: string } & NavEntry;

export type ShellManifest = {
	app: AppInfo;
	user: UserInfo | null;
	spaces: Array<Space>;
	nav: Array<NavInfo>;
	modules: Array<ModuleInfo>;
	widgets: Array<WidgetInfo>;
	connection_kinds: Array<ConnectionKind>;
	settings: Array<ModuleSettings>;
	flags: ShellFlags;
};

/** `shell.modules` event payload: install progress for the Modules page. */
export type ModuleProgress = {
	id: string;
	state: ModuleState;
	/** 0 to 1, when known. */
	progress: number | null;
	message: string | null;
};
