# Platform plan: Rust rebuild

Status: plan, not started. There is no product name yet. The plan says "the platform" and uses
the code prefix `pf`. Adding a name later is one isolated task (P0.15).
Written against the prior app `dev` at `2a89ae9` (2026-11-28).

**For agentic workers:** this directory is a complete build specification. Start with
`00-START-HERE.md`. Then read this file fully,
then read the file each task points to. In every file except the private reference material,
"the reference product" means the product whose capabilities the Flows area matches; its name
is deliberately not written in these files and must not be written anywhere in the product
(decision D16). Do one task from `04-TASKS.md` at a time, in order, run
its acceptance command, commit, then start the next. Do not batch tasks into one commit. Do not
skip, weaken or delete a test to get a green run.

## 1. What is being built

A new project (new repository) that replaces the prior app shell with a modular Rust server and
a new front end. It is the owner's single front door to an Unraid server.

Near-term scope, in priority order:

1. Server dashboard (host CPU, memory, network, disks, temperatures, containers).
2. Unraid dashboard (array, parity, disks, pools, shares, VMs, notifications).
3. Plex analytics (who watched what, direct play vs transcode, bandwidth, library growth).
4. Usenet and torrent analytics (speeds, volume over time, per server, per tracker, ratios).
5. Sonarr, Radarr, Lidarr (queue, calendar, missing, history, health, library statistics, actions).
6. File processing with feature parity with the reference product (flows, libraries, elements, scripts,
   workers), under a strict media safety contract.
7. A private space for Whisparr: browse, add and track adult content, with privacy controls.
8. Temporary file sharing: copy a file in, get a short link, automatic removal after a set time.
9. An app launcher, and a module contract that lets more be added without touching the backbone.

The native rewrite of the arr feature sets (indexers, scoring, release parsing, grabbing,
importing, renaming, libraries) is planned in `08-NATIVE-MEDIA-STACK.md` and follows the
integration phases. Out of scope: Live TV, streaming, ROMs, and the headless-browser code.

## 2. Decisions already made (do not reopen)

| #   | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Reason                                                                                                                                                                                  |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| D1  | Backend in Rust: axum, tokio, sqlx with SQLite.                                                                                                                                                                                                                                                                                                                                                                                                                                   | Small static binaries, low idle memory, strong module boundaries.                                                                                                                       |
| D2  | Front end is Svelte 5 + Tailwind 4 (confirmed by the owner on 2026-11-28: the Rust-only rule covers everything except code that runs in the browser). The shell is a SvelteKit static SPA embedded in the host. No Rust WASM UI.                                                                                                                                                                                                                                                  | Top-tier motion needs the View Transitions and Web Animations APIs and fast iteration. Existing components and tokens from the prior app can be ported.                                 |
| D3  | **A module that is not enabled is not installed.** A module is a separately built pack (its own binary plus its own web bundle). Enabling it downloads, verifies, installs and starts it as its own process. Disabling it stops it and removes its code. Data is kept unless the user deletes it.                                                                                                                                                                                 | The owner's requirement. The base install contains no module code at all. It also gives crash and memory isolation and independent releases.                                            |
| D4  | Modules never depend on each other and the host never depends on a module. Modules link `pf-sdk` only and talk through the event hub.                                                                                                                                                                                                                                                                                                                                             | Guarantees D3, gives fast isolated builds and tests, no hidden coupling.                                                                                                                |
| D5  | Sonarr, Radarr, Lidarr and Whisparr are integrated over their HTTP APIs first. Each feature set is then rewritten as a native Rust module and the C# applications are retired one at a time, through shadow, canary and primary stages (`08-NATIVE-MEDIA-STACK.md`).                                                                                                                                                                                                              | Usable media features early, no big-bang cutover, every step reversible. The prior app already serves Sonarr and Radarr compatible APIs, so it plugs in as-is in the meantime.          |
| D6  | Request handlers never call an upstream service to render a page. Collectors poll in the background and handlers serve the latest in-memory snapshot.                                                                                                                                                                                                                                                                                                                             | Every page responds in single-digit milliseconds regardless of how slow Plex or Unraid is.                                                                                              |
| D7  | Types cross the wire through `ts-rs` generated TypeScript, checked in, verified in CI.                                                                                                                                                                                                                                                                                                                                                                                            | One source of truth for payload shapes, no hand-written duplicates.                                                                                                                     |
| D8  | Module packs are native executables talking HTTP over a Unix socket, checksummed and signed. No dynamic libraries, no WASM runtime.                                                                                                                                                                                                                                                                                                                                               | The simplest mechanism that satisfies D3. Rust has no stable ABI for dynamic libraries, and WASM cannot yet reach the Docker socket, procfs or ffmpeg without large host shims.         |
| D9  | Dark-first design, own component library on OKLCH tokens, no daisyUI. The motion system rules carry over and are extended (see `02-FRONTEND.md`).                                                                                                                                                                                                                                                                                                                                 | Design quality is a stated goal. A purpose-built kit is what makes it look like one product.                                                                                            |
| D10 | **A feature set is a module.** Modules are as small as they can usefully be and compose at runtime through named, versioned capabilities. Presentation-only feature sets are `view` packs with no process.                                                                                                                                                                                                                                                                        | The owner's requirement. Any arr feature set, download client or media server can be enabled alone, and a later native implementation replaces a remote one behind the same capability. |
| D11 | **Every error has a code that identifies the function that raised it.** One code per failure site, structured logs with a request id that follows a call across processes, a generated error catalogue.                                                                                                                                                                                                                                                                           | The owner's requirement. A problem is isolated from the code alone.                                                                                                                     |
| D12 | **The convert module reaches feature parity with the reference product**, verified against the reference product's documentation and UI by an audit (task P5.0), built clean-room: behaviour is matched, code is not copied.                                                                                                                                                                                                                                                      | The owner's requirement. Parity cannot be claimed from memory.                                                                                                                          |
| D13 | **Media is never at risk.** The safety contract in `05-CONVERT.md` section 1 overrides parity, speed and convenience wherever they conflict.                                                                                                                                                                                                                                                                                                                                      | The owner's requirement: no mistakes when touching media.                                                                                                                               |
| D14 | **Every module is written in Rust.** Logic from the prior app or matched from other products is rewritten in Rust, never wrapped or embedded. No module starts another language runtime. The only non-Rust pieces are the stated exceptions in ARCH section 19.3 (ffmpeg as a tool, an optional RAR tool, user-written scripts, and the browser front end under D2).                                                                                                              | The owner's requirement. One language, one toolchain, one set of quality rules, no hidden runtimes.                                                                                     |
| D15 | **Changes reach production through fixed stages**: dev, CI, a staging instance on the owner's server that cannot write anywhere, then production, using release channels, an automated promotion checklist, snapshots and one-action rollback (ARCH section 20).                                                                                                                                                                                                                  | The owner's requirement: a smooth move from development to production.                                                                                                                  |
| D16 | **No branding of the reference product reaches the product.** Parity is of capability, not of names. No name, coined term, identifier, file name, text, icon or default of the reference product appears in the product's code, packs, binaries, user interface, shipped documentation, public repository, catalog or logs. The reference material (`reference-private/07-REFERENCE-PARITY.md`, `reference-private/`) is private and is never copied into the product repository. | The owner's requirement.                                                                                                                                                                |
| D17 | **A new project, written from scratch.** The prior app is not converted. It is a source of lessons (`09-LESSONS.md`), behaviour evidence and test vectors, and design assets. "Port" in this plan means rewrite in Rust guided by the old logic and tests where that is faster than designing fresh.                                                                                                                                                                              | The owner's choice: learnings and ideas carry over, structure and workarounds do not.                                                                                                   |
| D18 | **Modules live in a sidebar, and a media module's menu is Library, Activity, Wanted, Settings** (the Radarr model). Installing a starr module adds it to the sidebar under its noun (Movies, TV Shows, Music, Books).                                                                                                                                                                                                                                                             | The owner's requirement (2026-11-28): `02-FRONTEND.md` 4.1 and 4.4.                                                                                                                     |
| D19 | **Settings stick with the module.** A module's settings, connections and preferences live in its own database and Settings view, survive disable and update, and go only with "Delete data".                                                                                                                                                                                                                                                                                      | The owner's requirement (2026-11-28): `02-FRONTEND.md` 4.5.                                                                                                                             |
| D20 | **The games module lets the owner browse every part of the game library** (systems, games, BIOS, emulators, media, frontend data, DATs, sources, folders, duplicates).                                                                                                                                                                                                                                                                                                            | The owner's requirement (2026-11-28): `03-MODULES.md` M14.                                                                                                                              |
| D21 | **Download clients are invisible.** The owner works only with Movies, TV Shows, Music and Books. Usenet and torrent details and analytics are inside those modules (Activity, Settings, item detail); there is no Downloads entry by default.                                                                                                                                                                                                                                     | The owner's requirement (2026-11-28): `02-FRONTEND.md` 4.6.                                                                                                                             |

If a task seems to require breaking one of these, stop and report instead of working around it.

## 3. Files in this directory

| File                                                             | Contents                                                                                                                               |
| ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `00-START-HERE.md`                                               | Handoff to the implementing agent: what is proven, the execution path, the first session, the kickoff prompt.                          |
| `09-LESSONS.md`                                                  | What the prior app taught and where the plan applies it.                                                                               |
| `10-BRANDING-AGENT.md`                                           | The brief for the branding agent (name Aardvaarkaar, logo, identity). Not started: it waits for the owner's go after the first module. |
| `README.md`                                                      | This file: scope, decisions, rules for the executor, owner inputs, roadmap.                                                            |
| `01-ARCHITECTURE.md`                                             | Workspace layout, module contract, kernel services, data model, HTTP conventions, security, testing, CI.                               |
| `02-FRONTEND.md`                                                 | Front-end stack, folder layout, data layer, navigation model, design tokens, motion, components, budgets.                              |
| `03-MODULES.md`                                                  | One specification per module: data sources, tables, endpoints, topics, pages, widgets, tests.                                          |
| `05-CONVERT.md`                                                  | The flow-based file processing module: safety contract, engine, the reference product parity inventory.                                |
| `reference-private/07-REFERENCE-PARITY.md`, `reference-private/` | The verified the reference product inventory (264 elements, whole platform) and its mapping to the platform packs.                     |
| `08-NATIVE-MEDIA-STACK.md`                                       | Rewriting the arr feature sets as native Rust modules: ports, packs, shadow and canary stages, migration, handover, build order.       |
| `06-IMPROVEMENTS.md`                                             | Ranked ideas beyond the committed scope.                                                                                               |
| `reference/errors_proto/`                                        | Compiled and tested error-code macros: one code per failure site, function captured, code chains.                                      |
| `04-TASKS.md`                                                    | The ordered task list with acceptance criteria. This is what gets executed.                                                            |
| `reference/host_proto/`                                          | A compiled and tested prototype of install on enable: child process, Unix socket proxy, uninstall, checksum.                           |
| `reference/sdk_proto/`                                           | Compiled and tested in-process pieces for the SDK (trait core, migrations, SQLite pools, event bus, SSE).                              |
| `../design/motion-plan.md`, `*.md`                               | Background on the existing motion system. Read sections A2 to A4 of `motion-plan.md` once.                                             |
| `../design/motion-mock.html`                                     | The existing motion reference. The new shell must move at least this well.                                                             |
| `../architecture/BOUNDARIES.md`                                  | The layering rules the new workspace enforces with the compiler.                                                                       |

Both prototypes were built and their tests passed with Rust 1.97, axum 0.8, hyper 1, sqlx 0.8
and ts-rs 10. Start the host from `host_proto` and the SDK from `sdk_proto`. Do not rewrite
them from the prose.

## 4. Rules for the executor

1. **Order.** Tasks are numbered `P<phase>.<n>`. Finish a phase's exit gate before the next phase.
2. **One task, one commit.** Commit message: `<type>(<scope>): <summary> [P1.3]`.
3. **Gate before every commit:** `just verify` (defined in task P0.2). It must pass. If it fails,
   fix the cause. Never use `#[ignore]`, `.skip`, `--no-verify`, or a lowered threshold.
4. **Tests come with the code.** Each task lists its required tests. A task without its tests is
   not done.
5. **No live services.** The build environment cannot reach the owner's server. All adapters are
   developed against recorded fixtures in `fixtures/` and `wiremock`. Never invent an upstream
   field that is not in a fixture or in the upstream's public documentation. If a shape is
   unknown, write the adapter against the documented shape, mark the fixture file with
   `"_synthetic": true`, and list it in `fixtures/NEEDS_CAPTURE.md`.
6. **Dependencies.** Add crates with `cargo add` (latest compatible) and commit `Cargo.lock`.
   Allowed without asking: the crates named in `01-ARCHITECTURE.md` section 12. Anything else
   needs a one-line justification in the commit body. Front end: no new runtime dependency
   beyond those named in `02-FRONTEND.md` section 1.
7. **Boundaries.** A module crate may depend on `pf-sdk`, `pf-http`, pure helper crates, and
   `pf-testkit` (dev only). Never on `pf-host`, never on another module. The host never
   depends on a module. `cargo xtask boundaries` and `just isolation` enforce this.
8. **Safety.** Any endpoint that changes something outside the app's own database (stop a
   container, start a VM, run ffmpeg, delete a file, send an arr command) requires the `admin`
   role, writes an audit row, and is covered by a test that proves a `viewer` gets 403.
9. **Secrets** (API keys, tokens, passwords) go through `ctx.secrets`. Never log them, never
   return them from an endpoint, never write them to a fixture. Fixtures are redacted.
10. **Stop conditions.** Stop and report (do not guess) when: a decision in section 2 blocks
    you; an upstream API contradicts this plan; a task's acceptance cannot be met after two
    honest attempts; a destructive operation is not clearly specified.
11. **Writing style in UI text and docs:** plain, short sentences. No em dashes.

## 5. Inputs needed from the owner

None of these block Phase 0 or Phase 1 work on fixtures. They block the "live verification"
checkbox at the end of each module.

| Input                                                                                   | Used by             |
| --------------------------------------------------------------------------------------- | ------------------- |
| Unraid version (the GraphQL API is built in from 7.2; older needs the Connect plugin)   | `unraid`            |
| An Unraid API key with read access, and the output of `cargo xtask capture-fixtures`    | `unraid`            |
| Plex URL and token                                                                      | `plex`              |
| Which download clients are in use (SABnzbd, NZBGet, qBittorrent, Transmission, Deluge)  | `downloads`         |
| URLs and API keys for Sonarr, Radarr, Lidarr, Prowlarr, or the prior app compat API key | `arr`               |
| Media paths to mount into the container, and whether a GPU is passed through            | `convert`           |
| Whisparr (version 3, decided) URL and API key; optional Stash URL and API key           | `private`           |
| Final product name                                                                      | rename task (P0.15) |

`cargo xtask capture-fixtures` (task P0.14) is run by the owner on the server. It calls each
service's read-only endpoints, redacts keys, names, IPs and paths, and writes JSON files that
are then committed and replace the synthetic fixtures.

## 6. Roadmap after this plan

Each item is a new module crate plus a front-end folder. The backbone does not change.

| Later module                         | Notes                                                                                                                                            |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `requests`                           | Overseerr-style requests routed to arr instances.                                                                                                |
| `jellyfin`, `tautulli-import`        | Same analytics tables as `plex`, different collector.                                                                                            |
| `backups`, `ups`, `network`, `smart` | More server telemetry. Each is a collector plus widgets.                                                                                         |
| `homeassistant`                      | Entities as widgets.                                                                                                                             |
| Native media stack                   | Port the prior app domains as pure crates first (`release-parser`, `scoring`, `naming`) with the existing golden fixtures as differential tests. |
|                                      | Then `library`, `acquisition`, `indexers`. They replace remote arr instances behind the same `arr` pages by implementing the same data traits.   |

## 7. Glossary

| Term       | Meaning                                                                                                |
| ---------- | ------------------------------------------------------------------------------------------------------ |
| Kernel     | `pf-host` plus `pf-sdk`: everything that is not a module.                                              |
| Pack       | The installable archive of one module: binary, web bundle, manifest. Listed in the signed catalog.     |
| Module     | A crate in `modules/<id>/` implementing `pf_sdk::Module`, plus its web package in `modules/<id>/web/`. |
| Space      | Level 1 navigation destination (Home, Server, Media, Tools).                                           |
| Section    | Level 2 destination inside a space (Server: Overview, Array, Docker).                                  |
| View       | Level 3 sub-tab inside a section (Downloads: Overview, Usenet, Torrents, History).                     |
| Connection | A configured upstream instance (one Plex server, one Sonarr). Stored by the kernel, owned by a module. |
| Collector  | A background poller owned by a module that turns upstream state into snapshots, metrics and events.    |
| Snapshot   | The latest state a collector produced, held in memory and served by GET endpoints.                     |
| Topic      | A dotted event name on the bus and on the SSE stream, for example `docker.containers`.                 |
| Widget     | A dashboard tile contributed by a module.                                                              |
| Landing    | signature gesture 1: content that arrives after a navigation rises 8px and fades in once.              |
| Beacon     | signature gesture 2: one band of light crosses an element once when something succeeds.                |
