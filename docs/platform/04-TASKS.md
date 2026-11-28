# 04. Task list

Execute in order. Rules are in `README.md` section 4. Each task has: what to build, the tests
that must exist, and an acceptance command or observable result. "Spec" points to the section
that defines the details; read it before starting the task.

Abbreviations: ARCH = `01-ARCHITECTURE.md`, FE = `02-FRONTEND.md`, MOD = `03-MODULES.md`.

## Phase map

| Phase | Outcome                                                                                                                               | Exit gate                                                                                                 |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| P0    | Backbone: host, SDK, packs, module manager, auth, CI, dev harness, image                                                              | The demo module installs on enable and is removed on disable; `just verify`, `isolation`, image all green |
| P1    | Shell and design system: module loading, navigation, tokens, motion, component library, module manager UI                             | Shell e2e and perf budgets green against the demo module                                                  |
| P2    | Server: `system`, `docker`, `unraid`, `dashboard`, `links`                                                                            | The app is a usable server and Unraid dashboard                                                           |
| P2B   | `share`: temporary file sharing by short link                                                                                         | Every security line in MOD M13 has a passing test                                                         |
| P3    | Media analytics: `plex`, `downloads`                                                                                                  | History accumulates; analytics pages match seeded expectations                                            |
| P3G   | `games`: browse every part of the game library                                                                                        | Every part browsable in the browser; read only except a guarded copy                                      |
| P4    | Starr modules: `movies`, `tv`, `music`, `books`, `indexers`, each with Library, Activity, Wanted, Settings                            | Each appears in the sidebar by name and keeps its own settings                                            |
| P4B   | `private`: Whisparr browse and download behind a space lock                                                                           | Every privacy rule has a passing test                                                                     |
| P5    | Flows (`convert`): the reference product parity under the media safety contract                                                       | Parity audit complete, every safety test green, owner sign-off                                            |
| P5B   | `subtitles` and `audio-tracks` as their own packs                                                                                     | Sidecars and added tracks go through the safety crate; alignment tests green                              |
| P6    | Hardening and release                                                                                                                 | Budgets, accessibility, backup, docs, Unraid template                                                     |
| P7    | Native media stack: staging and channels, then each arr feature set rewritten in Rust and promoted through shadow, canary and primary | Each stage gate in `08-NATIVE-MEDIA-STACK.md` met; arr applications retired one by one                    |

Every module task below includes its `module.json`, its web package under `modules/<id>/web`
and its pack building with `just pack <id>`. P2 modules are independent of each other after P1. P3, P4 and P5 are independent of each
other after P2.4. If several workers are available, they can run in parallel, one module each.

---

## Phase 0: backbone

### P0.1 Workspace skeleton

- Create the repository layout in ARCH section 2 with empty crates that compile. Root
  `Cargo.toml` with `[workspace.dependencies]`, `[workspace.lints]` (ARCH section 15),
  `rust-toolchain.toml` (stable, with the `x86_64-unknown-linux-musl` target),
  `pnpm-workspace.yaml`, `.gitignore`, `deny.toml`, license file (GPL-3.0-or-later, same as
  the prior app), and copy `docs/platform/` in **except** `reference-private/07-REFERENCE-PARITY.md` and `reference-private/`, which are private
  reference material and stay out of the product repository (ARCH section 21).
- Accept: `cargo build --workspace` succeeds.

### P0.2 Tooling

- `justfile` with every target in ARCH section 15 (targets for parts that do not exist yet
  print "nothing to do" and exit 0). `xtask` crate with `boundaries` implemented and
  `gen-types`, `new-module`, `pack`, `sign`, `check-contract` as stubs. `xtask brand-check`
  implemented (ARCH 21.3): deny list read from the `PF_BRAND_DENYLIST` secret or a local file
  outside the repository, scanning files, history, binaries, packs and web bundles, failing
  closed when the list is missing.
- Tests: `brand-check` finds a planted term in a file, in a commit message, in a binary's
  strings and in a web bundle, prints the location without the term, and fails without a list.
  `xtask boundaries` has unit tests with fake metadata documents: a module depending
  on another module fails; `pf-host` depending on a module fails.
- Accept: `just verify` passes. Adding a module crate as a dependency of `pf-host` makes
  `just lint` fail (try it, then revert).

### P0.3 `pf-sdk`: wire types and contract

- `pf-sdk::wire` (no runtime dependencies): manifest types from ARCH 3.5 and 3.6, host API
  payloads (ARCH 3.4), `BusEvent`, `Role`, the error envelope. `pf-sdk` proper: `Module`
  trait, `ModuleCtx`, `Migration`, `ApiError`, `Clock` (real and fake). Start from
  `reference/sdk_proto/src/main.rs`.
- Tests: wire types round-trip through JSON; `ApiError` renders the envelope and status; fake
  clock advances.
- Accept: `cargo nextest run -p pf-sdk`.

### P0.4 `pf-sdk`: runtime

- `pf_sdk::run` per ARCH 3.2: environment, module database with `open_db` and `run_migrations`
  from the prototype, router with `/_hb/manifest`, `/_hb/health`, `/_hb/shutdown`, Unix socket
  bind (0600), identity extractors from `X-PF-*` headers, graceful shutdown, JSON logs.
  A `HostClient` trait with the real implementation (HTTP over `PF_HOST_SOCKET`) and an
  in-memory fake in `pf-testkit` that records calls.
- Create `modules/demo`: the prototype's demo module on the real SDK, with one migration, one
  poller-style task, one nav entry with one route. It is used by host tests and e2e only and
  is excluded from release catalogs.
- Tests: a spawned `pf-mod-demo` answers `/_hb/manifest` on its socket; migrations run once;
  shutdown stops the background task and exits 0; a database from a newer module version is
  refused with a clear error; identity headers map to roles.
- Accept: `cargo nextest run -p pf-sdk -p pf-mod-demo`.

### P0.5 `pf-pack`: pack format, catalog, signature

- ARCH 3.5: build a pack from a module directory, read and validate `module.json`, generate
  `index.json`, sign and verify with Ed25519, SHA-256 verification, safe extraction (reject
  absolute paths, `..`, links, oversize). `cargo xtask pack [id]` and `cargo xtask sign`.
- Tests: round trip pack then extract; each unsafe archive entry is rejected; a changed byte
  fails the checksum; a changed index fails the signature; `host_api` range checks with
  `semver`.
- Accept: `cargo nextest run -p pf-pack`; `just pack demo` writes a pack and an index into
  `target/packs/`.

### P0.6 `pf-host`: configuration, database, binary, health probe

- Typed `Config` from ARCH section 11, `tracing` setup, host database with the host tables
  (ARCH section 5), master secret key and per-module key derivation, `GET /healthz`, graceful
  shutdown.
- Tests: config parsing (defaults, invalid bind address is a clear error); key file created
  with mode 0600; derived keys differ per module and are stable.
- Accept: `cargo run -p pf-host` with a temp `PF_DATA_DIR`, then `curl -f localhost:8484/healthz`.

### P0.7 `pf-host`: module manager

- ARCH section 4 in full, starting from `reference/host_proto/src/lib.rs`: catalog fetch and
  verification (HTTP and `file://`), enable, disable with and without data, supervision and
  restart backoff, boot restart of installed modules without network, update with rollback,
  `PF_DISABLE_MODULES`, dependency ordering, log capture, progress events on `shell.modules`.
  Endpoints (admin): `GET /api/shell/catalog`, `PUT /api/shell/modules/{id}` (enable),
  `DELETE /api/shell/modules/{id}?purge=`, `POST /api/shell/modules/{id}/{restart|update}`,
  `GET /api/shell/modules/{id}/logs`.
- Tests (using the demo pack): port `enable_installs_and_disable_removes`; disable with purge
  removes the data directory; a crash is restarted and five crashes give `failed`; installed
  modules start on boot with the source unreachable; an unsigned catalog is refused unless
  `PF_ALLOW_UNSIGNED=1`; an incompatible `host_api` is refused before download; update
  failure rolls back; a module without `docker_socket` permission does not receive
  `PF_DOCKER_HOST`; disabling a dependency lists and disables dependents.
- Accept: `cargo nextest run -p pf-host modules`.

### P0.8 `pf-host`: authentication

- ARCH section 8 in full: setup, login, logout, sessions, API tokens, CSRF header check,
  roles, login rate limit, security headers, optional trusted proxy header. All `/api/*`
  except `/api/auth/*` require a user.
- Tests: setup only works once; wrong password; rate limit with the fake clock; expired
  session; cookie flags; non-GET without `X-PF-Request` is 403; mismatched `Origin` is 403;
  viewer on an admin route is 403; bearer token works and updates `last_used_at`; proxy header
  ignored from an untrusted peer.
- Accept: `cargo nextest run -p pf-host auth`.

### P0.9 `pf-host`: proxy, event hub, host API

- The proxy from the prototype, completed: strips client `X-PF-*` headers and adds the
  authenticated identity, streams bodies both ways (SSE from a module must pass through
  unbuffered), 503 while a module is not running, refuses `_hb` paths, 30s upstream timeout
  except for streaming responses.
- The hub (ARCH 6.1): `GET /api/events` with topic filters, wildcards, role filtering,
  keep-alive, `resync` on lag, last event per topic, listener interest tracking.
- The host API socket (ARCH 3.4) with per-module tokens. A module may publish only topics
  under its own id.
- Tests: identity headers cannot be spoofed by a client; a module's SSE stream arrives
  incrementally; publish from the demo module reaches a browser subscriber; publishing
  another module's topic is refused; filter and wildcard; lag gives `resync`; a new subscriber
  receives the last event; a wrong module token is 401.
- Accept: `cargo nextest run -p pf-host proxy events hostapi`.

### P0.10 `pf-sdk`: event bus, poller, snapshots, health

- `EventBus` over the host client with `publish_if_changed` and batching, `subscribe`,
  `listeners`. `Snapshot<T>`, `PollSpec`, `spawn_poller` (ARCH 6.2). `Health` with push on
  change. Snapshot response wrapper with `ETag`.
- Tests with the fake clock and the fake host: active and idle intervals follow listener
  interest; an error keeps the old snapshot, reports degraded, backs off, recovers; cancel
  stops the task; `stale` flag; `If-None-Match` returns 304; identical payloads are published
  once.
- Accept: `cargo nextest run -p pf-sdk poll bus`.

### P0.11 `pf-sdk`: settings, secrets, connections, outbound HTTP

- ARCH 6.4 and section 9: `Settings`, `Secrets` (key from `PF_MODULE_KEY`), `Connections`,
  the `/_hb/settings` and `/_hb/connections` control routes, `Module::test_connection`
  dispatch, `pf-http`. Host public routes `/api/settings/{module}` and `/api/connections*`
  forwarding to the right module.
- Tests: typed round trip; secret ciphertext differs per write; wrong key fails clearly;
  `SecretString` never prints; setting validation; secret fields never appear in responses;
  test-before-save does not persist; URL validation; a connection change publishes
  `<module>.connections`; retry on 503 for GET only; circuit breaker opens and closes.
- Accept: `cargo nextest run -p pf-sdk settings secrets connections -p pf-http`.

### P0.12 `pf-sdk`: metrics

- ARCH 6.3 inside the SDK: buffered writer, counter delta logic, rollup, retention,
  `/_hb/metrics/query`. Host route `/api/metrics/query` forwards by series prefix.
- Tests: gauge and counter writes; counter reset; rollup of a known series gives exact min,
  max, sum, count; retention deletes only old rows; query picks the right table for 1h, 7d and
  1y ranges and returns at most `points` buckets; counter rate maths; a query for a module
  that is not installed is 404 `module_not_installed`.
- Accept: `cargo nextest run -p pf-sdk metrics`.

### P0.13 Jobs, notifications, audit

- SDK: `Jobs`, the runner, `JobHandle`, boot recovery, `/_hb/jobs` (ARCH 6.5). Host:
  `/api/jobs` fan-out with a 2s per-module timeout, notifications and audit tables and
  endpoints, the `notify`, `audit` and `health` host API calls, health aggregation at
  `GET /api/shell/health`.
- Tests: concurrency limit; cancel reaches the handler; progress throttling; boot recovery
  for resumable and non-resumable kinds; retry; the fan-out tolerates one slow module;
  notification dedupe; health `down` raises exactly one notification; an audit row carries
  the forwarded user.
- Accept: `cargo nextest run -p pf-sdk jobs -p pf-host notify audit`.

### P0.14 Manifest, type generation, dev harness, fixtures script

- `GET /api/shell/manifest` (ARCH section 7) assembled from the cached runtime manifests of
  running modules, with per-user filtering, plus `modules` (installed) and their web asset
  base URLs. `cargo xtask gen-types` exports host types to `web/shell/src/lib/api/generated/`
  and each module's types to `modules/<id>/web/src/generated/`; `just check-gen`.
- `pf-dev` (ARCH section 13).
- `cargo xtask capture-fixtures <service>` for unraid, plex, sabnzbd, nzbget, qbittorrent,
  transmission, sonarr, radarr, lidarr, prowlarr, docker. It reads URLs and keys from the
  environment, calls only read endpoints, redacts (keys, tokens, IPs, hostnames, user names,
  serials, file paths to placeholders), and writes `fixtures/<service>/<name>.json`.
  `fixtures/NEEDS_CAPTURE.md` lists what is still synthetic.
- Tests: the manifest hides admin-only entries from a viewer, omits empty spaces, and changes
  when the demo module is enabled and disabled; redaction functions are unit tested.
- Accept: `just check-gen` passes; `cargo run -p pf-dev -- --module demo` serves a manifest
  containing the demo module.

### P0.15 CI, image, isolation check, rename hook

- GitHub Actions workflows (ARCH section 15) including `isolation` and the release `packs`
  job, `deploy/Dockerfile` (ARCH section 16) with `cargo-chef`, the `:bundled` variant, a
  compose file, the Unraid template, the promote workflow (`dev` to `main`).
- All product naming comes from one constant set (`pf_sdk::wire::brand`) and one web file.
  Document the rename steps in `docs/RENAME.md`.
- Budget harness `pf-dev/tests/budgets.rs` (ARCH section 14) with the host and demo module
  budgets implemented.
- Accept: all CI jobs green on the pushed commit; `docker run` of the base image, then
  `curl /healthz`, then `ls /config/modules` is empty.

### P0.16 Error codes and logging

Do this task right after P0.3 in practice (the macros are needed by everything); it is listed
here so the full logging pipeline can be tested end to end. From P0.3 onward every new
fallible function uses `pf_err!`.

- `pf-sdk::errors` from `reference/errors_proto/` (replace the test-only executor with
  tokio). `ApiError` built from `PfError`. `cargo xtask errors check` and `errors docs`
  (ARCH 17.1). The tracing setup, JSON sink, rotation, in-memory ring, `pf_log_index`,
  request id creation and forwarding, runtime level changes, the panic hook (ARCH 17.2).
  Host endpoints: `GET /api/shell/logs` (search and live tail over SSE), `GET /api/shell/errors`
  (catalogue), `GET /api/shell/errors/summary`, `POST /api/shell/client-log`,
  `GET /api/shell/diagnostics` (admin). Convert all code written so far to coded errors.
- Tests: ARCH 17.5 in full, with the demo module as consumer and a second demo provider.
- Accept: `cargo xtask errors check` passes; `docs/ERRORS.md` is generated and current;
  `cargo nextest run errors logging`.

### P0.17 Pack kinds, capabilities and peer calls

- ARCH section 18: `kind`, `provides` and `consumes` in manifests; `view` and `tool` packs in
  the module manager (no process; static nav from `module.json`); SDK `ctx.caps`; host API
  `GET /v1/cap/...` and `/v1/cap/demand`; public `/api/cap/<capability>/...` with fan-out and
  merge; demand-driven collection; enable and disable prompts for missing or last providers;
  catalog bundles. `pf-sdk::caps` with the first contract types.
- Demo packs for tests: `demo-provider-a`, `demo-provider-b` (services providing
  `demo.items`), `demo-view` (a view consuming it).
- Tests: a view installs with no process and its assets are served; a consumer sees zero, one
  and two providers; merged lists tag the provider; an undeclared capability call is refused;
  demand goes to zero when the last consumer is disabled and the provider stops collecting;
  disabling the last provider of a required capability warns; one request id spans consumer
  and provider logs; a slow provider does not block the merged response beyond its timeout.
- Accept: `cargo nextest run -p pf-host caps -p pf-sdk caps` and `just e2e -- caps`.

**P0 exit gate:** on a fresh data directory there is no module on disk. Enabling the demo
module through the API installs it, adds its nav entry and serves its routes. Disabling it
removes its process, code, nav entry and routes, and keeps its data. Re-enabling restores its
previous data.

---

## Phase 1: shell and design system

### P1.1 Web workspace and the module-loading spike

This task proves the front-end half of decision D3 before anything is built on it.

- `web/shell` (SvelteKit static SPA, Tailwind 4, ESLint, Prettier, Vitest node and jsdom
  projects, Playwright config that starts `pf-dev`, the Vite proxy for `/api` and `/m`),
  embedded in the host (ARCH section 10). `web/packages/sdk` with the types in FE 2.1,
  `definePage`, `defineWidget`, the Vite module preset and the dev harness. A minimal host
  object, `module-loader.ts` and `ModuleHost` (FE 2.2 and 2.3).
- `modules/demo/web`: one page and one widget, built by `cargo xtask pack` into the pack.
- Tailwind check (02-FRONTEND 2.1): the demo module's CSS is built with the verified
  reference recipe. Tests: its output defines no theme variables and reads `var(--token)`;
  a collision test lists every token name in `tokens.css` and fails if the class it generates
  already exists in Tailwind's default utilities with a different meaning (the `rounded-l`
  case).
- Tests: Playwright against `pf-dev --module demo`: the demo page renders through
  `ModuleHost`; network log shows `/m/demo/<version>/entry.js` is requested only after the
  module is enabled; after disabling, the URL shows "Module is not installed" and the asset
  URL returns 404; a module whose `mount` throws shows the shell error state. Rust tests for
  SPA fallback, module asset serving, traversal rejection and cache headers. A build check
  that the shell bundle contains no string from the demo page.
- Accept: `just verify` and `just e2e -- spike`. **If the spike cannot be made to work as
  specified, stop and report; do not continue to P1.2.**

### P1.2 Tokens, themes, base styles

- `styles/tokens.css`, `themes.css`, `base.css`, `motion.css` per FE section 5 and 6.1.
  Port the type scale and motion tokens from the prior app `src/lib/styles/tokens.css`, the font
  setup from `fonts.css`, and the reduced-motion collapse from `base.css`. Publish the token
  list as the `web_api` 1.0 CSS contract in `web/packages/sdk/TOKENS.md`.
- Tests: port `contrast.test.ts` and cover every text and status colour on every surface in
  both themes; port `fonts.test.ts` and `themes.test.ts`; a test that every token named in
  `TOKENS.md` is defined in both themes.
- Accept: `pnpm -C web/shell test src/lib/styles`.

### P1.3 API client, event stream, live queries

- FE section 3.1 to 3.3 in the shell, exposed through the host object, with the store
  contract and the runes wrapper in `@platform/web-sdk`. Formatters in `@platform/ui/format`.
- Tests: error envelope parsing; 401 redirect; CSRF header on non-GET; topic set changes
  reconnect once (debounced); `resync` refreshes; a live query cache hit renders
  synchronously; eviction after 5 minutes (fake timers); a module's entries are cleared when
  it is disabled; formatters (bytes, rates, durations, locale).
- Accept: `pnpm -C web/shell test src/lib/api` and `pnpm -C web/packages/ui test format`.

### P1.4 `@platform/ui`, part 1

- Layout, Actions, Inputs and Display groups from FE section 7, and a gallery app
  (`web/packages/ui/gallery`, served by the shell at `/settings/dev/gallery` in dev builds).
- Tests: one Testing Library test per component covering keyboard use and states; Playwright
  screenshot of each gallery section in dark and light.
- Accept: `pnpm -C web/packages/ui test` and the gallery screenshots committed.
- Primitives spike (02-FRONTEND 7.1): dialog, menu and select built from the two candidate
  libraries, vendored, compared on bundle size, keyboard behaviour against the contract
  tables and patching effort. Pick one, vendor it with its licence, create
  `THIRD-PARTY-NOTICES.md`, and record the result in `docs/STATUS.md`.

### P1.5 `@platform/ui`, part 2

- Data, Overlays and Connections groups. `DataTable` virtualization. `Form` generated from
  `SettingSpec`. `ConnectionForm` generated from `ConnectionKind`. Overlays render through
  the host object so stacking and focus are shared.
- Tests: `DataTable` renders 10,000 rows with under 60 row nodes in the DOM, sorts, keeps
  focus; dialog focus trap and escape; sheet on phone and desktop; secret field never shows a
  stored value; connection form posts test-before-save.
- Accept: `pnpm -C web/packages/ui test`.
- Every interactive component in 02-FRONTEND 7.1 has its keyboard and semantics contract
  table in its test file, derived from the matching APG pattern, and the tests drive it by
  keyboard only. The shared layer stack works across a shell layer and a module bundle's
  layer (test with the demo module). The web boundary check rejects a bare import of a
  vendored package.

### P1.6 Shell and navigation

- `AppShell`, `Sidebar` (groups, module items, nested views, collapse to an icon rail),
  `ViewTabs` (tablet and phone), `TopBar`, `MobileTabBar`, badges, health dots, remembered
  state, keyboard shortcuts (FE section 4, owner requirement 2026-11-28). The shell supplies the
  generated module Settings view (FE 4.5) and renders `NavView.standard` views with the standard
  icons and order. The current rail and tab row in `web/shell` are replaced. Boot flow: manifest load,
  redirect to setup or login, theme and `data-space` on `<html>`. The manifest refetches on
  `shell.manifest` events so enabling or disabling a module updates the nav live.
- Tests (Vitest): nav model built from a manifest (ordering, overflow, hidden empty spaces,
  role filter, route matching with params). Playwright against `pf-dev`: click through groups
  and modules; selection changes on the next frame; disabling the demo module removes its
  tab without a reload; keyboard navigation; phone viewport shows the bottom bar.
- Accept: `just e2e -- shell`.

### P1.7 Motion system

- In `@platform/ui/motion`: port `motion.ts`, the arrival window and Beacon from the prior app
  (`src/lib/motion.ts`, `styles/choreography.css`), and build the telemetry primitives in FE
  section 6.3. In the shell: port `NavigationProgress`, `RouteSkeleton`
  (`components/shell/route-skeleton.ts`), `view-transitions.ts` and `styles/navigation.css`,
  and build `transitions.ts` with the classification table in FE section 6.2, the ink
  elements and the `data-heavy` exclusion. The module page mount happens inside the view
  transition callback.
- Add a "Motion" page to the gallery with a slow-motion switch and a reduced-motion switch,
  as in `motion-mock.html`.
- Tests: the classifier is a pure function `classify(from, to, manifest) -> NavKind` with a
  table test covering every row of FE section 6.2 and browser back; no entrance animation on
  hard load; reduced motion registers no transform animations; ticker skips tiny changes and
  hidden tabs; the arrival window closes after 600 ms; a transition between two demo pages
  runs with the page mounted before the new snapshot.
- Accept: `pnpm -C web/packages/ui test motion`, `pnpm -C web/shell test src/lib/shell`, and
  a by-hand comparison with `design-assets/motion-mock.html` (note any difference in the commit
  body).

### P1.8 Module manager UI, settings, notifications, command palette, charts

- Settings, Modules: two lists, **Installed** and **Available** (from the catalog). An
  available module shows name, description, size and permissions; "Enable" opens a
  confirmation that lists the permissions, then shows download and install progress from
  `shell.modules`, with a Beacon on success. An installed module shows version, health,
  memory, uptime, logs, "Update", "Restart", and "Disable" with a "Also delete data" checkbox.
  A banner appears while `PF_ALLOW_UNSIGNED` is set.
- First-run flow after admin setup: a "Choose your modules" step listing the catalog, nothing
  preselected.
- Connections (grouped by installed module), the module Settings view generated by the shell (module-scoped, FE 4.5), Users and tokens,
  Appearance (theme, density, space order), About. Notification bell and list. Activity page
  (audit log and jobs). Command palette (FE section 4.2). Chart components (FE section 7)
  including the lazy uPlot wrapper.
- Tests: enable and disable the demo module from the UI as admin, including progress and the
  permission dialog; a viewer cannot see the Modules page; an install failure shows the
  reason and leaves the module "Available"; palette finds a nav entry and navigates; charts
  render from fixture series and expose an `aria-label`.
- Accept: `just e2e -- modules settings palette`.

### P1.9 PWA and front-end budgets

- Service worker and manifest (port the prior app's `src/lib/pwa`). The worker caches the shell and
  immutable assets, and `/m/<id>/<version>/*` on first use; entries of a disabled module are
  purged on the `shell.manifest` event. `web/shell/perf/*.spec.ts` measuring every budget in
  FE section 9 that the shell and the demo module can exercise.
- Accept: `just e2e -- perf` green; budget numbers printed in the CI log.

**P1 exit gate:** shell e2e and perf specs green; gallery screenshots reviewed in both themes;
the module-loading spike tests still pass.

---

## Phase 2: server

Packaging for phases 2 to 4: build each area as the packs listed in MOD "Pack decomposition".
The backend task of an area builds its service pack and the capability contracts it provides
(types in `pf-sdk::caps`). The front-end task builds one `view` pack per view. A task is done
only when each of its packs can be enabled alone and shows a clear empty state when a
required capability has no provider. Every function added uses coded errors (ARCH section 17).

### P2.1 `pf-procfs`

- Pure parsers and rate maths for every file in MOD M1. Fixture text files under
  `fixtures/procfs/` (take real samples from the build machine and add edge cases by hand).
- Accept: `cargo nextest run -p pf-procfs` with the tests listed in MOD M1.

### P2.2 `system` module, backend

- MOD M1: collector, snapshot, metrics, endpoints, threshold alerts, health.
- Accept: `just test-mod system`; `pf-dev --module system` shows changing numbers from
  `/api/m/system/stats` and `/api/metrics/query?series=system.cpu`.

### P2.3 `system` module, front end

- Server, Overview page and the seven widgets. Mock handlers from fixtures.
- Tests: page states (loading, stale, error); tiles tick on events; chart range switch.
- Accept: `just test-mod system` and `just e2e -- system`.

### P2.4 `dashboard` module

- MOD M4 and FE section 8, backend and front end, including edit mode and the default layout.
- Tests: MOD M4 list; e2e add, resize, reorder by keyboard, remove, reload persists; a widget
  that throws shows the error tile and the others keep working.
- Accept: `just test-mod dashboard` and `just e2e -- dashboard`.

### P2.5 `docker` module

- MOD M2, backend then front end. `DockerApi` trait with a fake.
- Accept: `just test-mod docker`, `just e2e -- docker`. By hand on a machine with Docker:
  the list matches `docker ps -a`.

### P2.6 `unraid` module: fixtures and client

- MOD M3 steps 1 to 4: query files, schema validation test, client, capability probe,
  `test_connection`. Synthetic fixtures if the owner's capture is not available yet.
- Accept: `cargo nextest run -p pf-mod-unraid upstream`.

### P2.7 `unraid` module: collectors, store, endpoints

- Normalize to the domain model, collectors, metrics, parity state machine and history,
  alert mirroring, VM actions behind the setting.
- Accept: `just test-mod unraid` with the tests listed in MOD M3.

### P2.8 `unraid` module: front end

- Array (three views), Shares, VMs, Alerts pages, the Overview cards and the six widgets.
- Accept: `just e2e -- unraid`.

### P2.9 `links` module

- MOD M9, backend and front end.
- Accept: `just test-mod links`, `just e2e -- links`.

### P2.10 Phase check

- Default dashboard looks right with all P2 modules on and with each one off. Update
  `fixtures/NEEDS_CAPTURE.md`. Run the full budgets (ARCH section 14, FE section 9).
- Accept: `just verify`, `just isolation`, `just e2e` green. A short `docs/STATUS.md` lists
  what is verified against live services and what is fixture-only.

**P2 exit gate:** the owner can install the image on Unraid and use it as the server dashboard.

---

## Phase 2B: file sharing

### P2B.1 Public routes (host)

- ARCH 18.6: `public_routes` and the `public_http` permission, unauthenticated forwarding
  with host-side rate limiting, prefix validation, the optional `PF_PUBLIC_BIND` listener.
- Tests: an undeclared path still requires sign-in; a declared prefix is reachable without a
  session and carries no identity headers; overlapping or reserved prefixes are refused at
  install; the public listener serves nothing else (every `/api` path is 404 there); rate
  limit applies before the module is called.
- Accept: `cargo nextest run -p pf-host public`.

### P2B.2 `share`: store, links, expiry, public download

- MOD M13 backend: store, chunked uploads, links, sweeper, reconciliation, drop folder,
  browsable roots with the read-only browser, reference and copy links from connected shares,
  on-the-fly zip,
  public routes, password, quotas, download log.
- Accept: `just test-mod share` with every test listed in MOD M13.

### P2B.3 `share`: front end

- The Share page with the drop zone and the "Choose from server" share browser, the public
  link page, the two widgets, QR codes (generated in the browser
  with a small own implementation or an approved tiny dependency).
- Accept: `just e2e -- share`: upload a file, open the link in a signed-out browser context,
  download it, advance the clock past expiry, and see the same 404 as for an unknown code.

---

## Phase 3: media analytics

### P3.1 `plex`: client and normalization

- MOD M5: client, DTOs, `normalize` for sessions, libraries, bandwidth. Reuse fixtures from
  the prior app `src/lib/server/plex/__fixtures__`.
- Accept: `cargo nextest run -p pf-mod-plex normalize upstream`.

### P3.2 `plex`: session state machine and store

- The pure `step` function, the effects applier writing `plex_plays`, start-up recovery.
- Accept: `cargo nextest run -p pf-mod-plex tracker` with every sequence in MOD M5.

### P3.3 `plex`: collectors, statistics, endpoints, backfill job

- Accept: `just test-mod plex`; aggregation tests on a seeded table with known answers.

### P3.4 `plex`: front end

- Five views, overview strip, widgets. `pf-dev --module plex --seed` generates 90 days of
  plays for realistic pages.
- Accept: `just e2e -- plex`.

### P3.5 `downloads`: adapters

- MOD M6: the trait and one adapter at a time, in the order the owner uses them (default:
  SABnzbd, qBittorrent, NZBGet, Transmission; Deluge only on request). One commit per adapter.
- Accept per adapter: `cargo nextest run -p pf-mod-downloads <adapter>`.

### P3.6 `downloads`: collectors, completion tracking, rollups, endpoints

- Accept: `just test-mod downloads`.

### P3.7 `downloads`: components, settings section and optional views

- No standalone pages by default (`02-FRONTEND.md` 4.6). Build, in `web/packages/media-ui`, the
  queue detail rows, history rows and the Analytics tab; the scoping by download id with
  category fallback; the Download clients settings section (contributed through
  `settings.section` with `targets`); detection from a source application's client list. Build
  the five widgets and the optional standalone view packs last.
- Accept: `just e2e -- downloads`: with the demo media module and a fake client, the Activity
  view shows queue rows with client details, an Analytics tab with data, and no Downloads entry
  exists in the sidebar until the optional view pack is enabled.

**P3 exit gate:** running `pf-dev --all --seed --speed 60` for two minutes produces plays and
completed downloads that appear in history and in the charts.

---

## Phase 4: starr modules

Specification: `03-MODULES.md` M7, `02-FRONTEND.md` 4.4 and 4.5. One module per kind, built from
one template and a shared client crate, each with the menu Library, Activity, Wanted, Settings.

### P4.1 Shared pieces

- `pf-arr-client` (pure crate): client, DTOs and normalization for Radarr, Sonarr, Lidarr and
  Readarr, the unified model, capability handling for the prior app's compatible API.
- `web/packages/media-ui`: poster grid, table, calendar mode, add-new sheet, queue, history,
  blocklist and wanted tables, statistics header (used by every starr module, bundled into each).
- Accept: `cargo nextest run -p pf-arr-client`; `pnpm -C web/packages/media-ui test`.

### P4.2 `movies` module (Radarr source): backend

- Collectors, capabilities (`media.*` for movies), settings, connections, actions (admin,
  audited), endpoints, metrics. Streamed library statistics.
- Accept: `just test-mod movies`, including the memory-bound test for a large library list.

### P4.3 `movies` module: front end and menu

- Views Library, Activity (Queue with download details, History, Blocklist, Analytics: see
  `02-FRONTEND.md` 4.6), Wanted and the generated Settings view (Connections, Download clients,
  Display, Alerts, Source, About). Shows in the sidebar as "Movies". Settings persist across disable and
  enable (test), and "Delete data" removes them.
- Accept: `just e2e -- movies`: enable the module, see "Movies" in the sidebar with its four
  views, change a setting, disable, enable, and the setting is still there.

### P4.4 `tv` module (Sonarr source)

- Same template and shared pieces. Series, seasons and episodes in the Library view; season
  pack and episode specifics in Activity and Wanted.
- Accept: `just test-mod tv` and `just e2e -- tv`.

### P4.5 `music` (Lidarr) and `books` (Readarr)

- Same template. Artists and albums; authors and books.
- Accept: `just test-mod music books` and `just e2e -- music books`.

### P4.6 `indexers` module (Prowlarr source)

- Views Indexers, Activity, Settings; `indexer.stats` capability.
- Accept: `just test-mod indexers` and `just e2e -- indexers`.

### P4.7 The prior app interop check

- Run the prior app from its source (or use recorded responses from its compat routes),
  add it as `sonarr` and `radarr` connections of the TV and Movies modules, and record which
  endpoints respond. Add fixtures under `fixtures/prior-app/`. Open issues in the prior app for
  any missing endpoint the pages need; do not special-case it in the platform beyond
  capability detection.
- Accept: a section in `docs/STATUS.md` with the endpoint support table.

---

## Phase 3G: games

Specification: `03-MODULES.md` M14. Independent of the starr modules; can run in parallel after
Phase 1. Needs `pf-media-safety` (P5.3) only for the guarded copy action, which is built last.

### P3G.1 Scanner, hashing, catalog

- Roots, quick pass, hashing pass, archive and disc-header readers in Rust, system detection
  tables, game grouping. Test vectors from the prior app's fixtures.
- Accept: `cargo nextest run -p pf-mod-games scan hash detect`, including the 200,000-file test.

### P3G.2 DATs, BIOS, emulators, media, frontend data

- DAT parsing and matching, BIOS requirements and status, emulator and core detection, media
  and frontend data discovery, duplicates.
- Accept: `just test-mod games`.

### P3G.3 Front end

- Games (browse by each part, virtualised), Activity, Wanted, generated Settings.
- Accept: `just e2e -- games`: browse every part of a generated library in the browser.

### P3G.4 Providers and guarded copy

- `games-meta-<provider>` packs (on demand). `games.copy` through `pf-media-safety`.
- Accept: the copy-never-overwrites and crash-injection tests; provider packs tested against
  mock servers.

---

## Phase 4B: private

### P4B.1 Fixtures and source facts

- Settle every "not confirmed" item in MOD M10 from captures (`cargo xtask capture-fixtures whisparr`, `stash`) or from the Whisparr and Stash source: base path, auth header, command
  names, routes of the unread controllers, image authentication. Record them in
  `fixtures/whisparr/README.md`. Extract `pf-arr-client` as a pure library crate shared with
  the starr modules.
- Accept: fixtures for Whisparr version 3 cover every route the module uses, read from the
  owner's instance or from the `Whisparr-Eros` source; anything still unknown is listed in
  `fixtures/NEEDS_CAPTURE.md`.

### P4B.2 Space lock (host)

- Per-space lock as a host feature (README improvement list, reusable): lock policy in the
  manifest, server-side lock state per session, re-authentication endpoint, inactivity
  timeout, the "Show private modules" setting gating catalog visibility, role-filtered topics.
- Tests: MOD M10 privacy rules 1 to 3 at the host level.
- Accept: `cargo nextest run -p pf-host lock`.

### P4B.3 `private`: sources, collectors, endpoints

- `PrivateSource` for Whisparr version 3 (the owner's version). Version 2 is not part of this
  task; optional Stash
  client; cache, favorites, endpoints, commands.
- Accept: `just test-mod private`, including every privacy test in MOD M10.

### P4B.4 `private`: front end

- The six views, discreet mode, the panic shortcut, the add sheet, no-store images.
- Accept: `just e2e -- private`, including a test that the dashboard gallery, the command
  palette and the notification list contain nothing from this module.

---

## Phase 5: flows (convert)

Specification: `05-CONVERT.md` (CONV). Order matters: safety first, then the engine, then
elements, then automation. No task may add a library write outside `safety`.

### P5.0 Parity table and running-copy audit (blocking)

The documentation audit is done: `reference-private/07-REFERENCE-PARITY.md` and `reference-private/*.md`.

- Create `reference-private/PARITY.md` from the inventories: one row per element (264), per platform
  setting, per variable, per status and per script API member, with columns the reference product item,
  source page, the platform equivalent, pack, tier, status (planned, built, different by design,
  awaiting owner, declined). Generate the skeleton with a script from the inventory tables
  so no row is lost; `cargo xtask check-contract` later fails if a row marked built has no
  implementation and test.
- A first read-only capture of the owner's running copy is done (`reference-private/07-REFERENCE-PARITY.md`
  section 1a, `reference-private/reference-running-elements.md`): 150 elements with outputs, option
  lists, the flow file format, permission areas, statuses, detection options. A second
  capture was not possible. By the owner's decision the work proceeds without it: the other
  114 elements are built from documentation and marked `basis: documentation only`
  (rules in section 1a). No access to a running copy is required for this task.
- Apply the four owner decisions already recorded in `reference-private/07-REFERENCE-PARITY.md` section 6.
- Accept: `reference-private/PARITY.md` has a row for every inventory item and no row without a status.
  **Do not start P5.6 before this is done.** P5.1 to P5.5 may proceed in parallel.

### P5.1 Probe and media model

- `pf-mediainfo` (pure library crate): port the prior app's `probe.ts` and fixtures; `MediaInfo`
  with everything the gates in CONV 1.2, 1.3 and 1.6 read (HDR formats, Dolby Vision profile,
  HDR10+, bit depth, chroma, field order, frame rate mode, closed captions, attachments,
  chapters, per-stream durations and start times, dispositions).
- Accept: `cargo nextest run -p pf-mediainfo`.

### P5.2 Tools and encoder probe

- `tool-ffmpeg` pack; tool discovery; version capture; runtime probe of each hardware encoder
  with a one second test encode (CONV 1.7); `capabilities` endpoint.
- Accept: tests with a fake tool runner; on a machine with ffmpeg the probe lists working
  encoders only.

### P5.3 Safety core: journal, replace, trash, restore, recovery

- CONV 1.1 (S1 to S5, S11, S12) and 1.4 as the library crate `pf-media-safety` (ARCH 18.5),
  with no dependency on the flow engine, plus the clippy and boundary enforcement. Root capability test for hard links and renames.
- Tests: CONV 1.8 crash injection and fault injection for replace and restore; same and
  cross filesystem (use two temp directories on different mounts where CI allows, and a
  forced "cross filesystem" switch otherwise).
- Accept: `cargo nextest run -p pf-media-safety`; `cargo mutants` on the crate has no
  surviving mutant in replace, journal or recovery.

### P5.4 Pre-flight and verification gates

- CONV 1.2 and 1.3 as pure decision functions over facts, plus the thin collectors of those
  facts (decode check, hashes, frame counts, VMAF sampling, free space, link count, in-use
  through optional capabilities).
- Tests: one named test per gate, pass and fail; generated-clip integration tests.
- Accept: `cargo nextest run -p pf-mod-convert gates`.

### P5.5 Planner, policy guards, builder model, command generation

- Port the prior app's `plan.ts`, `rules.ts`, `estimate.ts`, `size.ts`, `command.ts`, `gpu.ts`.
  The builder model (CONV section 2), policy guards (CONV 1.6), argument generation
  (CONV 1.7), estimates.
- Tests: ported tests; `insta` snapshots per operation on the reference fixtures; the
  `proptest` properties in CONV 1.8; one test per guard and per override.
- Accept: `cargo nextest run -p pf-mod-convert plan builder`. Read every snapshot: each must
  be a valid invocation for the bundled ffmpeg version.

### P5.6 Flow engine

- CONV section 3: model, validation, execution, `RunCtx`, templating and the variable
  catalogue, dry run, limits, revisions, import and export in the product's own format.
- Tests: branching, failure flow, sub flow, cycle rejection, step limit, timeout, dry run
  stops before the first writing element, validation messages, revision restore.
- Accept: `cargo nextest run -p pf-mod-convert engine`.

### P5.7 Elements, tier A

- Input, Conditions, File operations, Flow control, Video checks, all Builder groups and
  Video standalone from CONV 8.2 (as corrected by P5.0). One file and one table test per
  element. Writing elements call `safety` only.
- Accept: `cargo nextest run -p pf-mod-convert elements`; `cargo xtask check-contract`
  confirms every tier A element in `reference-private/PARITY.md` has an implementation and a test.

### P5.8 Libraries, scanner, statuses, runner, staged rollout

- CONV sections 4 and 5 (built-in worker), 1.5 and invariant S9: scanning, watcher, hold,
  schedule, ordering, fingerprinting, statuses and actions, the run job, canary approval,
  caps, auto-pause.
- Tests: status transitions as a table; schedule and hold with the fake clock; the first
  verification failure pauses the flow; an edited writing element resets the stage; caps.
- Accept: `just test-mod convert`.

### P5.9 Front end: files, runs, libraries, overview, compare, trash

- CONV section 7 except the editor. The compare view and canary approval.
- Accept: `just e2e -- convert-core`.

### P5.10 Flow editor

- CONV section 7, "Flow editor", with `@xyflow/svelte`, the generated config panel, the list
  view alternative, "Test with file", templates (CONV section 9).
- Accept: `just e2e -- convert-editor`: build the "HEVC space saver" flow by hand, validate,
  dry run a fixture file, and see the path highlighted.

### P5.11 Tier B packs

- One task each, in this order: `convert-scripts` (engine choice confirmed against community
  scripts, sandbox, script store), variables and schedules,
  `convert-audio`, `convert-images`, `convert-meta`, `convert-books`, `convert-integrations`
  and inbound webhooks, presets, sub flows and failure flows, tags and resources, revisions,
  tasks, `convert-reports`.
- Accept per pack: its tests, its rows in `reference-private/PARITY.md` marked built.

### P5.12 Tier C

- `convert-workers` with the remote worker binary and path mappings (CONV section 5), tool
  packs beyond ffmpeg, `convert-portal`, `convert-assist` tasks (subject to owner decision 3).
- Accept: an end-to-end test with a worker in a second container sharing a volume under a
  different path.

### P5.13 Parity and safety sign-off

- Walk `reference-private/PARITY.md` top to bottom against the running app and against the reference product. Run the
  whole safety suite and the media corpus. Write `docs/CONVERT-SIGNOFF.md` with the results
  and every known difference.
- Accept: no "planned" rows remain; all `safety_*` tests green; the owner signs off before any
  library is moved past Dry run on real media.

---

## Phase 5B: subtitles and audio tracks

Both depend on `pf-mediainfo` (P5.1) and `pf-media-safety` (P5.3). `audio-tracks` also needs
the `flow.run` capability with the "Add external audio track" flow (P5.7).

### P5B.1 On-demand services (host)

- ARCH 18.4: `activation: "on_demand"`, start on first capability call, idle stop, manifest
  check.
- Tests: first call starts the service and succeeds; it stops after the idle time (fake
  clock); concurrent first calls start it once; a crash while idle is not restarted until the
  next call.
- Accept: `cargo nextest run -p pf-host ondemand`.

### P5B.2 `subtitles`: core

- MOD M11: ported pure logic, roots and scan, profiles, missing detection, search
  orchestration with quotas and backoff, scoring, post-processing, sidecar writes and upgrades
  through `pf-media-safety`, rename following, endpoints, jobs. The `subtitle.provider`
  contract in `pf-sdk::caps`.
- Accept: `just test-mod subtitles` with the tests in MOD M11, using a fake provider pack.

### P5B.3 `subtitles`: provider packs

- One commit per provider, in the order the owner uses them (default: `opensubtitles`,
  `subdl`, `podnapisi`, then the rest of the prior app list). Each ports the prior app
  provider and its fixtures.
- Accept per provider: its tests; it installs, starts on demand and answers `info`.

### P5B.4 `subtitles`: sync and front end

- `subs-sync` (alignment to audio, offset and drift, rejection), the hand-off to convert for
  embedding, the five views and widgets.
- Accept: `just e2e -- subtitles`.

### P5B.5 `audio-tracks`: detection and alignment

- MOD M12: profiles, ported shortfall detection, donor discovery (sources 1 and 2),
  extraction, the alignment functions and checks.
- Accept: `cargo nextest run -p pf-mod-audio-tracks align shortfall` with the generated
  signal tests.

### P5B.6 `audio-tracks`: apply, review, front end

- Apply through `flow.run`, the approval step with A/B previews, history, the views.
  Donor source 3 only when a `release.search` provider exists; otherwise the UI explains what
  to enable.
- Accept: `just e2e -- audio-tracks` and the end-to-end sync and drift tests in MOD M12.

---

## Phase 6: hardening and release

| Task | Work                                                                                                                                                                                                                                                                                | Accept                                            |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| P6.1 | Accessibility pass: axe checks in Playwright on every page, keyboard-only walkthrough, focus order, reduced motion, 200% zoom, phone and foldable.                                                                                                                                  | `just e2e -- a11y` with zero serious violations   |
| P6.2 | Full budget run, all modules, seeded 1 year of metrics and 50,000 plays. Fix regressions.                                                                                                                                                                                           | ARCH 14 and FE 9 tables pass in CI                |
| P6.3 | Backup and restore: `POST /api/shell/backup` (SQLite online backup to a file plus the key, admin), documented restore, nightly retention setting.                                                                                                                                   | restore test: backup, wipe, restore, data matches |
| P6.4 | Failure drills as tests: upstream down, slow (30s), returning HTML, returning 401; a module killed mid-request; a module crash loop; catalog unreachable; a corrupt pack; database locked; disk full on write and on install. Pages show stale or error states, never a blank page. | `cargo nextest run chaos`, `just e2e -- chaos`    |
| P6.5 | Security review: run the `security-review` pass on the diff, check every mutating route has a role test and an audit row, dependency audit.                                                                                                                                         | `cargo deny check`, review notes committed        |
| P6.6 | Docs: install on Unraid, each module's setup, what the Docker socket grants, troubleshooting, the "add a module" guide from MOD.                                                                                                                                                    | docs build, links checked                         |
| P6.7 | Live verification with the owner: replace synthetic fixtures with captures, fix differences, tick `docs/STATUS.md`.                                                                                                                                                                 | `fixtures/NEEDS_CAPTURE.md` is empty              |
| P6.8 | Release: version 0.1.0, changelog, image published, Unraid template submitted.                                                                                                                                                                                                      | image runs on the owner's server                  |

---

## Phase 7: native media stack

Specification and task table: `08-NATIVE-MEDIA-STACK.md` section 5 (tasks P7.0 to P7.10).
P7.0 (staging, channels, promotion, rollback) is useful to every module and should be done
as soon as Phase 2 has produced something worth running on the owner's server; it does not
need to wait for Phase 6.

---

## Definition of done for any module

- [ ] Builds alone (`cargo build -p pf-mod-<id>`), packs (`just pack <id>`), and the host builds without it.
- [ ] `just test-mod <id>` passes; pure logic is covered without IO.
- [ ] Before enable nothing of it is on disk. Enable installs and starts it. Disable removes its process, binary, web assets, nav and routes, and keeps its data. "Delete data" removes its directory.
- [ ] No handler awaits an upstream call except actions and connection tests.
- [ ] Every mutating route: admin only, audited, with a viewer-403 test.
- [ ] No secret in logs, responses or fixtures.
- [ ] Every failure site has its own error code; `cargo xtask errors check` passes; each code has a test that produces it.
- [ ] Declares the capabilities it provides and consumes; works with zero, one and many providers.
- [ ] Pages handle loading, empty, error, stale and ready. Interactive components follow 02-FRONTEND 7.1. Widgets render at every declared size.
- [ ] Works with `prefers-reduced-motion`, keyboard only, at phone width, in both themes.
- [ ] Idle cost: no polling faster than the idle interval when no client is connected.
- [ ] Generated types are current (`just check-gen`).
- [ ] `cargo xtask brand-check` passes on its source, binary, web bundle and pack.
- [ ] `module.json` declares only the permissions it uses; idle memory and pack size are within ARCH section 14.
- [ ] A section in `03-MODULES.md` and a row in the navigation map.
