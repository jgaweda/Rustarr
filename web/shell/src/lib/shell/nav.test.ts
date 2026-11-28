import { describe, expect, it } from 'vitest';
import type { ModuleInfo, ShellManifest } from '$lib/api/generated';
import {
	buildNav,
	locate,
	matchPattern,
	matchRoute,
	normalizePath,
	roleAllows,
	savedSpaceOrder,
	splitOverflow,
	worstTone,
	type ShellNavEntry
} from './nav';

function mod(id: string, extra: Partial<ModuleInfo> = {}): ModuleInfo {
	return {
		id,
		name: id,
		version: '0.1.0',
		kind: 'service',
		state: 'running',
		web_base: `/m/${id}/0.1.0/`,
		health: 'ok',
		description: '',
		last_error: null,
		...extra
	};
}

function entry(e: Partial<ShellNavEntry> & Pick<ShellNavEntry, 'space' | 'section' | 'path'>): ShellNavEntry {
	return {
		label: e.section,
		icon: 'box',
		order: 10,
		views: [],
		routes: [{ pattern: e.path, page: 'main' }],
		badge_topic: null,
		min_role: 'viewer',
		...e
	};
}

function manifest(nav: ShellNavEntry[], modules: ModuleInfo[] = []): ShellManifest {
	return {
		app: { name: 'test', version: '0.0.0' },
		user: { id: 1, username: 'u', role: 'viewer', prefs: {} },
		spaces: [
			{ id: 'home', label: 'Home', icon: 'layout-dashboard', order: 10, accent: 'brass' },
			{ id: 'server', label: 'Server', icon: 'server', order: 20, accent: 'teal' },
			{ id: 'media', label: 'Media', icon: 'clapperboard', order: 30, accent: 'coral' },
			{ id: 'tools', label: 'Tools', icon: 'wrench', order: 40, accent: 'violet' }
		],
		nav: nav.map((n) => ({ ...n, module: n.module ?? "" })),
		modules,
		widgets: [],
		connection_kinds: [],
		settings: [],
		flags: { allow_unsigned: false, env: 'dev', needs_setup: false }
	};
}

const sample = manifest(
	[
		entry({ space: 'tools', section: 'demo', path: '/tools/demo', module: 'demo', order: 50 }),
		entry({ space: 'server', section: 'docker', path: '/server/docker', module: 'docker', order: 30,
			views: [
				{ id: 'containers', label: 'Containers', path: '/server/docker' },
				{ id: 'stats', label: 'Stats', path: '/server/docker/stats' }
			],
			routes: [
				{ pattern: '/server/docker', page: 'containers' },
				{ pattern: '/server/docker/stats', page: 'stats' },
				{ pattern: '/server/docker/:name', page: 'detail' }
			] }),
		entry({ space: 'server', section: 'overview', path: '/server', module: 'system', order: 10 }),
		entry({ space: 'home', section: 'dashboard', path: '/', module: 'dashboard', order: 10 }),
		entry({ space: 'server', section: 'secrets', path: '/server/secrets', module: 'system', min_role: 'admin' }),
		entry({ space: 'tools', section: 'admin-only', path: '/tools/admin', module: 'demo', min_role: 'admin' }),
		entry({ space: 'private', section: 'browse', path: '/private', module: 'private', order: 10 })
	],
	[mod('demo'), mod('docker', { health: 'degraded', last_error: 'Socket slow' }), mod('system'), mod('dashboard'), mod('private')]
);

describe('roleAllows', () => {
	it('admin sees everything, viewer only viewer entries, nobody sees nothing', () => {
		expect(roleAllows('admin', 'viewer')).toBe(true);
		expect(roleAllows('admin', 'admin')).toBe(true);
		expect(roleAllows('viewer', 'viewer')).toBe(true);
		expect(roleAllows('viewer', 'admin')).toBe(false);
		expect(roleAllows(null, 'viewer')).toBe(false);
	});
});

describe('buildNav', () => {
	it('orders spaces by order and sections by order within a space', () => {
		const nav = buildNav(sample, { role: 'viewer' });
		expect(nav.spaces.map((s) => s.id)).toEqual(['home', 'server', 'tools', 'private']);
		const server = nav.spaces.find((s) => s.id === 'server')!;
		expect(server.sections.map((s) => s.section)).toEqual(['overview', 'docker']);
	});

	it('hides spaces with no visible section', () => {
		const nav = buildNav(sample, { role: 'viewer' });
		expect(nav.spaces.some((s) => s.id === 'media')).toBe(false);
	});

	it('filters by role', () => {
		const viewer = buildNav(sample, { role: 'viewer' });
		const admin = buildNav(sample, { role: 'admin' });
		const sections = (n: typeof viewer) => n.spaces.flatMap((s) => s.sections.map((x) => x.key));
		expect(sections(viewer)).not.toContain('server/secrets');
		expect(sections(viewer)).not.toContain('tools/admin-only');
		expect(sections(admin)).toContain('server/secrets');
		expect(sections(admin)).toContain('tools/admin-only');
	});

	it('shows nothing without a user', () => {
		expect(buildNav(sample, { role: null }).spaces).toEqual([]);
		expect(buildNav(null, { role: 'admin' }).spaces).toEqual([]);
	});

	it('gives an unknown space a fallback definition, ordered last', () => {
		const nav = buildNav(sample, { role: 'viewer' });
		const priv = nav.spaces.at(-1)!;
		expect(priv.id).toBe('private');
		expect(priv.label).toBe('Private');
		expect(priv.icon).toBe('box');
	});

	it('applies the saved space order first', () => {
		const nav = buildNav(sample, { role: 'viewer', spaceOrder: ['tools', 'home'] });
		expect(nav.spaces.map((s) => s.id)).toEqual(['tools', 'home', 'server', 'private']);
	});

	it('carries module health onto sections', () => {
		const nav = buildNav(sample, { role: 'viewer' });
		const docker = nav.spaces.flatMap((s) => s.sections).find((s) => s.section === 'docker')!;
		expect(docker.health).toBe('degraded');
		expect(docker.healthMessage).toBe('Socket slow');
	});

	it('keeps the first of two entries with the same space and section', () => {
		const m = manifest([
			entry({ space: 'tools', section: 'x', path: '/tools/x', label: 'First' }),
			entry({ space: 'tools', section: 'x', path: '/tools/y', label: 'Second' })
		]);
		const nav = buildNav(m, { role: 'viewer' });
		expect(nav.spaces[0]!.sections.map((s) => s.label)).toEqual(['First']);
	});

	it('guesses the module from the section id when the entry has none', () => {
		const m = manifest([entry({ space: 'tools', section: 'demo', path: '/tools/demo' })], [mod('demo')]);
		const nav = buildNav(m, { role: 'viewer' });
		expect(nav.spaces[0]!.sections[0]!.module).toBe('demo');
	});
});

describe('route matching', () => {
	const nav = buildNav(sample, { role: 'viewer' });

	it('matches static patterns and the root', () => {
		expect(matchRoute(nav, '/tools/demo')?.module).toBe('demo');
		expect(matchRoute(nav, '/')?.module).toBe('dashboard');
		expect(matchRoute(nav, '/')?.page).toBe('main');
	});

	it('extracts and decodes params', () => {
		const m = matchRoute(nav, '/server/docker/my%20app');
		expect(m?.page).toBe('detail');
		expect(m?.params).toEqual({ name: 'my app' });
	});

	it('prefers the more specific pattern (longest match wins)', () => {
		expect(matchRoute(nav, '/server/docker/stats')?.page).toBe('stats');
		expect(matchRoute(nav, '/server/docker')?.page).toBe('containers');
	});

	it('ignores trailing slashes', () => {
		expect(matchRoute(nav, '/tools/demo/')?.module).toBe('demo');
		expect(normalizePath('/a//b/')).toBe('/a/b');
	});

	it('returns null when nothing matches', () => {
		expect(matchRoute(nav, '/nope')).toBeNull();
		expect(matchRoute(nav, '/tools/demo/extra')).toBeNull();
	});

	it('does not match routes the role cannot see', () => {
		expect(matchRoute(nav, '/server/secrets')).toBeNull();
		expect(matchRoute(buildNav(sample, { role: 'admin' }), '/server/secrets')?.module).toBe('system');
	});

	it('finds the active view', () => {
		expect(matchRoute(nav, '/server/docker/stats')?.view?.id).toBe('stats');
		expect(matchRoute(nav, '/server/docker')?.view?.id).toBe('containers');
	});

	it('supports a trailing wildcard below a param', () => {
		expect(matchPattern('/files/*', '/files/a/b')).toEqual({ '*': 'a/b' });
		expect(matchPattern('/files/:id', '/files/a')).toEqual({ id: 'a' });
		expect(matchPattern('/files/:id', '/files')).toBeNull();
	});

	it('ranks a param over a wildcard for the same path', () => {
		const m = manifest([
			entry({
				space: 'tools',
				section: 'files',
				path: '/files',
				routes: [
					{ pattern: '/files/*', page: 'any' },
					{ pattern: '/files/:id', page: 'one' }
				]
			})
		]);
		expect(matchRoute(buildNav(m, { role: 'viewer' }), '/files/x')?.page).toBe('one');
		expect(matchRoute(buildNav(m, { role: 'viewer' }), '/files/x/y')?.page).toBe('any');
	});
});

describe('locate', () => {
	const nav = buildNav(sample, { role: 'viewer' });

	it('finds space, section and view from a route', () => {
		const l = locate(nav, '/server/docker/stats');
		expect(l.space?.id).toBe('server');
		expect(l.section?.section).toBe('docker');
		expect(l.view?.id).toBe('stats');
	});

	it('falls back to the longest section path prefix', () => {
		expect(locate(nav, '/server/unknown/page').section?.section).toBe('overview');
	});

	it('does not let the root section swallow every path', () => {
		expect(locate(nav, '/elsewhere').section).toBeNull();
		expect(locate(nav, '/').section?.section).toBe('dashboard');
	});
});

describe('helpers', () => {
	it('splits overflow', () => {
		expect(splitOverflow([1, 2, 3], 4)).toEqual({ visible: [1, 2, 3], overflow: [] });
		expect(splitOverflow([1, 2, 3, 4, 5], 4)).toEqual({ visible: [1, 2, 3, 4], overflow: [5] });
	});

	it('picks the worst tone', () => {
		expect(worstTone([null, 'info', 'warn', 'neutral'])).toBe('warn');
		expect(worstTone([])).toBeNull();
	});

	it('reads the saved space order from prefs', () => {
		expect(savedSpaceOrder({ nav: { order: ['tools', 3, 'home'] } })).toEqual(['tools', 'home']);
		expect(savedSpaceOrder(null)).toEqual([]);
	});
});
