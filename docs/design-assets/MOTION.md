# Motion

How things move in the prior app. Tokens live in `src/lib/styles/tokens.css` (`--duration-*`, `--ease-*`, `--shift-*`), helpers in `src/lib/motion.ts`, `src/lib/arrival.ts`, `src/lib/beacon.ts` and `src/lib/view-transitions.ts`, global CSS in `src/lib/styles/surfaces.css`, `navigation.css` and `choreography.css`. The design behind the Landing and Beacon gestures is `motion-plan.md` Part A; `motion-mock.html` shows every motion. Short version of the rules is in `TOKENS.md` §6.

## 1. Principles

1. **Motion explains a change of place or state.** A poster that becomes a hero, a sheet that comes from the bottom, a selected tab. No decorative looping motion (the hero carousel's slow art drift is the one ambient exception and stops under reduced motion).
2. **Only `transform` and `opacity` animate.** Never `width`, `height`, `top`, `left`, `margin` or `filter`. Color transitions (`background-color`, `color`) are allowed for hover and selection; they do not trigger layout.
3. **Things arrive slower than they leave.** Enter with `ease-enter` / springs, exit with `ease-exit` at `--duration-fast`.
4. **Reduced motion is a first-class mode**, not an afterthought (§5).
5. **Hard loads are still.** The first document render shows finished content; no entrance animation delays first paint.
6. **Nothing loops.** Every animation runs once and ends. An active download is shown by its bar moving when data arrives, not by a shimmer.
7. **One sequence at a time.** A page transition plus one staggered group is the most that ever moves together, and it is over within 600ms.

## 2. Durations and easings

| Token                   | Value                            | Use                                                    |
| ----------------------- | -------------------------------- | ------------------------------------------------------ |
| `--duration-instant`    | 100ms                            | Press states (`active:scale-[0.97]`)                   |
| `--duration-fast`       | 160ms                            | Hover, color, opacity, old page fading out             |
| `--duration-base`       | 240ms                            | Popovers, new page fading in, rail arrows, tab capsule |
| `--duration-slow`       | 360ms                            | Sheets, image settle                                   |
| `--duration-deliberate` | 500ms                            | Shared-element morph (poster to hero), ping            |
| `--duration-sweep`      | 700ms                            | Beacon sweep (success)                                 |
| `--shift-s`             | 8px                              | Vertical travel: landing, forward and back pages       |
| `--shift-m`             | 16px                             | Horizontal travel: sibling tab changes                 |
| Arrival window          | 600ms after navigation completes | `ARRIVAL_WINDOW_MS` in `src/lib/arrival.ts`            |
| `ease-standard`         | `cubic-bezier(0.2, 0, 0, 1)`     | Moves within the screen                                |
| `ease-enter`            | `cubic-bezier(0.22, 1, 0.36, 1)` | Arrivals                                               |
| `ease-exit`             | `cubic-bezier(0.4, 0, 1, 1)`     | Departures                                             |
| `ease-spring-gentle`    | `linear(…)`                      | Sheets, shared-element morph                           |
| `ease-spring-snappy`    | `linear(…)`                      | Selection feedback: tab capsule, sidebar row, dots     |

### Springs

`spring({ stiffness, damping, mass })` in `motion.ts` is a damped harmonic oscillator (the SwiftUI/UIKit model) returning:

- `easing(t)`: for Svelte transitions and JS animations,
- `duration`: the settle time in ms (within `precision`, default 0.001),
- `css(points)`: a CSS `linear()` easing string, which is how the `--ease-spring-*` tokens are produced. Regenerate them with `spring({...}).css(24)` instead of hand-editing.

`stagger(index, step = 30, max = 240)` gives the delay for the n-th item of a list entrance, capped so long lists never trail, and 0 under reduced motion.

## 3. Component motion

| Component      | Motion                                                                                                                                                 |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Cards / tiles  | Hover: lift 3px + 1.5% scale and `shadow-e2` (`hover: hover` devices only). Press: scale 0.97 at `--duration-instant`.                                 |
| `Rail`         | Native momentum scrolling and snap. Arrow buttons fade/scale in on hover or focus-within, hidden at the ends; `scrollBy` is `smooth` unless reduced.   |
| `HeroCarousel` | Swipe = native scroll snap. Autoplay 7s; pauses on hover, keyboard focus, hidden tab, reduced motion and the pause button. Active art drifts 1.04 → 1. |
| Images         | `.art-img`: opacity 0 → 1 and scale 1.015 → 1 once decoded, over a blurred tiny rendition (`blurUp`). Boxes are pre-sized, so nothing shifts.          |
| Detail logo    | Fades and rises 4px when it loads; its slot is reserved, so the title never jumps.                                                                     |
| Tab bar        | The active tab gets a tinted capsule that springs in (`ease-spring-snappy`); icons press to 0.88.                                                      |
| Sidebar        | A newly active row springs from 0.97 with its fill; icons press to 0.85.                                                                               |
| Shell bars     | Over an immersive hero the toolbar / mobile bar are transparent and dark-themed; after 160px of scroll they cross-fade back to `material-chrome`.      |

## 3a. Landing and Beacon

Two gestures carry every signature moment, so the app moves as one thing.

**Landing** (`src/lib/arrival.ts`). Content that arrives after a navigation rises `--shift-s` and fades in over `--duration-base` with `ease-enter`, 30ms apart (`stagger()`), and then is still. It runs only inside the arrival window: `AppShell` calls `beginArrival(navigation.complete)` from SvelteKit's `onNavigate` (which does not fire on a hard load), and the window closes 600ms after the navigation completes. A newer navigation keeps it open. Content that mounts later never animates.

```svelte
<h1 use:arrive={{ index: 0, delay: 120 }}>{title}</h1>
<div use:arriveChildren={{ limit: 9 }}>
	{#each cards as card}...{/each}
</div>
```

`CardGrid arrive` wraps `arriveChildren` for card grids (Home uses it).

**Beacon** (`src/lib/beacon.ts`, `src/lib/styles/choreography.css`). When something succeeds, one soft band of light crosses the element once over `--duration-sweep`, and any `pop-in` (check mark, `ease-spring-snappy`) or `ping` (a ring that grows once, `--duration-deliberate`) inside it plays with it. The action sets `data-beacon="on"` for 800ms when its value turns from falsy to truthy; the value at mount never fires. `--beacon-color` tints the band (default `--tint`).

```svelte
<button
	class="beacon btn btn-primary"
	use:beacon={added}
	style:--beacon-color="var(--color-success)"
>
	{#if added}<Check class="pop-in" />{/if}
</button>
```

A `.beacon` host is `position: relative; overflow: hidden`, so a `ping` inside it is clipped to the host.

| Moment                    | Where                                            | What moves                                                                                                                                                        |
| ------------------------- | ------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Home card entrance        | `HomeDashboard` (`CardGrid arrive`)              | The first 9 cards land after a navigation to Home                                                                                                                 |
| Poster to detail and back | `view-transitions.ts`, `DetailHero`, game page   | Artwork morphs card to hero; title, meta line and actions land 120ms later; on back the artwork morphs home                                                       |
| Add dialog                | `ModalWrapper`, `AddDialog`, `AddToLibraryModal` | Every modal rises 8px and scales from 0.97 while the backdrop dims; on success the button shows a check, one beacon crosses it, and the dialog closes 350ms later |
| Download progress         | `ProgressBar` (Activity, engines, imports)       | The fill is a `scaleX` that glides to each value over 360ms; on completion it turns green with one beacon                                                         |
| Setup step success        | `SetupStepper`                                   | Check pops in, a ring pings once, one beacon crosses the step, its rail segment fills                                                                             |
| Game page hero            | `roms/game/[id]`, `BoxArt`, `InsertStage`        | Box art morphs from the insert stage; text lands; the console LED turns on 400ms after the page lands                                                             |
| Trailer and extras        | `ExtraPlayer`                                    | The room dims to 88 percent black over 360ms while the 16:9 frame scales from 0.94; the player mounts after                                                       |

## 4. Page transitions (View Transitions API)

`AppShell` calls `onNavigate((n) => viewTransitionFor(n))`. SvelteKit runs that after the next page's data has loaded and just before it renders, so the old page is never frozen while a request is in flight.

- Animates only real client-side page changes (different pathname), never form posts, query-only updates or full reloads.
- `root`: the old page fades out (`--duration-fast`, `ease-exit`), the new one fades in with an 8px rise (`--duration-base`, `ease-enter`).
- **Direction.** Before each transition the shell sets `data-nav` on `<html>` from `navigationDirection()`, and `navigation.css` picks the keyframes. Durations and easings stay the ones above.

  | Navigation                                        | `data-nav` | Old page                    | New page                 |
  | ------------------------------------------------- | ---------- | --------------------------- | ------------------------ |
  | Deeper (more path segments), or history forward   | `forward`  | fades out                   | fades in and rises 8px   |
  | Back or up (fewer path segments), or history back | `back`     | fades out and sinks 8px     | fades in from 8px above  |
  | Sibling tab to the right (same section nav)       | `next`     | fades out, moves 16px left  | fades in from 16px right |
  | Sibling tab to the left                           | `prev`     | fades out, moves 16px right | fades in from 16px left  |
  | Anything else                                     | `none`     | fades out                   | fades in and rises 8px   |

  Section switches that show a route skeleton still get no view transition (`shouldShowRouteSkeleton`), with one exception: the return morph below.

- Chrome is excluded from the cross-fade: the sidebar, desktop toolbar and tab bar carry `vt-sidebar`, `vt-toolbar`, `vt-tabbar` (their own `view-transition-name`), so they stay put.
- **Shared element `media-art`.** Put `data-shared-art` on the artwork inside a card link (`ShelfTile`, `MediaCard`, `LibraryMediaCard`, cast portraits, `AlbumCard` and `ArtistCard` through `AlbumArt sharedSource`, the Home "Continue watching" tiles). A capture-phase document click handler names the clicked card's artwork `media-art`; the destination names its counterpart with `sharedArt` on `LibraryArtwork` (the detail hero poster, the person portrait), on `AlbumArt` (the album cover, the artist portrait) or on `BoxArt` (the game page's front face). The browser morphs one into the other over `--duration-deliberate` with `ease-spring-gentle`. Games: library cards open the insert stage, not a page, so its "Open page" link claims the stage's box art explicitly.
- **One name at a time.** A page has at most one destination, and sources never carry a static name. Destinations also carry `data-shared-art-target`; while a source holds the claim, `claimSharedArt` sets every other destination on the page to `view-transition-name: none` (two elements with one name would make the browser skip the transition) and `releaseSharedArt` restores them when the transition finishes. Known limit: a hop between two pages of the same route (album to album) cross-fades without a morph.
- **Return morph.** On a `back` navigation, after the list has rendered, `claimReturnArt(from)` names the artwork of the card that links to the page being left, so the detail artwork morphs back into it. It skips cards with no box or outside the viewport and tries the next card for the same page; when none is visible or rendered (virtualized, paged, filtered) the page simply cross-fades.
- **Return morph into a section root.** Section roots (Home, Movies, TV, Music, Games) normally get a skeleton and no view transition. The way back from a detail page to the list whose card opened it is the exception (`isReturnMorph`): no skeleton, and a view transition so the artwork can morph home. It applies only while the detail artwork is on screen (phone heroes hide the poster, so phones keep the skeleton), and then to browser back (the list restores its scroll) and to the page's own back link when the card sat in the list's first screen (a list re-entered through a link opens at the top). A section switch from the sidebar or tab bar, or to any other list, keeps the skeleton and no transition.
- **Fallback:** without `document.startViewTransition` (Firefox before support, older Safari) or under reduced motion, `viewTransitionFor` returns undefined and navigation is instant, exactly as before.

## 5. Reduced motion

- CSS: `base.css` collapses every animation and transition to 1ms under `prefers-reduced-motion: reduce` (spinners excepted), and stops skeleton shimmer. View-transition CSS in `surfaces.css` sits inside `prefers-reduced-motion: no-preference`.
- JS: `fly`, `scale`, `slide` from `#lib/motion.js` become a 120ms fade; `stagger()` returns 0; `Rail` and `HeroCarousel` scroll with `behavior: 'auto'`; the carousel never autoplays and its art does not drift; `claimSharedArt` and `viewTransitionFor` do nothing.

Signature moments under reduced motion:

| Moment                    | Reduced motion                                                    |
| ------------------------- | ----------------------------------------------------------------- |
| Home card entrance        | Cards are simply there.                                           |
| Poster to detail and back | No morph, no landing; navigation is instant.                      |
| Add dialog                | Dialog appears; button shows the check; closes at once (no hold). |
| Download progress         | Bar jumps to each value; colour changes only.                     |
| Setup step success        | Check and colour change; rail segment is simply filled.           |
| Game page hero            | Everything is in place and the LED is on from the start.          |
| Trailer and extras        | No dim or scale; the player mounts at once.                       |

`arrive`, `beacon` and `holdAfterSuccess` ask `prefersReducedMotion()` and do nothing; the `beacon`, `pop-in` and `ping` animations sit inside `prefers-reduced-motion: no-preference`.

## 6. Performance budget

- 60 fps under 4x CPU throttle on Home and a detail page while scrolling and paging rails (measured with Playwright + CDP, see the Team N report).
- No added layout shift: every image box has a fixed aspect ratio, skeletons share the real component's box, and late content (logos, palettes) only changes paint, not geometry.
- `backdrop-filter` only on chrome and small floating controls, never on large scrolling surfaces.
- No entrance choreography (`arrive`, `arriveChildren`, `CardGrid arrive`, `beacon`, `pop-in`, `ping`) on `VirtualGrid` or `VirtualList` items, or on any list that can exceed a few dozen items. It is for card grids, hero text and single controls.
- No view transition on section switches; `shouldShowRouteSkeleton` decides that. The one exception is the return morph into the list that opened the detail page (`isReturnMorph`), measured in the platform review pass.
- Nothing runs before first paint: the arrival window opens only in `onNavigate`, and a beacon never fires for the value an element mounts with.
