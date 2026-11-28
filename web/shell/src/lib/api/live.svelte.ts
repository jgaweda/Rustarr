/**
 * Live queries (FE 3.2): a cache of `{ data, updatedAt, stale, error, loading }` by key, kept
 * fresh by topics on the event stream. Modules reach it through the host object as `live`.
 *
 * - Each query is a Svelte store contract (`subscribe` calls `run` synchronously with the
 *   current value), so it works across separately bundled Svelte runtimes.
 * - A second subscriber of a key gets the cached value in the same frame. The query
 *   revalidates in the background when it was fetched more than a second ago.
 * - With `topic`, an event with data replaces `data`; an event without data refreshes.
 * - Entries with no subscriber are dropped after 5 minutes. Keys are `<module id>:<name>`,
 *   so `clear('<module id>:')` drops a disabled module's entries.
 */
import { fromStore } from 'svelte/store';
import type { LiveOptions, LiveStore, LiveValue } from '@platform/web-sdk';
import { events, type EventHandler } from './events';

export interface LiveCacheDeps {
	on: (topic: string, fn: EventHandler) => () => void;
	now?: () => number;
	/** Default 5 minutes. */
	evictMs?: number;
	/** A subscribe within this many ms of the last fetch does not refetch. Default 1000. */
	freshMs?: number;
}

interface Entry {
	key: string;
	value: LiveValue<unknown>;
	subs: Set<(v: LiveValue<unknown>) => void>;
	fetcher: () => Promise<unknown>;
	opts: LiveOptions<unknown>;
	inflight: Promise<void> | null;
	lastFetch: number;
	evictTimer: ReturnType<typeof setTimeout> | undefined;
	offEvent: (() => void) | null;
	store: LiveStore<unknown>;
}

export interface LiveCache {
	live<T>(key: string, fetcher: () => Promise<unknown>, opts?: LiveOptions<T>): LiveStore<T>;
	/** Refresh every query that has a subscriber; mark the rest for refetch. */
	refreshAll(): void;
	/** Drop every entry whose key starts with `prefix`. */
	clear(prefix: string): void;
	has(key: string): boolean;
	size(): number;
}

const EMPTY: LiveValue<unknown> = {
	data: undefined,
	updatedAt: null,
	stale: false,
	error: null,
	loading: true
};

function isSnapshot(v: unknown): v is { data: unknown; updated_at: number | null; stale: boolean } {
	return typeof v === 'object' && v !== null && 'data' in v && 'stale' in v;
}

export function createLiveCache(deps: LiveCacheDeps): LiveCache {
	const now = deps.now ?? (() => Date.now());
	const evictMs = deps.evictMs ?? 5 * 60_000;
	const freshMs = deps.freshMs ?? 1000;
	const entries = new Map<string, Entry>();

	function emit(entry: Entry, next: LiveValue<unknown>) {
		entry.value = next;
		for (const run of [...entry.subs]) run(next);
	}

	function refresh(entry: Entry): Promise<void> {
		if (entry.inflight) return entry.inflight;
		emit(entry, { ...entry.value, loading: true });
		const started = now();
		entry.lastFetch = started;
		const p = (async () => {
			try {
				const res = await entry.fetcher();
				if (entries.get(entry.key) !== entry) return;
				if (entry.opts.snapshot) {
					if (!isSnapshot(res)) throw new Error(`Live query ${entry.key}: the response is not a snapshot.`);
					emit(entry, {
						data: res.data ?? null,
						updatedAt: res.updated_at ?? null,
						stale: !!res.stale,
						error: null,
						loading: false
					});
				} else {
					emit(entry, { data: res, updatedAt: now(), stale: false, error: null, loading: false });
				}
			} catch (error) {
				if (entries.get(entry.key) !== entry) return;
				emit(entry, { ...entry.value, error, loading: false });
			} finally {
				entry.inflight = null;
			}
		})();
		entry.inflight = p;
		return p;
	}

	function attachEvents(entry: Entry) {
		const topic = entry.opts.topic;
		if (!topic || entry.offEvent) return;
		entry.offEvent = deps.on(topic, (data) => {
			const mapped = entry.opts.fromEvent ? entry.opts.fromEvent(data) : data;
			if (mapped === undefined || mapped === null) {
				void refresh(entry);
				return;
			}
			emit(entry, { data: mapped, updatedAt: now(), stale: false, error: null, loading: entry.value.loading });
		});
	}

	function detachEvents(entry: Entry) {
		entry.offEvent?.();
		entry.offEvent = null;
	}

	function drop(entry: Entry) {
		clearTimeout(entry.evictTimer);
		detachEvents(entry);
		entries.delete(entry.key);
	}

	function create(key: string, fetcher: () => Promise<unknown>, opts: LiveOptions<unknown>): Entry {
		const entry = {
			key,
			value: EMPTY,
			subs: new Set(),
			fetcher,
			opts,
			inflight: null,
			lastFetch: 0,
			evictTimer: undefined,
			offEvent: null
		} as unknown as Entry;
		entry.store = {
			subscribe(run) {
				entry.subs.add(run);
				run(entry.value);
				if (entry.subs.size === 1) {
					clearTimeout(entry.evictTimer);
					entry.evictTimer = undefined;
					attachEvents(entry);
					const loaded = entry.value.data !== undefined;
					if (!entry.inflight && (!loaded || now() - entry.lastFetch > freshMs)) void refresh(entry);
				}
				return () => {
					if (!entry.subs.delete(run)) return;
					if (entry.subs.size === 0) {
						detachEvents(entry);
						clearTimeout(entry.evictTimer);
						entry.evictTimer = setTimeout(() => {
							if (entry.subs.size === 0 && entries.get(key) === entry) drop(entry);
						}, evictMs);
					}
				};
			},
			refresh: () => refresh(entry),
			peek: () => entry.value
		};
		entries.set(key, entry);
		// Nobody subscribed yet: start the eviction clock so an unused entry does not stay.
		entry.evictTimer = setTimeout(() => {
			if (entry.subs.size === 0 && entries.get(key) === entry) drop(entry);
		}, evictMs);
		return entry;
	}

	return {
		live<T>(key: string, fetcher: () => Promise<unknown>, opts: LiveOptions<T> = {}): LiveStore<T> {
			let entry = entries.get(key);
			if (entry) {
				// The latest caller's fetcher and options win (same key, same data).
				entry.fetcher = fetcher;
				const topicChanged = entry.opts.topic !== opts.topic;
				entry.opts = opts as LiveOptions<unknown>;
				if (topicChanged && entry.subs.size > 0) {
					detachEvents(entry);
					attachEvents(entry);
				}
				if (entry.subs.size > 0 && !entry.inflight && now() - entry.lastFetch > freshMs) void refresh(entry);
			} else {
				entry = create(key, fetcher, opts as LiveOptions<unknown>);
			}
			return entry.store as LiveStore<T>;
		},
		refreshAll() {
			for (const entry of entries.values()) {
				if (entry.subs.size > 0) void refresh(entry);
				else entry.lastFetch = 0;
			}
		},
		clear(prefix: string) {
			for (const entry of [...entries.values()]) if (entry.key.startsWith(prefix)) drop(entry);
		},
		has: (key) => entries.has(key),
		size: () => entries.size
	};
}

/** The shell's cache, on the shell's event stream. */
export const liveCache = createLiveCache({ on: events.on });
events.onReconnect(() => liveCache.refreshAll());

export const live = liveCache.live;

/** For shell components: a live query as a rune-friendly `{ current }`. */
export function useLive<T>(key: string, fetcher: () => Promise<unknown>, opts?: LiveOptions<T>) {
	const store = live<T>(key, fetcher, opts);
	const box = fromStore(store);
	return {
		get current(): LiveValue<T> {
			return box.current;
		},
		refresh: () => store.refresh()
	};
}
