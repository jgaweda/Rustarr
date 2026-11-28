//! `{{id}}`: {{description}}
//!
//! Layout (03-MODULES.md, "Module layout"): data flows
//! `collector -> normalize (pure) -> store/snapshot -> routes`.
//! Keep logic in `normalize.rs` (pure, tested without IO); keep IO thin.
pub mod codes;
pub mod collector;
pub mod model;
pub mod module;
pub mod normalize;
pub mod routes;
pub mod store;

pub use module::{{Struct}}Module;
