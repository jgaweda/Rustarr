/**
 * Response shapes of host endpoints that have no Rust wire type yet. When the host adds a
 * type for one of these, move it to the generated set and delete it here.
 */
import type { JsonValue, SettingSpec } from './generated';

/** `GET /api/settings/{module}` */
export type ModuleSettingsResponse = {
	specs: SettingSpec[];
	values: Record<string, JsonValue>;
};

/** `GET /api/shell/modules/{id}/logs` */
export type ModuleLogsResponse = {
	lines: string[];
};

/** Payload of a nav entry's `badge_topic` (FE 4.2). */
export type BadgePayload = {
	count?: number | null;
	tone: 'neutral' | 'info' | 'warn' | 'error';
};
