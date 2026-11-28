# CSS token contract, web_api 1.0

The shell defines these CSS custom properties on `:root` at runtime. A module bundle may read
any of them, directly with `var(--name)` or through the Tailwind utilities its build generates
from `styles/module.css`. A module never defines them and never ships colour values.

This list is part of `web_api` 1.x, together with the host object in `src/host.ts`. Adding a
token is a minor change. Removing or renaming one, or changing what it means, is a major
change. The values live in `web/shell/src/lib/styles/`. A test in the shell checks that every
token below is defined in both themes.

## Colour (themes.css)

Dark is the default. Light comes from the same names. `data-space` (or `data-accent`) on
`<html>` sets the accent.

| Token                                                          | Utility                  | Meaning                                       |
| -------------------------------------------------------------- | ------------------------ | --------------------------------------------- |
| `--bg-0`                                                       | `bg-surface-0`           | App background                                |
| `--bg-1`                                                       | `bg-surface-1`           | Cards, rail                                   |
| `--bg-2`                                                       | `bg-surface-2`           | Raised: popovers, hovered cards               |
| `--bg-3`                                                       | `bg-surface-3`           | Pressed, selected rows                        |
| `--line-1`                                                     | `border-line-1`          | Hairlines                                     |
| `--line-2`                                                     | `border-line-2`          | Control borders                               |
| `--text-1`                                                     | `text-fg-1`              | Primary text                                  |
| `--text-2`                                                     | `text-fg-2`              | Secondary text                                |
| `--text-3`                                                     | `text-fg-3`              | Tertiary text, axis labels                    |
| `--ok`, `--warn`, `--error`, `--info`                          | `text-ok`, `bg-warn`, …  | Status only. Never decoration.                |
| `--accent`                                                     | `bg-accent`, `text-accent` | Active nav, primary buttons, focus, series 1 |
| `--accent-soft`                                                | `bg-accent-soft`         | Accent wash, 16%                              |
| `--on-accent`                                                  | `text-on-accent`         | Text on the accent                            |
| `--accent-brass`, `--accent-teal`, `--accent-coral`, `--accent-violet` | `bg-accent-teal`, … | Chart series 2 to 5                    |
| `--shadow-float`                                               | `shadow-(--shadow-float)` | The one shadow for floating layers           |
| `--ambient`                                                    |                          | Reserved for artwork tint on media pages      |

## Type (tokens.css, Tailwind `text-*`)

`text-hero`, `text-large-title`, `text-display`, `text-title-1`, `text-title-2`,
`text-title-3`, `text-headline`, `text-body`, `text-callout`, `text-footnote`,
`text-caption`, `text-metric`, `text-metric-s`. Each sets size, line height, letter spacing
and weight. Fonts: `font-sans` (system stack), `font-display` (Jost, the largest titles
only), `font-mono`. Use `tabular-nums` (or the `numeric` utility) on every changing number.

## Shape

| Token                                                   | Use                                |
| ------------------------------------------------------- | ---------------------------------- |
| `--radius-s` 6px, `--radius-m` 10px, `--radius-l` 14px, `--radius-sheet` 20px (as `rounded-(--radius-l)`) | Chips and inputs, buttons and rows, cards, sheets and dialogs |
| Tailwind `rounded-xs` to `rounded-2xl`                  | The prior scale, kept for ported components |

## Motion (tokens.css)

| Token                                                                 | Value  |
| --------------------------------------------------------------------- | ------ |
| `--duration-instant`                                                  | 100ms  |
| `--duration-fast`                                                     | 160ms  |
| `--duration-base`                                                     | 240ms  |
| `--duration-slow`                                                     | 360ms  |
| `--duration-deliberate`                                               | 500ms  |
| `--duration-sweep`                                                    | 700ms  |
| `--shift-s`, `--shift-m`                                              | 8px, 16px |
| `--depth-scale`                                                       | 0.985  |
| `--ease-standard`, `--ease-enter`, `--ease-exit`                      | cubic-bezier |
| `--ease-spring-gentle`, `--ease-spring-snappy`                        | `linear()` springs |

Durations are plain properties: write `duration-(--duration-fast)` in markup. Only
`transform` and `opacity` animate. Nothing loops.

## Layout and stacking (tokens.css)

`--gutter`, `--toolbar-h`, `--tabbar-h`, `--rail-w`, `--shell-top`, `--shell-bottom`,
`--safe-area-top`, `--safe-area-right`, `--safe-area-bottom`, `--safe-area-left`.
Z-index: `--z-sticky`, `--z-chrome`, `--z-overlay`, `--z-modal`, `--z-popover`, `--z-toast`,
`--z-tooltip` (as `z-(--z-modal)`).

## Classes the shell provides

`beacon`, `pop-in`, `ping` (choreography, run by the host's `beacon(el)`), `numeric`,
`material-chrome`, `material-thick`.
