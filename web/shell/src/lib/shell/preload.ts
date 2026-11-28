/**
 * Preloading (FE 2.3): on hover or touchstart of a nav link, load the module entry for that
 * path and its page chunk, so the click mounts at once.
 */
import { shell } from './manifest.svelte';
import { preloadPage } from './module-loader';
import { matchRoute } from './nav';

export function preloadPath(path: string): void {
	const m = matchRoute(shell.nav, path);
	if (!m?.module) return;
	const mod = shell.manifest?.modules.find((x) => x.id === m.module);
	if (!mod || (mod.state !== 'running' && mod.state !== 'degraded')) return;
	preloadPage(mod, m.page);
}

/** Svelte action for a link: preload its path on pointerenter and touchstart. */
export function preloadOnIntent(node: HTMLAnchorElement) {
	const run = () => {
		try {
			preloadPath(new URL(node.href, location.href).pathname);
		} catch {
			// A malformed href is not preloaded.
		}
	};
	node.addEventListener('pointerenter', run);
	node.addEventListener('touchstart', run, { passive: true });
	node.addEventListener('focus', run);
	return {
		destroy() {
			node.removeEventListener('pointerenter', run);
			node.removeEventListener('touchstart', run);
			node.removeEventListener('focus', run);
		}
	};
}
