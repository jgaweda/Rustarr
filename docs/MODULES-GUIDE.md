# Building a module

A practical guide to adding a feature to the platform. The contract is specified in
`docs/platform/01-ARCHITECTURE.md` section 3 and `docs/platform/02-FRONTEND.md` section 2;
this file is the how-to. Nothing in the host or the shell is edited to add a module. If you
find you need to, the backbone is missing a general capability: add it to the SDK or host API
(and bump `host_api` or `web_api`), and record it in `docs/DECISIONS.md`.

## 1. What a module is

- A crate `modules/<id>` named `pf-mod-<id>`: a library (`src/lib.rs`, the `Module` impl) and
  a binary (`src/main.rs`, one line: `pf_sdk::run(MyModule::default())`).
- Its own process, its own SQLite file (`$PF_DATA_DIR/modules/<id>/data/module.db`), its own
  web bundle. It exists on disk only while enabled (decision D3).
- It depends on `pf-sdk` (plus `pf-http` and pure helper crates). Never on `pf-host`, never on
  another module. `cargo xtask boundaries` enforces this.

## 2. Scaffold

```sh
cargo xtask new-module my-thing --name "My Thing" --description "What it does, in one line."
cargo test -p pf-mod-my-thing      # the scaffold ships with passing tests
```

Ids are 2 to 32 of `a-z 0-9 -`. The id expands to: crate `pf-mod-my-thing`, lib `pf_mod_my_thing`,
tables `my_thing_*`, topics `my-thing.*`, URL `/api/m/my-thing/...`, error codes
`MYTHING-<AREA>-<NNN>`, struct `MyThingModule`.

## 3. Files and what goes where

```
modules/<id>/
  module.json            static manifest: id, version, kind, host_api, web_api, permissions
  src/main.rs            the entry point; do not add logic here
  src/lib.rs             module list
  src/module.rs          Module impl: nav, widgets, settings, routes, start
  src/model.rs           wire types (Serialize, Deserialize, TS); exported to the web
  src/normalize.rs       PURE logic: upstream data in, model out. Most tests live here.
  src/collector.rs       pollers: upstream -> normalize -> snapshot (spawn_poller)
  src/store.rs           SQL for this module's tables (runtime queries only)
  src/routes.rs          axum handlers; GET serves snapshots, never calls an upstream
  src/codes.rs           error catalogue: one code per failure site
  src/migrations/        0001_init.sql, 0002_... (forward only, never edited once released)
  tests/module.rs        real router and ModuleCtx on a temp db via pf-testkit
  web/                   the module's pages and widgets (Svelte 5 + Tailwind 4)
```

Data flows `collector -> normalize (pure) -> store/snapshot -> routes` (ARCH 13).

## 4. The rules that matter

1. **Handlers never wait on an upstream** (D6). A collector polls in the background and stores
   a `Snapshot<T>`; the GET handler returns `snapshot.respond(&headers, &ctx.clock)`, which
   gives `{ data, updated_at, stale }` with an ETag.
2. **Use `spawn_poller`** for every collector. It handles timeout, health, backoff, fast
   polling while a browser listens, `publish_if_changed`, and cancellation.
3. **Every background task stops on `ctx.cancel`.** Spawn with `ctx.spawn(...)` so shutdown
   waits for it.
4. **Coded errors.** Declare codes in `codes.rs` with `define_errors!`; raise with
   `pf_err!(CODE, "detail {}", x; field = v; source = e)`. Functions return
   `Result<_, PfError>`; route handlers return `Result<_, ApiError>` (`?` converts and logs).
5. **Mutating routes** take `RequireAdmin`, and when they change anything outside the
   module's own database (a container, a file, an arr command) they call `ctx.audit(...)` and
   have a test proving a viewer gets 403 (README rule 8).
6. **Topics** are `<id>.<noun>[.<id>]`. The host refuses anything else.
7. **Time** comes from `ctx.clock` (tests use a fake clock). Store Unix ms integers.
8. **Secrets** never in logs, fixtures, errors or responses (secrets store arrives in P0.11).
9. **Permissions** in `module.json` decide which host variables the module receives
   (`docker_socket` gives `PF_DOCKER_HOST`, `host_proc` gives `PF_HOST_PROC`/`PF_HOST_SYS`, ...).

## 5. Testing

```rust
let h = pf_testkit::harness(MyModule::default()).await;   // real ctx, temp db, fake host
let (status, body) = h.get("/summary").await;              // as a viewer
h.send("POST", "/reset", Some(Role::Admin), None).await;   // as an admin
h.send_as(2, "GET", "/layout", Some(Role::Viewer), None).await; // as another user
h.host.published_on("my-thing.summary");                  // what reached the hub
h.host.audit_rows();                                       // what was audited
h.host.set_widgets(...); h.host.set_listeners(1);          // steer host answers
h.shutdown().await;                                        // stop tasks, flush the bus
```

Pure functions get plain `#[test]`s. Upstream clients are tested against recorded fixtures in
`fixtures/<service>/` (README rule 5: no live services in tests).

## 6. Web package

`web/src/entry.ts` exports `{ webApi: 1, pages: { <page key>: loader }, widgets: { <key>: loader } }`.
Page keys match `RouteSpec.page` in `nav()`; widget keys match the part after the dot in
`WidgetSpec.id`. Module code uses only the host object from `@platform/web-sdk` (`api`,
`live`, `events`, `nav`, `widgets`, ...): never `fetch`, `EventSource` or `history` directly.
Each widget renders in every size it declares, shows its own skeleton, and never throws.

## 7. Run it

```sh
cargo xtask pack my-thing          # builds target/packs/<pack> and index.json
cargo xtask dev                    # host on 127.0.0.1:8484 with PF_ALLOW_UNSIGNED=1
# sign up at /, then: Settings, Modules, Enable (or PUT /api/shell/modules/my-thing)
```

## 8. Checklist before a module is done

The definition of done is at the end of `docs/platform/04-TASKS.md`; the short form:
pure logic tested without IO; one error code per failure site with a test that produces it;
every mutating route admin only, audited, and viewer-refused in a test; nothing on disk before
enable and only data after disable; every page handles loading, empty, error, stale and ready
states, the keyboard, a phone width, both themes and reduced motion.
