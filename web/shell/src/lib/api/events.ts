/**
 * The single event stream (FE 3.3). One `EventSource` on `/api/events?topics=...`.
 *
 * - Tracks the set of wanted topics. When it changes, reconnects with the new list, debounced
 *   by 150 ms.
 * - On `open` after a reconnect, and on a `resync` event, calls every reconnect listener (the
 *   live-query cache refreshes its active queries).
 * - On error, closes and retries after 1s, 2s, 5s, then every 10s.
 * - When the tab is hidden for more than 60s, closes the stream; reopens on focus.
 * - Coalesces updates: at most one delivery per topic per animation frame (latest wins).
 *
 * The host names each SSE event after its topic and sends the BusEvent JSON as data. Named
 * events only reach listeners registered for that exact name, so the stream listens for each
 * exact topic it wants, plus unnamed `message` events (in case the host sends those, which is
 * the only way a `prefix.*` subscription can receive anything).
 */
import type { BusEvent } from './generated';

export type EventHandler = (data: unknown, event: BusEvent) => void;

export interface EventSourceLike {
	onopen: ((ev: Event) => unknown) | null;
	onerror: ((ev: Event) => unknown) | null;
	onmessage: ((ev: MessageEvent) => unknown) | null;
	addEventListener(type: string, fn: (ev: MessageEvent) => void): void;
	close(): void;
}

export interface EventStreamOptions {
	/** Default `/api/events`. */
	url?: string;
	createSource?: (url: string) => EventSourceLike;
	debounceMs?: number;
	backoffMs?: number[];
	hiddenCloseMs?: number;
	/** Schedules a flush. Default requestAnimationFrame, or a 16 ms timer without it. */
	frame?: (cb: () => void) => void;
	/** For visibility handling. Default `document` when present. */
	doc?: Pick<Document, 'addEventListener' | 'visibilityState'> | null;
}

export interface EventStream {
	on(topic: string, fn: EventHandler): () => void;
	/** Called on open after a reconnect and on `resync`. Returns the unsubscribe function. */
	onReconnect(fn: () => void): () => void;
	/** The topic list of the current connection, comma separated. Empty when closed. */
	connectedTopics(): string;
	close(): void;
}

export function topicMatches(pattern: string, topic: string): boolean {
	if (pattern === topic || pattern === '*') return true;
	if (pattern.endsWith('.*')) return topic.startsWith(pattern.slice(0, -1));
	return false;
}

export function createEventStream(opts: EventStreamOptions = {}): EventStream {
	const url = opts.url ?? '/api/events';
	const createSource =
		opts.createSource ?? ((u: string) => new EventSource(u, { withCredentials: true }) as unknown as EventSourceLike);
	const debounceMs = opts.debounceMs ?? 150;
	const backoff = opts.backoffMs ?? [1000, 2000, 5000, 10000];
	const hiddenCloseMs = opts.hiddenCloseMs ?? 60_000;
	const frame =
		opts.frame ??
		(typeof requestAnimationFrame === 'function'
			? (cb: () => void) => void requestAnimationFrame(() => cb())
			: (cb: () => void) => void setTimeout(cb, 16));

	const handlers = new Map<string, Set<EventHandler>>();
	const reconnectFns = new Set<() => void>();
	const pending = new Map<string, BusEvent>();

	let source: EventSourceLike | null = null;
	let current = '';
	let everOpened = false;
	let attempt = 0;
	let debounceTimer: ReturnType<typeof setTimeout> | undefined;
	let retryTimer: ReturnType<typeof setTimeout> | undefined;
	let hiddenTimer: ReturnType<typeof setTimeout> | undefined;
	let pausedForHidden = false;
	let flushScheduled = false;
	let visibilityBound = false;

	const wanted = () => [...handlers.keys()].sort().join(',');

	function fireReconnect() {
		for (const fn of reconnectFns) {
			try {
				fn();
			} catch (e) {
				console.error(e);
			}
		}
	}

	function deliver(event: BusEvent) {
		for (const [pattern, set] of handlers) {
			if (!topicMatches(pattern, event.topic)) continue;
			for (const fn of [...set]) {
				try {
					fn(event.data, event);
				} catch (e) {
					console.error(e);
				}
			}
		}
	}

	function flush() {
		flushScheduled = false;
		const batch = [...pending.values()];
		pending.clear();
		for (const ev of batch) deliver(ev);
	}

	function receive(raw: string, name: string | null) {
		let parsed: unknown;
		try {
			parsed = JSON.parse(raw);
		} catch {
			return;
		}
		let event: BusEvent;
		if (parsed && typeof parsed === 'object' && typeof (parsed as BusEvent).topic === 'string') {
			event = parsed as BusEvent;
		} else if (name) {
			event = { topic: name, rev: 0, data: parsed as BusEvent['data'] };
		} else {
			return;
		}
		pending.set(event.topic, event);
		if (!flushScheduled) {
			flushScheduled = true;
			frame(flush);
		}
	}

	function closeSource() {
		clearTimeout(retryTimer);
		retryTimer = undefined;
		if (source) {
			const s = source;
			source = null;
			s.onopen = s.onerror = s.onmessage = null;
			s.close();
		}
	}

	function bindVisibility() {
		if (visibilityBound) return;
		const doc = opts.doc === undefined ? (typeof document === 'undefined' ? null : document) : opts.doc;
		if (!doc) return;
		visibilityBound = true;
		doc.addEventListener('visibilitychange', () => {
			if (doc.visibilityState === 'hidden') {
				clearTimeout(hiddenTimer);
				hiddenTimer = setTimeout(() => {
					pausedForHidden = true;
					closeSource();
					current = '';
				}, hiddenCloseMs);
			} else {
				clearTimeout(hiddenTimer);
				if (pausedForHidden) {
					pausedForHidden = false;
					connect(wanted());
				}
			}
		});
	}

	function connect(topics: string) {
		closeSource();
		current = topics;
		if (!topics || pausedForHidden) {
			current = '';
			return;
		}
		bindVisibility();
		const es = createSource(`${url}?topics=${encodeURIComponent(topics)}`);
		source = es;
		es.onopen = () => {
			if (source !== es) return;
			attempt = 0;
			if (everOpened) fireReconnect();
			everOpened = true;
		};
		es.onerror = () => {
			if (source !== es) return;
			closeSource();
			current = '';
			const delay = backoff[Math.min(attempt, backoff.length - 1)] ?? 10_000;
			attempt++;
			retryTimer = setTimeout(() => connect(wanted()), delay);
		};
		// The host sends every bus event unnamed (topic inside the data); only `resync` is named.
		es.onmessage = (m) => receive(String(m.data), null);
		es.addEventListener('resync', () => {
			if (source === es) fireReconnect();
		});
	}

	function schedule() {
		clearTimeout(debounceTimer);
		debounceTimer = setTimeout(() => {
			debounceTimer = undefined;
			const next = wanted();
			// An error retry is pending: it will pick up the new set itself.
			if (retryTimer !== undefined && next) return;
			if (next !== current || (!source && next)) connect(next);
		}, debounceMs);
	}

	return {
		on(topic, fn) {
			let set = handlers.get(topic);
			const added = !set;
			if (!set) handlers.set(topic, (set = new Set()));
			set.add(fn);
			if (added) schedule();
			return () => {
				const s = handlers.get(topic);
				if (!s) return;
				s.delete(fn);
				if (s.size === 0) {
					handlers.delete(topic);
					schedule();
				}
			};
		},
		onReconnect(fn) {
			reconnectFns.add(fn);
			return () => reconnectFns.delete(fn);
		},
		connectedTopics: () => (source ? current : ''),
		close() {
			clearTimeout(debounceTimer);
			clearTimeout(hiddenTimer);
			closeSource();
			current = '';
			handlers.clear();
		}
	};
}

/** The shell's stream. Nothing connects until the first `on`. */
export const events = createEventStream();
