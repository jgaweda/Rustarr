// Typed calls to this module's routes (/api/m/{{id}}/...) and its topic.
// Module code never calls fetch directly: `api` and `liveQuery` go through the shell.
import { api, liveQuery, type LiveQuery, type SnapshotResponse } from '@platform/web-sdk';
import type { Summary } from './generated/Summary';

export const MODULE_ID = '{{id}}';

/** Carries the full Summary whenever it changes (src/model.rs, TOPIC_SUMMARY). */
export const TOPIC_SUMMARY = '{{id}}.summary';

const base = `/m/${MODULE_ID}`;

/** `GET /api/m/{{id}}/summary`: the latest snapshot. */
export function getSummary(): Promise<SnapshotResponse<Summary>> {
	return api<SnapshotResponse<Summary>>(`${base}/summary`);
}

/** `POST /api/m/{{id}}/reset`: admin only. Clears the samples. */
export function resetSummary(): Promise<void> {
	return api<void>(`${base}/reset`, { method: 'POST' });
}

/**
 * The summary as a live query: cached by the shell, replaced by every event on the topic.
 * The page and the widget share one entry. Call during component setup.
 */
export function summaryQuery(): LiveQuery<Summary> {
	return liveQuery<Summary>(`${MODULE_ID}:summary`, getSummary, { topic: TOPIC_SUMMARY, snapshot: true });
}
