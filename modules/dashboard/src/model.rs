//! Domain types: the wire contract of this module's routes. `cargo xtask gen-types` exports
//! them to `web/src/generated/` (decision D7). Times are Unix ms.
use pf_sdk::wire::{WidgetInfo, WidgetSize};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// At most this many items in a `PUT /layout` body.
pub const MAX_ITEMS: usize = 64;
/// At most this many hidden items (of currently unavailable widgets) are kept on save.
pub const MAX_HIDDEN: usize = 64;
/// Serialized size limit of one item's `config`.
pub const MAX_CONFIG_BYTES: usize = 4096;

/// One tile on the grid. `config` is opaque to the dashboard and handed to the widget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct LayoutItem {
    pub widget_id: String,
    pub size: WidgetSize,
    /// Missing in a request means `null`.
    #[serde(default)]
    #[ts(type = "unknown")]
    pub config: serde_json::Value,
}

/// `GET /layout` and `PUT /layout` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct LayoutResponse {
    /// In display order. Only widgets currently available to the caller.
    pub items: Vec<LayoutItem>,
    /// True when nothing is stored for this user and `items` is the generated default.
    pub is_default: bool,
}

/// `PUT /layout` body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PutLayout {
    pub items: Vec<LayoutItem>,
}

/// `GET /widgets` response: the add-widget gallery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct WidgetList {
    pub items: Vec<WidgetInfo>,
    /// Always null: the list is never paged. Present for the list convention (ARCH 7).
    pub next_cursor: Option<String>,
}
