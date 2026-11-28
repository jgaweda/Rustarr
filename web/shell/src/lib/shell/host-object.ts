/**
 * Builds and installs `window.__platform` (FE 2.2). Installed by the root layout at boot and,
 * at the latest, by module-loader before the first module import.
 *
 * Everything a module bundle may use from the shell goes through this object. Its shape is
 * `PlatformHost` in @platform/web-sdk and is versioned as web_api 1.x.
 */
import { goto } from '$app/navigation';
import { page } from '$app/state';
import {
	pfError,
	type HostWidgets,
	type LiveFn,
	type MountHandle,
	type PlatformHost,
	type Role,
	type WidgetProps
} from '@platform/web-sdk';
import { api } from '$lib/api/client';
import { events } from '$lib/api/events';
import { live } from '$lib/api/live.svelte';
import { BEACON_MS } from '$lib/motion/beacon';
import { prefersReducedMotion } from '$lib/motion/motion';
import { CODES } from './codes';
import { shell } from './manifest.svelte';
import { loadWidget } from './module-loader';
import { roleAllows } from './nav';
import { confirm, toast } from './overlays.svelte';
import { readPrefs } from './prefs';

/** The minor version of web_api this shell implements. 0: the plan's members plus `widgets`. */
export const WEB_API_MINOR = 0;

const beaconTimers = new WeakMap<HTMLElement, ReturnType<typeof setTimeout>>();

/** The Beacon (FE 6.4): one band of light crosses `el` once. Nothing under reduced motion. */
export function fireBeacon(el: HTMLElement): void {
	if (prefersReducedMotion()) return;
	el.classList.add('beacon');
	clearTimeout(beaconTimers.get(el));
	// Restart the sweep if it is already running.
	delete el.dataset.beacon;
	void el.offsetWidth;
	el.dataset.beacon = 'on';
	beaconTimers.set(
		el,
		setTimeout(() => {
			delete el.dataset.beacon;
			beaconTimers.delete(el);
		}, BEACON_MS)
	);
}

const widgets: HostWidgets = {
	async mount(widgetId: string, target: HTMLElement, props: WidgetProps): Promise<MountHandle<WidgetProps>> {
		const m = shell.manifest;
		const spec = m?.widgets.find((w) => w.id === widgetId);
		if (!m || !spec) throw pfError(CODES.WIDGET_UNKNOWN, `No installed module provides widget "${widgetId}".`, { widget: widgetId });
		if (!roleAllows(m.user?.role, spec.min_role)) {
			throw pfError(CODES.WIDGET_FORBIDDEN, `Widget "${widgetId}" needs the ${spec.min_role} role.`, { widget: widgetId });
		}
		const mod = m.modules.find((x) => x.id === spec.module);
		if (!mod) {
			throw pfError(CODES.MODULE_NOT_INSTALLED, `The module "${spec.module}" is not installed.`, { widget: widgetId, module: spec.module });
		}
		const dot = widgetId.indexOf('.');
		const key = dot === -1 ? widgetId : widgetId.slice(dot + 1);
		const mountable = await loadWidget(mod, key);
		return mountable.mount(target, props);
	}
};

export function createHost(): PlatformHost {
	return {
		webApi: Object.freeze({ major: 1 as const, minor: WEB_API_MINOR }),
		api,
		live: live as LiveFn,
		events: Object.freeze({ on: (topic: string, fn: Parameters<typeof events.on>[1]) => events.on(topic, fn) }),
		nav: Object.freeze({
			async go(path: string, opts: { replace?: boolean; keepFocus?: boolean; noScroll?: boolean } = {}) {
				if (!path.startsWith('/') || path.startsWith('//')) {
					throw pfError(CODES.NAV_EXTERNAL, `nav.go only takes app paths, not "${path}".`);
				}
				// SvelteKit 3 folds keepFocus and noScroll into one option: `reset: false` leaves both alone.
				await goto(path, { replace: opts.replace, reset: opts.keepFocus || opts.noScroll ? false : undefined });
			},
			get current() {
				const u = page.url;
				return { pathname: u.pathname, search: u.search, hash: u.hash };
			}
		}),
		get user() {
			return shell.manifest?.user ?? null;
		},
		can(role: Role) {
			return roleAllows(shell.manifest?.user?.role, role);
		},
		toast,
		confirm,
		beacon: fireBeacon,
		get prefs() {
			return readPrefs(shell.manifest?.user?.prefs);
		},
		widgets: Object.freeze(widgets)
	};
}

/** Install the host object once. Safe to call many times. */
export function installHost(): PlatformHost | null {
	if (typeof window === 'undefined') return null;
	if (!window.__platform) {
		Object.defineProperty(window, '__platform', {
			value: Object.freeze(createHost()),
			writable: false,
			configurable: false,
			enumerable: false
		});
	}
	return window.__platform ?? null;
}
