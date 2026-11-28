//! `dashboard`: The Home page: a grid of widgets from every enabled module.
//!
//! There is no collector and no upstream (03-MODULES.md, M4). Data flows
//! `host widget list + stored layout -> normalize (pure) -> routes`.
//! All layout logic (default layout, validation, filtering, merging) is in `normalize.rs`.
pub mod codes;
pub mod model;
pub mod module;
pub mod normalize;
pub mod routes;
pub mod store;

pub use module::DashboardModule;
