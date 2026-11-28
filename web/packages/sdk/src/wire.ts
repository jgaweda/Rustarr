/**
 * The subset of the wire types a module bundle needs. These mirror
 * `crates/pf-core/src/wire.rs` by hand and will be replaced by `cargo xtask gen-types`
 * (ts-rs) output. Do not change a shape here without changing the Rust type.
 *
 * The shell has the full set in `web/shell/src/lib/api/generated/`.
 */

export type JsonValue =
	| number
	| string
	| boolean
	| null
	| JsonValue[]
	| { [key in string]?: JsonValue };

export type Role = 'viewer' | 'admin';

export type WidgetSize = 'S' | 'M' | 'L' | 'XL';

export type UserInfo = {
	id: number;
	username: string;
	role: Role;
	prefs: JsonValue;
};

/** One event on the SSE stream. The event name on the wire is the topic. */
export type BusEvent = {
	topic: string;
	rev: number;
	data: JsonValue;
};

/** What snapshot GET endpoints return. Times are Unix milliseconds. */
export type SnapshotResponse<T> = {
	data: T | null;
	updated_at: number | null;
	stale: boolean;
};

export type ErrorBody = {
	code: string;
	message: string;
	title: string | null;
	help: string | null;
	chain: Array<string>;
	request_id: string | null;
	details: JsonValue;
};

export type ErrorEnvelope = { error: ErrorBody };
