// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { beacon, BEACON_MS } from './beacon';
import { durations } from './motion';

let reduced = false;
beforeEach(() => {
	reduced = false;
	window.matchMedia = vi.fn(() => ({ matches: reduced })) as unknown as typeof window.matchMedia;
	vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

describe('beacon', () => {
	it('mirrors the sweep token', () => {
		expect(durations.sweep).toBe(700);
	});

	it('does not fire for a value that is already truthy at mount', () => {
		const node = document.createElement('div');
		beacon(node, true);
		expect(node.dataset.beacon).toBeUndefined();
	});

	it('fires once when the value turns truthy, then clears', () => {
		const node = document.createElement('div');
		const action = beacon(node, false);
		action.update(true);
		expect(node.dataset.beacon).toBe('on');
		vi.advanceTimersByTime(BEACON_MS);
		expect(node.dataset.beacon).toBeUndefined();
	});

	it('fires again after the value went falsy and truthy again', () => {
		const node = document.createElement('div');
		const action = beacon(node, false);
		action.update(true);
		vi.advanceTimersByTime(BEACON_MS);
		action.update(false);
		action.update('done');
		expect(node.dataset.beacon).toBe('on');
	});

	it('does nothing under reduced motion', () => {
		reduced = true;
		const node = document.createElement('div');
		const action = beacon(node, false);
		action.update(true);
		expect(node.dataset.beacon).toBeUndefined();
	});

	it('clears its timer on destroy', () => {
		const node = document.createElement('div');
		const action = beacon(node, false);
		action.update(true);
		action.destroy();
		vi.advanceTimersByTime(BEACON_MS);
		expect(node.dataset.beacon).toBe('on');
	});
});
