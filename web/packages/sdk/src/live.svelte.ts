/**
 * The runes wrapper around the host's live queries (FE 3.2).
 *
 *   const summary = liveQuery('demo:summary', getSummary, { topic: 'demo.summary', snapshot: true });
 *   {#if summary.current.data} ... {/if}
 *
 * Keys are namespaced by module id (`<module id>:<name>`) so the shell can drop a module's
 * entries when it is disabled. Call it during component setup.
 */
import { fromStore } from 'svelte/store';
import { live, type LiveOptions, type LiveValue } from './host';
import type { SnapshotResponse } from './wire';

export interface LiveQuery<T> {
	readonly current: LiveValue<T>;
	refresh(): Promise<void>;
}

export function liveQuery<T>(
	key: string,
	fetcher: () => Promise<SnapshotResponse<T>>,
	opts: LiveOptions<T> & { snapshot: true }
): LiveQuery<T>;
export function liveQuery<T>(key: string, fetcher: () => Promise<T>, opts?: LiveOptions<T>): LiveQuery<T>;
export function liveQuery<T>(
	key: string,
	fetcher: () => Promise<unknown>,
	opts?: LiveOptions<T>
): LiveQuery<T> {
	const store = live<T>(key, fetcher as () => Promise<T>, opts);
	const box = fromStore(store);
	return {
		get current() {
			return box.current;
		},
		refresh: () => store.refresh()
	};
}
