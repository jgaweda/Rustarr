# Status

Last updated: 2026-11-28 (first build session). Update this file at the end of every task.

## Summary

The backbone works end to end on a real machine: the `platform` host starts, an admin signs
up, enabling a module from a local catalog verifies, unpacks and starts it as its own
process, its routes are proxied with the caller's identity, its events reach browsers over
SSE, its nav and widgets appear in the manifest, and disabling it removes its code and keeps
its data. The module template compiles and is proven by `modules/demo`. The dashboard module
stores per-user layouts of every module's widgets.

The web shell, SDK and module web packages were first built, type-checked and run in a browser
on Linux on 2026-11-28 (see "Linux and browser verification" below). The first draft had five
defects, now fixed.

## Verified on 2026-11-28 (Windows 11, Rust 1.100.1, MSVC)

- `cargo test --workspace`: all green (about 137 tests).
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.
- `cargo xtask boundaries`: ok. `cargo xtask errors check`: ok (83 codes, 25 shared, L17).
- `cargo xtask pack`: builds `demo` and `dashboard` packs and `index.json`.
- A by-hand run of the real binary over HTTP (healthz, signed-out manifest, setup, enable
  demo and dashboard, proxied snapshot, default dashboard layout, nav, live SSE event,
  disable keeping only `data/`).
- Linux: see "Linux and browser verification" below.

## Tasks (`docs/platform/04-TASKS.md`)

| Task                                          | State            | Notes                                                                                                                                                                                                                                                                                                                                                                               |
| --------------------------------------------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| P0.1 workspace                                | done             | Layout per ARCH 2 plus `pf-core`, `pf-ipc` (L1, L2). License, `deny.toml`, toolchain file. Root `pnpm-workspace.yaml` covers `web/shell`, `web/packages/*`, `modules/*/web`.                                                                                                                                                                                                        |
| P0.2 tooling                                  | mostly           | `xtask`: new-module, boundaries, pack, keygen, sign, errors check/docs, brand-check, dev. `justfile` written (`just` not installed on the dev machine). Missing: gen-types, check-contract.                                                                                                                                                                                         |
| P0.3 wire types and contract                  | done             | `pf-core::wire`, `Module`, `ModuleCtx`, `ApiError`, `Clock`.                                                                                                                                                                                                                                                                                                                        |
| P0.4 SDK runtime                              | done             | `pf_sdk::run`, `/_hb/manifest                                                                                                                                                                                                                                                                                                                                                       | health | shutdown | settings`, identity extractors, migrations with newer-schema refusal, JSON logs, panic hook, demo module. Missing test: spawned-process shutdown exit code (covered indirectly by the host lifecycle test). |
| P0.5 pf-pack                                  | done             | Build, index, SHA-256, Ed25519, safe extraction, semver checks.                                                                                                                                                                                                                                                                                                                     |
| P0.6 host config, db, keys                    | done             |                                                                                                                                                                                                                                                                                                                                                                                     |
| P0.7 module manager                           | partial          | Enable (file:// catalogs), disable, purge, cascade (L10), supervision with 1/5/30 s backoff and failed after 5 in 10 min, boot without the source, `PF_DISABLE_MODULES`, dependency order, log capture, `shell.modules` progress. **Missing:** http(s) catalogs (needs pf-http), update with rollback, disk-space check, tests for crash restart and for permission-gated env vars. |
| P0.8 auth                                     | partial          | Setup, login, logout, me, sessions (sliding 30 days, hashed), bearer tokens (lookup), CSRF, roles, login rate limit, security headers. **Missing:** API token endpoints, trusted proxy header, route-level tests for expiry and rate limit through HTTP.                                                                                                                            |
| P0.9 proxy, hub, host API                     | mostly           | Proxy strips client `X-PF-*`, cookies and auth; streams; 503 when not running; refuses `_hb`. Hub with wildcards, last event, listeners, `resync` on lag. Host API: publish, listeners, health, notify, audit, widgets. **Missing:** role filtering of topics, tests for spoofed headers and SSE pass-through over HTTP.                                                            |
| P0.10 bus, poller, snapshots, health          | done             | Batching, `publish_if_changed`, `spawn_poller`, `Snapshot` with ETag/304 and `stale`, `Health`. Missing test: active vs idle interval with listener interest (poller unit test with paused time).                                                                                                                                                                                   |
| P0.11 settings, secrets, connections, pf-http | partial          | Settings done (typed, validated, `/_hb/settings`, host fronts `/api/settings/*`). Secrets, connections, pf-http not started.                                                                                                                                                                                                                                                        |
| P0.12 metrics                                 | not started      |                                                                                                                                                                                                                                                                                                                                                                                     |
| P0.13 jobs, notifications, audit              | partial          | Host tables, notify (dedupe) and audit; `GET /api/audit`. Jobs not started; no notification list endpoints yet.                                                                                                                                                                                                                                                                     |
| P0.14 manifest, gen-types, pf-dev             | partial          | `/api/shell/manifest` with role filtering (unit tested). gen-types, pf-dev, capture-fixtures not started (`cargo xtask dev` stands in).                                                                                                                                                                                                                                             |
| P0.15 CI, image, rename                       | not started      | Product naming is already centralised in `pf_core::wire::brand` and `web/packages/sdk/src/brand.ts`.                                                                                                                                                                                                                                                                                |
| P0.16 error codes and logging                 | partial          | Macros, catalogues, `errors check`, `docs/ERRORS.md`. Missing: request id forwarding into logs, rotation, log index, log endpoints, strict one-site rule (L17).                                                                                                                                                                                                                     |
| P0.17 capabilities                            | not started      | `kind`, `provides`, `consumes` exist in the manifest type; view packs start with no process.                                                                                                                                                                                                                                                                                        |
| M4 dashboard (P2.4)                           | backend done     | Pulled forward because the user asked for a dashboard. 27 tests. Web page written, unbuilt.                                                                                                                                                                                                                                                                                         |
| P1.x web                                      | written, unbuilt | See "Web" below.                                                                                                                                                                                                                                                                                                                                                                    |

## Linux and browser verification (2026-11-28, Linux, Rust 1.97, Node 22, pnpm 10)

- `cargo test --workspace`, clippy, fmt, `xtask boundaries`, `xtask errors check`: all pass.
- `pnpm install`, `svelte-check` (0 errors in shell and module packages), vitest (47 tests),
  production builds: pass. Shell 85 KB gzip, demo module about 30 KB, dashboard about 27 KB.
- Browser run (Chromium, real host, demo and dashboard packs): enable both; the shell loads the
  module bundles only after enable; the dashboard mounts the demo module's widget; disable
  removes the module's code, nav entry and assets and keeps `data/`; a deep link to a disabled
  module shows "Module is not installed". This is the module-loading spike (P1.1), passed.
- Fixed in that pass: relative data directory broke module spawn; the content security policy
  blocked the shell's boot script (now allowed by hash, L20 first item closed); SvelteKit 3
  configuration and aliases; wrong dependency versions (lockfile now committed); the dashboard
  module used the host accessor as an object.
- Not covered: setup and login screens in the browser, live event updates beyond first render,
  static (musl) module builds, signed catalogs.
- Defect found 2026-12-02: a module cannot start when the data directory path is long. The Unix
  socket path `<data>/modules/<id>/module.sock` must fit in SUN_LEN (108 bytes); error
  IPC-FS-001 "path must be shorter than SUN_LEN", surfaced as HOST-MOD-015. Fix: bind the
  socket under a short runtime directory (for example `/run/pf/<hash>/<id>.sock` or a short
  symlink) and keep the long path for data; add a test with a 150-character data directory.
- Still open: real Jost font files (the placeholder is rejected by browsers); `/_hb/` control
  routes should be renamed `/_pf/`; replace `$lib` with `#lib` subpath imports (SvelteKit 3
  deprecates the alias option); no CI yet (P0.15).

## Web (first draft, now verified as above)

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
- The indexer stack is written clean-room, with no code copied from the other Rust project (L14, owner decision 2026-11-28).

## Next tasks, in order

0. New owner requirements (L22, 2026-11-28) change the navigation and the media modules: sidebar and module menu (P1.6), module-scoped Settings views, the starr modules (Phase 4) and the games module (Phase 3G). Do the `pf-core` type changes and the sidebar before building more pages on the old rail and tabs.

1. P0.15 CI first: Rust checks, web check, test and build, and one browser scenario (enable demo and dashboard, load the shell, disable). Embed the shell in the release binary (P1.1).
2. Small fixes listed under "Still open" above (font, `/_pf/` rename, `#lib` imports).
3. Finish P0.7 (crash-restart test, update and rollback, permission env test) and P0.9 tests.
4. P0.11 (pf-http, secrets, connections), then P0.12, P0.13, P0.14, P0.16, P0.17.
5. Then Phase 2 modules (`system`, `docker`, `unraid`, `links`), each from the template.
