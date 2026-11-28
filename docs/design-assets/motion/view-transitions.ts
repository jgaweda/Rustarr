/**
 * Shared-element page transitions (design-assets/MOTION.md §4).
 *
 * The shell calls `viewTransitionFor(navigation)` from SvelteKit's
 * `onNavigate`, which runs after the next page's data has loaded and just
 * before it renders. Where the browser supports the View Transitions API and
 * the user has not asked for reduced motion, the DOM swap runs inside
 * `document.startViewTransition`: the page cross-fades, and an element named
 * `media-art` on both pages (the tapped card's artwork, the detail hero's
 * poster) morphs from one position to the other. Everywhere else navigation
 * is instant, exactly as before.
 *
 * Source side: put `data-shared-art` on the artwork inside a card link. On
 * click, `claimSharedArt` names that element `media-art` (and clears any
 * stale claim). Destination side: the detail hero sets
 * `view-transition-name: media-art` on its poster.
 */
import { prefersReducedMotion } from './motion.js';

export const SHARED_ART_NAME = 'media-art';

interface NavigationLike {
	from: { url: URL } | null;
	to: { url: URL } | null;
	type: string;
	willUnload?: boolean;
	complete: Promise<void>;
}

type StartViewTransition = (callback: () => Promise<void> | void) => {
	finished: Promise<void>;
	ready: Promise<void>;
	skipTransition?: () => void;
};

function startViewTransitionFn(): StartViewTransition | null {
	if (typeof document === 'undefined') return null;
	const fn = (document as unknown as { startViewTransition?: StartViewTransition })
		.startViewTransition;
	return typeof fn === 'function' ? fn.bind(document) : null;
}

export function supportsViewTransitions(): boolean {
	return startViewTransitionFn() !== null;
}

/**
 * Whether a navigation should animate: a real client-side page change (not a
 * same-page query/hash update, not a full reload), with transitions supported
 * and motion allowed.
 */
export function shouldAnimateNavigation(navigation: NavigationLike): boolean {
	if (!supportsViewTransitions() || prefersReducedMotion()) return false;
	if (navigation.willUnload || !navigation.from || !navigation.to) return false;
	if (navigation.type === 'form') return false;
	// The window is resizing (fold, unfold, rotation, posture.svelte.ts): a
	// snapshot taken now is aborted by the browser ("prepaint layout check").
	if (document.documentElement.hasAttribute('data-resizing')) return false;
	return navigation.from.url.pathname !== navigation.to.url.pathname;
}

/**
 * For `onNavigate`: returns a promise SvelteKit awaits before rendering the
 * new page (so the old DOM is captured first), or undefined for no transition.
 */
export function viewTransitionFor(navigation: NavigationLike): Promise<void> | undefined {
	const start = startViewTransitionFn();
	if (!start || !shouldAnimateNavigation(navigation)) {
		releaseSharedArt();
		return undefined;
	}
	return new Promise<void>((resolve) => {
		const transition = start(async () => {
			resolve();
			await navigation.complete;
			// Going back: the detail artwork morphs home into its card, if that card is on screen.
			if (navigation.from && navigationDirection(navigation) === 'back') {
				claimReturnArt(navigation.from.url.pathname);
			}
		});
		// The claim only matters for the snapshot of the old page.
		transition.finished.finally(releaseSharedArt).catch(() => {});
		// A transition the browser aborts (the viewport changed under it)
		// rejects `ready`; the navigation itself goes on.
		transition.ready?.catch(() => {});
	});
}

/** What a direction is read from: a SvelteKit navigation, or `navigating` while one is pending. */
type DirectionInput = Pick<NavigationLike, 'from' | 'to' | 'type'> & { delta?: number | null };

export type NavDirection = 'forward' | 'back' | 'next' | 'prev' | 'none';

/** A page's place in a row of sibling tabs (the section nav). */
export interface SiblingPosition {
	group: string;
	index: number;
}

const depth = (pathname: string) => pathname.split('/').filter(Boolean).length;

/**
 * Which way a navigation goes, for the page transition (MOTION.md section 4):
 * browser history by its delta, sibling tabs by their order, otherwise by
 * path depth (deeper is forward). Anything else is 'none'.
 */
export function navigationDirection(
	navigation: DirectionInput,
	sibling?: (pathname: string) => SiblingPosition | null
): NavDirection {
	const from = navigation.from?.url.pathname;
	const to = navigation.to?.url.pathname;
	if (from === undefined || to === undefined || from === to) return 'none';
	if (navigation.type === 'popstate' && typeof navigation.delta === 'number') {
		return navigation.delta < 0 ? 'back' : 'forward';
	}
	if (sibling) {
		const a = sibling(from);
		const b = sibling(to);
		if (a && b && a.group === b.group && a.index !== b.index) {
			return b.index > a.index ? 'next' : 'prev';
		}
	}
	const d = depth(to) - depth(from);
	if (d > 0) return 'forward';
	if (d < 0) return 'back';
	return 'none';
}

/** Sets `data-nav` on the root element; navigation.css picks the keyframes from it. */
export function applyNavDirection(direction: NavDirection): void {
	if (typeof document === 'undefined') return;
	document.documentElement.dataset.nav = direction;
}

let claimed: HTMLElement | null = null;
// Destinations (`[data-shared-art-target]`) on the current page that gave up
// their static name while a source holds it: two elements with one name in a
// snapshot make the browser skip the whole transition.
let suspended: HTMLElement[] = [];

/** Names `el` as the shared artwork for the next navigation. */
export function claimSharedArt(el: HTMLElement | null) {
	releaseSharedArt();
	if (!el || !supportsViewTransitions() || prefersReducedMotion()) return;
	for (const target of document.querySelectorAll<HTMLElement>('[data-shared-art-target]')) {
		if (target === el) continue;
		target.style.setProperty('view-transition-name', 'none');
		suspended.push(target);
	}
	el.style.setProperty('view-transition-name', SHARED_ART_NAME);
	claimed = el;
}

export function releaseSharedArt() {
	claimed?.style.removeProperty('view-transition-name');
	claimed = null;
	for (const target of suspended) {
		if (target.isConnected) target.style.setProperty('view-transition-name', SHARED_ART_NAME);
	}
	suspended = [];
}

/**
 * The return morph: names the artwork of the card that links to `pathname`
 * (the page being left) as `media-art`, but only when that card is inside the
 * viewport. A card that is scrolled away or not rendered (virtualized,
 * filtered) claims nothing, so the page simply cross-fades.
 */
export function claimReturnArt(pathname: string, root: ParentNode = document): boolean {
	if (typeof window === 'undefined') return false;
	for (const link of root.querySelectorAll<HTMLAnchorElement>('a[href]')) {
		let matches = false;
		try {
			const linkPath = new URL(link.href, location.href).pathname;
			matches = linkPath === pathname || decodeURIComponent(linkPath) === pathname;
		} catch {
			// A malformed href or escape sequence is simply not a match.
		}
		if (!matches) continue;
		const art = link.querySelector<HTMLElement>('[data-shared-art]');
		if (!art) continue;
		const rect = art.getBoundingClientRect();
		const inView =
			rect.width > 0 &&
			rect.height > 0 &&
			rect.bottom >= 0 &&
			rect.top <= window.innerHeight &&
			rect.right >= 0 &&
			rect.left <= window.innerWidth;
		// Another card for the same page (a second shelf, a hidden layout) may be the visible one.
		if (!inView) continue;
		claimSharedArt(art);
		return claimed === art;
	}
	return false;
}

/**
 * What the last card click left behind, so the way back can decide on a
 * morph before the list has rendered: the list it was on, the detail page it
 * opened, and whether the card sat in the list's first screen (a list that is
 * re-entered through a link opens at the top).
 */
interface ReturnHint {
	list: string;
	detail: string;
	firstScreen: boolean;
}
let returnHint: ReturnHint | null = null;
/** The last link clicked: its pathname and whether it was in the page content (not the sidebar or tab bar). */
let lastLink: { path: string; inContent: boolean } | null = null;

export function setReturnHint(hint: ReturnHint | null) {
	returnHint = hint;
}

/**
 * Whether a navigation is the way back from a detail page to the list whose
 * card opened it, with that card likely on screen: browser back (the list
 * restores its scroll), or the page's own back link when the card was in the
 * list's first screen. The shell lets such a navigation run a view transition
 * even into a section root, so the artwork can morph home. A section switch
 * from the sidebar or tab bar never qualifies.
 */
export function isReturnMorph(navigation: DirectionInput | null | undefined): boolean {
	if (!navigation?.from || !navigation.to || !returnHint) return false;
	if (!supportsViewTransitions() || prefersReducedMotion()) return false;
	if (navigation.from.url.pathname !== returnHint.detail) return false;
	if (navigation.to.url.pathname !== returnHint.list) return false;
	if (navigationDirection(navigation) !== 'back') return false;
	// The detail artwork must be on screen to morph from (phone heroes hide the poster).
	if (!visibleTarget()) return false;
	if (navigation.type === 'popstate') return true;
	return (
		navigation.type === 'link' &&
		!!lastLink?.inContent &&
		lastLink.path === returnHint.list &&
		returnHint.firstScreen
	);
}

function visibleTarget(): boolean {
	if (typeof document === 'undefined') return false;
	for (const el of document.querySelectorAll<HTMLElement>('[data-shared-art-target]')) {
		const rect = el.getBoundingClientRect();
		if (rect.width > 0 && rect.height > 0 && rect.bottom >= 0 && rect.top <= window.innerHeight) {
			return true;
		}
	}
	return false;
}

function pathOf(href: string): string | null {
	try {
		return new URL(href, location.href).pathname;
	} catch {
		return null;
	}
}

/**
 * Document-level click listener (installed once by the shell): a plain
 * left-click on a link that contains `[data-shared-art]` claims that artwork
 * and remembers the way back.
 */
export function sharedArtClickHandler(event: MouseEvent) {
	if (event.defaultPrevented || event.button !== 0) return;
	if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
	const target = event.target as Element | null;
	const link = target?.closest?.<HTMLAnchorElement>('a[href]');
	if (!link) return;
	const path = pathOf(link.href);
	lastLink = path ? { path, inContent: !!link.closest('#main-content') } : null;
	const art = link.querySelector<HTMLElement>('[data-shared-art]');
	claimSharedArt(art);
	if (art && path) {
		const rect = art.getBoundingClientRect();
		returnHint = {
			list: location.pathname,
			detail: path,
			firstScreen: rect.top + window.scrollY < window.innerHeight
		};
	}
}
