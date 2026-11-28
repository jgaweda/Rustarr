/**
 * Landing: the arrival gesture (design-assets/MOTION.md, "Landing and Beacon").
 *
 *   <div use:arriveChildren>{#each cards as card}...{/each}</div>
 *   <h1 use:arrive={{ index: 0, delay: 120 }}>{title}</h1>
 *
 * Content rises 8px and fades in, 30ms apart, but only inside the arrival
 * window: from a client-side navigation until ARRIVAL_WINDOW_MS after it
 * completes. AppShell opens the window from SvelteKit's onNavigate, which
 * does not fire on a hard load, so the first render is always still. Never
 * put these on virtualized lists.
 */
import { durations, prefersReducedMotion, stagger } from './motion.js';

export const ARRIVAL_WINDOW_MS = 600;

let open = false;
let generation = 0;

/** Open the window now; close it ARRIVAL_WINDOW_MS after `complete` settles. */
export function beginArrival(complete: Promise<unknown>): void {
	open = true;
	const mine = ++generation;
	const close = () => {
		setTimeout(() => {
			if (generation === mine) open = false;
		}, ARRIVAL_WINDOW_MS);
	};
	complete.then(close, close);
}

export function arrivalOpen(): boolean {
	return open;
}

export interface ArriveOptions {
	/** Position in a group; adds stagger(index) to the delay. */
	index?: number;
	/** Rise in px. Default 8 (--shift-s). */
	y?: number;
	/** Extra delay in ms before the stagger. */
	delay?: number;
}

export function arrive(node: HTMLElement, options: ArriveOptions = {}): void {
	if (!open || prefersReducedMotion() || typeof node.animate !== 'function') return;
	node.animate(
		[
			{ opacity: 0, transform: `translateY(${options.y ?? 8}px)` },
			{ opacity: 1, transform: 'none' }
		],
		{
			duration: durations.base,
			delay: (options.delay ?? 0) + stagger(options.index ?? 0),
			easing: 'cubic-bezier(0.22, 1, 0.36, 1)',
			fill: 'backwards'
		}
	);
}

/** Lands the first `limit` (default 9) element children present at mount. */
export function arriveChildren(
	node: HTMLElement,
	options: { limit?: number; y?: number } = {}
): void {
	const limit = options.limit ?? 9;
	const children = Array.from(node.children).slice(0, limit);
	children.forEach((child, index) => {
		if (child instanceof HTMLElement) arrive(child, { index, y: options.y });
	});
}
