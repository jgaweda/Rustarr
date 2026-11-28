# Signature motion and identity implementation plan

> **For agentic workers:** implement this plan task by task, in the order given. If the superpowers skills are installed, use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax for tracking. Do one task, run its checks, commit, then start the next. Do not batch tasks into one commit.

**Goal:** Give the prior app a look and a way of moving that is its own: direction-aware page transitions, seven signature moments built from two reusable gestures, and an optional colour and type identity, all without adding a dependency or touching the performance budgets.

**Architecture:** A thin layer on top of the motion system that already exists (`src/lib/motion.ts`, `src/lib/view-transitions.ts`, `src/lib/styles/navigation.css`). Phase 0 adds three small primitives (an arrival window, a beacon sweep, a transform-based progress bar). Phases 1 and 2 only wire those primitives into existing components. Phase 3 changes token values and adds one self-hosted font. Nothing is rewritten and no page layout changes.

**Tech stack:** SvelteKit 3, Svelte 5 runes, TypeScript, Tailwind CSS 4, daisyUI 5, Vitest (node and jsdom projects), the View Transitions API and the Web Animations API. No animation library.

**Spec:** Part A of this document. Background the executor should skim first: `design-assets/MOTION.md`, `design-assets/TOKENS.md` section 6, `design-assets/NAVIGATION.md`, `docs/design/STREAMLINE_PLAN.md`.

**Where this file lives:** save it in the repository as `design-assets/motion-plan.md` in the first commit.

**Reference mock:** `motion-mock.html` (delivered with this plan; save it as `design-assets/motion-mock.html`). It is one self-contained page that shows the platform look and every motion in this plan, in light and dark, at desktop and phone width, with switches for slow motion and reduced motion. Open it in a browser before starting and whenever a task says "check by hand": the app should move the way the mock does. Its CSS for the beacon, `pop-in`, `ping`, the page transitions and the progress bar is the same as in Tasks 0.1, 0.3 and 1.1, and its script shows the arrival window, the direction rules and the return morph in about 60 lines. It is a reference, not code to import: titles and numbers in it are invented, and its artwork is generated.

**Verified against:** `origin/dev` at `b1d4edf2` (2026-11-26). The branch moves daily. Every task starts with a "Locate" step; if an anchor has moved, find the new location with the given command and carry on. If a named file no longer exists at all, stop that task and report it instead of guessing.

---

# Part A: design

## A1. What already exists (do not rebuild it)

| Already in the repo                                                                         | Where                                                           |
| ------------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| Duration and easing tokens, two spring easings                                              | `src/lib/styles/tokens.css`                                     |
| Reduced-motion-aware `fade`, `fly`, `scale`, `slide`, `spring()`, `stagger()`               | `src/lib/motion.ts`                                             |
| Page cross-fade and the poster-to-hero morph (`media-art`)                                  | `src/lib/view-transitions.ts`, `src/lib/styles/navigation.css`  |
| Section switches use a skeleton layer, not a view transition (a measured decision, keep it) | `src/lib/components/shell/route-skeleton.ts`, `AppShell.svelte` |
| Navigation progress bar, image blur-up, card hover lift, sheet springs                      | `NavigationProgress.svelte`, `surfaces.css`, `Sheet.svelte`     |
| Global reduced-motion collapse                                                              | `src/lib/styles/base.css`                                       |

This plan adds what is missing: direction, a return morph, wider shared-element coverage, entrance choreography that never runs on a hard load, a success gesture, and motion for five flows that have none today (Add dialog, download progress, setup success, game hero, trailer).

## A2. The idea: the platform

The app is the home port of a home server: things arrive there (downloads land, files are imported, a game is added) and the owner checks that all is well. The mark is already a ship. Two gestures carry that idea everywhere, so the app feels like one thing instead of a set of effects:

1. **Landing.** Content that arrives after a navigation rises 8px and fades in, items 30ms apart, and then is still. It is the existing `enter` motion, made consistent and given a rule: it runs only after a client-side navigation, for 600ms, on a small number of elements.
2. **Beacon.** When something succeeds (a step passes its test, a download completes, an item is added) one soft band of light crosses that element once, in 700ms, and its check mark pops in. It is the only "celebration" in the app, and it is the same everywhere.

Three rules keep it calm and cheap:

- **Hard loads are still.** The first document render shows finished content. No entrance animation delays first paint.
- **Nothing loops.** Every animation in this plan runs once and ends. An active download is shown by its bar moving when data arrives, not by a shimmer.
- **One sequence at a time.** A page transition plus one staggered group is the most that ever moves together, and it is over within 600ms.

## A3. Motion tokens

Existing tokens are unchanged. New ones are marked.

| Token                    | Value                            | Use                                                     |
| ------------------------ | -------------------------------- | ------------------------------------------------------- |
| `--duration-instant`     | 100ms                            | Press                                                   |
| `--duration-fast`        | 160ms                            | Hover, colour, anything leaving                         |
| `--duration-base`        | 240ms                            | Landing, pop-in, dialog entrance, new page fading in    |
| `--duration-slow`        | 360ms                            | Sheets, trailer frame, progress bar catching up         |
| `--duration-deliberate`  | 500ms                            | Shared-element morph, ping                              |
| `--duration-sweep` (new) | 700ms                            | Beacon sweep                                            |
| `--shift-s` (new)        | 8px                              | Vertical travel: landing, forward and back page changes |
| `--shift-m` (new)        | 16px                             | Horizontal travel: sibling tab changes                  |
| `ease-enter`             | `cubic-bezier(0.22, 1, 0.36, 1)` | Arrivals                                                |
| `ease-exit`              | `cubic-bezier(0.4, 0, 1, 1)`     | Departures                                              |
| `ease-standard`          | `cubic-bezier(0.2, 0, 0, 1)`     | Moves within the screen, beacon sweep                   |
| `ease-spring-gentle`     | existing `linear()`              | Morphs, dialog and trailer entrance                     |
| `ease-spring-snappy`     | existing `linear()`              | Pop-in of check marks                                   |
| Stagger                  | 30ms per item, capped at 240ms   | `stagger()` in `motion.ts` (existing)                   |
| Arrival window (new)     | 600ms after navigation completes | `ARRIVAL_WINDOW_MS` in `src/lib/arrival.ts`             |

Enter and exit rule: things arrive over `--duration-base` or slower with `ease-enter` or a spring; things leave over `--duration-fast` with `ease-exit`, or instantly.

## A4. Page transitions

| Navigation                                                | `data-nav` on `<html>` | Old page                       | New page                          |
| --------------------------------------------------------- | ---------------------- | ------------------------------ | --------------------------------- |
| Deeper (list to detail, more path segments)               | `forward`              | fades out, 160ms               | fades in and rises 8px, 240ms     |
| Back or up (browser back, fewer path segments)            | `back`                 | fades out and sinks 8px, 160ms | fades in from 8px above, 240ms    |
| Sibling tab to the right (same section nav, higher index) | `next`                 | fades out, moves 16px left     | fades in from 16px right          |
| Sibling tab to the left                                   | `prev`                 | fades out, moves 16px right    | fades in from 16px left           |
| Anything else                                             | `none`                 | fades out                      | fades in and rises 8px (as today) |
| Section switch that shows a route skeleton                | set, but unused        | no view transition (as today)  | wrapper fade 160ms (as today)     |

Shared elements: the tapped artwork morphs into the detail artwork over 500ms (exists for movies, TV and people; Phase 2 adds albums, artists, the Home "Continue watching" tiles and games). New: on the way back, the detail artwork morphs back into its card when that card is on screen; if it is not, the page simply cross-fades. The sidebar, toolbar and tab bar never move.

## A5. Signature moments

| #   | Moment                    | What moves                                                                                                                                                                                                                      | Reduced motion                                           | Task          |
| --- | ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- | ------------- |
| 1   | Home card entrance        | After a navigation to Home the first 9 cards land: 8px rise and fade, 30ms apart. Content that loads later inside a card only fades.                                                                                            | Cards are simply there.                                  | 2.1           |
| 2   | Poster to detail and back | Artwork morphs card to hero (500ms, gentle spring); the title, meta line and actions land 120ms later, 30ms apart. On back, the artwork morphs home.                                                                            | 120ms cross-fade, no morph, no landing.                  | 1.2, 2.2, 2.3 |
| 3   | Add dialog                | Dialog rises 8px and scales from 0.97 with a gentle spring while the backdrop dims. On success the button shows a check that pops in, one beacon crosses the button, and the dialog closes 350ms later.                         | Dialog appears; button shows the check; closes at once.  | 2.4           |
| 4   | Download progress         | The bar is a `scaleX` fill that glides to each new value over 360ms. On completion it turns to the success colour and one beacon crosses it. Errors turn it to the error colour with no shake.                                  | Bar jumps to each value; colour changes only.            | 0.3, 2.5      |
| 5   | Setup step success        | The step number becomes a check that pops in, a ring pings outward once, one beacon crosses the step, and the rail segment under it fills left to right. Focus moves to the next step heading as it does today.                 | Check and colour change; rail segment is simply filled.  | 2.6           |
| 6   | Game page hero            | Box art morphs from the library's insert stage when the page is opened from it; title, meta and actions land; the console illustration's power LED turns on 400ms after the page lands.                                         | Everything is in place and the LED is on from the start. | 2.2, 2.3      |
| 7   | Trailer                   | The room dims to 88 percent black over 360ms while the 16:9 frame scales from 0.94 with a gentle spring. The player is mounted only after that, so loading it never stutters the motion. Closing is instant and stops playback. | 120ms fade; the player mounts at once.                   | 2.7           |

## A6. Performance rules

1. Only `transform` and `opacity` animate. `background-color` and `color` may transition for state changes. Never `width`, `height`, `top`, `left`, `margin`, `filter` or `box-shadow`.
2. No new `backdrop-filter`, no new blur, no canvas, no animation library, no new npm dependency.
3. Entrance choreography (`arrive`, `arriveChildren`) is never put on `VirtualGrid` or `VirtualList` items, or on any list that can exceed a few dozen items. It is for card grids and hero text.
4. No view transition is added to section switches. `shouldShowRouteSkeleton` keeps deciding that, exactly as today.
5. Nothing in this plan runs before first paint: the arrival window opens only in SvelteKit's `onNavigate`, which does not fire on a hard load.
6. Added weight: under 4 kB of CSS and under 3 kB of JavaScript before compression for phases 0 to 2; 54 kB of font files for Phase 3 (at most 27 kB on a first English page view).

## A7. Priority order

Highest impact for the least risk to the budgets comes first. Each phase leaves the app shippable, and a later phase can be dropped without undoing an earlier one.

| Order | Phase                                 | Impact                               | Risk                                                                            |
| ----- | ------------------------------------- | ------------------------------------ | ------------------------------------------------------------------------------- |
| 1     | Phase 0: primitives                   | None alone; everything else needs it | Very low: new files, one small shell change                                     |
| 2     | Phase 1: page transitions             | High: every navigation               | Low: CSS on an existing transition, one guarded lookup                          |
| 3     | Phase 2, tasks 2.1 to 2.3             | High: Home and every detail page     | Low                                                                             |
| 4     | Phase 2, tasks 2.5 and 2.6            | Medium: Downloads and first run      | Low                                                                             |
| 5     | Phase 2, tasks 2.4 and 2.7            | Medium                               | Medium: touches a shared modal and a flow under active work                     |
| 6     | Phase 3: the platform identity              | High: the whole look                 | No performance risk; a matter of taste, so it is separate and the owner decides |
| 7     | Phase 4: documentation and final gate | Keeps the system adoptable           | None                                                                            |

---

# Part B: tasks

## Global constraints

- Work on branch `dev`. Never push to `main`. After each push follow `CLAUDE.md` (watch CI and Docker Build until green).
- Local gate before every push: `ONLY="lint check test" scripts/verify.sh`. Before the final push: `UPGRADE_FROM=a860130 VERIFY_BUILD=1 scripts/verify.sh`.
- No new entries in `package.json` dependencies or devDependencies.
- Import Svelte transitions from `#lib/motion.js`, never from `svelte/transition`.
- Colours come from tokens (`var(--tint)`, `bg-fill-2`, `text-label-2`). No raw hex values or `text-white` in components.
- Every user-facing string is a paraglide message with entries in `messages/en.json`, `de.json`, `es.json` and `ru.json`. No fixed-width text: German and Russian labels can be 40 percent longer.
- No emojis anywhere (an ESLint rule fails the build) and no em dashes in copy or comments.
- Every animation has a reduced-motion path, stated in its task. `prefersReducedMotion()` from `#lib/motion.js` is the only way to ask.
- Check each changed page at 1280px and 390px wide: no horizontal scroll.
- Commits are conventional (`feat(motion): ...`, `test(motion): ...`, `docs(design): ...`), one task per commit.

## Review focus

Inputs and conditions the design implies that are most likely to bite a person using the app. Each has a test in the task named.

1. **A hard load or a full reload.** Nothing may animate; content is visible on first paint. Test: `arrive` does nothing before any `beginArrival` call (Task 0.2).
2. **Reduced motion.** Every helper must do nothing or fall back to a plain state change. Tests in Tasks 0.1, 0.2, 0.3 and 1.1.
3. **Two navigations within 600ms.** The first window's timer must not close the second window early. Test in Task 0.2.
4. **Going back to a list whose card is scrolled out of view or not rendered** (virtualized grids). The return morph must be skipped, not fly in from off screen. Test in Task 1.2.
5. **A progress value that is missing, not a number, below 0 or above 100** (engines report odd values while starting). The bar must clamp and never throw. Test in Task 0.3.

---

## Phase 0: Primitives

### Task 0.1: Tokens, the choreography stylesheet and the beacon action

**Files:**

- Modify: `src/lib/styles/tokens.css` (the `:root` block that holds `--duration-*`)
- Modify: `src/lib/motion.ts` (the `durations` constant)
- Create: `src/lib/styles/choreography.css`
- Modify: `src/routes/layout.css` (import list)
- Create: `src/lib/beacon.ts`
- Test: `src/lib/beacon.test.ts`

**Interfaces:**

- Consumes: `prefersReducedMotion()` from `src/lib/motion.ts`.
- Produces:
  - CSS custom properties `--duration-sweep`, `--shift-s`, `--shift-m`; `durations.sweep` (700).
  - CSS classes `beacon` (host), `pop-in` and `ping` (children or the host itself). `pop-in` and `ping` animate only while their nearest `.beacon` ancestor (or the element itself) has `data-beacon="on"`.
  - `export const BEACON_MS = 800`
  - `export function beacon(node: HTMLElement, fire: unknown): { update(fire: unknown): void; destroy(): void }` (a Svelte action).

- [ ] **Step 1: Locate**

Run: `grep -n "duration-deliberate" src/lib/styles/tokens.css src/lib/motion.ts && grep -n "@import" src/routes/layout.css`
Expected: one `:root` line in tokens.css, `deliberate: 500` in motion.ts, and an import list ending with `surfaces.css`.

- [ ] **Step 2: Write the failing test** in `src/lib/beacon.test.ts`

```ts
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
```

- [ ] **Step 3: Run it and see it fail**

Run: `npx vitest run src/lib/beacon.test.ts`
Expected: FAIL, cannot resolve `./beacon`.

- [ ] **Step 4: Add the tokens**

In `src/lib/styles/tokens.css`, inside the `:root` block that holds `--duration-deliberate`, add:

```css
--duration-sweep: 700ms; /* beacon sweep (success) */
--shift-s: 8px; /* vertical travel: landing, forward/back page changes */
--shift-m: 16px; /* horizontal travel: sibling tab changes */
```

In `src/lib/motion.ts`, add `sweep: 700` to `durations` after `deliberate: 500`.

- [ ] **Step 5: Create `src/lib/styles/choreography.css`** with exactly this content

```css
/*
 * the platform choreography (design-assets/MOTION.md, design-assets/motion-plan.md).
 * Beacon: one band of light crosses an element once to mark success.
 * pop-in and ping are its companions and only run while the beacon is on,
 * so nothing here ever plays on a hard load or under reduced motion.
 * Trigger with the `beacon` action in src/lib/beacon.ts.
 */
.beacon {
	position: relative;
	overflow: hidden;
}
.beacon::after {
	content: '';
	position: absolute;
	inset: 0;
	pointer-events: none;
	opacity: 0;
	transform: translateX(-100%);
	background: linear-gradient(
		105deg,
		transparent 35%,
		color-mix(in oklab, var(--beacon-color, var(--tint)) 30%, transparent) 50%,
		transparent 65%
	);
}

@media (prefers-reduced-motion: no-preference) {
	.beacon[data-beacon='on']::after {
		animation: beacon-sweep var(--duration-sweep) var(--ease-standard) 1 both;
	}
	.beacon[data-beacon='on'] .pop-in,
	.beacon[data-beacon='on'].pop-in {
		animation: pop-in var(--duration-base) var(--ease-spring-snappy) backwards;
	}
	.beacon[data-beacon='on'] .ping::before,
	.beacon[data-beacon='on'].ping::before {
		animation: ping var(--duration-deliberate) var(--ease-enter) 1 both;
	}
}

.ping {
	position: relative;
}
.ping::before {
	content: '';
	position: absolute;
	inset: 0;
	border-radius: inherit;
	pointer-events: none;
	opacity: 0;
	box-shadow: 0 0 0 2px var(--beacon-color, var(--tint));
}

@keyframes beacon-sweep {
	0% {
		opacity: 0;
		transform: translateX(-100%);
	}
	15%,
	85% {
		opacity: 1;
	}
	100% {
		opacity: 0;
		transform: translateX(100%);
	}
}
@keyframes pop-in {
	from {
		opacity: 0;
		transform: scale(0.5);
	}
}
@keyframes ping {
	from {
		opacity: 0.6;
		transform: scale(1);
	}
	to {
		opacity: 0;
		transform: scale(1.6);
	}
}
```

Note for the reviewer: a `.ping` element that sits inside a `.beacon` host is clipped by the host's `overflow: hidden`. That is intended for the setup stepper (the ring stays inside the step button).

Add `@import '../lib/styles/choreography.css';` to `src/routes/layout.css` directly after the `surfaces.css` import.

- [ ] **Step 6: Implement `beacon(node, fire)` in `src/lib/beacon.ts`**

Remember the last value. On `update`, when the previous value was falsy and the new one is truthy, and `prefersReducedMotion()` is false: set `node.dataset.beacon = 'on'` and start one `setTimeout` of `BEACON_MS` that deletes `node.dataset.beacon`. A new firing clears a pending timer first. `destroy` clears the timer and leaves the attribute alone. The mount value never fires.

- [ ] **Step 7: Run the test and the gate**

Run: `npx vitest run src/lib/beacon.test.ts src/lib/motion.test.ts`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add src/lib/styles/tokens.css src/lib/styles/choreography.css src/routes/layout.css src/lib/motion.ts src/lib/beacon.ts src/lib/beacon.test.ts
git commit -m "feat(motion): beacon sweep, pop-in and ping primitives with tokens"
```

### Task 0.2: The arrival window

**Files:**

- Create: `src/lib/arrival.ts`
- Test: `src/lib/arrival.test.ts`
- Modify: `src/lib/components/shell/AppShell.svelte` (the `onPageNavigate` callback)

**Interfaces:**

- Consumes: `durations`, `stagger(index, step = 30, max = 240)`, `prefersReducedMotion()` from `src/lib/motion.ts`.
- Produces:
  - `export const ARRIVAL_WINDOW_MS = 600`
  - `export function beginArrival(complete: Promise<unknown>): void` opens the window now and closes it `ARRIVAL_WINDOW_MS` after `complete` settles (resolved or rejected).
  - `export function arrivalOpen(): boolean`
  - `export interface ArriveOptions { index?: number; y?: number; delay?: number }`
  - `export function arrive(node: HTMLElement, options?: ArriveOptions): void` (Svelte action)
  - `export function arriveChildren(node: HTMLElement, options?: { limit?: number; y?: number }): void` (Svelte action; `limit` defaults to 9)

- [ ] **Step 1: Locate**

Run: `grep -n "onPageNavigate\|viewTransitionFor\|landing = true" src/lib/components/shell/AppShell.svelte`
Expected: an import of `onNavigate as onPageNavigate`, and one `onPageNavigate((navigation) => { ... })` block that sets `landing = true` and returns `viewTransitionFor(navigation)` or `undefined`.

- [ ] **Step 2: Write the failing test** in `src/lib/arrival.test.ts`

```ts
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
```

- [ ] **Step 3: Run it and see it fail**

Run: `npx vitest run src/lib/arrival.test.ts`
Expected: FAIL, cannot resolve `./arrival`.

- [ ] **Step 4: Implement `src/lib/arrival.ts`**

Module state: a boolean `open` and a counter `generation`. `beginArrival` sets `open = true`, increments `generation`, and after `complete` settles (use `.then(close, close)` so a rejection is handled) starts a `setTimeout(ARRIVAL_WINDOW_MS)` that sets `open = false` only if `generation` is unchanged. `arrive` returns early unless `arrivalOpen()`, not `prefersReducedMotion()`, and `typeof node.animate === 'function'`; otherwise it calls exactly:

```ts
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
```

`arriveChildren` calls `arrive(child, { index, y })` for the first `limit` element children present when it runs. Neither action returns an object: children added later are not animated, on purpose.

- [ ] **Step 5: Wire the shell**

In `src/lib/components/shell/AppShell.svelte`, import `beginArrival` from `#lib/arrival.js` and add one line as the first statement inside the `onPageNavigate` callback:

```ts
beginArrival(navigation.complete);
```

Change nothing else in that callback. SvelteKit does not call `onNavigate` for the initial page, which is what keeps hard loads still.

- [ ] **Step 6: Run the tests**

Run: `npx vitest run src/lib/arrival.test.ts src/lib/components/shell`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/lib/arrival.ts src/lib/arrival.test.ts src/lib/components/shell/AppShell.svelte
git commit -m "feat(motion): arrival window so entrances only run after client navigation"
```

### Task 0.3: ProgressBar

**Files:**

- Create: `src/lib/components/ui/ProgressBar.svelte`
- Modify: `src/lib/components/ui/index.ts` (add the export)
- Test: `src/lib/components/ui/ProgressBar.test.ts`

**Interfaces:**

- Consumes: `beacon` from `#lib/beacon.js`; the `beacon` class from `choreography.css`.
- Produces: `<ProgressBar value label state? size? class? />` with
  - `value: number` (0 to 100; anything else is clamped, `NaN`, `null` and `undefined` count as 0)
  - `label: string` (becomes `aria-label`)
  - `state?: 'active' | 'paused' | 'done' | 'error'` (default `'active'`)
  - `size?: 'sm' | 'md'` (default `'sm'`: 3px tall; `'md'`: 6px)
  - `class?: string` (on the track, for width)

- [ ] **Step 1: Locate**

Run: `sed -n 1,40p src/lib/components/ui/cards/cards.test.ts && grep -n "Skeleton" src/lib/components/ui/index.ts`
Expected: an existing component test to copy the render and import conventions from, and the export style used in the index.

- [ ] **Step 2: Write the failing test** in `src/lib/components/ui/ProgressBar.test.ts`

Use the same render helper and imports as `cards.test.ts`. Assertions:

```ts
it('exposes the value to assistive technology', () => {
	const { getByRole } = render(ProgressBar, { value: 42.4, label: 'Downloading Dune' });
	const bar = getByRole('progressbar', { name: 'Downloading Dune' });
	expect(bar.getAttribute('aria-valuemin')).toBe('0');
	expect(bar.getAttribute('aria-valuemax')).toBe('100');
	expect(bar.getAttribute('aria-valuenow')).toBe('42');
	expect(bar.dataset.state).toBe('active');
});

it('moves the fill with a transform, not a width', () => {
	const { getByRole } = render(ProgressBar, { value: 42, label: 'x' });
	const fill = getByRole('progressbar').firstElementChild as HTMLElement;
	expect(fill.style.transform).toBe('scaleX(0.42)');
	expect(fill.style.width).toBe('');
});

it.each([
	[140, '100', 'scaleX(1)'],
	[-5, '0', 'scaleX(0)'],
	[Number.NaN, '0', 'scaleX(0)'],
	[undefined, '0', 'scaleX(0)']
])('clamps %s', (value, now, transform) => {
	const { getByRole } = render(ProgressBar, { value: value as number, label: 'x' });
	const bar = getByRole('progressbar');
	expect(bar.getAttribute('aria-valuenow')).toBe(now);
	expect((bar.firstElementChild as HTMLElement).style.transform).toBe(transform);
});

it('carries the state for styling', () => {
	const { getByRole } = render(ProgressBar, { value: 100, label: 'x', state: 'done' });
	expect(getByRole('progressbar').dataset.state).toBe('done');
});
```

- [ ] **Step 3: Run it and see it fail**

Run: `npx vitest run src/lib/components/ui/ProgressBar.test.ts`
Expected: FAIL, cannot resolve `./ProgressBar.svelte`.

- [ ] **Step 4: Implement `ProgressBar.svelte`**

Markup: one track `<div role="progressbar" class="progress-track beacon {className}" data-state={state} data-size={size} aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={rounded} use:beacon={state === 'done'}>` containing one `<span class="progress-fill" style:transform="scaleX({fraction})"></span>`. `fraction` is the clamped value divided by 100; `rounded` is `Math.round` of the clamped value.

Scoped styles, exact values:

```css
.progress-track {
	display: block;
	height: 3px;
	min-width: 2rem;
	border-radius: 999px;
	background: var(--fill-2);
	--beacon-color: var(--color-success);
}
.progress-track[data-size='md'] {
	height: 6px;
}
.progress-fill {
	display: block;
	height: 100%;
	border-radius: inherit;
	background: var(--color-primary);
	transform-origin: left center;
	transition:
		transform var(--duration-slow) linear,
		background-color var(--duration-fast) var(--ease-standard);
}
.progress-track[data-state='paused'] .progress-fill {
	background: var(--label-3);
}
.progress-track[data-state='done'] .progress-fill {
	background: var(--color-success);
}
.progress-track[data-state='error'] .progress-fill {
	background: var(--color-error);
}
```

Reduced motion needs no extra code: `base.css` already collapses the transition. Add `export { default as ProgressBar } from './ProgressBar.svelte';` to `src/lib/components/ui/index.ts` in the style of its neighbours.

- [ ] **Step 5: Run the test**

Run: `npx vitest run src/lib/components/ui/ProgressBar.test.ts`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/lib/components/ui/ProgressBar.svelte src/lib/components/ui/ProgressBar.test.ts src/lib/components/ui/index.ts
git commit -m "feat(ui): ProgressBar that animates with transform and marks completion"
```

---

## Phase 1: Page transitions

### Task 1.1: Direction-aware transitions

**Files:**

- Modify: `src/lib/view-transitions.ts`
- Modify: `src/lib/view-transitions.test.ts`
- Modify: `src/lib/styles/navigation.css`
- Modify: `src/lib/components/shell/AppShell.svelte`

**Interfaces:**

- Consumes: `shellSectionNavFor(pathname, isAdmin, options)` and `activeSectionItem(items, pathname)` from `src/lib/components/shell/nav.ts`; the `--shift-s` and `--shift-m` tokens from Task 0.1.
- Produces:
  - `export type NavDirection = 'forward' | 'back' | 'next' | 'prev' | 'none'`
  - `export interface SiblingPosition { group: string; index: number }`
  - `export function navigationDirection(navigation: NavigationLike & { delta?: number }, sibling?: (pathname: string) => SiblingPosition | null): NavDirection`
  - `export function applyNavDirection(direction: NavDirection): void` sets `document.documentElement.dataset.nav`.

Rules for `navigationDirection`, first match wins:

1. `from` or `to` missing, or the same pathname: `'none'`.
2. `type === 'popstate'` with a numeric `delta`: `delta < 0` is `'back'`, otherwise `'forward'`.
3. `sibling` returns a position for both pathnames with the same `group` and different indexes: higher index is `'next'`, lower is `'prev'`.
4. Path depth (number of non-empty segments): deeper is `'forward'`, shallower is `'back'`.
5. Otherwise `'none'`.

- [ ] **Step 1: Locate**

Run: `grep -n "vt-out\|vt-in\|prefers-reduced-motion" src/lib/styles/navigation.css && grep -n "delta" node_modules/@sveltejs/kit/types/index.d.ts | head -5`
Expected: the existing `vt-out` and `vt-in` keyframes inside a `prefers-reduced-motion: no-preference` block, and a `delta?: number` field on the navigation type. If `delta` is not in the installed kit types, keep rule 2 as written (it simply never matches) and note that in the commit body.

- [ ] **Step 2: Write the failing tests** (append to `src/lib/view-transitions.test.ts`, using its existing `nav()` helper)

```ts
describe('navigationDirection', () => {
	const tabs = (pathname: string) => {
		const order = ['/roms/library', '/roms/system', '/roms/folders'];
		const index = order.indexOf(pathname);
		return index < 0 ? null : { group: 'games', index };
	};

	it('goes forward into a detail page and back out of it', () => {
		expect(navigationDirection(nav('/library/movies', '/library/movie/12'))).toBe('forward');
		expect(navigationDirection(nav('/library/movie/12', '/library/movies'))).toBe('back');
	});

	it('treats browser back and forward by their history delta', () => {
		expect(navigationDirection(nav('/a/b', '/a/b/c', { type: 'popstate', delta: -1 }))).toBe(
			'back'
		);
		expect(navigationDirection(nav('/a/b/c', '/a/b', { type: 'popstate', delta: 1 }))).toBe(
			'forward'
		);
	});

	it('slides between sibling tabs in their order', () => {
		expect(navigationDirection(nav('/roms/library', '/roms/folders'), tabs)).toBe('next');
		expect(navigationDirection(nav('/roms/folders', '/roms/library'), tabs)).toBe('prev');
	});

	it('is none for unrelated pages of the same depth and for the same page', () => {
		expect(navigationDirection(nav('/discover', '/calendar'), tabs)).toBe('none');
		expect(navigationDirection(nav('/discover', '/discover'))).toBe('none');
		expect(navigationDirection({ ...nav('/a', '/b'), to: null })).toBe('none');
	});
});

describe('applyNavDirection', () => {
	it('writes the direction on the root element', () => {
		applyNavDirection('back');
		expect(document.documentElement.dataset.nav).toBe('back');
	});
});
```

Add `navigationDirection` and `applyNavDirection` to the import at the top of the test file.

- [ ] **Step 3: Run and see them fail**

Run: `npx vitest run src/lib/view-transitions.test.ts`
Expected: FAIL, `navigationDirection` is not exported.

- [ ] **Step 4: Implement both functions in `src/lib/view-transitions.ts`** following the five rules above. `applyNavDirection` returns early when `document` is undefined.

- [ ] **Step 5: Add the CSS** to `src/lib/styles/navigation.css`

Inside the existing `@media (prefers-reduced-motion: no-preference)` block, after the `::view-transition-new(root)` rule:

```css
html[data-nav='back']::view-transition-old(root) {
	animation-name: vt-out-down;
}
html[data-nav='back']::view-transition-new(root) {
	animation-name: vt-in-down;
}
html[data-nav='next']::view-transition-old(root) {
	animation-name: vt-out-left;
}
html[data-nav='next']::view-transition-new(root) {
	animation-name: vt-in-left;
}
html[data-nav='prev']::view-transition-old(root) {
	animation-name: vt-out-right;
}
html[data-nav='prev']::view-transition-new(root) {
	animation-name: vt-in-right;
}
```

After the existing `@keyframes vt-in` block:

```css
@keyframes vt-out-down {
	to {
		opacity: 0;
		transform: translateY(var(--shift-s));
	}
}
@keyframes vt-in-down {
	from {
		opacity: 0;
		transform: translateY(calc(var(--shift-s) * -1));
	}
}
@keyframes vt-out-left {
	to {
		opacity: 0;
		transform: translateX(calc(var(--shift-m) * -1));
	}
}
@keyframes vt-in-left {
	from {
		opacity: 0;
		transform: translateX(var(--shift-m));
	}
}
@keyframes vt-out-right {
	to {
		opacity: 0;
		transform: translateX(var(--shift-m));
	}
}
@keyframes vt-in-right {
	from {
		opacity: 0;
		transform: translateX(calc(var(--shift-m) * -1));
	}
}
```

Durations and easings are inherited from the existing `animation:` shorthand on the root pseudo-elements; only the keyframes change. `forward` and `none` keep the existing `vt-out` and `vt-in`.

- [ ] **Step 6: Wire the shell**

In `AppShell.svelte`, next to the existing `sectionNav` derivation, add a function `siblingPosition(pathname: string): SiblingPosition | null` that calls `shellSectionNavFor(pathname, isAdmin, { gamesCollections, modules })` with the same options the component already passes, finds `activeSectionItem(items, pathname)`, and returns `{ group: items[0].href, index: items.indexOf(active) }`, or `null` when there are no items or no active item. Then, inside the `onPageNavigate` callback, after the `beginArrival` line from Task 0.2, add:

```ts
applyNavDirection(navigationDirection(navigation, siblingPosition));
```

Do not change which navigations get a view transition.

- [ ] **Step 7: Run the tests**

Run: `npx vitest run src/lib/view-transitions.test.ts src/lib/components/shell`
Expected: PASS.

- [ ] **Step 8: Check by hand** (dev server, Chrome and Safari)

Open a movie from the Movies grid: the page rises. Press the back link: the page sinks. Switch between two Games tabs: the page slides toward the tab you picked. Turn on "Reduce motion" in the OS: all three become an instant change.

- [ ] **Step 9: Commit**

```bash
git add src/lib/view-transitions.ts src/lib/view-transitions.test.ts src/lib/styles/navigation.css src/lib/components/shell/AppShell.svelte
git commit -m "feat(motion): page transitions follow navigation direction"
```

### Task 1.2: The return morph

**Files:**

- Modify: `src/lib/view-transitions.ts`
- Modify: `src/lib/view-transitions.test.ts`

**Interfaces:**

- Consumes: `claimSharedArt(el)`, `releaseSharedArt()`, `navigationDirection()` in the same file.
- Produces: `export function claimReturnArt(pathname: string, root?: ParentNode): boolean`. It finds the card that links to `pathname`, and if its `[data-shared-art]` element is inside the viewport names it `media-art` and returns true; otherwise it returns false and claims nothing.

- [ ] **Step 1: Locate**

Run: `grep -n "await navigation.complete" -B4 -A6 src/lib/view-transitions.ts`
Expected: inside `viewTransitionFor`, a `start(async () => { resolve(); await navigation.complete; })` callback followed by `transition.finished.finally(releaseSharedArt)`.

- [ ] **Step 2: Write the failing tests** (append to `src/lib/view-transitions.test.ts`)

```ts
describe('claimReturnArt', () => {
	function card(href: string, rect: Partial<DOMRect> = {}) {
		document.body.innerHTML = `<a href="${href}"><div data-shared-art></div></a>`;
		const art = document.querySelector<HTMLElement>('[data-shared-art]')!;
		art.getBoundingClientRect = () =>
			({ top: 100, bottom: 300, left: 50, right: 200, ...rect }) as DOMRect;
		return art;
	}

	it('names the card that links to the page being left', () => {
		installViewTransitions();
		const art = card('/library/movie/12');
		expect(claimReturnArt('/library/movie/12')).toBe(true);
		expect(art.style.getPropertyValue('view-transition-name')).toBe(SHARED_ART_NAME);
	});

	it('skips a card that is scrolled out of view', () => {
		installViewTransitions();
		const art = card('/library/movie/12', { top: 5000, bottom: 5200 });
		expect(claimReturnArt('/library/movie/12')).toBe(false);
		expect(art.style.getPropertyValue('view-transition-name')).toBe('');
	});

	it('returns false when no card links there (virtualized or filtered away)', () => {
		installViewTransitions();
		card('/library/movie/99');
		expect(claimReturnArt('/library/movie/12')).toBe(false);
	});

	it('does not throw on a pathname with characters that need escaping', () => {
		installViewTransitions();
		card('/roms/game/a"b');
		expect(() => claimReturnArt('/roms/game/a"b')).not.toThrow();
	});
});
```

Add `claimReturnArt` to the import at the top.

- [ ] **Step 3: Run and see them fail**

Run: `npx vitest run src/lib/view-transitions.test.ts`
Expected: FAIL, `claimReturnArt` is not exported.

- [ ] **Step 4: Implement `claimReturnArt`**

Do not build a selector from the pathname. Iterate `root.querySelectorAll<HTMLAnchorElement>('a[href]')`, and for each link compare `new URL(link.href, location.href).pathname` with `pathname`; stop at the first match that contains `[data-shared-art]`. The element counts as in view when its `getBoundingClientRect()` satisfies `bottom >= 0 && top <= window.innerHeight && right >= 0 && left <= window.innerWidth`. On a match in view, call `claimSharedArt(el)` and return true. `root` defaults to `document`.

- [ ] **Step 5: Call it from `viewTransitionFor`**

In the `start(async () => { ... })` callback, after `await navigation.complete;`, add:

```ts
if (navigation.from && navigationDirection(navigation) === 'back') {
	claimReturnArt(navigation.from.url.pathname);
}
```

The existing `transition.finished.finally(releaseSharedArt)` already releases the name afterwards. Add one test that proves the wiring: with `installViewTransitions()`, a card for `/library/movie/12` in the document and `nav('/library/movie/12', '/library/movies')`, awaiting `viewTransitionFor(...)` and then a microtask flush leaves `start` called once (the claim itself is released by `finished`, so assert on the call, not on the style).

- [ ] **Step 6: Run the tests**

Run: `npx vitest run src/lib/view-transitions.test.ts`
Expected: PASS.

- [ ] **Step 7: Check by hand**

Open a movie from the first row of the Movies grid, then go back: the poster shrinks back into its card. Then paste the URL of a movie from far down a long list into the address bar and use the back link in its hero: the list opens at the top, that card is not on screen, and the page cross-fades with no flying poster.

- [ ] **Step 8: Commit**

```bash
git add src/lib/view-transitions.ts src/lib/view-transitions.test.ts
git commit -m "feat(motion): artwork morphs back into its card on the way back"
```

---

## Phase 2: Signature moments

Seven moments, in priority order (highest impact for the least risk first). Each task is independent of the others and ships on its own. All of them depend on Phase 0 (`src/lib/arrival.ts`, `src/lib/beacon.ts`, `src/lib/styles/choreography.css`, `ProgressBar`).

Line numbers below were read from `dev` at commit `b1d4edf2` (2026-11-26). `dev` moves daily, so every task starts with a Locate step. If a grep in a Locate step finds nothing, stop and report it; do not guess a new location.

Rules that apply to every task in this phase:

- Component tests live next to the component as `*.test.ts`, start with `// @vitest-environment jsdom`, and use `render`, `screen`, `cleanup` from `@testing-library/svelte` (copy the conventions of `src/lib/components/ui/cards/cards.test.ts`).
- jsdom has no `Element.animate`, no `matchMedia` and no `HTMLDialogElement.showModal`. Phase 0 helpers already no-op without them. A test that needs them stubs them itself (see `src/lib/components/roms/library/InsertStage.test.ts` lines 92 to 97 and 20 to 21 for the pattern).
- New user-facing strings go into all four of `messages/en.json`, `messages/de.json`, `messages/es.json`, `messages/ru.json`. The guard is `ONLY=i18n scripts/verify.sh`. Key order in those files is not enforced; put a new key next to its relatives.
- Never add `use:arrive`, `use:arriveChildren`, `beacon`, `pop-in` or `ping` to anything rendered by `VirtualGrid.svelte` or `VirtualList.svelte`.
- After each task: `npm run format`, then the task's vitest command, then `ONLY="lint check" scripts/verify.sh`.

---

### Task 2.1: Home card entrance

Cards on Home rise 8px and fade in, 30ms apart, the first 9 only, and only after a client-side navigation.

**Files:**

- Modify: `src/lib/components/ui/cards/CardGrid.svelte` (Props at line 14, `<svelte:element>` at line 37)
- Modify: `src/lib/components/home/HomeDashboard.svelte` (widget grid at line 169)
- Modify: `src/lib/components/ui/cards/README.md` (document the new prop in the CardGrid section)
- Test: `src/lib/components/ui/cards/cards.test.ts` (the `describe('CardGrid'` block at line 138)

**Interfaces:**

- Consumes: `arriveChildren(node: HTMLElement, options?: { limit?: number; y?: number })` from `#lib/arrival.js`.
- Produces: `CardGrid` prop `arrive?: boolean` (default `false`).

- [ ] **Step 1: Locate**

```bash
grep -n "interface Props" -A12 src/lib/components/ui/cards/CardGrid.svelte
grep -n "<CardGrid" src/lib/components/home/HomeDashboard.svelte
```

Expected: two `<CardGrid` hits in HomeDashboard. The first (`minWidth="20rem"` only) is the loading skeleton grid. The second (`minWidth="20rem" dense`) is the widget grid.

- [ ] **Step 2: Write the failing tests**

At the top of `cards.test.ts`, under the existing `vi.mock('$app/paths', ...)` line, add:

```ts
vi.mock('#lib/arrival.js', () => ({ arriveChildren: vi.fn() }));
import { arriveChildren } from '#lib/arrival.js';
```

Inside `describe('CardGrid', ...)` add:

```ts
it('does not run the arrival action unless asked', () => {
	vi.mocked(arriveChildren).mockClear();
	render(CardGrid, { props: { children: html('<div>a</div>') } });
	expect(arriveChildren).not.toHaveBeenCalled();
});

it('runs arriveChildren on the grid element, first 9 children, when arrive is set', () => {
	vi.mocked(arriveChildren).mockClear();
	const { container } = render(CardGrid, {
		props: { arrive: true, children: html('<div>a</div>') }
	});
	const grid = container.querySelector('.card-grid') as HTMLElement;
	expect(arriveChildren).toHaveBeenCalledTimes(1);
	expect(arriveChildren).toHaveBeenCalledWith(grid, { limit: 9 });
});
```

- [ ] **Step 3: Run and see the second test fail**

Run: `npx vitest run src/lib/components/ui/cards/cards.test.ts`
Expected: FAIL, `arriveChildren` called 0 times.

- [ ] **Step 4: Implement in `CardGrid.svelte`**

Add to Props, with a doc comment: `arrive?: boolean;` ("Stagger the first cards in after a client-side navigation. Never on virtualized content."). Default `arrive = false`. A `use:` directive cannot be conditional, so add one local action and attach it to the `<svelte:element>`:

```ts
function arriveIf(node: HTMLElement) {
	if (arrive) return arriveChildren(node, { limit: 9 });
}
```

Attach as `use:arriveIf` on the existing `<svelte:element this={as} class="card-grid ...">`. Change nothing else on that element.

- [ ] **Step 5: Pass it from Home**

In `HomeDashboard.svelte` change only the widget grid: `<CardGrid minWidth="20rem" dense>` becomes `<CardGrid minWidth="20rem" dense arrive>`. Leave the loading grid a few lines above it untouched. Do not touch `animate:flip` on `.widget-slot`: it only runs on reorder and does not conflict.

- [ ] **Step 6: Run tests**

Run: `npx vitest run src/lib/components/ui/cards/cards.test.ts`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/lib/components/ui/cards/CardGrid.svelte src/lib/components/ui/cards/cards.test.ts src/lib/components/ui/cards/README.md src/lib/components/home/HomeDashboard.svelte
git commit -m "feat(motion): stagger Home cards in after navigation"
```

Notes for the implementer:

- The widget list is fetched in `onMount` (`loadList`) unless it was preloaded. If it resolves more than 600ms after the navigation (`ARRIVAL_WINDOW_MS`), the cards appear without motion. That is intended: late content never animates.
- Content that loads later inside a card (each `WidgetHost`) keeps its current behaviour. Do not add motion inside cards.
- Reduced motion: no motion at all (Phase 0 actions no-op). Hard loads: no motion.
- Performance: at most 9 WAAPI animations of `opacity` and `transform`, compositor only, each 240ms; nothing runs on a hard load, so first paint is unaffected.

---

### Task 2.2: Poster-to-detail coverage (games, music, Home)

Today only `LibraryMediaCard`, `ShelfTile`, `MediaCard` and `CastShelf` are morph sources, and only `DetailHero` and `PersonHero` are destinations. This task adds album, artist, Home "Continue watching" and game sources, and album, artist and game destinations.

The rule, stated once: **a page has at most one destination, and sources never carry a static name.** A source is marked with the attribute `data-shared-art` and is named only at click time by `claimSharedArt`. A destination carries `view-transition-name: media-art` permanently plus the new attribute `data-shared-art-target`.

**Files:**

- Modify: `src/lib/view-transitions.ts` (`claimSharedArt` at line 82, `releaseSharedArt` at line 89)
- Modify: `src/lib/components/library/LibraryArtwork.svelte` (root `<div>` at line 143)
- Modify: `src/lib/components/music/AlbumArt.svelte` (props at line 11, root `<div>` at line 88)
- Modify: `src/lib/components/music/AlbumCard.svelte` (the `<AlbumArt` inside the first link, line 57)
- Modify: `src/lib/components/music/ArtistCard.svelte` (the `<AlbumArt`, line ~7 of the markup)
- Modify: `src/routes/music/albums/[id]/+page.svelte` (`<AlbumArt` at line 174)
- Modify: `src/routes/music/artists/[id]/+page.svelte` (`<AlbumArt ... circle shadow priority />` at line 225)
- Modify: `src/lib/components/home/widgets/ContinueWidget.svelte` (watching tile, line 46)
- Modify: `src/lib/components/roms/detail/BoxArt.svelte` (Props at line 12, `.face.front-face` at line 53)
- Modify: `src/routes/roms/game/[id]/+page.svelte` (`<BoxArt` at line 141)
- Modify: `src/lib/components/roms/library/InsertStage.svelte` (the "Open page" link at line 625)
- Modify: `design-assets/MOTION.md` section 4 (list the new sources and destinations)
- Test: `src/lib/view-transitions.test.ts`, `src/lib/components/music/AlbumArt.test.ts` (new), `src/lib/components/roms/detail/BoxArt.test.ts` (new)

**Interfaces:**

- Consumes: `claimSharedArt(el: HTMLElement | null): void`, `releaseSharedArt(): void`, `SHARED_ART_NAME` from `#lib/view-transitions.js`.
- Produces:
  - `AlbumArt` props `sharedArt?: boolean` (destination) and `sharedSource?: boolean` (source). Both default `false`.
  - `BoxArt` prop `sharedArt?: boolean` (destination, default `false`).
  - Attribute `data-shared-art-target` on every destination element.
  - `claimSharedArt` now sets `view-transition-name: none` on every other `[data-shared-art-target]` in the document while a claim is active; `releaseSharedArt` restores `media-art` on those that are still connected.

Why the change to `claimSharedArt`: two elements with the same `view-transition-name` in one snapshot make the browser skip the whole transition. That already happens today when a cast portrait is clicked on a movie page (the hero poster keeps its static name). With album cards on the artist page it would happen on the most common music path.

Facts found in the snapshot that differ from the brief:

- The Home poster tiles are not in `PosterRow.svelte` (it is only the `<ul>` wrapper). They are in `ContinueWidget.svelte`.
- Game library cards (`roms/library/GameCard.svelte`) are buttons that open the insert stage, not links. The only link to the game page is the "Open page" link in `InsertStage.svelte` (`data-testid="stage-game-page"`), and it contains no artwork. So the game source is claimed explicitly in that link's `onclick`.
- The games row in `ContinueWidget` uses `data-sveltekit-reload` (a full page load). It gets no morph; leave it.

- [ ] **Step 1: Locate**

```bash
grep -n "export function claimSharedArt" -A12 src/lib/view-transitions.ts
grep -n "style:view-transition-name" src/lib/components/library/LibraryArtwork.svelte
grep -n "<AlbumArt" src/lib/components/music/AlbumCard.svelte src/lib/components/music/ArtistCard.svelte "src/routes/music/albums/[id]/+page.svelte" "src/routes/music/artists/[id]/+page.svelte"
grep -n "data.watching as item" -A12 src/lib/components/home/widgets/ContinueWidget.svelte
grep -n "front-face" src/lib/components/roms/detail/BoxArt.svelte
grep -n "stage-game-page" -B4 src/lib/components/roms/library/InsertStage.svelte
grep -n "class=\"box-art" -B4 src/lib/components/roms/library/InsertStage.svelte
```

- [ ] **Step 2: Write the failing test for the claim change**

In `src/lib/view-transitions.test.ts`, inside `describe('shared artwork', ...)`:

```ts
it('suspends the page destination while a source holds the name, and restores it', () => {
	installViewTransitions();
	const hero = document.createElement('div');
	hero.setAttribute('data-shared-art-target', '');
	hero.style.setProperty('view-transition-name', SHARED_ART_NAME);
	const card = document.createElement('div');
	document.body.append(hero, card);

	claimSharedArt(card);
	expect(card.style.getPropertyValue('view-transition-name')).toBe(SHARED_ART_NAME);
	expect(hero.style.getPropertyValue('view-transition-name')).toBe('none');

	releaseSharedArt();
	expect(card.style.getPropertyValue('view-transition-name')).toBe('');
	expect(hero.style.getPropertyValue('view-transition-name')).toBe(SHARED_ART_NAME);
});

it('does not suspend the destination when it is the claimed element itself', () => {
	installViewTransitions();
	const hero = document.createElement('div');
	hero.setAttribute('data-shared-art-target', '');
	document.body.append(hero);
	claimSharedArt(hero);
	expect(hero.style.getPropertyValue('view-transition-name')).toBe(SHARED_ART_NAME);
});
```

Run: `npx vitest run src/lib/view-transitions.test.ts`
Expected: FAIL on the first new test (hero still `media-art`).

- [ ] **Step 3: Implement in `src/lib/view-transitions.ts`**

Add a module-level `let suspended: HTMLElement[] = [];`. In `claimSharedArt`, after the existing early return and before naming `el`: collect `document.querySelectorAll<HTMLElement>('[data-shared-art-target]')`, skip `el`, set `view-transition-name` to `none` on each and remember them in `suspended`. In `releaseSharedArt`, after removing the claim: for each remembered element that `isConnected`, set `view-transition-name` back to `SHARED_ART_NAME`; then empty the list. Keep the function signatures unchanged. If Phase 1 has already edited these two functions, merge by hand: keep its logic and add only the suspend and restore lines.

Run: `npx vitest run src/lib/view-transitions.test.ts`
Expected: PASS (all existing tests too).

- [ ] **Step 4: Mark the existing destination**

`LibraryArtwork.svelte` root `<div>` (the one with `style:view-transition-name={sharedArt ? 'media-art' : undefined}`): add `data-shared-art-target={sharedArt || undefined}`. This covers `DetailHero` and `PersonHero`.

- [ ] **Step 5: Write the failing AlbumArt and BoxArt tests**

`src/lib/components/music/AlbumArt.test.ts`:

```ts
// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render } from '@testing-library/svelte';
import AlbumArt from './AlbumArt.svelte';

describe('AlbumArt shared element', () => {
	afterEach(() => cleanup());
	const root = (c: HTMLElement) => c.querySelector('.artwork') as HTMLElement;

	it('is neither source nor destination by default', () => {
		const { container } = render(AlbumArt, { props: { src: null, title: 'Kid A' } });
		expect(root(container).hasAttribute('data-shared-art')).toBe(false);
		expect(root(container).hasAttribute('data-shared-art-target')).toBe(false);
		expect(root(container).style.getPropertyValue('view-transition-name')).toBe('');
	});

	it('marks a source with the attribute only', () => {
		const { container } = render(AlbumArt, {
			props: { src: null, title: 'Kid A', sharedSource: true }
		});
		expect(root(container).hasAttribute('data-shared-art')).toBe(true);
		expect(root(container).style.getPropertyValue('view-transition-name')).toBe('');
	});

	it('names a destination and marks it as a target', () => {
		const { container } = render(AlbumArt, {
			props: { src: null, title: 'Kid A', sharedArt: true }
		});
		expect(root(container).hasAttribute('data-shared-art-target')).toBe(true);
		expect(root(container).style.getPropertyValue('view-transition-name')).toBe('media-art');
	});
});
```

`src/lib/components/roms/detail/BoxArt.test.ts`:

```ts
// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render } from '@testing-library/svelte';
import BoxArt from './BoxArt.svelte';

const props = {
	front: '/f.png',
	back: null,
	box3d: null,
	title: 'Game',
	hue: 200,
	kind: 'cartridge' as const
};

describe('BoxArt shared element', () => {
	afterEach(() => cleanup());

	it('names the front face only when sharedArt is set', () => {
		const plain = render(BoxArt, { props });
		const face = plain.container.querySelector('.front-face') as HTMLElement;
		expect(face.style.getPropertyValue('view-transition-name')).toBe('');
		cleanup();

		const shared = render(BoxArt, { props: { ...props, sharedArt: true } });
		const named = shared.container.querySelector('.front-face') as HTMLElement;
		expect(named.style.getPropertyValue('view-transition-name')).toBe('media-art');
		expect(named.hasAttribute('data-shared-art-target')).toBe(true);
	});
});
```

Run: `npx vitest run src/lib/components/music/AlbumArt.test.ts src/lib/components/roms/detail/BoxArt.test.ts`
Expected: FAIL.

- [ ] **Step 6: Implement the props**

`AlbumArt.svelte`: add `sharedArt = false` and `sharedSource = false` to the destructured props and to the type (`sharedArt?: boolean; sharedSource?: boolean;` with one-line doc comments). On the root `<div class="artwork ...">` add:

```svelte
data-shared-art={sharedSource || undefined}
data-shared-art-target={sharedArt || undefined}
style:view-transition-name={sharedArt ? 'media-art' : undefined}
```

`BoxArt.svelte`: add `sharedArt?: boolean;` to Props, default `false`. On `<span class="face front-face">` add the same two destination lines (`data-shared-art-target` and `style:view-transition-name`). Do not put the name on `.box-frame` or `.flipper`: the name must sit on the face so the flip (which rotates the faces) keeps working.

Run the two test files again. Expected: PASS.

- [ ] **Step 7: Wire sources and destinations**

| File                                     | Change                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `music/AlbumCard.svelte`                 | Add `sharedSource` to the `<AlbumArt` inside the first `<a>` (the art link). The second link (title text) stays as is; clicking it gives a plain cross-fade.                                                                                                                                                                                                                                                                                               |
| `music/ArtistCard.svelte`                | Add `sharedSource` to its `<AlbumArt ... circle`.                                                                                                                                                                                                                                                                                                                                                                                                          |
| `routes/music/albums/[id]/+page.svelte`  | Add `sharedArt` to the `<AlbumArt` at line 174 (the one with `shadow priority` inside the first `<section>`). No other `AlbumArt` on that page gets it.                                                                                                                                                                                                                                                                                                    |
| `routes/music/artists/[id]/+page.svelte` | Add `sharedArt` to the hero `<AlbumArt src={heroArt} ... circle shadow priority />` at line 225 only. Not the one at line 345.                                                                                                                                                                                                                                                                                                                             |
| `home/widgets/ContinueWidget.svelte`     | In the `data.watching` loop, add `data-shared-art` to `<div class="relative aspect-2/3 w-full overflow-hidden rounded-md bg-fill-3">`. Leave the games loop alone.                                                                                                                                                                                                                                                                                         |
| `routes/roms/game/[id]/+page.svelte`     | `<BoxArt {front} {back} {box3d} {title} {hue} {kind} />` gets `sharedArt`.                                                                                                                                                                                                                                                                                                                                                                                 |
| `roms/library/InsertStage.svelte`        | Import `claimSharedArt` from `#lib/view-transitions.js`. On the `<a ... data-testid="stage-game-page">` add `onclick={() => claimSharedArt(dialog?.querySelector<HTMLElement>('.details .box-art') ?? null)}`. `dialog` is the existing `bind:this` at line 321; `.box-art` is the class on the stage's details `FadeImage` at line 504. The document-level capture handler runs first and clears any stale claim, then this handler claims the stage art. |

- [ ] **Step 8: Run tests and check by hand**

Run: `npx vitest run src/lib/view-transitions.test.ts src/lib/components/music/AlbumArt.test.ts src/lib/components/roms/detail/BoxArt.test.ts src/lib/components/roms/library/InsertStage.test.ts src/lib/components/ui/cards/cards.test.ts`
Expected: PASS.

By hand in Chrome and in Safari (`npm run dev`): Albums grid to an album (cover morphs), Artists grid to an artist (circle morphs), artist page to one of its albums (cover morphs; before this task that path would have been skipped), Home "Continue watching" to a movie, Games library to stage to "Open page" (box morphs into the hero box). If the game morph looks wrong in Safari because the stage is a modal `<dialog>`, remove only the `onclick` from the stage link and note it in the commit body; the cross-fade remains.

- [ ] **Step 9: Commit**

```bash
git add src/lib/view-transitions.ts src/lib/view-transitions.test.ts src/lib/components/library/LibraryArtwork.svelte src/lib/components/music src/lib/components/home/widgets/ContinueWidget.svelte src/lib/components/roms/detail src/lib/components/roms/library/InsertStage.svelte "src/routes/music/albums/[id]/+page.svelte" "src/routes/music/artists/[id]/+page.svelte" "src/routes/roms/game/[id]/+page.svelte" design-assets/MOTION.md
git commit -m "feat(motion): shared-art morph for albums, artists, games and Home"
```

- Reduced motion: `claimSharedArt` already does nothing, so no element is ever named or suspended; navigation is instant as before.
- Performance: one extra `querySelectorAll('[data-shared-art-target]')` per card click (it matches 0 or 1 elements). The morph itself is the existing compositor-only group animation. Cards in virtualized grids only receive an attribute; nothing runs while scrolling.
- Known limit, leave it: when the same route stays mounted (movie page to another movie page, album page to another album), the destination is restored only when the transition ends, so that hop cross-fades without a morph.

---

### Task 2.3: Detail arrival (movie, series, game)

After the poster lands, the title, the meta line and the actions follow in three short steps. On the game page the console's power LED turns on when the page has landed.

**Files:**

- Modify: `src/lib/components/library/DetailHero.svelte` (content block, lines 173 to 205)
- Create: `src/lib/components/roms/detail/power-on.ts`
- Modify: `src/routes/roms/game/[id]/+page.svelte` (hero, lines 148 to 240)
- Test: `src/lib/components/library/DetailHero.arrival.test.ts` (new), `src/lib/components/roms/detail/power-on.test.ts` (new)

**Interfaces:**

- Consumes: `arrive(node, { index, delay })` and `arrivalOpen()` from `#lib/arrival.js`; `prefersReducedMotion()` from `#lib/motion.js`.
- Produces: `powerOnDelay(arriving: boolean, reduced: boolean): number` in `power-on.ts`. Returns `400` when `arriving && !reduced`, otherwise `0`. Exported constant `POWER_ON_DELAY_MS = 400`.

- [ ] **Step 1: Locate**

```bash
grep -n 'id="detail-hero-title"' -B1 -A2 src/lib/components/library/DetailHero.svelte
grep -n "{#if meta}" -A6 src/lib/components/library/DetailHero.svelte
grep -n 'class="actions' src/lib/components/library/DetailHero.svelte
grep -n 'id="gd-title"\|class="mt-3 flex flex-wrap items-center gap-1.5"\|class="mt-5 flex flex-wrap items-center gap-2"\|<ConsoleArt' -A1 "src/routes/roms/game/[id]/+page.svelte"
```

- [ ] **Step 2: Write the failing tests**

`src/lib/components/roms/detail/power-on.test.ts`:

```ts
import { describe, expect, it } from 'vitest';
import { POWER_ON_DELAY_MS, powerOnDelay } from './power-on';

describe('powerOnDelay', () => {
	it('waits 400ms when the page is arriving and motion is allowed', () => {
		expect(POWER_ON_DELAY_MS).toBe(400);
		expect(powerOnDelay(true, false)).toBe(400);
	});
	it('is immediate on hard loads and under reduced motion', () => {
		expect(powerOnDelay(false, false)).toBe(0);
		expect(powerOnDelay(true, true)).toBe(0);
	});
});
```

`src/lib/components/library/DetailHero.arrival.test.ts`: copy the imports, `movieStub` and `renderHeader` helper from `src/lib/components/library/LibraryMovieHeader.test.ts` (lines 10 to 31), add this mock above the component import, and this test:

```ts
vi.mock('#lib/arrival.js', () => ({ arrive: vi.fn(), arrivalOpen: () => false }));
import { arrive } from '#lib/arrival.js';

describe('DetailHero arrival', () => {
	afterEach(() => cleanup());

	it('arrives title then actions, after the poster morph has a head start', () => {
		vi.mocked(arrive).mockClear();
		const { container } = renderHeader();
		const calls = vi.mocked(arrive).mock.calls;
		const title = container.querySelector('#detail-hero-title');
		const actions = container.querySelector('.actions');
		expect(calls.find(([node]) => node === title)?.[1]).toEqual({ index: 0, delay: 120 });
		expect(calls.find(([node]) => node === actions)?.[1]).toEqual({ index: 2, delay: 120 });
		expect(calls.every(([, options]) => options?.delay === 120)).toBe(true);
	});
});
```

Run: `npx vitest run src/lib/components/library/DetailHero.arrival.test.ts src/lib/components/roms/detail/power-on.test.ts`
Expected: FAIL (module missing; `arrive` never called).

- [ ] **Step 3: Implement `power-on.ts`**

Two exports as described under Interfaces. Pure function, no DOM access.

- [ ] **Step 4: Implement in `DetailHero.svelte`**

Import `arrive` from `#lib/arrival.js`. Add the action to exactly these three existing elements and nothing else:

| Element                                                                                                                               | Directive                               |
| ------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- |
| `<h1 id="detail-hero-title" class="title" ...>`                                                                                       | `use:arrive={{ index: 0, delay: 120 }}` |
| the meta wrapper `<div class="flex flex-wrap items-center gap-x-1.5 gap-y-1 numeric text-footnote text-label-2">` inside `{#if meta}` | `use:arrive={{ index: 1, delay: 120 }}` |
| `<div class="actions mt-1 flex flex-wrap items-center gap-2.5">`                                                                      | `use:arrive={{ index: 2, delay: 120 }}` |

Do not animate the poster (the morph moves it), the backdrop, the chips row, the tagline or the overview.

- [ ] **Step 5: Implement on the game page**

In `src/routes/roms/game/[id]/+page.svelte` import `arrive`, `arrivalOpen` from `#lib/arrival.js`, `prefersReducedMotion` from `#lib/motion.js` and `powerOnDelay` from `#lib/components/roms/detail/power-on.js`.

| Element                                                                               | Directive                               |
| ------------------------------------------------------------------------------------- | --------------------------------------- |
| `<h1 id="gd-title" ...>`                                                              | `use:arrive={{ index: 0, delay: 120 }}` |
| `<div class="mt-3 flex flex-wrap items-center gap-1.5">` (regions and chips row)      | `use:arrive={{ index: 1, delay: 120 }}` |
| `<div class="mt-5 flex flex-wrap items-center gap-2">` (the row holding `PlayButton`) | `use:arrive={{ index: 2, delay: 120 }}` |

Power LED: add `let powered = $state(false);` and one `$effect` that reads `powerOnDelay(arrivalOpen(), prefersReducedMotion())`; when it is `0` set `powered = true` at once, otherwise set it in a `setTimeout` and return a cleanup that clears the timer. Change `<ConsoleArt ... power />` to `power={powered}`. The LED change itself is the existing `.is-on` class on the SVG; add no new animation. The `{#if d.consoleArt?.device}` image branch has no LED and stays as is.

- [ ] **Step 6: Run tests**

Run: `npx vitest run src/lib/components/library/DetailHero.arrival.test.ts src/lib/components/roms/detail/power-on.test.ts src/lib/components/library/LibraryMovieHeader.test.ts src/lib/components/library/LibrarySeriesHeader.test.ts`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/lib/components/library/DetailHero.svelte src/lib/components/library/DetailHero.arrival.test.ts src/lib/components/roms/detail/power-on.ts src/lib/components/roms/detail/power-on.test.ts "src/routes/roms/game/[id]/+page.svelte"
git commit -m "feat(motion): three-step arrival on detail heroes, console powers on"
```

- Reduced motion: text is in place at once; the LED is on from the first frame.
- Performance: three WAAPI animations of `opacity` and `transform`, last one ends at 120 + 60 + 240 = 420ms; one timer on the game page. Hard loads get neither, so the hero title stays the first paint.

---

### Task 2.4: Add dialog

Every modal gets a calm entrance. The Add dialog also confirms success on its own button before it closes.

**Files:**

- Modify: `src/lib/components/ui/modal/ModalWrapper.svelte` (`<style>` at line 105)
- Create: `src/lib/components/library/add/success-hold.ts`
- Modify: `src/lib/components/library/AddToLibraryModal.svelte` (import line 2, `isSubmitting` at line 122, `handleSubmit` at line 488, success branches at lines 545 to 558 and 591 to 605, primary button at lines 706 to 720)
- Test: `src/lib/components/ui/modal/ModalWrapper.test.ts` (new), `src/lib/components/library/add/success-hold.test.ts` (new)

**Interfaces:**

- Consumes: `beacon` from `#lib/beacon.js`; classes `beacon`, `pop-in` from `choreography.css`; `prefersReducedMotion` from `#lib/motion.js`; message `m.common_added()` (exists in all four locales: "Added", "Hinzugefügt", "Añadido", "Добавлено").
- Produces: `ADD_SUCCESS_HOLD_MS = 350` and `holdAfterSuccess(): Promise<void>` in `success-hold.ts`. It resolves after 350ms, or on the next microtask when `prefersReducedMotion()` is true.

- [ ] **Step 1: Locate**

```bash
grep -n "<style>" src/lib/components/ui/modal/ModalWrapper.svelte
grep -n "onClose();" -B3 -A2 src/lib/components/library/AddToLibraryModal.svelte
grep -n 'class="btn btn-primary"' -A14 src/lib/components/library/AddToLibraryModal.svelte
grep -rln "AddToLibraryModal" src --include="*.test.ts"
```

Expected: three `onClose();` hits (two success branches and `handleClose`). The last grep printed nothing on 2026-11-26: there is no existing test for this modal. If one exists by now, it must call `vi.useFakeTimers()` and `await vi.advanceTimersByTimeAsync(350)` before asserting that the dialog closed.

- [ ] **Step 2: Write the failing tests**

`src/lib/components/library/add/success-hold.test.ts`:

```ts
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ADD_SUCCESS_HOLD_MS, holdAfterSuccess } from './success-hold';

let reduced = false;
beforeEach(() => {
	reduced = false;
	vi.useFakeTimers();
	window.matchMedia = vi.fn(() => ({ matches: reduced })) as unknown as typeof window.matchMedia;
});
afterEach(() => vi.useRealTimers());

describe('holdAfterSuccess', () => {
	it('holds the dialog for 350ms so the confirmation can be seen', async () => {
		expect(ADD_SUCCESS_HOLD_MS).toBe(350);
		const done = vi.fn();
		void holdAfterSuccess().then(done);
		await vi.advanceTimersByTimeAsync(349);
		expect(done).not.toHaveBeenCalled();
		await vi.advanceTimersByTimeAsync(1);
		expect(done).toHaveBeenCalledTimes(1);
	});

	it('does not hold under reduced motion', async () => {
		reduced = true;
		const done = vi.fn();
		void holdAfterSuccess().then(done);
		await vi.advanceTimersByTimeAsync(0);
		expect(done).toHaveBeenCalledTimes(1);
	});
});
```

`src/lib/components/ui/modal/ModalWrapper.test.ts`:

```ts
// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import ModalWrapper from './ModalWrapper.svelte';

const children = createRawSnippet(() => ({ render: () => '<p>Body</p>' }));

describe('ModalWrapper', () => {
	afterEach(() => cleanup());

	it('unmounts in the same update that closes it (no exit animation)', async () => {
		const { rerender } = render(ModalWrapper, {
			props: { open: true, onClose: vi.fn(), children }
		});
		expect(screen.getByRole('dialog')).toBeTruthy();
		await rerender({ open: false });
		expect(screen.queryByRole('dialog')).toBeNull();
	});

	it('has a CSS-only entrance that is off under reduced motion', () => {
		const source = readFileSync(
			resolve(process.cwd(), 'src/lib/components/ui/modal/ModalWrapper.svelte'),
			'utf8'
		);
		expect(source).toContain('@keyframes modal-pop');
		expect(source).toContain('@keyframes modal-dim');
		expect(source).toMatch(/prefers-reduced-motion:\s*no-preference/);
		expect(source).not.toMatch(/\bout:|transition:/);
	});
});
```

Run: `npx vitest run src/lib/components/library/add/success-hold.test.ts src/lib/components/ui/modal/ModalWrapper.test.ts`
Expected: FAIL (module missing; keyframes missing).

- [ ] **Step 3: Implement the modal entrance**

Add to the existing `<style>` block of `ModalWrapper.svelte` (the `.modal-box` and `.modal-backdrop` elements are in this component's own markup, so plain scoped selectors work):

```css
@media (prefers-reduced-motion: no-preference) {
	.modal-box {
		animation: modal-pop var(--duration-base) var(--ease-spring-gentle) backwards;
	}
	.modal-backdrop {
		animation: modal-dim var(--duration-base) var(--ease-enter) backwards;
	}
}
@keyframes modal-pop {
	from {
		opacity: 0;
		transform: translateY(8px) scale(0.97);
	}
}
@keyframes modal-dim {
	from {
		opacity: 0;
	}
}
```

`backwards` and not `both`: a finished animation must not leave a transform behind, because a transformed box traps `position: fixed` children (the same rule as `animate-enter` in `tokens.css`).

No exit animation, on purpose. The wrapper unmounts with `{#if open}`. An exit would need a Svelte `out:` transition, which calls `Element.animate`; the jsdom test setup (`src/test/setup.ts`) has no stub for it, and 65 components render through this wrapper and rely on the dialog being gone in the same update. Do not add `transition:`, `in:` or `out:` here.

- [ ] **Step 4: Implement `success-hold.ts`**

The two exports under Interfaces. Use `setTimeout` for the 350ms case and `Promise.resolve()` for reduced motion.

- [ ] **Step 5: Implement the confirmation in `AddToLibraryModal.svelte`**

1. Imports: add `Check` to the `@lucide/svelte` import on line 2; import `beacon` from `#lib/beacon.js`, `holdAfterSuccess` from `./add/success-hold.js`, and `* as m from '#lib/paraglide/messages.js'` if the file does not already import it.
2. State: next to `let isSubmitting = $state(false);` add `let added = $state(false);`.
3. `handleSubmit`: make the first line `if (isSubmitting) return;` and set `added = false;` where `isSubmitting = true;` is set.
4. Single-add success branch: directly before the `onClose();` that follows the two toasts (line 557), insert `added = true;` and `await holdAfterSuccess();`. The toasts stay where they are and fire first.
5. Collection success branch: directly before its `onClose();` (line 604), insert `if (addedCount > 0) { added = true; await holdAfterSuccess(); }`.
6. `isSubmitting` stays `true` during the hold (the existing `finally` resets it), so `handleClose` and Cancel remain blocked and a second submit returns early.
7. Primary button (line 706): class becomes `btn btn-primary beacon`, add `use:beacon={added}` and `style:--beacon-color="var(--color-success)"`, change `disabled` to `isLoading || (isSubmitting && !added) || filteredRootFolders.length === 0`, and add a first branch to its content:

```svelte
{#if added}
	<Check class="pop-in mr-2 h-4 w-4" aria-hidden="true" />
	{m.common_added()}
{:else if isSubmitting}
```

Leave the other hard-coded English labels in this file alone; translating the modal is a separate job.

- [ ] **Step 6: Run tests and check by hand**

Run: `npx vitest run src/lib/components/library/add/success-hold.test.ts src/lib/components/ui/modal/ModalWrapper.test.ts src/lib/components/library`
Expected: PASS.

By hand: Discover, pick a title, Add. The dialog rises 8px and settles; after "Add + Search" the button shows a check and "Added" with one green sweep, the toast appears, and the dialog closes about a third of a second later. With "Reduce motion" on in the OS: the dialog appears and closes with no movement and no hold.

- [ ] **Step 7: Commit**

```bash
git add src/lib/components/ui/modal/ModalWrapper.svelte src/lib/components/ui/modal/ModalWrapper.test.ts src/lib/components/library/add/success-hold.ts src/lib/components/library/add/success-hold.test.ts src/lib/components/library/AddToLibraryModal.svelte
git commit -m "feat(motion): modal entrance and Add dialog success confirmation"
```

- Reduced motion: no entrance, no sweep, no pop, no 350ms hold. The button still reads "Added" for the instant before the dialog closes.
- Performance: one `opacity` and `transform` animation on the box and one `opacity` animation on the backdrop, 240ms, compositor only. The hold adds 350ms to a successful add and nothing to a failed one.

---

### Task 2.5: Download progress

Native `<progress>` cannot move with `transform`. Replace it with `ProgressBar` on the download and import surfaces so the fill glides between live updates and completion is marked once.

**Files:**

- Modify: `src/lib/components/activity/ActivityRow.svelte` (progress cell, lines 228 to 241)
- Modify: `src/lib/components/engines/EngineDownloadRow.svelte` (lines 131 to 138 and 152 to 156)
- Modify: `src/lib/components/activity/LibraryImportJobsCard.svelte` (lines 232 to 233)
- Modify: `messages/en.json`, `messages/de.json`, `messages/es.json`, `messages/ru.json`
- Test: `src/lib/components/activity/ActivityTable.test.ts`, `src/lib/components/activity/progress-bars.test.ts` (new)
- Do not touch: `src/lib/components/activity/GrabBrakesCard.svelte`. Its `<progress>` is a daily budget meter with a warning colour, not download progress.

**Interfaces:**

- Consumes: `ProgressBar` from `#lib/components/ui/index.js` with props `value`, `state`, `label`, `size`, `class`.
- Produces: three message keys.

| Key                                    | en                              | de                                 | es                                | ru                           |
| -------------------------------------- | ------------------------------- | ---------------------------------- | --------------------------------- | ---------------------------- |
| `activity_progressLabel`               | `Download progress for {title}` | `Download-Fortschritt für {title}` | `Progreso de descarga de {title}` | `Прогресс загрузки: {title}` |
| `engines_progressLabel`                | `Download progress for {name}`  | `Download-Fortschritt für {name}`  | `Progreso de descarga de {name}`  | `Прогресс загрузки: {name}`  |
| `activity_importJobsCardProgressLabel` | `Import progress`               | `Import-Fortschritt`               | `Progreso de importación`         | `Прогресс импорта`           |

State mapping (statuses are from `src/lib/types/activity.ts` line 13 and `src/lib/types/engines.ts` line 6):

| Surface                       | `state` expression                                                                                                                        |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| ActivityRow                   | `activity.status === 'paused' ? 'paused' : activity.status === 'failed' ? 'error' : activity.downloadProgress >= 100 ? 'done' : 'active'` |
| EngineDownloadRow (both bars) | `item.status === 'error' ? 'error' : item.status === 'paused' ? 'paused' : item.status === 'completed' ? 'done' : 'active'`               |
| LibraryImportJobsCard         | `progressPct >= 1 ? (batch.failed > 0 ? 'error' : 'done') : 'active'`                                                                     |

- [ ] **Step 1: Locate**

```bash
grep -n "<progress" -A5 src/lib/components/activity/ActivityRow.svelte src/lib/components/engines/EngineDownloadRow.svelte src/lib/components/activity/LibraryImportJobsCard.svelte
grep -n "<progress" src/lib/components/activity/GrabBrakesCard.svelte
```

Expected: one hit in ActivityRow, two in EngineDownloadRow, one in LibraryImportJobsCard, one in GrabBrakesCard (leave that one).

- [ ] **Step 2: Write the failing tests**

Append to `src/lib/components/activity/ActivityTable.test.ts`:

```ts
describe('ActivityTable download progress', () => {
	afterEach(() => cleanup());

	it('shows a ProgressBar (not a native progress element) with the live value', () => {
		const { container } = render(ActivityTable, {
			props: { tab: 'active', activities: [{ ...activity, downloadProgress: 42 }] }
		});
		const bar = container.querySelector('[role="progressbar"]') as HTMLElement;
		expect(bar).toBeTruthy();
		expect(bar.tagName).not.toBe('PROGRESS');
		expect(bar.getAttribute('aria-valuenow')).toBe('42');
		expect(bar.getAttribute('aria-label')).toBe('Download progress for The Matrix');
		expect(container.textContent).toContain('42%');
	});
});
```

`src/lib/components/activity/progress-bars.test.ts`:

```ts
// @vitest-environment node
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(resolve(process.cwd(), path), 'utf8');

describe('download and import progress', () => {
	it.each([
		'src/lib/components/activity/ActivityRow.svelte',
		'src/lib/components/engines/EngineDownloadRow.svelte',
		'src/lib/components/activity/LibraryImportJobsCard.svelte'
	])('%s uses ProgressBar, not a native progress element', (path) => {
		const source = read(path);
		expect(source).not.toMatch(/<progress\b/);
		expect(source).toContain('<ProgressBar');
	});
});
```

Run: `npx vitest run src/lib/components/activity/ActivityTable.test.ts src/lib/components/activity/progress-bars.test.ts`
Expected: FAIL.

- [ ] **Step 3: Add the three message keys to all four locale files**

Then: `ONLY=i18n scripts/verify.sh`. Expected: PASS.

- [ ] **Step 4: Replace the bars**

In each file import `{ ProgressBar }` from `#lib/components/ui/index.js` (or add it to an existing import from that module).

| Old element                                                                                                               | New element                                                                                                                                                    |
| ------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ActivityRow: `<progress class="progress w-16 progress-primary" value={activity.downloadProgress} max="100">`              | `<ProgressBar class="w-16" size="sm" value={activity.downloadProgress} state={...} label={m.activity_progressLabel({ title: activity.mediaTitle })} />`        |
| EngineDownloadRow desktop: `<progress class="progress w-full ...">` inside `<span class="hidden w-28 shrink-0 sm:block">` | `<ProgressBar class="w-full" size="sm" value={percent} state={...} label={m.engines_progressLabel({ name: item.name })} />`                                    |
| EngineDownloadRow phone: `<progress class="progress mx-3 mb-2 block w-[calc(100%-1.5rem)] progress-primary sm:hidden">`   | `<ProgressBar class="mx-3 mb-2 w-[calc(100%-1.5rem)] sm:hidden" size="sm" value={percent} state={...} label={m.engines_progressLabel({ name: item.name })} />` |
| LibraryImportJobsCard: `<progress class="progress w-full progress-primary" value={progressPct * 100} max={100}>`          | `<ProgressBar class="w-full" size="md" value={progressPct * 100} state={...} label={m.activity_importJobsCardProgressLabel()} />`                              |

In `EngineDownloadRow` compute the state once as `const barState = $derived(...)` and use it for both bars. Keep the percent text next to each bar exactly where it is and make sure its `<span>` has `tabular-nums` (ActivityRow already has it; add the class to `<span class="block text-right text-xs text-base-content/60">` in EngineDownloadRow). Do not add any shimmer, stripe or pulse to active bars: nothing loops.

- [ ] **Step 5: Run tests**

Run: `npx vitest run src/lib/components/activity src/lib/components/ui`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/lib/components/activity src/lib/components/engines/EngineDownloadRow.svelte messages
git commit -m "feat(motion): transform-driven progress bars for downloads and imports"
```

- Reduced motion: the fill jumps to each new value; completion changes colour with no sweep.
- Performance: the fill is one `transform: scaleX()` per row, updated when a server event arrives, compositor only, no layout. Rows that are already complete when they mount do not sweep. Nothing animates while a table scrolls.

---

### Task 2.6: Setup step success

When a setup step passes its self-test, its circle fills green, the check pops, one ring pings out, one sweep crosses the step, and the rail under the steps fills to that point.

**Files:**

- Modify: `src/lib/components/setup/SetupStepper.svelte`
- Test: `src/lib/components/setup/SetupStepper.test.ts` (new)
- Do not touch: `src/routes/setup/wizard/+page.svelte`. Its `heading?.focus()` calls (lines 45 and 52), `data-testid="setup-step-heading"` and `data-testid="setup-step-state"` stay as they are.

**Interfaces:**

- Consumes: `beacon` from `#lib/beacon.js`; classes `beacon`, `pop-in`, `ping` from `choreography.css`; `SetupStepStatus`, `SetupStepId` from `#lib/types/setup-wizard.js` (states are `'done' | 'skipped' | 'todo' | 'failed'`).
- Produces: nothing other components consume. Existing `data-testid="setup-step-{id}"`, `data-state`, `aria-current="step"` and the `onselect` callback are unchanged. New `data-testid="setup-rail"` on the rail and `data-filled` on each segment.

- [ ] **Step 1: Locate**

```bash
grep -n 'data-testid="setup-step-' -B8 -A22 src/lib/components/setup/SetupStepper.svelte
grep -n "</ol>" src/lib/components/setup/SetupStepper.svelte
```

- [ ] **Step 2: Write the failing test**

`src/lib/components/setup/SetupStepper.test.ts`:

```ts
// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render } from '@testing-library/svelte';
import SetupStepper from './SetupStepper.svelte';
import type { SetupStepStatus } from '#lib/types/setup-wizard.js';

const steps = (storage: SetupStepStatus['state']): SetupStepStatus[] => [
	{ id: 'storage', state: storage, problems: [] },
	{ id: 'media', state: 'todo', problems: [] },
	{ id: 'downloads', state: 'todo', problems: [] },
	{ id: 'quality', state: 'todo', problems: [] }
];
const step = (c: HTMLElement) =>
	c.querySelector('[data-testid="setup-step-storage"]') as HTMLElement;

describe('SetupStepper success', () => {
	afterEach(() => cleanup());

	it('keeps test ids, state and current step', () => {
		const { container } = render(SetupStepper, {
			props: { steps: steps('todo'), current: 'storage', onselect: vi.fn() }
		});
		expect(step(container).getAttribute('data-state')).toBe('todo');
		expect(step(container).getAttribute('aria-current')).toBe('step');
		expect(step(container).classList.contains('beacon')).toBe(true);
	});

	it('does not celebrate a step that was already done when the page loaded', () => {
		const { container } = render(SetupStepper, {
			props: { steps: steps('done'), current: 'media', onselect: vi.fn() }
		});
		expect(step(container).querySelector('.ping')).toBeNull();
		expect(step(container).querySelector('.pop-in')).toBeNull();
	});

	it('celebrates once when a step turns done', async () => {
		const { container, rerender } = render(SetupStepper, {
			props: { steps: steps('todo'), current: 'storage', onselect: vi.fn() }
		});
		await rerender({ steps: steps('done') });
		expect(step(container).getAttribute('data-state')).toBe('done');
		expect(step(container).querySelector('.ping')).toBeTruthy();
		expect(step(container).querySelector('.pop-in')).toBeTruthy();
	});

	it('fills one rail segment per finished step', async () => {
		const { container, rerender } = render(SetupStepper, {
			props: { steps: steps('todo'), current: 'storage', onselect: vi.fn() }
		});
		const rail = container.querySelector('[data-testid="setup-rail"]') as HTMLElement;
		expect(rail.getAttribute('aria-hidden')).toBe('true');
		expect(rail.querySelectorAll('[data-filled]')).toHaveLength(0);
		await rerender({ steps: steps('done') });
		expect(rail.children).toHaveLength(4);
		expect(rail.querySelectorAll('[data-filled]')).toHaveLength(1);
	});
});
```

Run: `npx vitest run src/lib/components/setup/SetupStepper.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement in `SetupStepper.svelte`**

1. Imports: `beacon` from `#lib/beacon.js`, `SvelteSet` from `svelte/reactivity`.
2. Track which steps turned done after mount, so a step that is already green on load never animates:

```ts
const celebrating = new SvelteSet<SetupStepId>();
const seen = new Map<SetupStepId, SetupStepStatus['state']>(); // plain Map: not reactive on purpose
$effect(() => {
	for (const step of steps) {
		const before = seen.get(step.id);
		if (before !== undefined && before !== 'done' && step.state === 'done')
			celebrating.add(step.id);
		if (step.state !== 'done') celebrating.delete(step.id);
		seen.set(step.id, step.state);
	}
});
```

If the lint rule for non-reactive `Map` fires, add the same `// eslint-disable-next-line` comment other files in this repo use for deliberate plain collections. 3. Step button: add `beacon` to its class list, add `use:beacon={step.state === 'done'}` and `style:--beacon-color="var(--color-success)"`. Keep every existing class and attribute. 4. Circle (`<span class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full ...">`): add `relative` and, when `celebrating.has(step.id)`, the class `ping`. 5. Check icon: `<CircleCheck class="h-5 w-5 {celebrating.has(step.id) ? 'pop-in' : ''}" />`. 6. Rail: directly after `</ol>`, still inside `<nav>`:

```svelte
<div class="mt-2 grid grid-cols-4 gap-1 sm:gap-2" aria-hidden="true" data-testid="setup-rail">
	{#each steps as step (step.id)}
		<span class="h-0.5 overflow-hidden rounded-full bg-fill-2">
			<span
				class="rail-fill block h-full bg-success"
				data-filled={step.state === 'done' || undefined}
			></span>
		</span>
	{/each}
</div>
```

```css
.rail-fill {
	transform: scaleX(0);
	transform-origin: left;
	transition: transform var(--duration-slow) var(--ease-standard);
}
.rail-fill[data-filled] {
	transform: scaleX(1);
}
```

Only `done` fills a segment. `skipped` and `failed` leave it empty (their state is already shown by the icon and the label).

- [ ] **Step 4: Run tests**

Run: `npx vitest run src/lib/components/setup/SetupStepper.test.ts`
Expected: PASS.

By hand: open `/setup/wizard`, finish the Storage step. Check that keyboard focus still lands on the step heading after the step changes, at 390px width that the four columns and the rail fit with no horizontal scroll, and that German labels still truncate rather than wrap.

- [ ] **Step 5: Commit**

```bash
git add src/lib/components/setup/SetupStepper.svelte src/lib/components/setup/SetupStepper.test.ts
git commit -m "feat(motion): setup steps confirm success with a check, ping and rail"
```

- Reduced motion: the circle turns green, the check appears and the rail segment is full, all at once. No pop, ping, sweep or slide (`base.css` collapses the transition; Phase 0 classes are inert).
- Performance: one-shot `transform` and `opacity` animations on at most one step at a time; the rail is four 2px bars moved with `scaleX`. No layout change: the rail has a fixed 2px height from first render.

---

### Task 2.7: Trailer modal

Trailers play in place. The lights go down, the frame settles in, and the video only starts loading once the motion is over.

**Files:**

- Create: `src/lib/components/library/TrailerModal.svelte` (only if Step 1 finds no existing player)
- Modify: `src/lib/components/library/LibraryMovieHeader.svelte` (`openTrailer` at line 182)
- Modify: `src/lib/components/library/LibrarySeriesHeader.svelte` (`openTrailer` at line 189)
- Modify: `messages/en.json`, `messages/de.json`, `messages/es.json`, `messages/ru.json` (next to `hero_trailer`, line 1026)
- Test: `src/lib/components/library/TrailerModal.test.ts` (new)
- Do not touch: `src/lib/components/tmdb/MediaHero.svelte` (Discover has its own trailer picker with a YouTube search fallback; moving it to the modal is a follow-up).

**Interfaces:**

- Consumes: `Sheet` from `#lib/components/ui/Sheet.svelte`; `durations`, `prefersReducedMotion` from `#lib/motion.js`.
- Produces: `TrailerModal` props `open: boolean`, `onClose: () => void`, `videoKey: string`, `title: string`.

| Key                       | en                 | de                   | es                 | ru                   |
| ------------------------- | ------------------ | -------------------- | ------------------ | -------------------- |
| `hero_trailerTitle`       | `Trailer: {title}` | `Trailer: {title}`   | `Tráiler: {title}` | `Трейлер: {title}`   |
| `hero_trailerOpenYoutube` | `Open on YouTube`  | `Auf YouTube öffnen` | `Abrir en YouTube` | `Открыть на YouTube` |

What `Sheet` gives you (read from `src/lib/components/ui/Sheet.svelte`): a native `<dialog>` opened with `showModal()` (focus trap, Esc, backdrop click, focus returns to the opener), props `open`, `onClose`, `title`, `side`, `size` (`sm` 22rem, `md` 32rem, `lg` 48rem, `full`), `bodyClass`, `class` (applied to the `<dialog>`), and a `footer` snippet. With `side="center"` the panel is centred from 640px up and pops with its own `sheet-pop` animation; below 640px it becomes a bottom sheet that rises with `sheet-up`. Keep that phone behaviour (do not pass `keepSideOnMobile`): a full-width bottom sheet gives the widest video on a phone. Sheet's own backdrop is `rgb(var(--shadow-rgb) / 0.32)` fading over `--duration-base`.

Motion contract (this is the part to apply to an existing player if Step 1 finds one):

1. Backdrop dims to `rgb(0 0 0 / 0.88)` over `--duration-slow` (360ms).
2. The 16:9 frame scales from `0.94` to `1` and fades in over `--duration-slow` with `--ease-spring-gentle`, fill `backwards`.
3. The `<iframe>` is not in the DOM during the open animation. It mounts `durations.slow` (360ms) after `open` becomes true, or at once under reduced motion. Until then the frame shows a black box with a `loading loading-spinner`.
4. On close the `<iframe>` is removed in the same update, which stops playback and sound.
5. A plain link "Open on YouTube" is always available.

- [ ] **Step 1: Locate, and check whether engineering has already built this**

```bash
grep -rniE "TrailerModal|TrailerPlayer|youtube-nocookie|youtube\.com/embed" src/lib/components src/routes --include="*.svelte" -l
grep -n "window.open" -B3 src/lib/components/library/LibraryMovieHeader.svelte src/lib/components/library/LibrarySeriesHeader.svelte
grep -n "frame-src" src/lib/server/security/headers.ts vite.config.ts
```

On 2026-11-26 the first grep found nothing in `src/lib/components/library`, and both headers still call `window.open('https://www.youtube.com/watch?v=' + trailer.key, '_blank', 'noopener')`. The third grep must show `https://www.youtube-nocookie.com` in `frame-src` in both files; if it does not, stop and report.

If the first grep now finds a trailer modal or inline player in the library components: do not create `TrailerModal.svelte`. Apply points 1 to 4 of the motion contract to that component, add a test for point 3 and point 4 in the style of Step 2, and skip to Step 6.

- [ ] **Step 2: Write the failing test**

`src/lib/components/library/TrailerModal.test.ts`:

```ts
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import TrailerModal from './TrailerModal.svelte';

let reduced = false;
beforeEach(() => {
	reduced = false;
	vi.useFakeTimers();
	window.matchMedia = vi.fn(() => ({ matches: reduced })) as unknown as typeof window.matchMedia;
	HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
		this.open = true;
	};
	HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
		this.open = false;
	};
});
afterEach(() => {
	cleanup();
	vi.useRealTimers();
});

const props = { open: true, onClose: vi.fn(), videoKey: 'abc123', title: 'The Matrix' };
const frame = () => document.querySelector('iframe');

describe('TrailerModal', () => {
	it('mounts the player only after the open animation', async () => {
		render(TrailerModal, { props });
		expect(frame()).toBeNull();
		await vi.advanceTimersByTimeAsync(359);
		expect(frame()).toBeNull();
		await vi.advanceTimersByTimeAsync(1);
		expect(frame()?.getAttribute('src')).toBe(
			'https://www.youtube-nocookie.com/embed/abc123?autoplay=1&rel=0'
		);
		expect(frame()?.getAttribute('title')).toBe('Trailer: The Matrix');
	});

	it('mounts the player at once under reduced motion', async () => {
		reduced = true;
		render(TrailerModal, { props });
		await vi.advanceTimersByTimeAsync(0);
		expect(frame()).toBeTruthy();
	});

	it('removes the player on close so playback stops', async () => {
		const { rerender } = render(TrailerModal, { props });
		await vi.advanceTimersByTimeAsync(360);
		expect(frame()).toBeTruthy();
		await rerender({ open: false });
		expect(frame()).toBeNull();
	});

	it('always offers the YouTube link', () => {
		render(TrailerModal, { props });
		const link = screen.getByText('Open on YouTube').closest('a') as HTMLAnchorElement;
		expect(link.getAttribute('href')).toBe('https://www.youtube.com/watch?v=abc123');
		expect(link.getAttribute('target')).toBe('_blank');
		expect(link.getAttribute('rel')).toContain('noopener');
	});
});
```

Run: `npx vitest run src/lib/components/library/TrailerModal.test.ts`
Expected: FAIL (component missing).

- [ ] **Step 3: Add the two message keys to all four locale files**

Then: `ONLY=i18n scripts/verify.sh`. Expected: PASS.

- [ ] **Step 4: Create `TrailerModal.svelte`**

Structure (write the component from this; do not add features):

- Root: `<Sheet {open} {onClose} title={m.hero_trailerTitle({ title })} side="center" size="lg" bodyClass="px-3 pb-3 sm:px-5 sm:pb-5" class="trailer-sheet">`.
- Body: `<div class="trailer-frame">`. Inside it, `{#if showPlayer}` the iframe, `{:else}` a centred `<span class="loading loading-spinner" aria-hidden="true"></span>`.
- Iframe attributes: `src="https://www.youtube-nocookie.com/embed/{encodeURIComponent(videoKey)}?autoplay=1&rel=0"`, `title={m.hero_trailerTitle({ title })}`, `allow="autoplay; encrypted-media; picture-in-picture; fullscreen"`, `allowfullscreen`, `referrerpolicy="strict-origin-when-cross-origin"`, class `absolute inset-0 h-full w-full border-0`.
- Footer snippet: `<a class="text-callout font-semibold text-tint hover:underline" href="https://www.youtube.com/watch?v={encodeURIComponent(videoKey)}" target="_blank" rel="noopener noreferrer">{m.hero_trailerOpenYoutube()}</a>`.
- State: `let showPlayer = $state(false);` and one `$effect`: when `open` is false set `showPlayer = false`; when `open` is true and `prefersReducedMotion()` set it `true`; otherwise `setTimeout(() => (showPlayer = true), durations.slow)` and return a cleanup that clears the timer.

Styles, exact values:

```css
.trailer-frame {
	position: relative;
	display: grid;
	place-items: center;
	width: 100%;
	aspect-ratio: 16 / 9;
	overflow: hidden;
	border-radius: var(--radius-lg);
	background: rgb(0 0 0);
	color: rgb(255 255 255 / 0.7);
}
:global(dialog.trailer-sheet.sheet::backdrop) {
	background: rgb(0 0 0 / 0.88);
}
@media (prefers-reduced-motion: no-preference) {
	.trailer-frame {
		animation: trailer-pop var(--duration-slow) var(--ease-spring-gentle) backwards;
	}
	:global(dialog.trailer-sheet.sheet::backdrop) {
		animation-duration: var(--duration-slow);
	}
}
@keyframes trailer-pop {
	from {
		opacity: 0;
		transform: scale(0.94);
	}
}
```

The `dialog.trailer-sheet.sheet::backdrop` selector is deliberate: it out-ranks Sheet's own scoped `.sheet::backdrop` rule without `!important`. The raw black is allowed here because the frame is a video letterbox (the same exception as artwork scrims in `TOKENS.md`, colour rule 5).

- [ ] **Step 5: Wire the two headers**

In `LibraryMovieHeader.svelte` and `LibrarySeriesHeader.svelte`:

1. Import `TrailerModal` from `./TrailerModal.svelte`.
2. Add `let trailerOpen = $state(false);`.
3. Replace the body of `openTrailer()` with `if (trailer) trailerOpen = true;`. Both buttons that call `openTrailer` (the primary button and the round icon button) keep working unchanged.
4. After the closing `</DetailHero>` tag add:

```svelte
{#if trailer}
	<TrailerModal
		open={trailerOpen}
		onClose={() => (trailerOpen = false)}
		videoKey={trailer.key}
		{title}
	/>
{/if}
```

`title` is the display title variable each header already passes to `DetailHero`.

- [ ] **Step 6: Run tests and check by hand**

Run: `npx vitest run src/lib/components/library/TrailerModal.test.ts src/lib/components/library/LibraryMovieHeader.test.ts src/lib/components/library/LibrarySeriesHeader.test.ts`
Expected: PASS.

By hand, in Chrome and Safari, at 1280px and 390px: open a movie with a trailer, press Trailer. The page dims almost to black, the frame settles, the spinner shows for a moment, then the video plays with sound. Esc, the close button and a click on the backdrop all close it and the sound stops at once. Focus returns to the Trailer button. If YouTube shows "Video unavailable" or error 153 for every video, the embed is being refused for this origin: keep the modal, report it, and do not change the CSP or referrer headers in this task.

- [ ] **Step 7: Commit**

```bash
git add src/lib/components/library/TrailerModal.svelte src/lib/components/library/TrailerModal.test.ts src/lib/components/library/LibraryMovieHeader.svelte src/lib/components/library/LibrarySeriesHeader.svelte messages
git commit -m "feat(library): play trailers in a dimmed modal instead of a new tab"
```

- Reduced motion: no frame scale; the player mounts at once; the backdrop keeps Sheet's short fade.
- Performance: `opacity` and `transform` only, on one element. The iframe (the expensive part) loads after the animation, never during it, and is gone as soon as the modal closes, so an idle detail page carries no YouTube frame.

---

## Phase 3: the platform identity

This phase is independent of phases 0 to 2: it only changes colour values, the logo tint and one font, so it can ship before them, after them or not at all. It deliberately replaces two rules in `design-assets/TOKENS.md`: the blue accent (section 1) and "System UI font stack only; no webfonts" (section 2). Whether to ship it is the owner's call, so keep its three tasks in three separate commits that can each be reverted alone.

The idea: ink and chart-paper neutrals with one teal "platform light" accent. It matches the ship in the logo and looks unlike Plex (amber), Jellyfin (purple), Sonarr (blue) and Radarr (gold). Every token keeps its name, so no component changes are needed for the palette.

All line numbers below are from `dev` at commit `b1d4edf2` (2026-11-26). `dev` moves daily, so each task starts with a Locate step. If a Locate command prints different lines, trust the command, not the numbers in this file.

Gate for every task in this phase: `ONLY="lint check test" scripts/verify.sh` must pass before the commit. Run `npx prettier --write` on every file you touched outside `static/` first (`static/` is in `.prettierignore`).

---

### Task 3.1: the platform palette

**Files:**

- Create: `src/lib/styles/contrast.test.ts`
- Modify: `src/lib/styles/themes.css:22-189` (both daisyUI theme blocks, the semantic token blocks, the high-contrast blocks)
- Modify: `src/app.html:11-12`
- Modify: `static/offline.html:7-8`, `:13-16`, `:21-24`
- Modify: `src/lib/theme.svelte.ts:68`
- Modify: `static/theme-init.js:64`
- Modify: `static/manifest.webmanifest:9-10`
- Modify: `design-assets/TOKENS.md:41-52`, `:62-77`, `:85-93`, `:107` and the "Color rules" list after line 109
- Do not touch: `src/lib/styles/surfaces.css` (`--art-wash-strength` stays at 4% and 8%), `src/lib/server/playback/newsletter.ts`, `src/lib/components/roms/library/console-art/others.ts`, `src/routes/roms/play/[gameId]/+page.svelte`

**Interfaces:**

- Consumes: nothing from other tasks.
- Produces: new values for the existing custom properties only. No token is added, renamed or removed. `--color-primary` is `#0a6b76` (light) and `#0c7a85` (dark); `--tint` is `#0a6570` (light) and `#56d0d4` (dark); `--color-base-100` is `#fcfbf8` (light) and `#0c1116` (dark). The invariant "white text on `primary` fills in both themes" stays true. Component overrides written as `:global([data-theme='arr-dark']) ...` need no change, because they read the tokens.

- [ ] **Step 1: Locate the anchors**

```bash
grep -n "name: 'arr-light'\|name: 'arr-dark'\|^:root,\|:root:not(\[data-theme\]) {\|^\[data-theme='arr-dark'\] {\|prefers-contrast\|^@theme inline" src/lib/styles/themes.css
grep -rIn -i "0a66d6\|1f6fe5\|4c9bff\|0a4fae\|0b0b0d" src static | grep -v "src/lib/styles/themes.css"
grep -n "theme-color" src/app.html static/offline.html
grep -n "THEME_COLORS" src/lib/theme.svelte.ts
grep -n "background_color\|theme_color" static/manifest.webmanifest
```

Expected for the first command: `name: 'arr-light'` near line 23, `name: 'arr-dark'` near 58, `:root,` near 97, `:root:not([data-theme]) {` near 123 and 174, `[data-theme='arr-dark'] {` near 143, three `prefers-contrast` lines near 163, 173 and 182, `@theme inline` near 191.

Expected for the second command (14 hits). Decide each one like this:

| Hit                                                         | Decision                                                                                                                                   |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `src/app.html:12`                                           | Replace (step 6)                                                                                                                           |
| `src/lib/theme.svelte.ts:68`                                | Replace (step 6)                                                                                                                           |
| `static/theme-init.js:64`                                   | Replace (step 6)                                                                                                                           |
| `static/offline.html:8`, `:16`, `:21`                       | Replace (step 6)                                                                                                                           |
| `static/logo.svg:5-6`, `static/icons/maskable.svg:6-7`      | Leave here. Task 3.2 changes them.                                                                                                         |
| `src/lib/server/playback/newsletter.ts:137-138`             | Leave. It is the inlined stylesheet of the e-mail newsletter, which has its own palette for mail clients and is not part of the app theme. |
| `src/lib/components/roms/library/console-art/others.ts:775` | Leave. It is the ink colour of a console drawing, not a theme colour.                                                                      |

If the command prints a hit that is not in this table, replace it only when it is clearly the app accent or the app background; otherwise leave it and mention it in the commit body.

- [ ] **Step 2: Write the failing test**

Create `src/lib/styles/contrast.test.ts` (node project, same file-reading approach as `src/lib/styles/themes.test.ts`):

```ts
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(resolve(process.cwd(), path), 'utf8');
const css = read('src/lib/styles/themes.css');

/** Custom property declarations between `anchor` and the next closing brace. */
function declarationsAfter(anchor: string): Map<string, string> {
	const start = css.indexOf(anchor);
	if (start < 0) throw new Error(`anchor not found in themes.css: ${anchor}`);
	const body = css.slice(start, css.indexOf('}', start));
	const out = new Map<string, string>();
	for (const m of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) out.set(m[1], m[2].trim());
	return out;
}

function get(map: Map<string, string>, key: string): string {
	const value = map.get(key);
	if (!value) throw new Error(`missing ${key}`);
	return value;
}

/** WCAG 2.x relative luminance of a 6-digit hex colour. */
function luminance(hex: string): number {
	const match = /^#([0-9a-f]{6})$/i.exec(hex);
	if (!match) throw new Error(`not a 6-digit hex colour: ${hex}`);
	const n = parseInt(match[1], 16);
	const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((channel) => {
		const s = channel / 255;
		return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2.x contrast ratio between two hex colours. */
function contrast(a: string, b: string): number {
	const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
	return (hi + 0.05) / (lo + 0.05);
}

const ANCHORS = {
	light: { daisy: "name: 'arr-light';", semantic: ":root,\n[data-theme='arr-light'] {" },
	dark: { daisy: "name: 'arr-dark';", semantic: "\n[data-theme='arr-dark'] {" }
} as const;

const MOTION_PRIMARY = { light: '#0a6b76', dark: '#0c7a85' } as const;

describe.each(['light', 'dark'] as const)('%s theme contrast', (name) => {
	const daisy = () => declarationsAfter(ANCHORS[name].daisy);
	const semantic = () => declarationsAfter(ANCHORS[name].semantic);

	it.each(['--label', '--label-2', '--label-3', '--tint'])(
		'%s reads at 4.5:1 or better on base-100 and base-200',
		(token) => {
			const text = get(semantic(), token);
			for (const base of ['--color-base-100', '--color-base-200']) {
				expect(contrast(text, get(daisy(), base)), `${token} on ${base}`).toBeGreaterThanOrEqual(
					4.5
				);
			}
		}
	);

	it('keeps white text readable on primary fills', () => {
		expect(contrast('#ffffff', get(daisy(), '--color-primary'))).toBeGreaterThanOrEqual(4.5);
	});

	it('uses the platform primary', () => {
		expect(get(daisy(), '--color-primary')).toBe(MOTION_PRIMARY[name]);
	});
});

describe('browser chrome colours mirror base-100', () => {
	const light = () => get(declarationsAfter(ANCHORS.light.daisy), '--color-base-100');
	const dark = () => get(declarationsAfter(ANCHORS.dark.daisy), '--color-base-100');

	it.each(['src/app.html', 'static/offline.html'])('%s theme-color metas', (file) => {
		const html = read(file);
		expect(html).toContain(
			`<meta name="theme-color" content="${light()}" media="(prefers-color-scheme: light)" />`
		);
		expect(html).toContain(
			`<meta name="theme-color" content="${dark()}" media="(prefers-color-scheme: dark)" />`
		);
	});

	it('theme store, pre-paint script and manifest', () => {
		expect(read('src/lib/theme.svelte.ts')).toContain(`{ light: '${light()}', dark: '${dark()}' }`);
		expect(read('static/theme-init.js')).toContain(`dark ? '${dark()}' : '${light()}'`);
		const manifest = JSON.parse(read('static/manifest.webmanifest')) as {
			background_color: string;
			theme_color: string;
		};
		expect(manifest.background_color).toBe(light());
		expect(manifest.theme_color).toBe(light());
	});
});
```

- [ ] **Step 3: Run it and confirm it fails for the right reason**

Run: `npx vitest run src/lib/styles/contrast.test.ts`

Expected: exactly 2 failures, both named `uses the platform primary` (`expected '#0a66d6' to be '#0a6b76'` and `expected '#1f6fe5' to be '#0c7a85'`). Every other test in the file passes, because the old palette also meets 4.5:1 and the old mirrors agree with the old base-100. If any contrast or mirror test fails here, stop: the anchors moved, so fix the `ANCHORS` strings to match the selectors printed in step 1.

- [ ] **Step 4: Replace the colour blocks in `src/lib/styles/themes.css`**

Leave the header comment and the `@plugin 'daisyui' { themes: false; logs: false; }` block above, and the `@theme inline { ... }` block below, exactly as they are. Replace everything between them (from the first `@plugin 'daisyui/theme' {` through the closing brace of the last `@media (prefers-contrast: more)` block) with exactly this:

```css
@plugin 'daisyui/theme' {
	name: 'arr-light';
	default: true;
	prefersdark: false;
	color-scheme: light;
	--color-base-100: #fcfbf8;
	--color-base-200: #f4f2ec;
	--color-base-300: #e8e5dc;
	--color-base-content: #17212b;
	--color-primary: #0a6b76;
	--color-primary-content: #ffffff;
	--color-secondary: #e8e5dc;
	--color-secondary-content: #17212b;
	--color-accent: #0a6b76;
	--color-accent-content: #ffffff;
	--color-neutral: #17212b;
	--color-neutral-content: #f4f2ec;
	--color-info: #1663c7;
	--color-info-content: #ffffff;
	--color-success: #17753a;
	--color-success-content: #ffffff;
	--color-warning: #9a4d00;
	--color-warning-content: #ffffff;
	--color-error: #c8102e;
	--color-error-content: #ffffff;
	--radius-selector: 0.375rem;
	--radius-field: 0.5rem;
	--radius-box: 0.75rem;
	--size-selector: 0.25rem;
	--size-field: 0.25rem;
	--border: 1px;
	--depth: 0;
	--noise: 0;
}

@plugin 'daisyui/theme' {
	name: 'arr-dark';
	default: false;
	prefersdark: true;
	color-scheme: dark;
	--color-base-100: #0c1116;
	--color-base-200: #131a21;
	--color-base-300: #1c262f;
	--color-base-content: #eef2f4;
	--color-primary: #0c7a85;
	--color-primary-content: #ffffff;
	--color-secondary: #25313b;
	--color-secondary-content: #eef2f4;
	--color-accent: #0c7a85;
	--color-accent-content: #ffffff;
	--color-neutral: #dfe6e9;
	--color-neutral-content: #17212b;
	--color-info: #5aa9ff;
	--color-info-content: #000000;
	--color-success: #30d158;
	--color-success-content: #000000;
	--color-warning: #ffb340;
	--color-warning-content: #000000;
	--color-error: #ff5a52;
	--color-error-content: #000000;
	--radius-selector: 0.375rem;
	--radius-field: 0.5rem;
	--radius-box: 0.75rem;
	--size-selector: 0.25rem;
	--size-field: 0.25rem;
	--border: 1px;
	--depth: 0;
	--noise: 0;
}

/*
 * Semantic tokens. Automatic mode = no data-theme attribute.
 * An unknown data-theme value (stale client) also falls back to light here,
 * matching daisyUI's :where(:root) default, so nothing renders unstyled.
 */
:root,
[data-theme='arr-light'] {
	--label: #17212b;
	--label-2: #48535d;
	--label-3: #59646d;
	--label-4: #a7acae;
	--tint: #0a6570;
	--separator: rgb(40 52 62 / 0.14);
	--separator-strong: rgb(40 52 62 / 0.29);
	--fill-1: rgb(96 108 116 / 0.16);
	--fill-2: rgb(96 108 116 / 0.12);
	--fill-3: rgb(96 108 116 / 0.08);
	--material-chrome: rgb(244 242 236 / 0.72);
	--material-thick: rgb(252 251 248 / 0.84);
	--material-fallback: #f4f2ec;
	--artwork-hairline: rgb(0 0 0 / 0.1);
	--artwork-placeholder: #e8e5dc;
	--shadow-rgb: 16 24 32;
}

/*
 * Dark values appear twice on purpose: CSS cannot share one block between a
 * media query and a plain selector. Keep both blocks byte-identical;
 * src/lib/styles/themes.test.ts diffs them.
 */
@media (prefers-color-scheme: dark) {
	:root:not([data-theme]) {
		--label: #eef2f4;
		--label-2: #a9b5bc;
		--label-3: #8d9ba3;
		--label-4: #4f5b63;
		--tint: #56d0d4;
		--separator: rgb(214 228 236 / 0.12);
		--separator-strong: rgb(214 228 236 / 0.24);
		--fill-1: rgb(112 128 138 / 0.32);
		--fill-2: rgb(112 128 138 / 0.24);
		--fill-3: rgb(112 128 138 / 0.16);
		--material-chrome: rgb(19 26 33 / 0.72);
		--material-thick: rgb(30 40 49 / 0.82);
		--material-fallback: #131a21;
		--artwork-hairline: rgb(255 255 255 / 0.08);
		--artwork-placeholder: #1c262f;
		--shadow-rgb: 0 0 0;
	}
}

[data-theme='arr-dark'] {
	--label: #eef2f4;
	--label-2: #a9b5bc;
	--label-3: #8d9ba3;
	--label-4: #4f5b63;
	--tint: #56d0d4;
	--separator: rgb(214 228 236 / 0.12);
	--separator-strong: rgb(214 228 236 / 0.24);
	--fill-1: rgb(112 128 138 / 0.32);
	--fill-2: rgb(112 128 138 / 0.24);
	--fill-3: rgb(112 128 138 / 0.16);
	--material-chrome: rgb(19 26 33 / 0.72);
	--material-thick: rgb(30 40 49 / 0.82);
	--material-fallback: #131a21;
	--artwork-hairline: rgb(255 255 255 / 0.08);
	--artwork-placeholder: #1c262f;
	--shadow-rgb: 0 0 0;
}

/* Higher-contrast variants: stronger secondary labels and separators. */
@media (prefers-contrast: more) {
	:root:not([data-theme='arr-dark']),
	[data-theme='arr-light'] {
		--label-2: #343e47;
		--label-3: #48535d;
		--separator: rgb(40 52 62 / 0.36);
		--separator-strong: rgb(40 52 62 / 0.5);
	}
}

@media (prefers-contrast: more) and (prefers-color-scheme: dark) {
	:root:not([data-theme]) {
		--label-2: #cdd6db;
		--label-3: #a9b5bc;
		--separator: rgb(214 228 236 / 0.3);
		--separator-strong: rgb(214 228 236 / 0.45);
	}
}

@media (prefers-contrast: more) {
	[data-theme='arr-dark'] {
		--label-2: #cdd6db;
		--label-3: #a9b5bc;
		--separator: rgb(214 228 236 / 0.3);
		--separator-strong: rgb(214 228 236 / 0.45);
	}
}
```

Notes on what changed besides the hex values: `info` in the light theme is now its own blue (`#1663c7`) instead of being equal to `primary`, so informational status no longer looks like the accent. `--shadow-rgb` in the light theme is ink (`16 24 32`) instead of black, which keeps shadows from looking grey on warm paper.

- [ ] **Step 5: Run the theme tests**

Run: `npx vitest run src/lib/styles/contrast.test.ts src/lib/styles/themes.test.ts`

Expected: `themes.test.ts` passes (3 tests: the two dark blocks are identical, light and dark define the same tokens, exactly two themes). In `contrast.test.ts` every contrast and `uses the platform primary` test passes, and exactly 3 tests fail: the two `theme-color metas` tests and `theme store, pre-paint script and manifest`. Those failures are the mirrors you fix next.

- [ ] **Step 6: Update the hard-coded mirrors of base-100**

The light value is `#fcfbf8`, the dark value is `#0c1116`.

`src/app.html` lines 11 and 12 become:

```html
<meta name="theme-color" content="#fcfbf8" media="(prefers-color-scheme: light)" />
<meta name="theme-color" content="#0c1116" media="(prefers-color-scheme: dark)" />
```

`src/lib/theme.svelte.ts` line 68 becomes:

```ts
const THEME_COLORS = { light: '#fcfbf8', dark: '#0c1116' } as const;
```

`static/theme-init.js` line 64 becomes (keep the indentation of the file):

```js
if (attr) metas[i].setAttribute('content', dark ? '#0c1116' : '#fcfbf8');
```

`static/manifest.webmanifest` lines 9 and 10 become (the manifest has one value per key and has always used the light one):

```json
	"background_color": "#fcfbf8",
	"theme_color": "#fcfbf8",
```

`static/offline.html`: lines 7 and 8 get the same two metas as `src/app.html`. In its inline `<style>`, `--tint` is the fill under the white "Retry" link text, so it takes the `primary` values, not the `tint` values:

| Line | Old                 | New                 |
| ---- | ------------------- | ------------------- |
| 13   | `--bg: #ffffff;`    | `--bg: #fcfbf8;`    |
| 14   | `--label: #1d1d1f;` | `--label: #17212b;` |
| 16   | `--tint: #1f6fe5;`  | `--tint: #0a6b76;`  |
| 21   | `--bg: #0b0b0d;`    | `--bg: #0c1116;`    |
| 22   | `--label: #f5f5f7;` | `--label: #eef2f4;` |
| 24   | `--tint: #4c8ff0;`  | `--tint: #0c7a85;`  |

Leave the two `--label-2` lines (15 and 23) as they are.

- [ ] **Step 7: Run the tests again**

Run: `npx vitest run src/lib/styles/contrast.test.ts src/lib/styles/themes.test.ts src/lib/pwa/sw-routing.test.ts`

Expected: all pass. (`sw-routing.test.ts` reads the manifest; it does not check colours, it is here to prove the JSON is still valid.)

Then run `grep -rIn -i "0a66d6\|1f6fe5\|4c9bff\|0b0b0d" src static`. Expected remaining hits: only `static/logo.svg`, `static/icons/maskable.svg`, `src/lib/server/playback/newsletter.ts` and `src/lib/components/roms/library/console-art/others.ts`.

- [ ] **Step 8: Update `design-assets/TOKENS.md`**

Locate: `grep -n "daisyUI theme colors\|### Semantic tokens\|### Contrast\|worst case\|^### Color rules" design-assets/TOKENS.md` and `grep -n -i "blue" design-assets/TOKENS.md`.

1. In the "daisyUI theme colors" table (lines 41 to 52) replace the arr-light and arr-dark columns with the values from step 4. Keep the "Use" column. Change the `info` row to `#1663c7` and `#5aa9ff`, and the `accent` row stays "= primary".
2. In the "Semantic tokens" table (lines 62 to 77) replace the arr-light and arr-dark columns with the values from step 4. In the doc the alpha values are written without the leading zero (`rgb(40 52 62 / .14)`); keep that style. In the `label-3` row delete the sentence "**Never on base-300 in light.**": it now measures 4.81 there.
3. Replace the body of the "Contrast (WCAG 2.x, measured)" table (lines 85 to 93) with:

```markdown
| Token                     | Light on base-100 / 200 / 300 | Dark on base-100 / 200 / 300 |
| ------------------------- | ----------------------------- | ---------------------------- |
| label                     | 15.75 / 14.55 / 12.94         | 16.83 / 15.57 / 13.63        |
| label-2                   | 7.60 / 7.02 / 6.24            | 9.05 / 8.37 / 7.33           |
| label-3                   | 5.85 / 5.41 / 4.81            | 6.64 / 6.14 / 5.37           |
| label-4                   | 2.22 (decorative only)        | 2.72 (decorative only)       |
| tint (text)               | 6.53 / 6.03 / 5.36            | 10.27 / 9.49 / 8.31          |
| primary fill + white text | 6.22                          | 5.07                         |
| success text              | 5.57 / 5.15 / 4.58            | 9.38 / 8.67 / 7.59           |
| warning text              | 5.91 / 5.46 / 4.85            | 10.63 / 9.83 / 8.61          |
| error text                | 5.69 / 5.26 / 4.67            | 6.17 / 5.71 / 5.00           |
| info text                 | 5.57 / 5.15 / 4.58            | 7.72 / 7.14 / 6.25           |
```

4. In the "Artwork accent" paragraph (line 107) replace the bracket at the end, `(worst case over a 5x5x5 sRGB grid: label-3 4.64:1 light / 4.84:1 dark, tint 4.95:1 / 5.86:1)`, with `(worst case over a 5x5x5 sRGB grid: label-3 4.94:1 light / 4.93:1 dark, tint 5.52:1 / 7.63:1; do not raise --art-wash-strength)`. The margin on `label-3` is small, which is why `src/lib/styles/surfaces.css` must stay as it is.
5. In "Color rules", every sentence that says "blue" means the accent. Reword each hit of the second grep so it says "accent" instead (for example "Blue text is `text-tint`, blue fills are `bg-primary`" becomes "Accent text is `text-tint`, accent fills are `bg-primary`"). Do not change the rule itself: `tint` for text and `primary` for fills are still two tokens, because the dark `tint` (`#56d0d4`) cannot carry white text.
6. Do not touch section 2 (Typography) in this task. Task 3.3 owns that sentence.

- [ ] **Step 9: Look at it**

Start the app the way the repository documents it and check, in Light and in Dark (Account menu, Appearance), at 1280 px and at 390 px wide: Home, one movie detail page, Downloads, one Settings page.

Pass when: page background is warm off-white in Light and blue-black in Dark; primary buttons are teal with a white label; links, active sidebar icon and the focus ring are teal; no element is still Apple blue except `info` status badges; body text is clearly readable on cards and on the sidebar; no horizontal scroll at 390 px. If the sandbox cannot run the app, say so in the commit body instead of claiming the check.

- [ ] **Step 10: Gate and commit**

```bash
npx prettier --write src/lib/styles/contrast.test.ts src/lib/styles/themes.css src/lib/theme.svelte.ts src/app.html design-assets/TOKENS.md
ONLY="lint check test" scripts/verify.sh
git add src/lib/styles/contrast.test.ts src/lib/styles/themes.css src/app.html src/lib/theme.svelte.ts static/theme-init.js static/manifest.webmanifest static/offline.html design-assets/TOKENS.md
git commit -m "feat(theme): the platform palette, ink and chart-paper neutrals with a teal accent"
```

---

### Task 3.2: Logo tint

**Files:**

- Modify: `static/logo.svg:5-6`, `:13`
- Modify: `static/icons/maskable.svg:6-7`, `:11`
- Modify: `src/lib/components/shell/AppSidebar.svelte:76`
- Modify: `src/lib/components/shell/MobileTopBar.svelte:44`
- Modify: `src/routes/setup/wizard/+page.svelte:66`
- Modify: `src/routes/setup/+page.svelte:176`
- Modify: `src/routes/login/+page.svelte:70`
- Create: `src/lib/styles/logo.test.ts`
- Not regenerated here (owner follow-up): every PNG listed in step 6

**Interfaces:**

- Consumes: the `primary` values of Task 3.1 (`#0c7a85`). The task still works without 3.1, but the logo would then not match the app accent, so do it after 3.1.
- Produces: `static/logo.svg` is the in-app logo everywhere the app draws its own mark. The PNG files stay on disk and keep their names, because the manifest, the favicon fallback and the home-screen icon still point at them.

- [ ] **Step 1: Locate the anchors**

```bash
grep -n "stop-color\|#08356f" static/logo.svg static/icons/maskable.svg
grep -rn 'src="/logo\.png"' src --include="*.svelte"
ls static/*.png static/icons/*.png the prior appLogo.png deploy/unraid/icon.png
```

Expected: two `stop-color` lines and one `#08356f` line in each SVG; five `<img src="/logo.png"` lines (`AppSidebar.svelte:76`, `MobileTopBar.svelte:44`, `setup/wizard/+page.svelte:66`, `setup/+page.svelte:176`, `login/+page.svelte:70`); nine PNG files.

- [ ] **Step 2: Write the failing test**

Create `src/lib/styles/logo.test.ts`:

```ts
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(resolve(process.cwd(), path), 'utf8');

describe('logo tint', () => {
	it.each(['static/logo.svg', 'static/icons/maskable.svg'])('%s uses the platform tile', (file) => {
		const svg = read(file);
		expect(svg).toContain('<stop offset="0" stop-color="#0c7a85" />');
		expect(svg).toContain('<stop offset="1" stop-color="#095a63" />');
		expect(svg).not.toMatch(/#1f6fe5|#0a4fae|#08356f/i);
	});

	it.each([
		'src/lib/components/shell/AppSidebar.svelte',
		'src/lib/components/shell/MobileTopBar.svelte',
		'src/routes/setup/wizard/+page.svelte',
		'src/routes/setup/+page.svelte',
		'src/routes/login/+page.svelte'
	])('%s draws the SVG logo', (file) => {
		const source = read(file);
		expect(source).toContain('src="/logo.svg"');
		expect(source).not.toContain('src="/logo.png"');
	});
});
```

- [ ] **Step 3: Run it and confirm it fails**

Run: `npx vitest run src/lib/styles/logo.test.ts`

Expected: 7 failures (2 SVG files, 5 components).

- [ ] **Step 4: Edit the two SVG files**

In `static/logo.svg` lines 5 and 6, and in `static/icons/maskable.svg` lines 6 and 7, the gradient becomes:

```svg
			<stop offset="0" stop-color="#0c7a85" />
			<stop offset="1" stop-color="#095a63" />
```

In the same two files the sea wave (`static/logo.svg:13`, `static/icons/maskable.svg:11`) is a dark blue that would sit on a teal tile. Change only its fill, from `fill="#08356f"` to `fill="#063f46"`. Keep `opacity="0.6"` and the path data. Do not change any other fill or stroke: the hull, sails and flag stay `#111114` and `#ffffff`.

- [ ] **Step 5: Point the five in-app logos at the SVG**

In each of the five files from step 1, change `src="/logo.png"` to `src="/logo.svg"` and nothing else on the line (keep `alt` and `class`). Reason: the PNG cannot be regenerated in this task, so without this change the app would show a blue logo on a teal theme. `static/logo.svg` is already served and already used as the favicon (`src/routes/+layout.svelte:148`) and by `static/offline.html`.

- [ ] **Step 6: Record the PNG follow-up**

These files are raster exports of the old blue tile and cannot be regenerated here without an image tool. Do not add a dependency or a script to convert them, and do not delete them. List them in the commit body as an owner follow-up, to be re-exported from the two SVG files at the same pixel sizes:

- `static/logo.png`
- `static/favicon-32.png`
- `static/apple-touch-icon.png`
- `static/icons/icon-192.png`
- `static/icons/icon-512.png`
- `static/icons/maskable-192.png`
- `static/icons/maskable-512.png`
- `the prior appLogo.png` (repository root, shown in the README)
- `deploy/unraid/icon.png`

Until then the browser tab icon is already teal in browsers that take the SVG favicon; the installed-app icon, the Apple touch icon and the Unraid icon stay blue.

- [ ] **Step 7: Run the tests**

Run: `npx vitest run src/lib/styles/logo.test.ts src/lib/pwa/sw-routing.test.ts`

Expected: all pass.

- [ ] **Step 8: Gate and commit**

```bash
npx prettier --write src/lib/styles/logo.test.ts src/lib/components/shell/AppSidebar.svelte src/lib/components/shell/MobileTopBar.svelte src/routes/setup/wizard/+page.svelte src/routes/setup/+page.svelte src/routes/login/+page.svelte
ONLY="lint check test" scripts/verify.sh
git add static/logo.svg static/icons/maskable.svg src/lib/styles/logo.test.ts src/lib/components/shell/AppSidebar.svelte src/lib/components/shell/MobileTopBar.svelte src/routes/setup/wizard/+page.svelte src/routes/setup/+page.svelte src/routes/login/+page.svelte
git commit -m "feat(brand): tint the logo tile teal and draw the in-app logo from the SVG"
```

---

### Task 3.3: Display type (Jost for the largest titles)

One self-hosted variable font, Jost (SIL Open Font License 1.1), for the largest titles only. Body text, buttons, tables and numbers stay on the system font. Budget: 54 kB of fonts in total (26.6 + 17.1 + 10.1), at most 27 kB on a first English page view because the browser only downloads the subsets a page needs, and nothing after that because the files are content-hashed and cached. Content Security Policy already allows it: `font-src 'self'` at `src/lib/server/security/headers.ts:14` and `vite.config.ts:84`. Do not change either line.

If `npm pack` cannot reach the npm registry (step 2), skip this whole task and say so. Nothing else in the plan depends on it, and the `--font-display` token keeps resolving to the system stack.

**Files:**

- Create: `src/lib/assets/fonts/jost-latin-wght-normal.woff2`, `jost-latin-ext-wght-normal.woff2`, `jost-cyrillic-wght-normal.woff2`, `OFL.txt` (all vendored, in `src/lib/assets/fonts/`; the directory does not exist yet)
- Create: `src/lib/styles/fonts.css`
- Create: `src/lib/styles/fonts.test.ts`
- Modify: `src/routes/layout.css:1-2` (one new import)
- Modify: `src/lib/styles/tokens.css:7`, `:12-14`, `:20-21`, `:25-26`, `:30-31`, `:35-36`
- Modify: `src/lib/styles/base.css:11` (one rule inside the existing `@layer utilities` block)
- Modify: `src/routes/+layout.svelte:2`, `:147-151` (import and preload link)
- Modify: `.gitattributes` (one line)
- Modify: `THIRD-PARTY-NOTICES.md` (new section before "## External Services")
- Modify: `design-assets/TOKENS.md:5-16` (files table), `:120` (the "no webfonts" sentence), four rows of the type table after line 122

**Interfaces:**

- Consumes: nothing from other tasks.
- Produces: font family `'Jost Variable'` (weights 100 to 900); `--font-display` starts with it; elements with the classes `text-hero`, `text-display`, `text-large-title` or `text-title-1` (plain or behind a breakpoint prefix such as `md:text-display`) render in it. No component file changes.

- [ ] **Step 1: Locate the anchors**

```bash
sed -n 1,7p src/routes/layout.css
grep -n "font-display\|no webfonts\|--text-hero\|--text-display\|--text-large-title\|--text-title-1" src/lib/styles/tokens.css
grep -n "@layer utilities" src/lib/styles/base.css
grep -n "import './layout.css'\|svelte:head\|rel=\"icon\"" src/routes/+layout.svelte
grep -n "font-src" src/lib/server/security/headers.ts vite.config.ts
grep -n "no webfonts\|text-hero\|text-large-title\|text-display\|text-title-1" design-assets/TOKENS.md
ls src/lib/assets 2>/dev/null || echo "no assets directory yet"
```

Expected: `layout.css` imports `tailwindcss`, then `tokens.css`, `themes.css`, `base.css`, `navigation.css`, `surfaces.css` in that order; `--font-display` at `tokens.css:12`; `@layer utilities {` at `base.css:11`; `import './layout.css';` at `+layout.svelte:2` and `<svelte:head>` at line 147; two `font-src` lines that both contain `self`.

- [ ] **Step 2: Vendor the three font files and the licence**

```bash
TMP="$(mktemp -d)"
( cd "$TMP" && npm pack @fontsource-variable/jost@5.3.0 >/dev/null && tar -xzf fontsource-variable-jost-5.3.0.tgz )
mkdir -p src/lib/assets/fonts
cp "$TMP/package/files/jost-latin-wght-normal.woff2" \
   "$TMP/package/files/jost-latin-ext-wght-normal.woff2" \
   "$TMP/package/files/jost-cyrillic-wght-normal.woff2" src/lib/assets/fonts/
cp "$TMP/package/LICENSE" src/lib/assets/fonts/OFL.txt
rm -rf "$TMP"
ls -l src/lib/assets/fonts
```

Expected sizes: 26576, 17104 and 10140 bytes, plus `OFL.txt`. This adds no dependency: `package.json` and `package-lock.json` must be unchanged (`git status --short package.json package-lock.json` prints nothing). If `npm pack` fails with a network error, stop here and skip the task as described above.

Add one line at the end of `.gitattributes` so git never treats the fonts as text:

```
*.woff2 binary
```

- [ ] **Step 3: Write the failing test**

Create `src/lib/styles/fonts.test.ts`:

```ts
import { existsSync, readFileSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = (path: string) => resolve(process.cwd(), path);
const read = (path: string) => readFileSync(root(path), 'utf8');

const FILES = [
	'jost-latin-wght-normal.woff2',
	'jost-latin-ext-wght-normal.woff2',
	'jost-cyrillic-wght-normal.woff2'
];
const FONTS_IMPORT = "@import '../lib/styles/fonts.css';";

describe('display font', () => {
	it.each(FILES)('%s is vendored and under 30 kB', (file) => {
		const path = root(`src/lib/assets/fonts/${file}`);
		expect(existsSync(path), path).toBe(true);
		expect(statSync(path).size).toBeLessThan(30_000);
	});

	it('ships the licence next to the files', () => {
		expect(read('src/lib/assets/fonts/OFL.txt')).toContain('SIL Open Font License');
	});

	it('fonts.css declares three swap faces that point at the vendored files', () => {
		const css = read('src/lib/styles/fonts.css');
		expect(css.match(/@font-face/g)).toHaveLength(3);
		expect(css.match(/font-display:\s*swap/g)).toHaveLength(3);
		expect(css.match(/font-family:\s*'Jost Variable'/g)).toHaveLength(3);
		for (const file of FILES) expect(css).toContain(`../assets/fonts/${file}`);
	});

	it('the display stack starts with Jost and keeps a system fallback', () => {
		const tokens = read('src/lib/styles/tokens.css');
		expect(tokens).toMatch(/--font-display:\s*'Jost Variable',\s*-apple-system/);
	});

	it('layout.css imports fonts.css after tailwindcss and before tokens.css', () => {
		const layout = read('src/routes/layout.css');
		const at = layout.indexOf(FONTS_IMPORT);
		expect(at).toBeGreaterThan(layout.indexOf("@import 'tailwindcss';"));
		expect(at).toBeLessThan(layout.indexOf("@import '../lib/styles/tokens.css';"));
	});

	it('the root layout preloads only the latin subset', () => {
		const layout = read('src/routes/+layout.svelte');
		expect(layout).toContain("jost-latin-wght-normal.woff2?url'");
		expect(layout).toMatch(/rel="preload"[\s\S]*?as="font"[\s\S]*?crossorigin="anonymous"/);
		expect(layout).not.toContain('jost-cyrillic');
		expect(layout).not.toContain('jost-latin-ext');
	});
});
```

- [ ] **Step 4: Run it and confirm it fails**

Run: `npx vitest run src/lib/styles/fonts.test.ts`

Expected: the three "is vendored" tests and the licence test pass (step 2 is done); the other four fail (`fonts.css` does not exist, the stack still starts with `-apple-system`, no import, no preload).

- [ ] **Step 5: Create `src/lib/styles/fonts.css`**

The unicode ranges are copied from `wght.css` in `@fontsource-variable/jost` 5.3.0. Do not edit them: they are what lets the browser skip the subsets a page does not need.

```css
/*
 * Display face: Jost (SIL Open Font License 1.1), self-hosted in three subsets.
 * Used only through --font-display, on the largest titles (see base.css).
 * Body text stays on the system stack. Files and licence: src/lib/assets/fonts/.
 * Unicode ranges copied from @fontsource-variable/jost 5.3.0.
 */

/* cyrillic (Russian locale) */
@font-face {
	font-family: 'Jost Variable';
	font-style: normal;
	font-display: swap;
	font-weight: 100 900;
	src: url('../assets/fonts/jost-cyrillic-wght-normal.woff2') format('woff2-variations');
	unicode-range: U+0301, U+0400-045F, U+0490-0491, U+04B0-04B1, U+2116;
}

/* latin-ext */
@font-face {
	font-family: 'Jost Variable';
	font-style: normal;
	font-display: swap;
	font-weight: 100 900;
	src: url('../assets/fonts/jost-latin-ext-wght-normal.woff2') format('woff2-variations');
	unicode-range:
		U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+0304, U+0308, U+0329,
		U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C0, U+2113, U+2C60-2C7F,
		U+A720-A7FF;
}

/* latin */
@font-face {
	font-family: 'Jost Variable';
	font-style: normal;
	font-display: swap;
	font-weight: 100 900;
	src: url('../assets/fonts/jost-latin-wght-normal.woff2') format('woff2-variations');
	unicode-range:
		U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329,
		U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD;
}
```

Run `npx prettier --write src/lib/styles/fonts.css` and keep whatever line wrapping it produces.

- [ ] **Step 6: Import it from `src/routes/layout.css`**

Insert one line between the existing lines 1 and 2, so the file starts:

```css
@import 'tailwindcss';
@import '../lib/styles/fonts.css';
@import '../lib/styles/tokens.css';
```

- [ ] **Step 7: Edit `src/lib/styles/tokens.css`**

Line 7, the comment, becomes:

```css
/* Typography: system UI stack for text; one self-hosted display face (fonts.css) for the largest titles. CSP font-src stays 'self'. */
```

Lines 12 to 14 become (Jost first, the old system stack kept as the fallback):

```css
--font-display:
	'Jost Variable', -apple-system, BlinkMacSystemFont, 'Segoe UI Variable Display', 'Segoe UI',
	system-ui, Roboto, 'Helvetica Neue', Arial, sans-serif;
```

For these four tokens only, set the letter spacing to `-0.012em` and the weight to `600`. Jost is geometric and already tight, so the old values (tuned for the system font) look cramped and too heavy:

| Token                                 | Old `--letter-spacing` | Old `--font-weight` | New `--letter-spacing` | New `--font-weight` |
| ------------------------------------- | ---------------------- | ------------------- | ---------------------- | ------------------- |
| `--text-hero` (lines 20 to 21)        | `-0.028em`             | `700`               | `-0.012em`             | `600`               |
| `--text-large-title` (lines 25 to 26) | `-0.022em`             | `700`               | `-0.012em`             | `600`               |
| `--text-display` (lines 30 to 31)     | `-0.024em`             | `700`               | `-0.012em`             | `600`               |
| `--text-title-1` (lines 35 to 36)     | `-0.018em`             | `700`               | `-0.012em`             | `600`               |

Do not change sizes, line heights, or any token from `--text-title-2` down. Elements that also carry an explicit `font-bold` class keep weight 700; leave them.

- [ ] **Step 8: Apply the family in `src/lib/styles/base.css`**

Directly after the line `@layer utilities {` (line 11), before the focus-ring comment, add:

```css
/*
	 * Display face on the largest titles only. Zero specificity, so an explicit
	 * font-* utility on an element still wins. The attribute selectors catch the
	 * same sizes behind a breakpoint prefix (md:text-display, sm:text-title-1).
	 */
:where(
	.text-hero,
	.text-display,
	.text-large-title,
	.text-title-1,
	[class*=':text-hero'],
	[class*=':text-display'],
	[class*=':text-large-title'],
	[class*=':text-title-1']
) {
	font-family: var(--font-display);
}
```

Why the attribute selectors: a class such as `md:text-display` is not matched by `.text-display`, and at `b1d4edf2` there are 15 such uses (5 of them, `text-title-2 ... sm:text-title-1`, have no plain title class at all). A title that only reaches the display size at a breakpoint is drawn in Jost at every width, which is intended.

- [ ] **Step 9: Preload the latin subset from `src/routes/+layout.svelte`**

Directly under `import './layout.css';` (line 2) add (a relative path, not the `#lib` alias, so the `?url` suffix resolves through Vite):

```ts
import jostLatinUrl from '../lib/assets/fonts/jost-latin-wght-normal.woff2?url';
```

Inside the existing `<svelte:head>` (lines 147 to 151), after the three icon links, add:

```svelte
<link rel="preload" as="font" type="font/woff2" crossorigin="anonymous" href={jostLatinUrl} />
```

Preload only this one file. `crossorigin="anonymous"` is required even for same-origin fonts, otherwise the browser downloads the file twice. Do not preload the latin-ext or cyrillic subsets: a Russian page fetches the cyrillic file on demand (10 kB) and titles swap in when it arrives.

If `npm run check` reports that the module `...woff2?url` cannot be found, the project is missing Vite's client types for asset imports. `import.meta.env` is already used in `src/lib/logging/index.ts`, so the types should be present; if they are not, add `/// <reference types="vite/client" />` as the first line of `src/app.d.ts` and nothing else.

- [ ] **Step 10: Run the tests**

Run: `npx vitest run src/lib/styles/fonts.test.ts`

Expected: all 8 tests pass.

- [ ] **Step 11: Prove the build emits and links the fonts**

```bash
ONLY="build" VERIFY_BUILD=1 scripts/verify.sh
find build .svelte-kit/output -name "jost-*-wght-normal*.woff2" 2>/dev/null | sort
grep -rlo "jost-latin-wght-normal[^\"')]*\.woff2" build/client .svelte-kit/output/client 2>/dev/null | head
```

Expected: the build passes; `find` lists the three font files with a content hash in their names; `grep` lists at least one `.css` file (the stylesheet references the hashed latin file).

If the fonts are missing from the build, or the CSS still contains the literal `../assets/fonts/` path, the `@import` chain did not rebase the relative URL. In that case, and only then: remove the import line from `src/routes/layout.css`, add `import '../lib/styles/fonts.css';` directly under `import './layout.css';` in `src/routes/+layout.svelte`, change the `layout.css imports fonts.css` test to assert that `src/routes/+layout.svelte` contains `import '../lib/styles/fonts.css';`, and run this step again.

- [ ] **Step 12: Credit the font and update the docs**

`THIRD-PARTY-NOTICES.md`: add this section directly before the line `## External Services`:

```markdown
## Bundled Fonts

| Font                                                | Version                                  | License     | Use                                                                        |
| --------------------------------------------------- | ---------------------------------------- | ----------- | -------------------------------------------------------------------------- |
| [Jost](https://github.com/indestructible-type/Jost) | 5.3.0 (from `@fontsource-variable/jost`) | SIL OFL 1.1 | Display face for page and hero titles (latin, latin-ext, cyrillic subsets) |

Copyright 2020 The Jost Project Authors. The font files are unmodified and live in `src/lib/assets/fonts/` next to the full license text (`OFL.txt`).
```

`design-assets/TOKENS.md`:

1. In the files table at the top (lines 5 to 16) add a row: ``| `src/lib/styles/fonts.css` | The one self-hosted display face (Jost) and its three subsets |``.
2. Replace line 120, `System UI font stack only (`--font-sans`, `--font-display`, `--font-mono`); no webfonts.`, with:

```markdown
Text uses the system UI font stack (`--font-sans`, `--font-mono`). The largest titles (`text-hero`, `text-display`, `text-large-title`, `text-title-1`) use one self-hosted display face, Jost, through `--font-display`. Its files are in `src/lib/assets/fonts/` and it is declared in `src/lib/styles/fonts.css`. Do not add any other webfont, and do not use Jost for body text, buttons, tables or numbers.
```

3. In the type table below it, change the Tracking column to `-0.012em` and the Weight column to `600` in the four rows `text-hero`, `text-large-title`, `text-display` and `text-title-1`. Leave every other row.

- [ ] **Step 13: Look at it**

Check at 1280 px and at 390 px wide, with the language set to English and then to Russian (Account menu, Language): Home, Movies, one movie detail page, Settings.

Pass when: page titles and hero titles render in Jost (geometric, round "o", single-storey "a") in English and in Russian; body text, buttons, table cells and all numbers (counts, sizes, runtimes, percentages) are still in the system font; titles do not jump in height when the font swaps in; a long German or Russian title wraps instead of overflowing; no horizontal scroll at 390 px. In the browser's network panel a first English page view downloads only `jost-latin-wght-normal` (about 27 kB), and a reload downloads no font. Pages whose title is styled with raw utilities such as `text-3xl font-bold` (older pages) keep the system font; that is expected and not part of this task. If the sandbox cannot run the app, say so in the commit body instead of claiming the check.

- [ ] **Step 14: Gate and commit**

```bash
npx prettier --write src/lib/styles/fonts.css src/lib/styles/fonts.test.ts src/lib/styles/tokens.css src/lib/styles/base.css src/routes/layout.css src/routes/+layout.svelte THIRD-PARTY-NOTICES.md design-assets/TOKENS.md
ONLY="lint check test" scripts/verify.sh
git add src/lib/assets/fonts src/lib/styles/fonts.css src/lib/styles/fonts.test.ts src/lib/styles/tokens.css src/lib/styles/base.css src/routes/layout.css src/routes/+layout.svelte .gitattributes THIRD-PARTY-NOTICES.md design-assets/TOKENS.md
git commit -m "feat(type): self-hosted Jost display face for page and hero titles"
```

---

## Phase 4: Documentation and final gate

### Task 4.1: Record the system and run the full gate

**Files:**

- Modify: `design-assets/MOTION.md`
- Modify: `design-assets/TOKENS.md` (section 6, Motion)
- Modify: `docs/design/COMPONENTS.md` (primitives list)

**Interfaces:**

- Consumes: everything produced by phases 0 to 3 that was actually shipped.
- Produces: documentation only.

- [ ] **Step 1: Update `design-assets/MOTION.md`**

Add, in the file's existing voice and table style:

- To section 1, three principles: hard loads are still; nothing loops; one sequence at a time.
- To section 2, the new tokens `--duration-sweep`, `--shift-s`, `--shift-m` and the 600ms arrival window.
- A new section "Landing and Beacon" that documents `arrive`, `arriveChildren` and `beginArrival` (`src/lib/arrival.ts`), the `beacon` action (`src/lib/beacon.ts`) and the `beacon`, `pop-in` and `ping` classes (`src/lib/styles/choreography.css`), each with a two-line usage example.
- To section 4, the direction table from A4 of this plan and the return morph, including its rule: skipped when the card is not on screen.
- To section 5, one reduced-motion line per signature moment, copied from the table in A5.
- To section 6, the three rules that are new: no entrance choreography on virtualized lists, no view transition on section switches, nothing before first paint.

Document only what shipped. If a task was skipped, leave it out.

- [ ] **Step 2: Update `design-assets/TOKENS.md` section 6** with the three new tokens, and `docs/design/COMPONENTS.md` with a `ProgressBar` entry (props and one example) in the style of the `Skeleton` entry.

- [ ] **Step 3: Confirm the rules held**

Run each command; the expected output is in the comment.

```bash
# No entrance choreography on virtualized lists: expect no output.
grep -rln "arriveChildren\|use:arrive" src | xargs grep -ln "VirtualGrid\|VirtualList"
# Transitions come from #lib/motion.js: expect no new files compared with the base commit.
git diff --name-only b1d4edf2 -- src | xargs grep -ln "from 'svelte/transition'" | grep -v "src/lib/motion.ts"
# No new dependency: expect no output.
git diff b1d4edf2 -- package.json
# No em dashes in what this plan added: expect no output.
git diff b1d4edf2 -- src messages design-assets/MOTION.md | grep "^+" | grep -n "—"
```

If the first command prints a file, open it and make sure the action is on a card grid or hero element in that file and not on virtualized items; fix it if it is.

- [ ] **Step 4: Run the full gate**

Run: `UPGRADE_FROM=a860130 VERIFY_BUILD=1 scripts/verify.sh`
Expected: every step passes. Fix what fails and rerun the failed step with `ONLY=<step>`.

- [ ] **Step 5: Acceptance walk** (production build, Chrome and Safari, 1280px and 390px, light and dark)

| Check                                                                                | Expected                                                         |
| ------------------------------------------------------------------------------------ | ---------------------------------------------------------------- |
| Reload Home                                                                          | Content is visible at once; nothing animates in                  |
| Go from Movies to Home through the sidebar                                           | Cards land in order, done within about half a second             |
| Open a movie, go back                                                                | Poster morphs to the hero and back; page rises, then sinks       |
| Switch Games tabs                                                                    | Page slides toward the chosen tab                                |
| Add a title from search                                                              | Dialog springs in; button shows a check and one sweep; it closes |
| Watch a download finish                                                              | Bar glides, turns green, one sweep                               |
| Pass a setup step                                                                    | Check pops, ring pings once, rail segment fills, focus moves on  |
| Open a game page from the library                                                    | Box art morphs; text lands; the console LED turns on             |
| Play a trailer                                                                       | Room dims, frame scales in, then the player appears              |
| Turn on the OS "Reduce motion" setting and repeat all of the above                   | Same states, no movement                                         |
| Scroll a 3,000 item grid and the Games library while throttled 4x in Chrome DevTools | No dropped-frame bursts; no animation starts on scroll           |
| German and Russian locale on the setup wizard and the trailer dialog at 390px        | No clipped labels, no horizontal scroll                          |

- [ ] **Step 6: Commit and push**

```bash
git add design-assets/MOTION.md design-assets/TOKENS.md docs/design/COMPONENTS.md
git commit -m "docs(design): record the motion system system"
git push origin dev
```

Then follow `CLAUDE.md`: watch CI and Docker Build until both are green.

---

## Not in this plan

Left out on purpose. Each is a separate piece of work.

- A countdown line on the Undo toast.
- Regenerating the PNG icons after the logo tint changes (needs an image tool; see Task 3.2).
- View transitions on section switches. They were measured and removed; revisit only with new measurements.
- A shared-element morph from a search result into the Add dialog.
- Count-up numbers and chart draw-in for the Plex analytics pages.
- An automated frame-rate test in CI. `design-assets/MOTION.md` section 6 names the manual method; Phase 5 of the streamline plan adds the WebKit run.
