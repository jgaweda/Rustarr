# Working on this repository (agents start here)

A modular, Rust-based front door to a home server ("the platform", code prefix `pf`, no
product name yet). A small host process with no feature code; every feature is a module that
is installed only while enabled, runs as its own process, and plugs into a Svelte shell.

## Read in this order

1. `docs/STATUS.md`: what is built, what is verified, what is next. **Always read first.**
2. `docs/DECISIONS.md`: local decisions (L1, L2, ...) that refine or bend the plan.
3. `docs/platform/README.md` (scope, decisions D1 to D17, executor rules) and
   `docs/platform/00-START-HERE.md`. The plan in `docs/platform/` is the specification.
4. `docs/MODULES-GUIDE.md` when you build or change a module.
5. Only the plan file your task points to (`01-ARCHITECTURE.md`, `02-FRONTEND.md`,
   `03-MODULES.md`, `04-TASKS.md`, ...). Do not load the whole plan into one session.

## Layout

```
crates/pf-core      wire types, error codes, Clock (no runtime)               [L1]
crates/pf-ipc       host <-> module transport (Unix socket / loopback TCP)    [L2, L3]
crates/pf-sdk       Module trait, ModuleCtx, runtime behind pf_sdk::run
crates/pf-pack      pack format, catalog, SHA-256, Ed25519, safe extraction
crates/pf-host      the `platform` binary: auth, manager, proxy, hub, host API
crates/pf-testkit   harness: real ModuleCtx on a temp db + recording fake host
crates/pf-http      outbound HTTP client (stub, task P0.11)
crates/pf-dev       dev harness (stub, task P0.14; use `cargo xtask dev` for now)
modules/demo        test module, generated from templates/module            [L13]
modules/dashboard   the Home page: widget grid (M4)
templates/module    the module template (`cargo xtask new-module <id>`)
xtask               new-module, boundaries, pack, keygen, sign, errors, brand-check, dev
web/                shell, @platform/web-sdk, @platform/ui (unverified build) [L16]
docs/platform       the plan (spec). docs/design-assets: tokens, motion, mock
```

## Commands

```sh
cargo test --workspace                                  # all Rust tests
cargo clippy --workspace --all-targets -- -D warnings  # lints (unwrap/expect/panic denied)
cargo fmt --all
cargo xtask boundaries                                  # dependency rules
cargo xtask errors check                                # error-code rules; `errors docs` regenerates docs/ERRORS.md
cargo xtask new-module <id>                             # scaffold a module
cargo xtask pack [id]                                   # packs + index.json into target/packs
cargo xtask dev [--port N]                              # host + local packs on 127.0.0.1:8484
```

`just verify` runs the gate (fmt check, lint, test) where `just` is installed. On Windows,
Rust lives in `%USERPROFILE%\.cargo\bin` (add it to PATH in Git Bash:
`export PATH="$HOME/.cargo/bin:$PATH"`).

## Rules (from the plan, non-negotiable)

- One task from `docs/platform/04-TASKS.md` at a time. Commit message
  `<type>(<scope>): <summary> [P0.7]`. Tests come with the code. Never skip, weaken or delete a
  test to get green.
- The host never depends on a module or on `pf-sdk`; modules never depend on each other.
- Handlers serve snapshots; they never await an upstream (D6).
- Every error has a code naming its failure site (`define_errors!` + `pf_err!`).
- Every mutating route: admin only, audited, viewer-refused test (README rule 8).
- No live services in tests: fixtures and mocks only. Secrets never in logs or fixtures.
- Media safety (05-CONVERT section 1) overrides everything when touching files.
- No branding of the reference product anywhere (D16); `cargo xtask brand-check` needs
  `PF_BRAND_DENYLIST` and fails closed without it.
- UI text and docs: plain short sentences, no em dashes.

## Keep the breadcrumbs true

- When you finish a task, update `docs/STATUS.md` (done, verified, next).
- When you decide something the plan did not, add an entry to `docs/DECISIONS.md` and, if it
  changes the spec, edit the plan file in the same commit.
- When you change the template, regenerate `modules/demo` (see L13).
