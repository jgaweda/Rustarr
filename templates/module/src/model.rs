//! Domain types: the wire contract of this module's routes and topics. `cargo xtask gen-types`
//! exports them to `web/src/generated/` (decision D7). Times are Unix ms.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Topic carrying the full [`Summary`] whenever it changes.
pub const TOPIC_SUMMARY: &str = "{{id}}.summary";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Summary {
    /// Samples recorded since the last reset.
    #[ts(type = "number")]
    pub total: i64,
    #[ts(type = "number | null")]
    pub last_at: Option<i64>,
    /// Samples in the 60 seconds before the snapshot was taken.
    pub last_minute: u32,
}
