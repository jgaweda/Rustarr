/**
 * Remembers which module rendered which route pattern, so that a URL of a module that has
 * since been disabled shows "Module is not installed" instead of a plain 404.
 * Kept in localStorage; capped so it cannot grow without bound.
 */
import { STORAGE_PREFIX } from '@platform/web-sdk/brand';
import type { ShellManifest } from '$lib/api/generated';
import { matchPattern, type ShellNavEntry } from './nav';

const KEY = `${STORAGE_PREFIX}knownRoutes`;
const MAX = 300;

export interface KnownRoute {
	module: string;
	name: string;
}

type Store = Record<string, KnownRoute>;

function read(): Store {
	try {
		const raw = localStorage.getItem(KEY);
		const v = raw ? (JSON.parse(raw) as unknown) : null;
		return v && typeof v === 'object' ? (v as Store) : {};
	} catch {
		return {};
	}
}

function write(s: Store) {
	try {
		localStorage.setItem(KEY, JSON.stringify(s));
	} catch {
		// Storage full or blocked: the 404 page is the fallback.
	}
}

export function rememberRoutes(manifest: ShellManifest): void {
	if (typeof localStorage === 'undefined') return;
	const store = read();
	let changed = false;
	for (const e of manifest.nav as ShellNavEntry[]) {
		const id = e.module ?? manifest.modules.find((m) => m.id === e.section)?.id;
		if (!id) continue;
		const name = manifest.modules.find((m) => m.id === id)?.name ?? id;
		const patterns = [e.path, ...(e.routes ?? []).map((r) => r.pattern)];
		for (const p of patterns) {
			const prev = store[p];
			if (prev?.module === id && prev.name === name) continue;
			store[p] = { module: id, name };
			changed = true;
		}
	}
	if (!changed) return;
	const keys = Object.keys(store);
	for (const k of keys.slice(0, Math.max(0, keys.length - MAX))) delete store[k];
	write(store);
}

/** The module that last rendered `pathname`, if any. */
export function lookupKnownRoute(pathname: string): KnownRoute | null {
	if (typeof localStorage === 'undefined') return null;
	const store = read();
	for (const [pattern, route] of Object.entries(store)) {
		if (matchPattern(pattern, pathname)) return route;
	}
	return null;
}
