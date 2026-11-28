/**
 * The host object (docs/platform/02-FRONTEND.md section 2.2).
 *
 * The shell sets `window.__platform` before any module bundle loads. Module code never reads
 * the global directly; it imports the typed accessors below:
 *
 *   import { api, live, events, nav, toast, can } from '@platform/web-sdk';
 *
 * Every accessor looks the host up at call time, so importing this file before the host
 * exists (in tests or in the dev harness) is safe.
 *
 * The object is part of `web_api` 1.x. Adding a member is a minor bump. Removing or changing
 * one is a major bump.
 */
import type { MountHandle, WidgetProps } from './types';
import type { BusEvent, Role, SnapshotResponse, UserInfo } from './wire';

export interface WebApiVersion {
	major: 1;
	minor: number;
}

export interface ApiInit extends Omit<RequestInit, 'body'> {
	body?: BodyInit | null;
	/** Sent as JSON with `Content-Type: application/json`. */
	json?: unknown;
	/** Appended as a query string. `null` and `undefined` values are skipped. */
	query?: Record<string, string | number | boolean | null | undefined>;
	/** Do not send the browser to the sign-in page on a 401. */
	noRedirect?: boolean;
}

/**
 * The shell's fetch client. `path` is relative to `/api`, so a module calls
 * `api('/m/<id>/summary')`. Resolves to the parsed JSON body, or `undefined` for 204.
 * Rejects with an `ApiError` (see `isApiError`).
 */
export type ApiFn = <T = unknown>(path: string, init?: ApiInit) => Promise<T>;

/** The value a live query holds. `data` is `undefined` until the first load. */
export interface LiveValue<T> {
	/** `undefined`: never loaded. `null`: loaded, the snapshot is empty. */
	data: T | null | undefined;
	/** Unix ms of the data, from the snapshot's `updated_at` or the time it arrived. */
	updatedAt: number | null;
	stale: boolean;
	/** The last error. Kept next to old data, cleared by the next success. */
	error: unknown;
	loading: boolean;
}

/**
 * A live query as a Svelte store contract (`subscribe` calls `run` synchronously with the
 * current value). This works across separately bundled Svelte runtimes. Module code usually
 * wraps it with `liveQuery` from this package to get runes.
 */
export interface LiveStore<T> {
	subscribe(run: (value: LiveValue<T>) => void): () => void;
	refresh(): Promise<void>;
	/** The current value without subscribing. */
	peek(): LiveValue<T>;
}

export interface LiveOptions<T> {
	/** Topic to follow. An event with data replaces `data`; an event without data refreshes. */
	topic?: string;
	/** The fetcher returns `{ data, updated_at, stale }`; unwrap it. */
	snapshot?: boolean;
	/** Turn an event payload into the query's data. Return `undefined` to refresh instead. */
	fromEvent?: (data: unknown) => T | null | undefined;
}

export interface LiveFn {
	<T>(
		key: string,
		fetcher: () => Promise<SnapshotResponse<T>>,
		opts: LiveOptions<T> & { snapshot: true }
	): LiveStore<T>;
	<T>(key: string, fetcher: () => Promise<T>, opts?: LiveOptions<T>): LiveStore<T>;
}

export type EventHandler = (data: unknown, event: BusEvent) => void;

export interface HostEvents {
	/**
	 * Follow a topic on the shared event stream. `topic` may end in `.*`. Returns the
	 * unsubscribe function.
	 */
	on(topic: string, fn: EventHandler): () => void;
}

export interface NavLocation {
	pathname: string;
	search: string;
	hash: string;
}

export interface HostNav {
	/** Navigate through the shell router, so transitions and selection apply. */
	go(path: string, opts?: { replace?: boolean; keepFocus?: boolean; noScroll?: boolean }): Promise<void>;
	readonly current: NavLocation;
}

export type ToastTone = 'neutral' | 'success' | 'warn' | 'error';

export interface ToastInput {
	message: string;
	title?: string;
	tone?: ToastTone;
	/** Default 5000. 0 keeps the toast until it is dismissed. */
	timeoutMs?: number;
}

export interface ConfirmOptions {
	title: string;
	body?: string;
	/** Shown as a list under the body, for example the permissions a module asks for. */
	items?: string[];
	confirmLabel?: string;
	cancelLabel?: string;
	/** Styles the confirm button as destructive. */
	danger?: boolean;
}

export type ThemePref = 'auto' | 'dark' | 'light';
export type DensityPref = 'comfortable' | 'compact';
export type TimeFormatPref = 'auto' | '12h' | '24h';

export interface Prefs {
	theme: ThemePref;
	density: DensityPref;
	/** True when the user or the system asks for reduced motion. */
	reducedMotion: boolean;
	timeFormat: TimeFormatPref;
}

export interface HostWidgets {
	/**
	 * Mount another module's widget (used by the dashboard). The shell resolves the widget's
	 * module from the manifest, loads that module's entry and calls `entry.widgets[key]`.
	 * Rejects when the widget is unknown, its module is not installed, or loading fails.
	 */
	mount(widgetId: string, target: HTMLElement, props: WidgetProps): Promise<MountHandle<WidgetProps>>;
}

export interface PlatformHost {
	readonly webApi: WebApiVersion;
	readonly api: ApiFn;
	readonly live: LiveFn;
	readonly events: HostEvents;
	readonly nav: HostNav;
	readonly user: UserInfo | null;
	can(role: Role): boolean;
	toast(input: ToastInput | string): void;
	confirm(opts: ConfirmOptions): Promise<boolean>;
	/** The success gesture: one band of light crosses `el` once. */
	beacon(el: HTMLElement): void;
	readonly prefs: Prefs;
	readonly widgets: HostWidgets;
}

declare global {
	interface Window {
		__platform?: PlatformHost;
	}
}

/** The installed host object. Throws when the shell has not installed it. */
export function host(): PlatformHost {
	const h = typeof window === 'undefined' ? undefined : window.__platform;
	if (!h) {
		throw new Error(
			'The platform host object is missing. Module code must run inside the shell or the dev harness.'
		);
	}
	return h;
}

/** True when a host object is installed. */
export function hasHost(): boolean {
	return typeof window !== 'undefined' && !!window.__platform;
}

export const api: ApiFn = (path, init) => host().api(path, init);

export const live: LiveFn = ((key: string, fetcher: () => Promise<unknown>, opts?: LiveOptions<unknown>) =>
	host().live(key, fetcher, opts)) as LiveFn;

export const events: HostEvents = {
	on: (topic, fn) => host().events.on(topic, fn)
};

export const nav: HostNav = {
	go: (path, opts) => host().nav.go(path, opts),
	get current() {
		return host().nav.current;
	}
};

/** The signed-in user, or null. */
export function user(): UserInfo | null {
	return host().user;
}

/** True when the signed-in user has at least `role`. */
export function can(role: Role): boolean {
	return host().can(role);
}

export function toast(input: ToastInput | string): void {
	host().toast(input);
}

export function confirm(opts: ConfirmOptions): Promise<boolean> {
	return host().confirm(opts);
}

export function beacon(el: HTMLElement): void {
	host().beacon(el);
}

export function prefs(): Prefs {
	return host().prefs;
}

export const widgets: HostWidgets = {
	mount: (widgetId, target, props) => host().widgets.mount(widgetId, target, props)
};
