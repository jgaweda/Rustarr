//! `pf-dev`: the development harness (ARCH 13, "The dev harness").
//!
//! **Not built yet: task P0.14.** Until then `cargo xtask dev` builds every pack into
//! `target/packs` and runs the host with `PF_ALLOW_UNSIGNED=1` against them. To build here:
//! `--module <id>` / `--all`, a built-in wiremock upstream replaying `fixtures/`, a seeded
//! admin, 30 days of seeded metrics, `--speed` time compression (`PF_CLOCK_SPEED`), and the
//! budget tests in `tests/budgets.rs` (ARCH 14). Allowed deps: pf-host, pf-pack, pf-core, pf-ipc.
