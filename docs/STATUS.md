# Status

Last updated: 2026-11-28 (first build session). Update this file at the end of every task.

## Summary

The backbone works end to end on a real machine: the `platform` host starts, an admin signs
up, enabling a module from a local catalog verifies, unpacks and starts it as its own
process, its routes are proxied with the caller's identity, its events reach browsers over
SSE, its nav and widgets appear in the manifest, and disabling it removes its code and keeps
its data. The module template compiles and is proven by `modules/demo`. The dashboard module
stores per-user layouts of every module's widgets.

The web shell, SDK and module web packages are **written but never built** (npm is blocked on
the machine used so far; `docs/DECISIONS.md` L16).

## Verified on 2026-11-28 (Windows 11, Rust 1.100.1, MSVC)

- `cargo test --workspace`: all green (about 137 tests).
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.
- `cargo xtask boundaries`: ok. `cargo xtask errors check`: ok (83 codes, 25 shared, L17).
- `cargo xtask pack`: builds `demo` and `dashboard` packs and `index.json`.
- A by-hand run of the real binary over HTTP (healthz, signed-out manifest, setup, enable
  demo and dashboard, proxied snapshot, default dashboard layout, nav, live SSE event,
  disable keeping only `data/`).
- **Not verified on Linux yet.** The Unix socket paths (`#[cfg(unix)]`) compile only there.
  The first Linux agent: run `cargo test --workspace` and fix what fails before anything else.

## Tasks (`docs/platform/04-TASKS.md`)

| Task | State | Notes |
| ---- | ----- | ----- |
| P0.1 workspace | done | Layout per ARCH 2 plus `pf-core`, `pf-ipc` (L1, L2). License, `deny.toml`, toolchain file. Root `pnpm-workspace.yaml` covers `web/shell`, `web/packages/*`, `modules/*/web`. |
| P0.2 tooling | mostly | `xtask`: new-module, boundaries, pack, keygen, sign, errors check/docs, brand-check, dev. `justfile` written (`just` not installed on the dev machine). Missing: gen-types, check-contract. |
| P0.3 wire types and contract | done | `pf-core::wire`, `Module`, `ModuleCtx`, `ApiError`, `Clock`. |
| P0.4 SDK runtime | done | `pf_sdk::run`, `/_hb/manifest|health|shutdown|settings`, identity extractors, migrations with newer-schema refusal, JSON logs, panic hook, demo module. Missing test: spawned-process shutdown exit code (covered indirectly by the host lifecycle test). |
| P0.5 pf-pack | done | Build, index, SHA-256, Ed25519, safe extraction, semver checks. |
| P0.6 host config, db, keys | done | |
| P0.7 module manager | partial | Enable (file:// catalogs), disable, purge, cascade (L10), supervision with 1/5/30 s backoff and failed after 5 in 10 min, boot without the source, `PF_DISABLE_MODULES`, dependency order, log capture, `shell.modules` progress. **Missing:** http(s) catalogs (needs pf-http), update with rollback, disk-space check, tests for crash restart and for permission-gated env vars. |
| P0.8 auth | partial | Setup, login, logout, me, sessions (sliding 30 days, hashed), bearer tokens (lookup), CSRF, roles, login rate limit, security headers. **Missing:** API token endpoints, trusted proxy header, route-level tests for expiry and rate limit through HTTP. |
| P0.9 proxy, hub, host API | mostly | Proxy strips client `X-PF-*`, cookies and auth; streams; 503 when not running; refuses `_hb`. Hub with wildcards, last event, listeners, `resync` on lag. Host API: publish, listeners, health, notify, audit, widgets. **Missing:** role filtering of topics, tests for spoofed headers and SSE pass-through over HTTP. |
| P0.10 bus, poller, snapshots, health | done | Batching, `publish_if_changed`, `spawn_poller`, `Snapshot` with ETag/304 and `stale`, `Health`. Missing test: active vs idle interval with listener interest (poller unit test with paused time). |
| P0.11 settings, secrets, connections, pf-http | partial | Settings done (typed, validated, `/_hb/settings`, host fronts `/api/settings/*`). Secrets, connections, pf-http not started. |
| P0.12 metrics | not started | |
| P0.13 jobs, notifications, audit | partial | Host tables, notify (dedupe) and audit; `GET /api/audit`. Jobs not started; no notification list endpoints yet. |
| P0.14 manifest, gen-types, pf-dev | partial | `/api/shell/manifest` with role filtering (unit tested). gen-types, pf-dev, capture-fixtures not started (`cargo xtask dev` stands in). |
| P0.15 CI, image, rename | not started | Product naming is already centralised in `pf_core::wire::brand` and `web/packages/sdk/src/brand.ts`. |
| P0.16 error codes and logging | partial | Macros, catalogues, `errors check`, `docs/ERRORS.md`. Missing: request id forwarding into logs, rotation, log index, log endpoints, strict one-site rule (L17). |
| P0.17 capabilities | not started | `kind`, `provides`, `consumes` exist in the manifest type; view packs start with no process. |
| M4 dashboard (P2.4) | backend done | Pulled forward because the user asked for a dashboard. 27 tests. Web page written, unbuilt. |
| P1.x web | written, unbuilt | See "Web" below. |

## Web (unverified)

Written to the plan (FE sections 2 to 5 and 8) but **never installed, built, type-checked or
tested**. Treat it as a careful first draft.

- `web/packages/sdk` (`@platform/web-sdk`): the module entry contract (FE 2.1), the typed host
  object with the added `widgets.mount` (L6), `definePage`/`defineWidget`, `liveQuery`
  runes wrapper, `defineErrors`/`pfError`, `brand.ts`, a fake host for tests, the Vite module
  preset `vite.module.ts`, Tailwind entry for modules (utilities only, no preflight).
- `web/packages/ui` (`@platform/ui`): `format.ts` with tests; Card, Button, Badge,
  StatusDot, Skeleton, EmptyState, ErrorState.
- `web/shell`: SvelteKit static SPA. API client, single EventSource with topic set and
  backoff, live-query cache, pure nav model with tests, module loader and `ModuleHost`, host
  object, app chrome (rail, section tabs, view tabs, top bar, phone bar), login and setup,
  Settings (generic settings form) and Settings, Modules (enable with permission confirmation,
  progress, disable with "Also delete data", unsigned banner), the catch-all module route.
- `templates/module/web` and its render `modules/demo/web`; `modules/dashboard/web` (grid,
  edit mode, add, remove, resize, move, save, reset; no drag yet).
- `themes.css` was rewritten (the design-asset one is built on daisyUI, which D9 bans);
  `--radius-sheet` replaces FE 5.2's `--radius-xl` (name taken by Tailwind's scale).

**First steps for an agent with npm access** (the web agent's list, condensed):

1. Package versions in every `package.json` are guesses (SvelteKit 3, Vite 8, Svelte 5,
   Tailwind 4, Vitest 5, TypeScript 6, `@sveltejs/vite-plugin-svelte`, `@lucide/svelte`).
   `pnpm install`, then fix majors.
2. Vite 8 (Rolldown): `build.rollupOptions` may need to be `rolldownOptions`; check that a
   module build gives `dist/entry.js` with a default export, one `assets/style.css`, and lazy
   chunks relative to `entry.js`. Check the TS preset import from a workspace package.
3. Tailwind 4: `theme(static)` / `theme(reference)` imports, `@source` through pnpm
   symlinks, `pointer-coarse:` (4.1+).
4. SvelteKit/Svelte APIs used: `$app/state`, `afterNavigate`, `goto` options, `kit.csp`
   hash mode, `svelte:boundary` (5.3+), `fromStore`.
5. Lucide icon names used: Ellipsis, AppWindow, AudioLines, House, Captions, Share2, X.
6. Fonts: copy `jost-*.woff2` (OFL) from the prior app into `web/shell/static/fonts/`.
7. Port the contrast, themes and fonts tests to the new tokens (P1.2).
8. Host-side contract items still open: L20 in `docs/DECISIONS.md` (CSP hash for the boot
   script is the one that will block the shell from loading at all).

Not written yet: command palette and shortcuts, view-transition classifier (P1.7),
standalone module dev harness, ESLint/Prettier configs, tests for client/events/live,
Playwright, service worker, gallery.

## Known gaps and risks

- `keys/catalog.pub` is empty, so every catalog is refused unless `PF_ALLOW_UNSIGNED=1`.
  Generate a key pair with `cargo xtask keygen --out <outside the repo>`, commit the public
  key, keep the secret as the CI secret `PF_SIGNING_KEY`.
- `cargo xtask brand-check` needs `PF_BRAND_DENYLIST` (the owner holds the list).
- Settings are read once at module start; the template's collector does not restart when the
  interval changes (comment in `templates/module/src/collector.rs`).
- `cargo fmt` formats `modules/demo` but not `templates/module` (excluded from the workspace);
  regenerating demo resets its formatting until `cargo fmt` runs (L13).
- oxidarr (L14) needs an owner decision on licensing before any code is copied.

## Next tasks, in order

1. On a machine with npm: install, build and test `web/`; fix it; embed the shell (P1.1 spike).
2. On Linux: run the Rust tests (Unix socket path), then P0.15 CI so every push is checked.
3. Finish P0.7 (crash-restart test, update and rollback, permission env test) and P0.9 tests.
4. P0.11 (pf-http, secrets, connections), then P0.12, P0.13, P0.14, P0.16, P0.17.
5. Then Phase 2 modules (`system`, `docker`, `unraid`, `links`), each from the template.
