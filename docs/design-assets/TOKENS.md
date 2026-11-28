# Design tokens

The token API every UI change builds on. Source of truth for the values is `docs/design/APPLE_UX_SPEC.md` §2; this file is the working reference. If you need a value that is not here, add a token (and a line in this file) instead of writing a raw color, size or offset in a component.

Files:

| File                          | Holds                                                                            |
| ----------------------------- | -------------------------------------------------------------------------------- |
| `src/lib/styles/tokens.css`   | Type, radii, elevation, motion, layout, z-index                                  |
| `src/lib/styles/themes.css`   | The two daisyUI themes and the semantic color tokens                             |
| `src/lib/styles/base.css`     | Focus ring, reduced motion/transparency/contrast, materials, touch sizing        |
| `src/routes/layout.css`       | Imports the three files; safe-area vars; sidebar states (until the shell rework) |
| `src/lib/themes.ts`           | Appearance model (`auto`/`light`/`dark`) and legacy theme migration              |
| `src/lib/theme.svelte.ts`     | Appearance store: `theme.current`, `theme.set(value)`                            |
| `static/theme-init.js`        | Pre-paint script (applies the stored appearance before first render)             |
| `src/lib/motion.ts`           | Reduced-motion-aware `fade`/`fly`/`scale`/`slide`, durations, easings, `spring`  |
| `src/lib/styles/surfaces.css` | Text rendering, artwork accent, glass, image fade/blur-up, page transitions      |
| `src/lib/color/palette.ts`    | Artwork palette math (`colorsFromPixels`, `accentVars`, contrast helpers)        |
| `src/lib/view-transitions.ts` | Page transitions and the shared `media-art` element (see MOTION.md)              |

## 1. Color

### Themes and appearance

There are exactly two themes, `arr-light` and `arr-dark`. Do not add themes.

| Appearance (stored value) | `<html data-theme>` | Result                                                                                               |
| ------------------------- | ------------------- | ---------------------------------------------------------------------------------------------------- |
| `auto` (default)          | _no attribute_      | `arr-light`, or `arr-dark` under `prefers-color-scheme: dark`. Follows OS changes live, in CSS only. |
| `light`                   | `arr-light`         | Always light                                                                                         |
| `dark`                    | `arr-dark`          | Always dark                                                                                          |

- Set the appearance with `theme.set('auto' | 'light' | 'dark')` from `#lib/theme.svelte.js`. It applies the attribute and saves to localStorage, the `prior-app-theme` cookie and the account preference (`/api/user/preferences/theme`). Never write `data-theme` on `<html>` yourself.
- Immersive surfaces (detail hero, Now Playing, game sheet header) put `data-theme="arr-dark"` on their own container. daisyUI colors and every semantic token below follow nested `data-theme`.
- Values saved by older builds (35 stock daisyUI theme names) are migrated at read time by `normalizeAppearance()`: dark-family names (`dark`, `night`, `dracula`, `black`, `business`, `coffee`, `dim`, `sunset`, `abyss`, `synthwave`, `halloween`, `forest`, `luxury`) become `dark`, `light` stays `light`, everything else becomes `auto`. This runs in the pre-paint script, the client store (which also rewrites the cookie/localStorage) and the server preference schema. An unknown `data-theme` value still renders the light theme, never an unstyled page.

### daisyUI theme colors

| Token (`--color-*`) | arr-light | arr-dark  | Use                                                                             |
| ------------------- | --------- | --------- | ------------------------------------------------------------------------------- |
| `base-100`          | `#fcfbf8` | `#0c1116` | Content background                                                              |
| `base-200`          | `#f4f2ec` | `#131a21` | Page background, sidebar, grouped sections                                      |
| `base-300`          | `#e8e5dc` | `#1c262f` | Wells, pressed fills                                                            |
| `base-content`      | `#17212b` | `#eef2f4` | Same as `label`                                                                 |
| `primary`           | `#0a6b76` | `#0c7a85` | **Fills** under white text (`btn-primary`), borders, rings                      |
| `secondary`         | `#e8e5dc` | `#25313b` | Neutral gray **fill** (`btn-secondary`, `badge-secondary`). Never a text color. |
| `accent`            | = primary | = primary | Collapsed onto primary. Do not use as a second hue.                             |
| `neutral`           | `#17212b` | `#dfe6e9` | Inverted fill (high-emphasis chips). Inverts between themes.                    |
| `info`              | `#1663c7` | `#5aa9ff` | Informational status (its own blue, distinct from the accent)                   |
| `success`           | `#17753a` | `#30d158` | Status text and fills                                                           |
| `warning`           | `#9a4d00` | `#ffb340` | Status text and fills                                                           |
| `error`             | `#c8102e` | `#ff5a52` | Status text, destructive buttons                                                |

daisyUI shape: `--radius-selector` 6px, `--radius-field` 8px, `--radius-box` 12px, `--depth: 0`, `--noise: 0`.

### Semantic tokens

Tailwind utilities are generated for all of these: `text-label-2`, `bg-fill-2`, `border-separator`, `text-tint`, etc. Raw custom properties (`var(--label-2)`) are available for `<style>` blocks.

| Token                 | arr-light                | arr-dark                 | Utility examples                       | Use                                                               |
| --------------------- | ------------------------ | ------------------------ | -------------------------------------- | ----------------------------------------------------------------- |
| `label`               | `#17212b`                | `#eef2f4`                | `text-label`                           | All primary text                                                  |
| `label-2`             | `#48535d`                | `#a9b5bc`                | `text-label-2`                         | Metadata, secondary lines, placeholders                           |
| `label-3`             | `#59646d`                | `#8d9ba3`                | `text-label-3`                         | Timestamps, captions, section labels                              |
| `label-4`             | `#a7acae`                | `#4f5b63`                | `text-label-4`                         | Disabled text, decorative glyphs only. **Never meaningful text.** |
| `tint`                | `#0a6570`                | `#56d0d4`                | `text-tint`, `outline-tint`            | Links, active nav labels/icons, toggled icons, focus ring         |
| `separator`           | `rgb(40 52 62 / .14)`    | `rgb(214 228 236 / .12)` | `border-separator`, `divide-separator` | Hairlines between rows, chrome edges                              |
| `separator-strong`    | `rgb(40 52 62 / .29)`    | `rgb(214 228 236 / .24)` | `border-separator-strong`              | Field borders, emphasized dividers                                |
| `fill-1`              | `rgb(96 108 116 / .16)`  | `rgb(112 128 138 / .32)` | `bg-fill-1`                            | Pressed / strongest neutral fill                                  |
| `fill-2`              | `rgb(96 108 116 / .12)`  | `rgb(112 128 138 / .24)` | `bg-fill-2`                            | Selected row, segmented track                                     |
| `fill-3`              | `rgb(96 108 116 / .08)`  | `rgb(112 128 138 / .16)` | `bg-fill-3`                            | Hover row, empty-state icon circle                                |
| `material-chrome`     | `rgb(244 242 236 / .72)` | `rgb(19 26 33 / .72)`    | `material-chrome` (utility)            | Sidebar, toolbars, tab bar                                        |
| `material-thick`      | `rgb(252 251 248 / .84)` | `rgb(30 40 49 / .82)`    | `material-thick` (utility)             | Menus, popovers, toasts, mini player, mobile sheets               |
| `material-fallback`   | `#f4f2ec`                | `#131a21`                | (used by the material utilities)       | Solid material when blur is off                                   |
| `artwork-hairline`    | `rgb(0 0 0 / .1)`        | `rgb(255 255 255 / .08)` | `var(--artwork-hairline)`              | 0.5px inner hairline on artwork                                   |
| `artwork-placeholder` | `#e8e5dc`                | `#1c262f`                | `var(--artwork-placeholder)`           | Monogram placeholder background                                   |
| `shadow-rgb`          | `16 24 32`               | `0 0 0`                  | (used by `shadow-e*`)                  | Shadow color channel                                              |

Under `prefers-contrast: more`, `label-2`, `label-3` and both separators get stronger values automatically.

### Contrast (WCAG 2.x, measured)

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

### Artwork accent

Detail pages are tinted with colors extracted from their artwork (Apple Music / Plexamp style). The palette is extracted **server-side** (`src/lib/server/artwork/palette.ts`: fetch a small TMDB rendition or the cached album cover, decode a thumbnail with the dependency-free decoders in `thumbnail-decode.ts`, run `colorsFromPixels`) and cached in memory (LRU, 2,000 entries) and in `${DATA_DIR}/artwork-palettes.json`. Page loads wait at most 250ms for a cold extraction and otherwise let it finish in the background; the client then asks `/api/artwork/palette?tmdb=/x.jpg&kind=poster` (or `?album=<id>`). Music's client canvas extractor (`artworkColor.ts`) uses the same math and is primed with the server result.

`accentVars(palette)` sets three custom properties on a wrapper (`ArtPage` does this for you):

| Property       | Meaning                                                 | Contract                                          |
| -------------- | ------------------------------------------------------- | ------------------------------------------------- |
| `--art-bg`     | Dominant color clamped to OKLab L 0.20-0.30             | White text and 62% white text >= 4.5:1 on it      |
| `--art-tint`   | Raw dominant color                                      | Washes and glows only; **never under text**       |
| `--art-accent` | Second hue, lifted until it reaches 4.5:1 on `--art-bg` | Text or glyphs on `--art-bg` / the dark hero only |

Utilities: `art-wash` (soft radial wash of `--art-tint` behind a page; 4% in light, 8% in dark via `--art-wash-strength`), `art-surface` (`--art-bg` fill with white text), `text-art-accent`. Without a palette the defaults are neutral (`--art-tint: transparent`), so untinted pages look exactly as before. Body text on tinted pages stays on the label tokens: the wash strength is capped so every label token and `tint` keep AA for any tint color (worst case over a 5x5x5 sRGB grid: `label-3` 4.94:1 light / 4.93:1 dark, `tint` 5.52:1 / 7.63:1; do not raise `--art-wash-strength`).

### Color rules

1. **Text color is a label token.** Not `text-base-content/60`, `/50`, `/40`: those fail AA in light (`/50` is 3.38:1). Map: `/80`–`/90` → `text-label`, `/55`–`/75` → `text-label-2`, `/40`–`/50` → `text-label-3`, `≤/35` → `text-label-4` (decorative only).
2. **Accent text is `text-tint`, accent fills are `bg-primary`.** In dark mode no single teal passes 4.5:1 both as text on the background and as a fill under white text, so they are separate tokens. Never use `text-primary` or `link-primary` for text (dark primary on base-100 is 3.74:1); `src/lib/styles/contrast.test.ts` fails on any use outside a loading spinner. A `btn-link` takes `text-tint` too. `border-primary`, `ring-primary`, `bg-primary` are fine (non-text, ≥3:1).
3. **One accent.** Do not use `secondary` or `accent` as a hue. `text-secondary` currently renders as `label-2` through a transitional bridge in `base.css`; replace uses with `text-label-2` and the bridge goes away.
4. **Status is never color alone.** Pair success/warning/error color with a glyph shape and an accessible label.
5. **No raw palette classes** (`bg-black/50`, `text-white`, `bg-gray-*`, hex values) in components. The only raw white/black allowed is inside artwork scrims and `material-artwork`. Scrim for white text over arbitrary art: `linear-gradient(to top, rgb(0 0 0 / .72) 0%, rgb(0 0 0 / .55) 35%, transparent 75%)`.
6. **No daisyUI 4 variables.** `oklch(var(--p))`, `oklch(var(--b2))` and friends are undefined in daisyUI 5 and render nothing. Use `var(--color-primary)`, `var(--color-base-200)` or the semantic tokens.

## 2. Typography

Text uses the system UI font stack (`--font-sans`, `--font-mono`). The largest titles (`text-hero`, `text-display`, `text-large-title`, `text-title-1`) use one self-hosted display face, Jost, through `--font-display`. Its files are in `src/lib/assets/fonts/` and it is declared in `src/lib/styles/fonts.css`. Do not add any other webfont, and do not use Jost for body text, buttons, tables or numbers.

- **Breakpoint titles.** A title that reaches one of those four sizes only behind a breakpoint (`text-title-2 sm:text-title-1`, `text-title-1 md:text-display`) is drawn in Jost at every width, so it does not change face when the window is resized. Below the breakpoint a `text-title-2` base takes weight 600 like the display sizes (`base.css`); an explicit `font-bold` keeps 700.
- **Fallback.** `--font-display` lists `'Jost Fallback'` second: local Arial with `size-adjust`, `ascent-override` and `descent-override` measured against Jost, so titles neither move nor rewrap when Jost swaps in.
- **Loading.** The root layout preloads the latin subset (about 27 kB) on every page except the focused ones (login, setup, the game player), and the cyrillic subset (10 kB) when the locale is `ru`. latin-ext loads only when a title needs it. SvelteKit's own font preloads are off (`hooks.server.ts`), because they would fetch every subset. The licence ships at `/fonts/OFL.txt`.

| Utility            | Size / line height | Tracking | Weight | Use                                         |
| ------------------ | ------------------ | -------- | ------ | ------------------------------------------- |
| `text-hero`        | 48 / 52            | -0.012em | 600    | Immersive hero titles without logo art (lg) |
| `text-large-title` | 34 / 41            | -0.012em | 600    | Mobile page titles                          |
| `text-display`     | 40 / 44            | -0.012em | 600    | Detail hero titles (md+)                    |
| `text-title-1`     | 28 / 34            | -0.012em | 600    | Desktop page titles                         |
| `text-title-2`     | 22 / 28            | -0.012em | 700    | Section titles                              |
| `text-title-3`     | 18 / 24            | -0.008em | 600    | Shelf titles, sheet titles                  |
| `text-headline`    | 15 / 20            | -0.004em | 600    | Row titles                                  |
| `text-body`        | 14 / 20            | -0.003em | 400    | Default body text                           |
| `text-callout`     | 13 / 18            | 0        | 400    | Card titles (with `font-semibold`), buttons |
| `text-footnote`    | 12 / 16            | 0        | 400    | Metadata                                    |
| `text-caption`     | 11 / 14            | 0.01em   | 500    | Chips, section labels                       |

Each size utility sets its own line height, tracking and weight; add `font-semibold` etc. only to deviate.

Rules: page title `text-large-title lg:text-title-1`; detail hero title `text-title-1 md:text-display lg:text-hero` (or the TMDB logo, see `pickLogo`); card title `text-callout font-semibold`, card metadata `text-footnote text-label-2`. Weights 400/500/600/700 only. No uppercase except 2–4 letter format chips (`4K`, `HDR`, `FLAC`). Numbers that update or line up use the `numeric` utility (`tabular-nums` + `tnum`). `surfaces.css` turns on antialiasing, kerning and optical sizing for the whole document. On touch devices fields are forced to 16px by `base.css` (prevents iOS zoom); do not fight it.

## 3. Spacing and layout

Tailwind's 4px grid (`--spacing: 0.25rem`) stays. Layout tokens:

| Token               | Value                                  | Utility / usage                                             |
| ------------------- | -------------------------------------- | ----------------------------------------------------------- |
| `--gutter`          | 16 / 24 (md) / 32 (lg) / 40 (2xl)      | `px-gutter`, `gap-gutter`: page side padding                |
| `--spacing-section` | 40px                                   | `mt-section`, `gap-section`: between Home/Artist sections   |
| `--spacing-shelf`   | 16px                                   | `gap-shelf`: between cards (md+; use `gap-3` below md)      |
| `--spacing-row`     | 44px                                   | `min-h-row`: minimum list row / touch target height         |
| `--toolbar-h`       | 52px                                   | Desktop toolbar height                                      |
| `--mobile-bar-h`    | 44px                                   | Compact mobile nav bar                                      |
| `--tabbar-h`        | 50px (+ safe area)                     | Mobile tab bar                                              |
| `--miniplayer-h`    | 56px                                   | Mini player                                                 |
| `--sidebar-w`       | 240px                                  | Sidebar                                                     |
| `--inspector-w`     | 360px                                  | Docked inspector                                            |
| `--shell-top`       | mobile bar + safe area; toolbar on lg+ | `top-(--shell-top)`: **every** sticky page toolbar          |
| `--shell-bottom`    | tab bar + safe area; 0 on lg+          | `pb-(--shell-bottom)`: bottom clearance                     |
| `--card-min`        | 9.5rem (S 7.5rem, L 12rem)             | `grid-cols-[repeat(auto-fill,minmax(var(--card-min),1fr))]` |
| `--safe-area-*`     | `env(safe-area-inset-*)`               | Notch insets (in `layout.css`)                              |

Rules: no hard-coded sticky offsets (`top-16`, `lg:top-12`); no fixed `grid-cols-3 … 2xl:grid-cols-9` ladders for media grids.

## 4. Radii

These replace Tailwind's defaults, so `rounded-lg` is 12px in this app.

| Utility       | px  | Use                                                          |
| ------------- | --- | ------------------------------------------------------------ |
| `rounded-xs`  | 4   | Chips, kbd                                                   |
| `rounded-sm`  | 6   | Album covers, game boxes, small buttons, settings icon tiles |
| `rounded-md`  | 8   | Buttons, fields, posters, episode stills                     |
| `rounded-lg`  | 12  | Cards, grouped lists, popovers, mini player                  |
| `rounded-xl`  | 16  | Sheets, modals, system tiles                                 |
| `rounded-2xl` | 22  | Now Playing artwork (desktop), large hero cards              |

Nested radius: inner = outer − padding (12px card with 4px padding → 8px art).

## 5. Elevation and materials

| Level / utility  | Use                                                              |
| ---------------- | ---------------------------------------------------------------- |
| e0 (no shadow)   | Content and grid cards at rest; artwork carries its own hairline |
| `shadow-e1`      | Grouped lists, inputs                                            |
| `shadow-e2`      | Card hover/focus lift, mini player at rest                       |
| `shadow-e3`      | Popovers, menus, toasts                                          |
| `shadow-e4`      | Sheets, modals                                                   |
| `shadow-artwork` | Album art and posters on detail pages and Now Playing            |

Materials (`base.css`, `surfaces.css`): `material-chrome` (sidebar, toolbars, tab bar), `material-thick` (menus, popovers, toasts, mini player, mobile sheets), `material-artwork` (controls floating over artwork; white text), `material-glass` (lighter, more transparent bar over content, with a 0.5px hairline).

Immersive chrome: a full-bleed hero (`DetailHero`) sets `shellState.immersive`; while it is on screen the desktop toolbar and the mobile bar are transparent, dark-themed and shaded only by a top gradient, then switch back to `material-chrome` after 160px of scroll (`IMMERSIVE_SCROLL_THRESHOLD`). Each falls back to a solid color when `backdrop-filter` is unsupported, under `prefers-reduced-transparency: reduce` or `prefers-contrast: more`, and when `<html>` has `data-reduce-transparency` (the in-app override for Settings › Appearance).

Separate surfaces with 1px `border-separator` hairlines, not boxed borders around cards.

## 6. Motion

| Token                   | Value                              | Use                                                                              |
| ----------------------- | ---------------------------------- | -------------------------------------------------------------------------------- |
| `--duration-instant`    | 100ms                              | Press states                                                                     |
| `--duration-fast`       | 160ms                              | Hover, color, opacity                                                            |
| `--duration-base`       | 240ms                              | Popovers, toasts, segmented thumb                                                |
| `--duration-slow`       | 360ms                              | Sheets, inspector                                                                |
| `--duration-deliberate` | 500ms                              | Mini player → Now Playing, shared-element transitions, ping                      |
| `--duration-sweep`      | 700ms                              | Beacon sweep (success)                                                           |
| `--shift-s`             | 8px                                | Vertical travel: landing, forward and back page changes                          |
| `--shift-m`             | 16px                               | Horizontal travel: sibling tab changes                                           |
| `ease-standard`         | `cubic-bezier(0.2, 0, 0, 1)`       | Moves within the screen                                                          |
| `ease-enter`            | `cubic-bezier(0.22, 1, 0.36, 1)`   | Things arriving                                                                  |
| `ease-exit`             | `cubic-bezier(0.4, 0, 1, 1)`       | Things leaving (faster than enter)                                               |
| `ease-spring-gentle`    | `linear(…)` spring                 | Sheets                                                                           |
| `ease-spring-snappy`    | `linear(…)` spring                 | Segmented thumb, artwork play/pause scale                                        |
| `animate-enter`         | fade + 6px rise, 240ms, ease-enter | Content arriving (replaces the dead `animate-in fade-in slide-in-from-bottom-4`) |

Durations are custom properties, not Tailwind theme keys: write `duration-(--duration-fast)` or `transition-[opacity] duration-(--duration-base) ease-enter`. `animate-enter` uses `backwards` fill (not `both`) so a finished animation never leaves a transform that would trap `position: fixed` children.

In Svelte, import transitions from `#lib/motion.js`, not `svelte/transition`:

```ts
import { fly, scale, slide, fade, durations, easeEnter } from '#lib/motion.js';
```

Springs, staggering, page transitions, the shared-element morph and the Landing and Beacon gestures (`arrive`, `beacon`) are documented in `MOTION.md`. `fly`, `scale` and `slide` default to the token durations/easings and become a 120ms opacity fade when the user prefers reduced motion. CSS animation/transition durations collapse to 1ms under reduced motion globally (`base.css`); progress spinners (`.loading`, `.animate-spin`) keep spinning, skeleton shimmer stops.

Never animate `width`, `height`, `top` or `left`; animate `transform` and `opacity`.

## 7. Z-index

`--z-sticky` 20 · `--z-chrome` 30 · `--z-player` 40 · `--z-overlay` 50 · `--z-modal` 60 · `--z-popover` 70 · `--z-toast` 80 · `--z-tooltip` 90. Use `z-(--z-modal)`; no literal `z-50` / `z-2000` in new code.

## 8. Focus and accessibility base

- Every focusable element gets a 2px `tint` outline offset 2px on `:focus-visible` (`base.css`). Text fields and selects get an inset 2px tint ring instead (error variants use the error color). Do not remove focus outlines; if a component needs a different ring, restyle it, don't hide it.
- The base rules use zero specificity in the utilities layer: they override daisyUI's component focus styles, and an explicit Tailwind utility on an element still wins.
- Active navigation uses `aria-current="page"` plus `bg-fill-2`, weight 600 and a `text-tint` icon. Hover rows use `bg-fill-3`.
- Icon-only buttons need `aria-label`. Hover-only affordances must also appear on `focus-within`.
