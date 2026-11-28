import { afterEach, describe, expect, it, vi } from 'vitest';
import { easeEnter, easeStandard, fly, scale, slide } from './motion';

function stubReducedMotion(matches: boolean) {
	vi.stubGlobal('window', { matchMedia: () => ({ matches }) });
}

// svelte/transition reads getComputedStyle for slide/scale; give it a minimal one.
vi.stubGlobal('getComputedStyle', () => ({
	opacity: '1',
	transform: 'none',
	height: '100px',
	paddingTop: '0px',
	paddingBottom: '0px',
	marginTop: '0px',
	marginBottom: '0px',
	borderTopWidth: '0px',
	borderBottomWidth: '0px',
	getPropertyValue: () => ''
}));

const node = { style: {} } as unknown as Element;

afterEach(() => {
	vi.unstubAllGlobals();
	vi.stubGlobal('getComputedStyle', () => ({ opacity: '1', transform: 'none' }));
});

describe('motion', () => {
	it('easings hit their endpoints and are monotonic', () => {
		for (const ease of [easeEnter, easeStandard]) {
			expect(ease(0)).toBe(0);
			expect(ease(1)).toBe(1);
			let prev = 0;
			for (let t = 0.05; t < 1; t += 0.05) {
				const v = ease(t);
				expect(v).toBeGreaterThanOrEqual(prev);
				prev = v;
			}
		}
		// ease-enter front-loads progress (decelerating curve).
		expect(easeEnter(0.5)).toBeGreaterThan(0.8);
	});

	it('uses token durations when motion is allowed', () => {
		stubReducedMotion(false);
		expect(fly(node, { y: 12 }).duration).toBe(240);
	});

	it('degrades fly/scale/slide to a 120ms fade under reduced motion', () => {
		stubReducedMotion(true);
		for (const t of [fly(node, { y: 40 }), scale(node), slide(node)]) {
			expect(t.duration).toBe(120);
			const css = t.css?.(0.5, 0.5) ?? '';
			expect(css).toContain('opacity');
			expect(css).not.toContain('transform');
			expect(css).not.toContain('height');
		}
	});
});
