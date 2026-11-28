# Platform

A modular, Rust-based front door to a home server. No product name yet.

Status: **backbone built (Phase 0, in part).** The host installs, runs, proxies and removes
module packs; the SDK, the module template, a demo module and the dashboard module work and
are tested. The web shell is written but not yet built (see `docs/STATUS.md`).

- `CLAUDE.md`: start here if you are working on the code (people and agents alike).
- `docs/STATUS.md`: what is built, verified, and next.
- `docs/DECISIONS.md`: implementation decisions made along the way.
- `docs/MODULES-GUIDE.md`: how to build a module.
- `docs/platform/`: the build plan (the specification), with three prototypes in `reference/`.
- `docs/design-assets/`: design tokens, motion code and a motion mock for the front end.

Quick start (Rust stable; on Windows also the MSVC build tools):

```sh
cargo test --workspace
cargo xtask dev            # then open http://127.0.0.1:8484 and create the admin
```

Branches: work on `dev`. `main` is promoted from `dev` by a workflow (task P0.15 in the plan)
only after the checks pass.
