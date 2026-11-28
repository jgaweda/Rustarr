//! Pure layout logic: no IO, no async, no clock reads. Inputs are the widget list the host
//! reports (every running module's widgets) and the layout stored for one user.
//!
//! Storage keeps the full item list, including items whose widget is currently unavailable
//! (its module is disabled, or the caller's role does not allow it). Reads filter those out
//! ([`visible`]); saves put them back where they were ([`merge_for_save`]), so a disabled
//! module's tiles reappear when it is enabled again.
use std::collections::{BTreeMap, HashSet};

use pf_sdk::{
    PfError, pf_err,
    wire::{Role, WidgetInfo},
};

use crate::{
    codes::*,
    model::{LayoutItem, MAX_CONFIG_BYTES, MAX_HIDDEN, MAX_ITEMS},
};

/// The default order (03-MODULES.md, M4). Ids that are not available are skipped.
pub const DEFAULT_ORDER: &[&str] = &[
    "unraid.array",
    "system.cpu",
    "system.memory",
    "system.network",
    "docker.summary",
    "unraid.parity",
    "unraid.disks_temp",
    "plex.now_playing",
    "downloads.speed",
    "arr.queue",
    "arr.calendar",
    "convert.queue",
    "links.apps",
];

/// The widgets `role` may see. Keeps the host's order; drops repeated ids (first wins).
pub fn available_for(widgets: &[WidgetInfo], role: Role) -> Vec<WidgetInfo> {
    let mut seen = HashSet::new();
    widgets
        .iter()
        .filter(|w| role.allows(w.spec.min_role) && seen.insert(w.spec.id.as_str()))
        .cloned()
        .collect()
}

fn by_id(available: &[WidgetInfo]) -> BTreeMap<&str, &WidgetInfo> {
    let mut m = BTreeMap::new();
    for w in available {
        m.entry(w.spec.id.as_str()).or_insert(w);
    }
    m
}

/// The generated layout for a user with nothing stored: [`DEFAULT_ORDER`] first (skipping
/// missing ids), then every other available widget sorted by id, each at its default size.
pub fn default_layout(available: &[WidgetInfo]) -> Vec<LayoutItem> {
    let index = by_id(available);
    let item = |w: &WidgetInfo| LayoutItem {
        widget_id: w.spec.id.clone(),
        size: w.spec.default_size,
        config: serde_json::Value::Null,
    };
    let mut out: Vec<LayoutItem> = DEFAULT_ORDER
        .iter()
        .filter_map(|id| index.get(id))
        .map(|w| item(w))
        .collect();
    // BTreeMap iterates in id order.
    out.extend(
        index
            .iter()
            .filter(|(id, _)| !DEFAULT_ORDER.contains(id))
            .map(|(_, w)| item(w)),
    );
    out
}

/// What the grid shows: stored items whose widget is available, in stored order. A stored
/// size the widget no longer offers (the module changed) falls back to its default size.
pub fn visible(stored: &[LayoutItem], available: &[WidgetInfo]) -> Vec<LayoutItem> {
    let index = by_id(available);
    stored
        .iter()
        .filter_map(|it| {
            let w = index.get(it.widget_id.as_str())?;
            let mut it = it.clone();
            if !w.spec.sizes.contains(&it.size) {
                it.size = w.spec.default_size;
            }
            Some(it)
        })
        .collect()
}

/// Check a `PUT /layout` body against the widgets available to the caller. Every error
/// carries `index` and `widget_id` fields so the route can report which item failed.
///
/// The same widget may appear more than once only when the configs differ (for example two
/// `arr.calendar` tiles for two connections). An identical `widget_id` + `config` pair twice
/// is rejected: it would render the same tile twice.
pub fn validate(items: &[LayoutItem], available: &[WidgetInfo]) -> Result<(), PfError> {
    if items.len() > MAX_ITEMS {
        return Err(
            pf_err!(DASHBOARD_RT_TOO_MANY, "{} items, max {}", items.len(), MAX_ITEMS; count = items.len(), max = MAX_ITEMS),
        );
    }
    let index = by_id(available);
    let mut seen: Vec<(&str, &serde_json::Value)> = Vec::with_capacity(items.len());
    for (i, it) in items.iter().enumerate() {
        let id = it.widget_id.as_str();
        let Some(w) = index.get(id) else {
            return Err(
                pf_err!(DASHBOARD_RT_UNKNOWN_WIDGET, "unknown widget {id}"; index = i, widget_id = id),
            );
        };
        if !w.spec.sizes.contains(&it.size) {
            return Err(
                pf_err!(DASHBOARD_RT_BAD_SIZE, "{id} does not offer size {:?}", it.size; index = i, widget_id = id, size = format!("{:?}", it.size)),
            );
        }
        let config_len = serde_json::to_string(&it.config)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if config_len > MAX_CONFIG_BYTES {
            return Err(
                pf_err!(DASHBOARD_RT_CONFIG_TOO_LARGE, "{id} config is {config_len} bytes"; index = i, widget_id = id, max = MAX_CONFIG_BYTES),
            );
        }
        if seen.iter().any(|(sid, sc)| *sid == id && **sc == it.config) {
            return Err(
                pf_err!(DASHBOARD_RT_DUPLICATE, "{id} repeated with the same config"; index = i, widget_id = id),
            );
        }
        seen.push((id, &it.config));
    }
    Ok(())
}

/// The list to store after a validated save. `incoming` holds only available widgets (it was
/// validated). Items of `stored` whose widget is not available now are kept and put back at
/// their old index in the stored list (clamped to the end), in their old relative order, so
/// they reappear roughly where they were when their module comes back. At most
/// [`MAX_HIDDEN`] hidden items are kept (the earliest ones).
pub fn merge_for_save(
    incoming: Vec<LayoutItem>,
    stored: &[LayoutItem],
    available: &[WidgetInfo],
) -> Vec<LayoutItem> {
    let index = by_id(available);
    let hidden = stored
        .iter()
        .enumerate()
        .filter(|(_, it)| !index.contains_key(it.widget_id.as_str()))
        .take(MAX_HIDDEN);
    let mut out = incoming;
    for (at, it) in hidden {
        let at = at.min(out.len());
        out.insert(at, it.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pf_sdk::wire::{WidgetSize, WidgetSpec};
    use serde_json::json;

    fn w(id: &str, sizes: &[WidgetSize], default: WidgetSize) -> WidgetInfo {
        WidgetInfo {
            module: id.split('.').next().unwrap_or_default().to_owned(),
            spec: WidgetSpec {
                id: id.to_owned(),
                title: id.to_owned(),
                sizes: sizes.to_vec(),
                default_size: default,
                topic: None,
                link: None,
                min_role: Role::Viewer,
            },
        }
    }

    fn s(id: &str) -> WidgetInfo {
        w(id, &[WidgetSize::S, WidgetSize::M], WidgetSize::S)
    }

    fn item(id: &str, size: WidgetSize) -> LayoutItem {
        LayoutItem {
            widget_id: id.to_owned(),
            size,
            config: serde_json::Value::Null,
        }
    }

    fn ids(items: &[LayoutItem]) -> Vec<&str> {
        items.iter().map(|i| i.widget_id.as_str()).collect()
    }

    #[test]
    fn default_layout_of_nothing_is_empty() {
        assert!(default_layout(&[]).is_empty());
    }

    #[test]
    fn default_layout_follows_the_spec_order_and_skips_missing_ids() {
        // Given in a scrambled order; only some of the spec ids present.
        let avail = vec![
            s("links.apps"),
            s("system.memory"),
            s("unraid.array"),
            s("system.cpu"),
            s("arr.queue"),
        ];
        let l = default_layout(&avail);
        assert_eq!(
            ids(&l),
            [
                "unraid.array",
                "system.cpu",
                "system.memory",
                "arr.queue",
                "links.apps"
            ]
        );
    }

    #[test]
    fn default_layout_appends_other_widgets_sorted_by_id_at_their_default_size() {
        let avail = vec![
            w(
                "zeta.thing",
                &[WidgetSize::L, WidgetSize::XL],
                WidgetSize::XL,
            ),
            s("system.cpu"),
            w("alpha.thing", &[WidgetSize::M], WidgetSize::M),
            s("docker.summary"),
        ];
        let l = default_layout(&avail);
        assert_eq!(
            ids(&l),
            ["system.cpu", "docker.summary", "alpha.thing", "zeta.thing"]
        );
        assert_eq!(l[2].size, WidgetSize::M);
        assert_eq!(l[3].size, WidgetSize::XL);
        assert!(l.iter().all(|i| i.config.is_null()));
    }

    #[test]
    fn default_layout_with_every_spec_widget_uses_the_full_order() {
        let avail: Vec<_> = DEFAULT_ORDER.iter().rev().map(|id| s(id)).collect();
        assert_eq!(ids(&default_layout(&avail)), DEFAULT_ORDER);
    }

    #[test]
    fn default_layout_ignores_repeated_ids() {
        let avail = vec![s("system.cpu"), s("system.cpu"), s("x.y"), s("x.y")];
        assert_eq!(ids(&default_layout(&avail)), ["system.cpu", "x.y"]);
    }

    #[test]
    fn available_for_filters_by_role() {
        let mut admin_only = s("private.browse");
        admin_only.spec.min_role = Role::Admin;
        let all = vec![s("system.cpu"), admin_only];
        assert_eq!(available_for(&all, Role::Viewer).len(), 1);
        assert_eq!(available_for(&all, Role::Admin).len(), 2);
    }

    #[test]
    fn visible_drops_unavailable_items_and_clamps_unsupported_sizes() {
        let avail = vec![s("system.cpu")];
        let stored = vec![
            item("docker.summary", WidgetSize::M),
            item("system.cpu", WidgetSize::XL),
        ];
        let v = visible(&stored, &avail);
        assert_eq!(v, vec![item("system.cpu", WidgetSize::S)]);
    }

    #[test]
    fn validate_accepts_a_good_layout() {
        let avail = vec![s("system.cpu"), s("docker.summary")];
        let items = vec![
            item("system.cpu", WidgetSize::M),
            item("docker.summary", WidgetSize::S),
        ];
        assert!(validate(&items, &avail).is_ok());
        assert!(validate(&[], &avail).is_ok());
    }

    #[test]
    fn validate_rejects_unknown_ids() {
        let e = validate(
            &[
                item("system.cpu", WidgetSize::S),
                item("nope.x", WidgetSize::S),
            ],
            &[s("system.cpu")],
        )
        .unwrap_err();
        assert_eq!(e.code(), "DASHBOARD-RT-002");
        assert!(e.fields.contains(&("index", "1".to_owned())));
    }

    #[test]
    fn validate_rejects_unsupported_sizes() {
        let e = validate(&[item("system.cpu", WidgetSize::XL)], &[s("system.cpu")]).unwrap_err();
        assert_eq!(e.code(), "DASHBOARD-RT-003");
    }

    #[test]
    fn validate_rejects_too_many_items() {
        let avail = vec![s("system.cpu")];
        let items: Vec<_> = (0..=MAX_ITEMS)
            .map(|n| LayoutItem {
                widget_id: "system.cpu".into(),
                size: WidgetSize::S,
                config: json!({ "n": n }),
            })
            .collect();
        assert_eq!(
            validate(&items, &avail).unwrap_err().code(),
            "DASHBOARD-RT-001"
        );
        assert!(validate(&items[..MAX_ITEMS], &avail).is_ok());
    }

    #[test]
    fn validate_allows_a_widget_twice_only_with_different_configs() {
        let avail = vec![s("arr.calendar")];
        let a = LayoutItem {
            widget_id: "arr.calendar".into(),
            size: WidgetSize::S,
            config: json!({ "connection": 1 }),
        };
        let b = LayoutItem {
            config: json!({ "connection": 2 }),
            ..a.clone()
        };
        assert!(validate(&[a.clone(), b], &avail).is_ok());
        // Same config, different size: still the same tile twice.
        let a2 = LayoutItem {
            size: WidgetSize::M,
            ..a.clone()
        };
        assert_eq!(
            validate(&[a, a2], &avail).unwrap_err().code(),
            "DASHBOARD-RT-004"
        );
        let n = item("arr.calendar", WidgetSize::S);
        assert_eq!(
            validate(&[n.clone(), n], &avail).unwrap_err().code(),
            "DASHBOARD-RT-004"
        );
    }

    #[test]
    fn validate_rejects_huge_configs() {
        let big = LayoutItem {
            widget_id: "system.cpu".into(),
            size: WidgetSize::S,
            config: json!("x".repeat(MAX_CONFIG_BYTES)),
        };
        assert_eq!(
            validate(&[big], &[s("system.cpu")]).unwrap_err().code(),
            "DASHBOARD-RT-005"
        );
    }

    #[test]
    fn merge_keeps_hidden_items_at_their_old_positions() {
        // Stored: cpu, [plex hidden], mem, [arr hidden]. Docker and plex modules are off.
        let stored = vec![
            item("system.cpu", WidgetSize::S),
            item("plex.now_playing", WidgetSize::L),
            item("system.memory", WidgetSize::S),
            item("arr.queue", WidgetSize::M),
        ];
        let avail = vec![s("system.cpu"), s("system.memory"), s("system.network")];
        let incoming = vec![
            item("system.memory", WidgetSize::M),
            item("system.network", WidgetSize::S),
            item("system.cpu", WidgetSize::S),
        ];
        let merged = merge_for_save(incoming, &stored, &avail);
        assert_eq!(
            ids(&merged),
            [
                "system.memory",
                "plex.now_playing",
                "system.network",
                "arr.queue",
                "system.cpu"
            ]
        );
        // And read back with the same widgets, the hidden ones are filtered again.
        assert_eq!(
            ids(&visible(&merged, &avail)),
            ["system.memory", "system.network", "system.cpu"]
        );
    }

    #[test]
    fn merge_appends_hidden_items_past_the_end() {
        let stored = vec![
            item("a.x", WidgetSize::S),
            item("b.x", WidgetSize::S),
            item("gone.x", WidgetSize::S),
        ];
        let merged = merge_for_save(
            vec![item("a.x", WidgetSize::S)],
            &stored,
            &[s("a.x"), s("b.x")],
        );
        assert_eq!(ids(&merged), ["a.x", "gone.x"]);
    }

    #[test]
    fn merge_caps_hidden_items() {
        let stored: Vec<_> = (0..MAX_HIDDEN + 5)
            .map(|n| item(&format!("gone.w{n}"), WidgetSize::S))
            .collect();
        let merged = merge_for_save(Vec::new(), &stored, &[]);
        assert_eq!(merged.len(), MAX_HIDDEN);
        assert_eq!(merged[0].widget_id, "gone.w0");
    }
}
