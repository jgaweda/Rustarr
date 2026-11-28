/**
 * User preferences the host object exposes as `prefs`: theme, density, reduced motion, time
 * format. Read from `user.prefs` (server) with a local copy of the theme for the pre-paint
 * script (static/theme-init.js).
 */
import type { Prefs, ThemePref } from '@platform/web-sdk';
import { STORAGE_PREFIX } from '@platform/web-sdk/brand';
import { prefersReducedMotion } from '$lib/motion/motion';

const THEME_KEY = `${STORAGE_PREFIX}theme`;

function pick<T extends string>(v: unknown, allowed: readonly T[], fallback: T): T {
	return typeof v === 'string' && (allowed as readonly string[]).includes(v) ? (v as T) : fallback;
}

export function readPrefs(userPrefs: unknown): Prefs {
	const p = (userPrefs && typeof userPrefs === 'object' ? userPrefs : {}) as Record<string, unknown>;
	let localTheme: string | null = null;
	try {
		localTheme = typeof localStorage === 'undefined' ? null : localStorage.getItem(THEME_KEY);
	} catch {
		localTheme = null;
	}
	return {
		theme: pick(p.theme ?? localTheme, ['auto', 'dark', 'light'] as const, 'dark'),
		density: pick(p.density, ['comfortable', 'compact'] as const, 'comfortable'),
		reducedMotion: p.reduced_motion === true || prefersReducedMotion(),
		timeFormat: pick(p.time_format, ['auto', '12h', '24h'] as const, 'auto')
	};
}

export function resolveTheme(theme: ThemePref): 'dark' | 'light' {
	if (theme !== 'auto') return theme;
	if (typeof window === 'undefined' || !window.matchMedia) return 'dark';
	return window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
}

/** Apply theme and density to <html> and remember the theme for the next first paint. */
export function applyPrefs(prefs: Prefs): void {
	if (typeof document === 'undefined') return;
	const root = document.documentElement;
	root.dataset.theme = resolveTheme(prefs.theme);
	root.dataset.density = prefs.density;
	try {
		localStorage.setItem(THEME_KEY, prefs.theme);
	} catch {
		// Blocked storage only costs the pre-paint theme.
	}
}
