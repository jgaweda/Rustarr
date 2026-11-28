//! `pf-core`: the types that cross a process or language boundary, and the error-code
//! machinery every crate uses.
//!
//! This crate has no runtime (no tokio, no axum, no sqlx) so that `pf-host`, `pf-pack` and
//! `pf-sdk` can all depend on it without the host pulling in the SDK runtime. The plan calls
//! this `pf-sdk::wire`; it was split into its own crate (docs/DECISIONS.md, L1). `pf-sdk`
//! re-exports it as `pf_sdk::wire` and `pf_sdk::errors`, so module code reads as the plan says.

pub mod clock;
pub mod errors;
pub mod wire;

pub use clock::Clock;
pub use errors::{ErrorDef, PfError, Severity};
