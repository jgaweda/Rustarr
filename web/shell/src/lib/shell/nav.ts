/**
 * The navigation model (FE 4.1, 4.2), built from the shell manifest by pure functions.
 *
 * - Spaces ordered by `order` (or the user's saved order). A space with no visible section is
 *   not shown. A nav entry whose space is not in `spaces` gets a fallback space.
 * - Sections ordered by `order` within their space, filtered by `min_role`.
 * - Route patterns are matched with `:param` segments and an optional trailing `*`. The most
 *   specific match wins: a non-wildcard pattern beats a wildcard, then more segments, then
 *   more static segments, then manifest order.
 *
 * Nothing here touches the DOM or Svelte, so it is tested directly (nav.test.ts).
 */
import type {
	HealthStatus,
	ModuleInfo,
	NavEntry,
	NavView,
	Role,
	RouteSpec,
	ShellManifest,
	Space
} from '$lib/api/generated';

/**
 * A nav entry as the shell receives it: the host sends `NavInfo` (`module` plus the flattened
 * entry, docs/DECISIONS.md L19). The section-id guess remains only as a fallback.
 */
export type ShellNavEntry = NavEntry & { module?: string | null };

export interface NavSection {
	/** `<space>/<section>`, unique. */
	key: string;
	space: string;
	section: string;
	label: string;
	icon: string;
	path: string;
	order: number;
	views: NavView[];
	routes: RouteSpec[];
	badgeTopic: string | null;
	/** Id of the module that renders it, or null when it cannot be told. */
	module: string | null;
	health: HealthStatus;
	healthMessage: string | null;
}

export interface NavSpace {
	id: string;
	label: string;
	icon: string;
	order: number;
	accent: string;
	sections: NavSection[];
}

type Segment = { kind: 'static'; value: string } | { kind: 'param'; name: string } | { kind: 'rest' };

export interface CompiledRoute {
	pattern: string;
	page: string;
	section: NavSection;
	segments: Segment[];
	/** Manifest order, for ties. */
	index: number;
}

export interface NavModel {
	spaces: NavSpace[];
	routes: CompiledRoute[];
}

export interface RouteMatch {
	route: CompiledRoute;
	section: NavSection;
	module: string | null;
	page: string;
	params: Record<string, string>;
	view: NavView | null;
}

export interface NavLocation {
	space: NavSpace | null;
	section: NavSection | null;
	view: NavView | null;
}

export const EMPTY_NAV: NavModel = { spaces: [], routes: [] };

const RANK: Record<Role, number> = { viewer: 0, admin: 1 };

export function roleAllows(role: Role | null | undefined, min: Role | null | undefined): boolean {
	if (!role) return false;
	return RANK[role] >= RANK[min ?? 'viewer'];
}

/** `/a/b/` and `/a//b` to `/a/b`. The root stays `/`. */
export function normalizePath(pathname: string): string {
	const parts = pathname.split('/').filter(Boolean);
	return `/${parts.join('/')}`;
}

export function compilePattern(pattern: string): Segment[] {
	const parts = normalizePath(pattern).split('/').filter(Boolean);
	return parts.map((p, i): Segment => {
		if (p === '*' && i === parts.length - 1) return { kind: 'rest' };
		if (p.startsWith(':') && p.length > 1) return { kind: 'param', name: p.slice(1) };
		return { kind: 'static', value: p };
	});
}

function decode(s: string): string {
	try {
		return decodeURIComponent(s);
	} catch {
		return s;
	}
}

/** Params of `pathname` against compiled `segments`, or null when it does not match. */
export function matchSegments(segments: Segment[], pathname: string): Record<string, string> | null {
	const parts = normalizePath(pathname).split('/').filter(Boolean);
	const hasRest = segments.at(-1)?.kind === 'rest';
	const fixed = hasRest ? segments.length - 1 : segments.length;
	if (hasRest ? parts.length < fixed : parts.length !== fixed) return null;
	const params: Record<string, string> = {};
	for (let i = 0; i < fixed; i++) {
		const seg = segments[i]!;
		const part = parts[i]!;
		if (seg.kind === 'static') {
			if (decode(part) !== seg.value) return null;
		} else if (seg.kind === 'param') {
			params[seg.name] = decode(part);
		}
	}
	if (hasRest) params['*'] = parts.slice(fixed).map(decode).join('/');
	return params;
}

export function matchPattern(pattern: string, pathname: string): Record<string, string> | null {
	return matchSegments(compilePattern(pattern), pathname);
}

/** Higher is more specific. Compared element by element. */
function score(segments: Segment[]): [number, number, number] {
	const rest = segments.at(-1)?.kind === 'rest';
	const statics = segments.filter((s) => s.kind === 'static').length;
	return [rest ? 0 : 1, segments.length, statics];
}

function compareScore(a: [number, number, number], b: [number, number, number]): number {
	return b[0] - a[0] || b[1] - a[1] || b[2] - a[2];
}

function titleCase(id: string): string {
	return id
		.split(/[-_]/)
		.filter(Boolean)
		.map((p) => p.charAt(0).toUpperCase() + p.slice(1))
		.join(' ');
}

function resolveModule(entry: ShellNavEntry, modules: ModuleInfo[]): ModuleInfo | null {
	if (entry.module) return modules.find((m) => m.id === entry.module) ?? null;
	// Fallback until the host sends `module`: the module whose id is the section id.
	return modules.find((m) => m.id === entry.section) ?? null;
}

export interface BuildNavOptions {
	/** The signed-in user's role. Null shows nothing. */
	role: Role | null;
	/** Space ids in the user's saved order (`user.prefs.nav.order`). Others follow by `order`. */
	spaceOrder?: string[];
}

export function buildNav(manifest: ShellManifest | null | undefined, opts: BuildNavOptions): NavModel {
	if (!manifest || !opts.role) return EMPTY_NAV;
	const modules = manifest.modules ?? [];
	const spaceDefs = new Map<string, Space>();
	for (const s of manifest.spaces ?? []) if (!spaceDefs.has(s.id)) spaceDefs.set(s.id, s);

	const seen = new Set<string>();
	const sections: Array<{ section: NavSection; index: number }> = [];
	(manifest.nav as ShellNavEntry[]).forEach((entry, index) => {
		if (!roleAllows(opts.role, entry.min_role)) return;
		const key = `${entry.space}/${entry.section}`;
		if (seen.has(key)) return;
		seen.add(key);
		const mod = resolveModule(entry, modules);
		sections.push({
			index,
			section: {
				key,
				space: entry.space,
				section: entry.section,
				label: entry.label,
				icon: entry.icon,
				path: normalizePath(entry.path),
				order: entry.order,
				views: entry.views ?? [],
				routes: entry.routes ?? [],
				badgeTopic: entry.badge_topic ?? null,
				module: mod?.id ?? entry.module ?? null,
				health: mod?.health ?? 'ok',
				healthMessage: mod?.last_error ?? null
			}
		});
	});

	const bySpace = new Map<string, NavSection[]>();
	for (const { section } of sections.sort(
		(a, b) => a.section.order - b.section.order || a.index - b.index
	)) {
		const list = bySpace.get(section.space) ?? [];
		list.push(section);
		bySpace.set(section.space, list);
	}

	const spaces: NavSpace[] = [];
	for (const [id, list] of bySpace) {
		const def = spaceDefs.get(id);
		spaces.push({
			id,
			label: def?.label ?? titleCase(id),
			icon: def?.icon ?? 'box',
			order: def?.order ?? 1000,
			accent: def?.accent ?? 'brass',
			sections: list
		});
	}
	const saved = opts.spaceOrder ?? [];
	const rank = (s: NavSpace) => {
		const i = saved.indexOf(s.id);
		return i === -1 ? Number.POSITIVE_INFINITY : i;
	};
	spaces.sort((a, b) => rank(a) - rank(b) || a.order - b.order || a.id.localeCompare(b.id));

	const routes: CompiledRoute[] = [];
	let i = 0;
	for (const space of spaces) {
		for (const section of space.sections) {
			for (const r of section.routes) {
				routes.push({ pattern: r.pattern, page: r.page, section, segments: compilePattern(r.pattern), index: i++ });
			}
		}
	}
	routes.sort((a, b) => compareScore(score(a.segments), score(b.segments)) || a.index - b.index);
	return { spaces, routes };
}

/** The active view of `section` for `pathname`: the longest view path that is a prefix. */
export function viewFor(section: NavSection, pathname: string): NavView | null {
	const path = normalizePath(pathname);
	let best: NavView | null = null;
	for (const v of section.views) {
		const vp = normalizePath(v.path);
		if (path === vp || path.startsWith(`${vp}/`)) {
			if (!best || vp.length > normalizePath(best.path).length) best = v;
		}
	}
	return best;
}

/** The route that renders `pathname`, or null. */
export function matchRoute(model: NavModel, pathname: string): RouteMatch | null {
	for (const route of model.routes) {
		const params = matchSegments(route.segments, pathname);
		if (!params) continue;
		return {
			route,
			section: route.section,
			module: route.section.module,
			page: route.page,
			params,
			view: viewFor(route.section, pathname)
		};
	}
	return null;
}

/**
 * Where `pathname` is in the nav: by its route first, else by the section whose path is the
 * longest prefix of it. The root path `/` only matches itself.
 */
export function locate(model: NavModel, pathname: string): NavLocation {
	const path = normalizePath(pathname);
	const m = matchRoute(model, path);
	let section: NavSection | null = m?.section ?? null;
	if (!section) {
		let bestLen = -1;
		for (const sp of model.spaces) {
			for (const s of sp.sections) {
				const hit = s.path === '/' ? path === '/' : path === s.path || path.startsWith(`${s.path}/`);
				if (hit && s.path.length > bestLen) {
					section = s;
					bestLen = s.path.length;
				}
			}
		}
	}
	if (!section) return { space: null, section: null, view: null };
	const found = section;
	const space = model.spaces.find((s) => s.id === found.space) ?? null;
	return { space, section: found, view: m?.view ?? viewFor(found, path) };
}

/** Split for the rail (max 7) and the phone bar (max 4 plus "More"). */
export function splitOverflow<T>(items: T[], max: number): { visible: T[]; overflow: T[] } {
	if (items.length <= max) return { visible: items, overflow: [] };
	return { visible: items.slice(0, max), overflow: items.slice(max) };
}

export type Tone = 'neutral' | 'info' | 'warn' | 'error';
const TONE_RANK: Record<Tone, number> = { neutral: 0, info: 1, warn: 2, error: 3 };

/** The worst of several tones, or null for none. */
export function worstTone(tones: Array<Tone | null | undefined>): Tone | null {
	let worst: Tone | null = null;
	for (const t of tones) if (t && (!worst || TONE_RANK[t] > TONE_RANK[worst])) worst = t;
	return worst;
}

/** The dot a module's health adds to its sections. */
export function healthTone(h: HealthStatus): Tone | null {
	return h === 'down' ? 'error' : h === 'degraded' ? 'warn' : null;
}

/** `user.prefs.nav.order`, when it is a list of strings. */
export function savedSpaceOrder(prefs: unknown): string[] {
	const order = (prefs as { nav?: { order?: unknown } } | null)?.nav?.order;
	return Array.isArray(order) ? order.filter((x): x is string => typeof x === 'string') : [];
}
