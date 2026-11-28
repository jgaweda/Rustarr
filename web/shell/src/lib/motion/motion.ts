// Copied from docs/design-assets/motion/motion.ts (P1.7 moves it to @platform/ui/motion).
/**
 * Reduced-motion-aware Svelte transitions.
 *
 * Import transitions from here instead of 'svelte/transition':
 *   import { fly, scale, slide, fade } from '#lib/motion.js';
 *   <div transition:fly={{ y: 12 }}>
 *
 * When the user asks for reduced motion, fly/scale/slide become a 120ms
 * crossfade (opacity only), so nothing moves across the screen. Durations and
 * easings default to the motion tokens in src/lib/styles/tokens.css.
 */
import {
	fade as svelteFade,
	fly as svelteFly,
	scale as svelteScale,
	slide as svelteSlide,
	type FadeParams,
	type FlyParams,
	type ScaleParams,
	type SlideParams,
	type TransitionConfig
} from 'svelte/transition';

/** Milliseconds, mirroring --duration-* in tokens.css (JS cannot read @theme at import time). */
export const durations = {
	instant: 100,
	fast: 160,
	base: 240,
	slow: 360,
	deliberate: 500,
	sweep: 700
} as const;

/** Mirrors --ease-enter: cubic-bezier(0.22, 1, 0.36, 1). */
export function easeEnter(t: number): number {
	return cubicBezier(0.22, 1, 0.36, 1, t);
}

/** Mirrors --ease-exit: cubic-bezier(0.4, 0, 1, 1). */
export function easeExit(t: number): number {
	return cubicBezier(0.4, 0, 1, 1, t);
}

/** Mirrors --ease-standard: cubic-bezier(0.2, 0, 0, 1). */
export function easeStandard(t: number): number {
	return cubicBezier(0.2, 0, 0, 1, t);
}

const REDUCED_FADE_MS = 120;

export function prefersReducedMotion(): boolean {
	if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
	return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

function reducedFade(node: Element, delay?: number): TransitionConfig {
	return svelteFade(node, { duration: REDUCED_FADE_MS, delay });
}

export function fade(node: Element, params: FadeParams = {}): TransitionConfig {
	if (prefersReducedMotion()) return reducedFade(node, params.delay);
	return svelteFade(node, { duration: durations.fast, ...params });
}

export function fly(node: Element, params: FlyParams = {}): TransitionConfig {
	if (prefersReducedMotion()) return reducedFade(node, params.delay);
	return svelteFly(node, { duration: durations.base, easing: easeEnter, ...params });
}

export function scale(node: Element, params: ScaleParams = {}): TransitionConfig {
	if (prefersReducedMotion()) return reducedFade(node, params.delay);
	return svelteScale(node, { duration: durations.base, easing: easeEnter, start: 0.96, ...params });
}

export function slide(node: Element, params: SlideParams = {}): TransitionConfig {
	if (prefersReducedMotion()) return reducedFade(node, params.delay);
	return svelteSlide(node, { duration: durations.base, easing: easeStandard, ...params });
}

export interface SpringOptions {
	/** Spring constant (higher = faster). Default 170 (snappy). */
	stiffness?: number;
	/** Friction (lower = more overshoot). Default 26. */
	damping?: number;
	mass?: number;
	/** Settle threshold for the computed duration. Default 0.001. */
	precision?: number;
}

export interface Spring {
	/** Progress 0..1 to eased value (may overshoot 1 for underdamped springs). */
	easing: (t: number) => number;
	/** Milliseconds until the spring settles within `precision` of 1. */
	duration: number;
	/** A CSS `linear()` easing with `points` samples, for `animation-timing-function`. */
	css: (points?: number) => string;
}

/**
 * A damped harmonic spring from 0 to 1 (zero initial velocity), as an easing
 * function plus its settle time. Same model as SwiftUI/UIKit springs, so the
 * `--ease-spring-*` tokens in tokens.css are `spring(...).css()` output:
 * gentle = spring({ stiffness: 120, damping: 20 }), snappy = spring({ stiffness: 260, damping: 22 }).
 */
export function spring(options: SpringOptions = {}): Spring {
	const stiffness = options.stiffness ?? 170;
	const damping = options.damping ?? 26;
	const mass = options.mass ?? 1;
	const precision = options.precision ?? 0.001;
	const w0 = Math.sqrt(stiffness / mass);
	const zeta = damping / (2 * Math.sqrt(stiffness * mass));

	const position = (seconds: number): number => {
		if (zeta < 1) {
			const wd = w0 * Math.sqrt(1 - zeta * zeta);
			const envelope = Math.exp(-zeta * w0 * seconds);
			return 1 - envelope * (Math.cos(wd * seconds) + ((zeta * w0) / wd) * Math.sin(wd * seconds));
		}
		if (zeta === 1) return 1 - Math.exp(-w0 * seconds) * (1 + w0 * seconds);
		const r1 = -w0 * (zeta - Math.sqrt(zeta * zeta - 1));
		const r2 = -w0 * (zeta + Math.sqrt(zeta * zeta - 1));
		return 1 - (r2 * Math.exp(r1 * seconds) - r1 * Math.exp(r2 * seconds)) / (r2 - r1);
	};

	// Settle time: the last moment the spring is outside `precision` (1 ms steps, capped at 3 s).
	let settle = 0;
	for (let ms = 0; ms <= 3000; ms++) {
		if (Math.abs(1 - position(ms / 1000)) > precision) settle = ms;
	}
	const duration = Math.max(1, settle + 1);

	const easing = (t: number): number => {
		if (t <= 0) return 0;
		if (t >= 1) return 1;
		return position((t * duration) / 1000);
	};

	const css = (points = 32): string => {
		const stops: string[] = [];
		for (let i = 0; i <= points; i++) {
			const v = i === points ? 1 : easing(i / points);
			stops.push(String(Math.round(v * 1000) / 1000));
		}
		return `linear(${stops.join(', ')})`;
	};

	return { easing, duration, css };
}

/**
 * Delay for the `index`-th item of a staggered entrance: `step` ms apart,
 * capped at `max` so long lists don't trail in. 0 under reduced motion.
 */
export function stagger(index: number, step = 30, max = 240): number {
	if (prefersReducedMotion()) return 0;
	return Math.min(Math.max(0, index) * step, max);
}

/**
 * Solve a CSS cubic-bezier(x1, y1, x2, y2) for progress t (0..1) with Newton
 * iterations plus a bisection fallback. Endpoints are fixed at (0,0) and (1,1).
 */
function cubicBezier(x1: number, y1: number, x2: number, y2: number, t: number): number {
	if (t <= 0) return 0;
	if (t >= 1) return 1;
	const cx = 3 * x1;
	const bx = 3 * (x2 - x1) - cx;
	const ax = 1 - cx - bx;
	const cy = 3 * y1;
	const by = 3 * (y2 - y1) - cy;
	const ay = 1 - cy - by;
	const sampleX = (s: number) => ((ax * s + bx) * s + cx) * s;
	const sampleY = (s: number) => ((ay * s + by) * s + cy) * s;
	const slopeX = (s: number) => (3 * ax * s + 2 * bx) * s + cx;

	let s = t;
	for (let i = 0; i < 8; i++) {
		const err = sampleX(s) - t;
		if (Math.abs(err) < 1e-6) return sampleY(s);
		const d = slopeX(s);
		if (Math.abs(d) < 1e-6) break;
		s -= err / d;
	}
	let lo = 0;
	let hi = 1;
	s = t;
	for (let i = 0; i < 30; i++) {
		const x = sampleX(s);
		if (Math.abs(x - t) < 1e-6) break;
		if (x < t) lo = s;
		else hi = s;
		s = (lo + hi) / 2;
	}
	return sampleY(s);
}
