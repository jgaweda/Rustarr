/**
 * Instant navigation feedback (pure helpers). While a section's data loads,
 * the shell shows that section's skeleton layout instead of leaving the old
 * page on screen. Only top-level library sections have a known layout.
 */
import { DISCOVER_PAGE_PATHS } from '#lib/types/discover-page.js';

export type RouteSkeletonKind = 'poster-grid' | 'square-grid' | 'box-grid' | 'shelves' | 'discover';

interface Section {
	/** Pathname prefix of the section root ("/" matches only itself). */
	path: string;
	kind: RouteSkeletonKind;
}

/** Section roots, most specific first. Detail pages fall back to no skeleton. */
const SECTIONS: Section[] = [
	{ path: DISCOVER_PAGE_PATHS.movie, kind: 'discover' },
	{ path: DISCOVER_PAGE_PATHS.tv, kind: 'discover' },
	{ path: '/library/movies', kind: 'poster-grid' },
	{ path: '/library/tv', kind: 'poster-grid' },
	{ path: '/music', kind: 'square-grid' },
	{ path: '/roms', kind: 'box-grid' },
	{ path: '/discover', kind: 'discover' },
	{ path: '/', kind: 'shelves' }
];

/** Skeleton for a destination, or null when the page has no known layout. */
export function routeSkeletonKind(pathname: string): RouteSkeletonKind | null {
	for (const section of SECTIONS) {
		if (section.path === '/') {
			if (pathname === '/') return section.kind;
			continue;
		}
		// The section root itself (and /music, /roms landing pages), not detail pages.
		if (pathname === section.path || pathname === `${section.path}/`) return section.kind;
	}
	return null;
}

/**
 * Whether to swap the current page for the destination's skeleton: a real
 * section change (different pathname) to a page with a known layout.
 * Query-only changes (filters, sort) keep the page and its own loading UI.
 */
export function shouldShowRouteSkeleton(
	from: { pathname: string } | null | undefined,
	to: { pathname: string } | null | undefined
): RouteSkeletonKind | null {
	if (!to) return null;
	if (from && from.pathname === to.pathname) return null;
	return routeSkeletonKind(to.pathname);
}

/** Progress bar policy: appears only for navigations slower than `delay` ms. */
export const PROGRESS_DELAY_MS = 150;
/**
 * Skeleton swap delay. The nav selection and title move at once (well under
 * 100ms); the skeleton follows at 100ms, so fast (preloaded) hops skip it:
 * under a 4x CPU throttle, mounting it ahead of a quick page cost more than
 * it hid.
 */
export const SKELETON_DELAY_MS = 100;
