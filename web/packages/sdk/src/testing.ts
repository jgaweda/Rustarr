/**
 * A small fake host object for module tests and standalone development (FE 2.4).
 *
 *   const fake = installFakeHost({ handlers, user: { id: 1, username: 'a', role: 'admin', prefs: {} } });
 *   fake.emit('demo.summary', { total: 3, last_at: null, last_minute: 0 });
 *
 * `handlers` maps `"<METHOD> <path>"` (path relative to `/api`, no query) to a function that
 * returns the JSON body, or throws `{ status, code, message }`.
 */
import type {
	ApiInit,
	EventHandler,
	LiveOptions,
	LiveStore,
	LiveValue,
	PlatformHost,
	Prefs,
	ToastInput
} from './host';
import type { MountHandle, WidgetProps } from './types';
import type { BusEvent, Role, UserInfo } from './wire';

export type MockHandler = (req: { method: string; path: string; query: URLSearchParams; body: unknown }) => unknown;
export type MockHandlers = Record<string, MockHandler>;

export interface FakeHostOptions {
	handlers?: MockHandlers;
	user?: UserInfo | null;
	prefs?: Partial<Prefs>;
	confirmAnswer?: boolean;
}

export interface FakeHost extends PlatformHost {
	emit(topic: string, data: unknown): void;
	toasts: ToastInput[];
	calls: Array<{ method: string; path: string; body: unknown }>;
}

class FakeApiError extends Error {
	override name = 'ApiError';
	constructor(
		readonly status: number,
		readonly code: string,
		message: string,
		readonly requestId: string | null = null
	) {
		super(message);
	}
}

export function createFakeHost(opts: FakeHostOptions = {}): FakeHost {
	const handlers = opts.handlers ?? {};
	const listeners = new Map<string, Set<EventHandler>>();
	const toasts: ToastInput[] = [];
	const calls: FakeHost['calls'] = [];
	let rev = 0;

	async function api<T>(path: string, init: ApiInit = {}): Promise<T> {
		const method = (init.method ?? 'GET').toUpperCase();
		const clean = path.replace(/^\/api(?=\/)/, '');
		const [p, q] = clean.split('?');
		const query = new URLSearchParams(q ?? '');
		for (const [k, v] of Object.entries(init.query ?? {})) if (v != null) query.set(k, String(v));
		const body = init.json;
		calls.push({ method, path: p ?? clean, body });
		const handler = handlers[`${method} ${p}`];
		if (!handler) throw new FakeApiError(404, 'not_found', `No mock for ${method} ${p}`);
		try {
			return (await handler({ method, path: p ?? clean, query, body })) as T;
		} catch (e) {
			const o = e as { status?: number; code?: string; message?: string };
			throw new FakeApiError(o.status ?? 500, o.code ?? 'internal', o.message ?? 'Mock error');
		}
	}

	function on(topic: string, fn: EventHandler) {
		let set = listeners.get(topic);
		if (!set) listeners.set(topic, (set = new Set()));
		set.add(fn);
		return () => set.delete(fn);
	}

	function emit(topic: string, data: unknown) {
		const event: BusEvent = { topic, rev: ++rev, data: data as BusEvent['data'] };
		for (const [pattern, set] of listeners) {
			const match =
				pattern === topic || (pattern.endsWith('.*') && topic.startsWith(pattern.slice(0, -1)));
			if (match) for (const fn of set) fn(data, event);
		}
	}

	function live<T>(_key: string, fetcher: () => Promise<unknown>, o: LiveOptions<T> = {}): LiveStore<T> {
		let value: LiveValue<T> = { data: undefined, updatedAt: null, stale: false, error: null, loading: true };
		const subs = new Set<(v: LiveValue<T>) => void>();
		const set = (v: LiveValue<T>) => {
			value = v;
			for (const s of subs) s(value);
		};
		const refresh = async () => {
			set({ ...value, loading: true });
			try {
				const res = (await fetcher()) as Record<string, unknown>;
				if (o.snapshot) {
					set({
						data: (res.data ?? null) as T | null,
						updatedAt: (res.updated_at as number | null) ?? null,
						stale: !!res.stale,
						error: null,
						loading: false
					});
				} else {
					set({ data: res as T, updatedAt: Date.now(), stale: false, error: null, loading: false });
				}
			} catch (error) {
				set({ ...value, error, loading: false });
			}
		};
		let off: (() => void) | null = null;
		return {
			subscribe(run) {
				subs.add(run);
				run(value);
				if (subs.size === 1) {
					if (o.topic)
						off = on(o.topic, (data) => {
							const next = o.fromEvent ? o.fromEvent(data) : (data as T | null | undefined);
							if (next === undefined || next === null) void refresh();
							else set({ data: next, updatedAt: Date.now(), stale: false, error: null, loading: false });
						});
					void refresh();
				}
				return () => {
					subs.delete(run);
					if (subs.size === 0) off?.();
				};
			},
			refresh,
			peek: () => value
		};
	}

	const user = opts.user === undefined ? { id: 1, username: 'tester', role: 'admin' as Role, prefs: {} } : opts.user;
	const prefs: Prefs = { theme: 'dark', density: 'comfortable', reducedMotion: true, timeFormat: 'auto', ...opts.prefs };

	return {
		webApi: { major: 1, minor: 0 },
		api,
		live: live as PlatformHost['live'],
		events: { on },
		nav: {
			go: async () => {},
			get current() {
				return { pathname: '/', search: '', hash: '' };
			}
		},
		user,
		can: (role: Role) => !!user && (role === 'viewer' || user.role === 'admin'),
		toast: (t) => void toasts.push(typeof t === 'string' ? { message: t } : t),
		confirm: async () => opts.confirmAnswer ?? true,
		beacon: () => {},
		prefs,
		widgets: {
			mount: async (): Promise<MountHandle<WidgetProps>> => ({ update() {}, destroy() {} })
		},
		emit,
		toasts,
		calls
	};
}

/** Create a fake host and install it as `window.__platform`. */
export function installFakeHost(opts: FakeHostOptions = {}): FakeHost {
	const fake = createFakeHost(opts);
	(globalThis as unknown as { window?: Window }).window ??= globalThis as unknown as Window;
	window.__platform = fake;
	return fake;
}
