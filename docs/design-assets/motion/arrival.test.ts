// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ARRIVAL_WINDOW_MS, arrivalOpen, arrive, arriveChildren, beginArrival } from './arrival';

let reduced = false;
beforeEach(() => {
	reduced = false;
	window.matchMedia = vi.fn(() => ({ matches: reduced })) as unknown as typeof window.matchMedia;
	vi.useFakeTimers();
});
afterEach(async () => {
	// Close any window left open by a test.
	await vi.advanceTimersByTimeAsync(ARRIVAL_WINDOW_MS * 2);
	vi.useRealTimers();
});

function animated() {
	const node = document.createElement('div');
	const animate = vi.fn();
	(node as unknown as { animate: unknown }).animate = animate;
	return { node, animate };
}

describe('arrival window', () => {
	it('is closed on a hard load, so nothing animates', () => {
		const { node, animate } = animated();
		expect(arrivalOpen()).toBe(false);
		arrive(node);
		expect(animate).not.toHaveBeenCalled();
	});

	it('opens on beginArrival and closes 600ms after the navigation completes', async () => {
		beginArrival(Promise.resolve());
		expect(arrivalOpen()).toBe(true);
		await vi.advanceTimersByTimeAsync(ARRIVAL_WINDOW_MS - 1);
		expect(arrivalOpen()).toBe(true);
		await vi.advanceTimersByTimeAsync(1);
		expect(arrivalOpen()).toBe(false);
	});

	it('closes even when the navigation fails', async () => {
		beginArrival(Promise.reject(new Error('cancelled')));
		await vi.advanceTimersByTimeAsync(ARRIVAL_WINDOW_MS);
		expect(arrivalOpen()).toBe(false);
	});

	it('a second navigation keeps the window open past the first one', async () => {
		beginArrival(Promise.resolve());
		await vi.advanceTimersByTimeAsync(400);
		beginArrival(Promise.resolve());
		await vi.advanceTimersByTimeAsync(400);
		expect(arrivalOpen()).toBe(true);
		await vi.advanceTimersByTimeAsync(200);
		expect(arrivalOpen()).toBe(false);
	});
});

describe('arrive', () => {
	it('animates opacity and an 8px rise with the token timing', () => {
		beginArrival(Promise.resolve());
		const { node, animate } = animated();
		arrive(node, { index: 2, delay: 120 });
		expect(animate).toHaveBeenCalledWith(
			[
				{ opacity: 0, transform: 'translateY(8px)' },
				{ opacity: 1, transform: 'none' }
			],
			{
				duration: 240,
				delay: 180,
				easing: 'cubic-bezier(0.22, 1, 0.36, 1)',
				fill: 'backwards'
			}
		);
	});

	it('does nothing under reduced motion', () => {
		reduced = true;
		beginArrival(Promise.resolve());
		const { node, animate } = animated();
		arrive(node);
		expect(animate).not.toHaveBeenCalled();
	});

	it('does nothing when the element cannot animate', () => {
		beginArrival(Promise.resolve());
		expect(() => arrive(document.createElement('div'))).not.toThrow();
	});
});

describe('arriveChildren', () => {
	it('staggers the first `limit` children and leaves the rest alone', () => {
		beginArrival(Promise.resolve());
		const parent = document.createElement('div');
		const spies = Array.from({ length: 4 }, () => {
			const { node, animate } = animated();
			parent.append(node);
			return animate;
		});
		arriveChildren(parent, { limit: 3 });
		expect(spies.map((s) => s.mock.calls.length)).toEqual([1, 1, 1, 0]);
		expect(spies.map((s) => s.mock.calls[0]?.[1]?.delay)).toEqual([0, 30, 60, undefined]);
	});
});
