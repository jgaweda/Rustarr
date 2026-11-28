/**
 * The shell's view of the host: the manifest, and the nav model derived from it.
 *
 * The manifest is fetched at boot and again on every `shell.manifest` or `shell.health`
 * event, so enabling or disabling a module updates the nav without a reload. When a module
 * leaves the manifest (or changes version) its loader cache, stylesheet and live queries go.
 */
import { api } from '$lib/api/client';
import { events } from '$lib/api/events';
import type { ShellManifest } from '$lib/api/generated';
import { rememberRoutes } from './known-routes';
import { forgetModule } from './module-loader';
import { buildNav, EMPTY_NAV, savedSpaceOrder, type NavModel } from './nav';

class ShellState {
	manifest = $state<ShellManifest | null>(null);
	error = $state<unknown>(null);
	loading = $state(false);
	nav: NavModel = $derived(
		this.manifest
			? buildNav(this.manifest, {
					role: this.manifest.user?.role ?? null,
					spaceOrder: savedSpaceOrder(this.manifest.user?.prefs)
				})
			: EMPTY_NAV
	);
	user = $derived(this.manifest?.user ?? null);
}

export const shell = new ShellState();

let inflight: Promise<ShellManifest> | null = null;
let again = false;

function apply(next: ShellManifest) {
	const prev = shell.manifest;
	if (prev) {
		for (const m of prev.modules) {
			const now = next.modules.find((n) => n.id === m.id);
			if (!now || now.version !== m.version || !now.web_base) forgetModule(m.id);
		}
	}
	shell.manifest = next;
	shell.error = null;
	rememberRoutes(next);
}

/** Fetch the manifest. Concurrent calls share one request; a call during a request queues one more. */
export function loadManifest(): Promise<ShellManifest> {
	if (inflight) {
		again = true;
		return inflight;
	}
	shell.loading = true;
	inflight = api<ShellManifest>('/shell/manifest', { noRedirect: true })
		.then((m) => {
			apply(m);
			return m;
		})
		.catch((e: unknown) => {
			shell.error = e;
			throw e;
		})
		.finally(() => {
			inflight = null;
			shell.loading = false;
			if (again) {
				again = false;
				void loadManifest().catch(() => {});
			}
		});
	return inflight;
}

let unwatch: (() => void) | null = null;

/** Follow the kernel topics. Only while signed in: the event stream needs a session. */
export function watchManifest(): () => void {
	if (unwatch) return unwatch;
	const refetch = () => void loadManifest().catch(() => {});
	const offs = [events.on('shell.manifest', refetch), events.on('shell.health', refetch)];
	unwatch = () => {
		for (const off of offs) off();
		unwatch = null;
	};
	return unwatch;
}
