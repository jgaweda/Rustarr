/**
 * Loads module web bundles (FE 2.3, step 3).
 *
 * - `import('/m/<id>/<version>/entry.js')`, cached per id and version.
 * - Adds `<link rel="stylesheet" href="/m/<id>/<version>/assets/style.css">` once per module,
 *   and swaps its href when the version changes.
 * - Checks `webApi` before anything of the module runs.
 * - `forgetModule(id)` drops the cache, the stylesheet and the module's live queries; the
 *   shell calls it when a module leaves the manifest or changes version.
 *
 * The host object is installed before the first import, so module code can read it at load.
 */
import {
	pfError,
	WEB_API_MAJOR,
	type ModuleEntry,
	type Mountable,
	type PageProps,
	type WidgetProps
} from '@platform/web-sdk';
import type { ModuleInfo } from '$lib/api/generated';
import { liveCache } from '$lib/api/live.svelte';
import { CODES } from './codes';
import { installHost } from './host-object';

type Importer = (url: string) => Promise<unknown>;

// @vite-ignore: the URL is only known at runtime; Vite must not try to bundle it.
let importer: Importer = (url) => import(/* @vite-ignore */ url);

const entries = new Map<string, Promise<ModuleEntry>>();
/** Failed attempts per key. A failed module URL stays failed in the browser's module map, so a
    retry imports it with a cache-busting query. */
const failures = new Map<string, number>();

/** Replace the importer (tests). */
export function setImporter(fn: Importer): void {
	importer = fn;
}

export function webBase(mod: Pick<ModuleInfo, 'web_base'>): string | null {
	const base = mod.web_base;
	if (!base) return null;
	return base.endsWith('/') ? base : `${base}/`;
}

function cacheKey(mod: Pick<ModuleInfo, 'id' | 'version'>): string {
	return `${mod.id}@${mod.version}`;
}

function ensureStylesheet(id: string, base: string): void {
	if (typeof document === 'undefined') return;
	const href = `${base}assets/style.css`;
	const existing = document.head.querySelector<HTMLLinkElement>(`link[data-pf-module="${CSS.escape(id)}"]`);
	if (existing) {
		if (existing.getAttribute('href') !== href) existing.setAttribute('href', href);
		return;
	}
	const link = document.createElement('link');
	link.rel = 'stylesheet';
	link.href = href;
	link.dataset.pfModule = id;
	document.head.appendChild(link);
}

function removeStylesheet(id: string): void {
	if (typeof document === 'undefined') return;
	document.head.querySelector(`link[data-pf-module="${CSS.escape(id)}"]`)?.remove();
}

function validate(mod: ModuleInfo, ns: unknown): ModuleEntry {
	const entry = (ns as { default?: unknown } | null)?.default as Partial<ModuleEntry> | undefined;
	if (!entry || typeof entry !== 'object') {
		throw pfError(CODES.LOAD_IMPORT, `${mod.name}: entry.js has no default export.`, { module: mod.id });
	}
	if (entry.webApi !== WEB_API_MAJOR) {
		throw pfError(
			CODES.LOAD_WEB_API,
			`${mod.name} needs web_api ${String(entry.webApi)}. This shell provides web_api ${WEB_API_MAJOR}.`,
			{ module: mod.id, webApi: entry.webApi }
		);
	}
	return {
		webApi: entry.webApi,
		pages: entry.pages ?? {},
		widgets: entry.widgets ?? {},
		actions: entry.actions ?? []
	};
}

export function loadEntry(mod: ModuleInfo): Promise<ModuleEntry> {
	const base = webBase(mod);
	if (!base) return Promise.reject(pfError(CODES.LOAD_NO_BUNDLE, `${mod.name} has no web bundle.`, { module: mod.id }));
	const key = cacheKey(mod);
	const cached = entries.get(key);
	if (cached) return cached;

	installHost();
	ensureStylesheet(mod.id, base);
	const tries = failures.get(key) ?? 0;
	const url = `${base}entry.js${tries > 0 ? `?retry=${tries}` : ''}`;
	const p = importer(url).then(
		(ns) => validate(mod, ns),
		(e: unknown) => {
			throw pfError(CODES.LOAD_IMPORT, `${mod.name} ${mod.version}: ${String((e as Error)?.message ?? e)}`, { module: mod.id, url }, e);
		}
	);
	entries.set(key, p);
	p.then(
		() => failures.delete(key),
		() => {
			// Allow a retry to import again.
			if (entries.get(key) === p) entries.delete(key);
			failures.set(key, tries + 1);
		}
	);
	return p;
}

export async function loadPage(mod: ModuleInfo, page: string): Promise<Mountable<PageProps>> {
	const entry = await loadEntry(mod);
	const loader = entry.pages[page];
	if (typeof loader !== 'function') {
		throw pfError(CODES.LOAD_PAGE_MISSING, `${mod.name} has no page "${page}".`, { module: mod.id, page });
	}
	return loader();
}

export async function loadWidget(mod: ModuleInfo, key: string): Promise<Mountable<WidgetProps>> {
	const entry = await loadEntry(mod);
	const loader = entry.widgets[key];
	if (typeof loader !== 'function') {
		throw pfError(CODES.WIDGET_MISSING, `${mod.name} has no widget "${key}".`, { module: mod.id, widget: key });
	}
	return loader();
}

/** Warm a module's entry and one page chunk (hover and touchstart on nav links). */
export function preloadPage(mod: ModuleInfo, page: string): void {
	if (!webBase(mod)) return;
	loadPage(mod, page).catch(() => {
		// The real navigation shows the error.
	});
}

/** Drop everything the shell holds for a module. */
export function forgetModule(id: string): void {
	for (const key of [...entries.keys()]) if (key.startsWith(`${id}@`)) entries.delete(key);
	for (const key of [...failures.keys()]) if (key.startsWith(`${id}@`)) failures.delete(key);
	removeStylesheet(id);
	liveCache.clear(`${id}:`);
}
