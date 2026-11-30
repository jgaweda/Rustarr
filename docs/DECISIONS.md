# Implementation decisions

The plan's decisions (D1 to D17) are in `docs/platform/README.md` section 2 and are not
reopened here. This file records the **local** decisions taken while building, where the plan
was silent, wrong in a detail, or had to bend to reality. Each one says what, why, and what
it changes. Add new entries at the end; never renumber. If a decision is reversed, mark it
"Superseded by Lnn" instead of deleting it.

## L1. `pf-core` is its own crate (the plan's `pf-sdk::wire`)

- **What.** Wire types (`wire.rs`), the error-code machinery (`errors.rs`: `define_errors!`,
  `pf_err!`, `PfError`) and `Clock` live in `crates/pf-core`, which has no runtime
  dependencies (serde, ts-rs, tracing only). `pf-sdk` re-exports them, so module code still
  writes `pf_sdk::wire::...`, `pf_sdk::pf_err!`, `pf_sdk::Clock`.
- **Why.** The plan says `pf-host` may import `pf-sdk::wire` but never the SDK runtime. A
  module inside a crate cannot be depended on alone, so the host would have pulled in tokio
  runtime code, sqlx pools and the module trait. A separate crate makes the rule physical.
- **Changes.** Boundary table (enforced by `cargo xtask boundaries`):
  `pf-core`: external only. `pf-ipc`: pf-core. `pf-sdk`: pf-core, pf-ipc. `pf-pack`: pf-core.
  `pf-host`: pf-core, pf-ipc, pf-pack, pf-http. Never pf-sdk, never a module.

## L2. `pf-ipc`: one transport crate for host and SDK

- **What.** `crates/pf-ipc` holds `Endpoint`, `bind_at`, `resolve_at`, `serve`, `call`,
  `call_json`, used by both sides.
- **Why.** The host cannot depend on the SDK (L1) and both need identical client and server
  code for the module sockets. One implementation, one set of tests.

## L3. Loopback TCP on non-Unix platforms, plus a control token everywhere

- **What.** On Unix a module serves on a Unix socket (mode 0600) exactly as planned. Tokio
  has no Unix sockets on Windows, so there `bind_at(path)` binds `127.0.0.1:0` and writes the
  address into the file at `path`; the host reads it with `resolve_at`. On **every** platform
  the host passes `PF_CONTROL_TOKEN` and sends it as `X-PF-Control` on every request it
  makes to a module; the SDK refuses requests without it (401).
- **Why.** The owner develops on Windows (no WSL, no Docker on that machine). Loopback TCP is
  reachable by any local process, so it needs a secret; on Unix the token is defence in
  depth. Production remains Linux with Unix sockets.
- **Also.** On Windows the host keeps `SystemRoot`, `windir`, `TEMP` and `TMP` in a module's
  otherwise cleared environment; without them a Windows process cannot open sockets.

## L4. Catalog platform keys are `<arch>-<os>`

- **What.** `index.json` targets are keyed `x86_64-linux`, `aarch64-linux`, `x86_64-windows`
  (from `std::env::consts`), not full target triples. Pack files are
  `pf-mod-<id>-<version>-<arch>-<os>.tar.gz`.
- **Why.** The host must find "the pack for this machine" without knowing how it was linked.
  Release packs are still built for `x86_64-unknown-linux-musl` (ARCH 3.5); a musl binary
  runs on any Linux, so `x86_64-linux` is the right key for it.

## L5. Host API `POST /v1/publish` accepts one event or an array

- **Why.** ARCH 3.4 requires batching (at most one request per 100 ms). The SDK sends arrays;
  a single `{topic, data}` still works. A module may publish only topics that start with
  `<its id>.`; a batch with any other topic is refused whole (403 `topic_not_owned`).

## L6. Host API `GET /v1/widgets` and host object `widgets.mount`

- **What.** The host API gains `GET /v1/widgets` (widgets of every running module, as
  `WidgetInfo`), exposed in the SDK as `HostClient::widgets()`. The browser host object
  (`window.__platform`) gains `widgets.mount(widgetId, target, props)`.
- **Why.** The plan makes the dashboard a module (M4) that hosts widgets of every other
  module, but gave a module no way to learn which widgets exist or to mount another module's
  widget. Both are general capabilities (not dashboard special cases), so they belong in the
  backbone. This is a `host_api` 1.x / `web_api` 1.x addition, not a break.

## L7. `GET /api/shell/manifest` answers signed out

- **What.** Without a session it returns `user: null`, empty nav, and
  `flags: { allow_unsigned, env, needs_setup }`.
- **Why.** The shell needs one call at boot to choose between the setup page (no users), the
  login page, and the app. Every other `/api/*` route except `/api/auth/*` requires a user.

## L8. A module crate is a library plus a thin binary; `module.json` is embedded

- **What.** `modules/<id>` has `src/lib.rs` (the `Module` impl and everything else) and
  `src/main.rs` (`pf_sdk::run(X::default())`). The trait method is
  `fn manifest_json(&self) -> &'static str { module_json!() }`, which embeds `module.json`
  at compile time, replacing the plan's `fn manifest() -> &'static ModuleManifest`.
- **Why.** Integration tests must drive the real `Module` through `pf-testkit` without a
  process. `module.json` is the single source of the static manifest (the same file goes into
  the pack), so it is never duplicated in Rust.

## L9. `Module::start` returns `Result<(), PfError>`; `pf_sdk::run` returns `ExitCode`

- **Why.** ARCH 17.1: every `Result` crossing a function boundary carries `PfError`. `run`
  logs the coded error itself and exits non-zero, which the host's supervisor understands.

## L10. Disabling a module that others depend on is a 409 unless `cascade=true`

- **What.** `DELETE /api/shell/modules/{id}` answers `HOST-MOD-011` with the dependents in
  `details` when others depend on it. The UI lists them, asks, then repeats the call with
  `?cascade=true`, which disables dependents first. The response is `{ disabled: [ids] }`.

## L11. The shell is served from disk for now

- **What.** The host serves `PF_SHELL_DIR` (default `web/shell/build` when it exists) with SPA
  fallback. Without a built shell it serves a small placeholder page. Embedding with
  rust-embed in release builds is part of task P1.1.

## L12. Module web assets and module APIs require sign-in

- **What.** `/m/<id>/<version>/*` and `/api/m/*` both need a session or API token.
- **Why.** The plan is silent. A module bundle can reveal what a private module does
  (the private space, 03-MODULES.md M10), and nothing loads module code before sign-in anyway.

## L13. The module template is real code, proven by the build

- **What.** `templates/module/` (excluded from the workspace) is rendered by
  `cargo xtask new-module <id>`. `modules/demo` **is** the rendered template (plus
  `"internal": true` in its `module.json`). When you change the template, regenerate demo
  with `cargo xtask new-module demo --name Demo --force`, restore `"internal": true`, run
  `cargo fmt --all`, and run its tests. Placeholders: `{{id}}`, `{{snake}}`, `{{CONST}}`,
  `{{CODE}}`, `{{Struct}}`, `{{name}}`, `{{description}}`.
- **Why.** A template that is not compiled rots. This way every CI run proves it.

## L14. The indexer stack is written clean-room; no code is copied from the other Rust project

- **Decided by the owner (2026-11-28).** An earlier decision allowed adapting code from
  another Rust indexer project (GPL-3.0-only). That is withdrawn. D17 ("written from
  scratch") applies in full: the native `indexers` pack (Phase 7, `08-NATIVE-MEDIA-STACK.md`)
  and its helper crates are rewritten.
- **Why.** Copied code keeps its licence, so any pack containing it would be effectively
  GPL-3.0-only, while this project is GPL-3.0-or-later. Rewriting avoids the conflict and the
  sqlx and chrono differences that the port would have needed (ARCH 5 wants sqlx 0.8 with
  runtime queries and Unix-ms integers).
- **How to stay clean.**
  1. Do not copy, translate or closely paraphrase that project's source. Do not keep it open
     while writing the replacement.
  2. Work from public specifications and the prior app's behaviour evidence: the Newznab and
     Torznab specifications, the public documentation of the indexer definition format, and
     the exported test vectors in `08-NATIVE-MEDIA-STACK.md` section 1.
  3. Indexer definitions are third-party and unlicensed: never commit or ship them; fetch them
     at runtime from a source the owner configures.
- **Shape.** A pure helper crate for the definition engine and one for Newznab and Torznab,
  linked by the `indexers` pack, as in `08-NATIVE-MEDIA-STACK.md` section 2.

## L15. Tailwind CSS 4 is confirmed for the web

- The owner asked for Tailwind where it improves the result. It is already decision D2.
  Tailwind maps onto the OKLCH tokens (`web/shell/src/lib/styles/`); module packages emit
  utilities only and take theme variables from the shell (FE 2.1).

## L16. The web code was written without a build on the owner's machine

- The npm registry is blocked by corporate DNS on the development machine used for the first
  session. Everything under `web/`, `templates/module/web/` and `modules/*/web/` was written
  but never installed, built, type-checked or tested. The first agent with npm access must
  run `pnpm install`, `pnpm -r build`, `pnpm -r test` and fix what breaks before building on
  it. `docs/STATUS.md` lists what to check.

## L17. Error codes: "at least once" for now

- `cargo xtask errors check` requires every declared code to be raised at least once, and
  warns (does not fail) when one code is raised from several sites. ARCH 17.1 wants exactly
  one site per code; about 25 codes are shared today, mostly several `map_err` calls in one
  function (open the writer pool, open the reader pool). Splitting them is task P0.16. Make
  the check strict once that is done.

## L18. The host database keeps its own small migration runner

- `pf-host` cannot use the SDK's `run_migrations` (L1), so `crates/pf-host/src/db.rs` has a
  copy with the same rules (forward only, refuse a newer schema). If a third user appears,
  move the runner into a small pure crate.

## L19. The shell manifest's `nav` carries the module id; SSE events are unnamed

- **What.** `ShellManifest.nav` is `Vec<NavInfo>` (`{ module, ...NavEntry }`, like
  `WidgetInfo`). `/api/events` sends every bus event as an unnamed SSE event (so it arrives as
  `message`) with the `BusEvent` JSON as data; only `resync` is a named event.
- **Why.** Raised by the web build-out: the shell could not tell which module renders a nav
  entry, and a browser `EventSource` can only listen to exact event names, so a `docker.*`
  subscription would have received nothing.

## L20. Open contract items raised by the web build-out (not done yet)

- The host's `Content-Security-Policy` header (`default-src 'self'`) blocks the inline boot
  script in SvelteKit's fallback `index.html`. When the shell is embedded (P1.1), allow that
  script's hash (read it from the built page's CSP meta tag at embed time).
- `PUT /api/shell/modules/{id}` answers 204 after the install finishes; the UI also gets
  `shell.modules` progress events. Switching to 202 plus progress-to-completion is open.
- The catalog lists a size per platform; the Modules page should show the size for the
  host's platform (add it to the response or filter targets).
- `ModuleInfo` has no memory or uptime yet (P1.8 wants them).
- The SSE stream does not signal an expired session; the shell sees an error and backs off.

## L21. Free to use now; commercial options stay open

- **Decided by the owner (2026-11-30, replacing the earlier "free forever" wording).** The
  project is shared for free to grow a user base. The owner may one day earn money from it, and
  at minimum wants a donations link. Maximum flexibility is the goal.
- **Consequences for the build today.** No licence keys, paid tiers, feature gating, payment
  code, account linking or licence-enforcing telemetry in the open code. Every feature is
  available to every user. A donations link may appear in the README and the About page, never
  as a nag. None of this closes any door.
- **What keeps the doors open** (see L24): one copyright holder, a licence structure chosen with
  monetisation in mind, no copied third-party copyleft code (L14), a reserved name and logo
  (`docs/platform/10-BRANDING-AGENT.md`), a licence field on every pack, and paid offerings, if
  any ever exist, kept as separate services or separate packs.
- **What it does not decide.** The software licence (L24) and any price or product. Both are
  owner decisions to make later, with advice.

## L22. Owner requirements added after the first build session (2026-11-28)

- **Sidebar and module menu.** Modules appear in a sidebar under their own names. A starr
  module (Radarr, Sonarr, Lidarr, Readarr source) appears as Movies, TV Shows, Music or Books
  with the views Library, Activity, Wanted and Settings. Plan: D18, `02-FRONTEND.md` 4.1 and 4.4.
- **Module-scoped settings.** Settings stick with the module. Plan: D19, `02-FRONTEND.md` 4.5,
  `ARCH` 3.6 (`SettingSpec.scope`, `NavView.standard`).
- **Games.** Browse every part of the library. Plan: D20, `03-MODULES.md` M14, Phase 3G.
- **Packs replaced.** `arr-core` and the `arr-queue`, `arr-calendar`, `arr-wanted`,
  `arr-history`, `arr-stats`, `arr-add`, `arr-indexers` view packs are replaced by the modules
  `movies`, `tv`, `music`, `books` and `indexers`. Nothing was built under the old names.
- **Code impact.** The shell currently implements the earlier icon rail plus tab row; P1.6 now
  replaces it with the sidebar. The `NavEntry`, `NavView` and `SettingSpec` types in `pf-core`
  need the new fields (`standard`, `section`, `scope`).
- **Download clients are invisible (D21).** No Downloads entry in the sidebar by default; the
  details and analytics live in each media module's Activity view, the client connections in its
  Settings, `downloads` is a hub pack, and the raw views are optional view packs.

## L23. Branding is postponed; the name is Aardvaarkaar

- **Decided by the owner (2026-11-29).** The product name is Aardvaarkaar. A dedicated branding
  agent designs the logo and identity and applies the name in one pass, **after the owner says
  the first module is complete**. The brief is `docs/platform/10-BRANDING-AGENT.md`.
- **Until then, nobody writes the name.** All other work keeps "the platform" and the code
  prefix `pf`, so the later rename stays small (brand constants, assets, copy).

## L24. Licence structure for flexibility (proposed, awaiting owner decision)

- **Proposal.** Host and official modules under AGPL-3.0-or-later (or GPL-3.0-or-later if the
  owner prefers). The module contract crates (`pf-core`, `pf-ipc`, `pf-sdk`, `pf-pack`) and the
  web SDK under Apache-2.0, so anyone, including the owner, can write packs under any licence.
  The owner keeps the copyright of everything and accepts outside contributions only under a
  contributor agreement that lets the owner relicense. Name and logo reserved.
- **Not changed yet.** `LICENSE` and the crate licence fields stay GPL-3.0-or-later until the
  owner decides. Do not change them without the owner.
- **Until decided, do not accept outside contributions** (no pull requests merged), so nothing
  with unclear rights enters the code.
- **Why this shape.** It keeps the code free and trusted by the self-hosting community, lets
  the owner dual-license or sell separate things later, and stops a third party selling a
  closed hosted copy.
