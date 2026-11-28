// Copied from docs/design-assets/motion/beacon.ts.
/**
 * Beacon: the one success gesture (design-assets/MOTION.md, "Landing and Beacon").
 *
 *   <div class="beacon" use:beacon={done}>
 *
 * When `fire` turns from falsy to truthy, the node gets `data-beacon="on"` for
 * BEACON_MS, which plays the sweep in choreography.css plus any `pop-in` or
 * `ping` inside it. The value at mount never fires, so a page that loads with
 * a finished state stays still. Under reduced motion nothing is set.
 */
import { durations, prefersReducedMotion } from './motion.js';

/** Sweep length plus a little room for the pop-in to settle. */
export const BEACON_MS = durations.sweep + 100;

export function beacon(
	node: HTMLElement,
	fire: unknown
): { update(fire: unknown): void; destroy(): void } {
	let last = fire;
	let timer: ReturnType<typeof setTimeout> | undefined;

	return {
		update(next: unknown) {
			const rising = !last && !!next;
			last = next;
			if (!rising || prefersReducedMotion()) return;
			clearTimeout(timer);
			node.dataset.beacon = 'on';
			timer = setTimeout(() => {
				timer = undefined;
				delete node.dataset.beacon;
			}, BEACON_MS);
		},
		destroy() {
			clearTimeout(timer);
		}
	};
}
