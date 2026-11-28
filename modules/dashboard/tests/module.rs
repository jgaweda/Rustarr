//! Module tests: the real router and a real ModuleCtx on a temp database, with the
//! recording fake host from pf-testkit (`h.host.set_widgets(...)` steers which widgets the
//! "running modules" provide). No host process, no network.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use http_body_util::BodyExt;
use pf_mod_dashboard::{DashboardModule, codes, store};
use pf_sdk::{
    axum::{body::Body, http::Request},
    wire::{Role, WidgetInfo, WidgetSize, WidgetSpec, headers},
};
use pf_testkit::Harness;
use serde_json::{Value, json};
use tower::ServiceExt;

fn widget(id: &str, sizes: &[WidgetSize], default: WidgetSize, min_role: Role) -> WidgetInfo {
    WidgetInfo {
        module: id.split('.').next().unwrap().to_owned(),
        spec: WidgetSpec {
            id: id.to_owned(),
            title: id.to_owned(),
            sizes: sizes.to_vec(),
            default_size: default,
            topic: None,
            link: None,
            min_role,
        },
    }
}

fn sm(id: &str) -> WidgetInfo {
    widget(
        id,
        &[WidgetSize::S, WidgetSize::M],
        WidgetSize::S,
        Role::Viewer,
    )
}

/// The widgets of system, docker and plex.
fn three_modules() -> Vec<WidgetInfo> {
    vec![
        sm("system.cpu"),
        sm("system.memory"),
        sm("docker.summary"),
        widget(
            "plex.now_playing",
            &[WidgetSize::M, WidgetSize::L],
            WidgetSize::L,
            Role::Viewer,
        ),
    ]
}

fn ids(layout: &Value) -> Vec<String> {
    layout["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["widget_id"].as_str().unwrap().to_owned())
        .collect()
}

/// A request as a specific user id (the testkit helper always sends user 1).
async fn send_as(
    h: &Harness,
    user_id: i64,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(path)
        .header(headers::USER_ID, user_id.to_string())
        .header(headers::USER, format!("user{user_id}"))
        .header(headers::ROLE, "viewer");
    let body = match body {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = h
        .router
        .clone()
        .oneshot(b.body(body).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn put(h: &Harness, items: Value) -> (u16, Value) {
    h.send(
        "PUT",
        "/layout",
        Some(Role::Viewer),
        Some(json!({ "items": items })),
    )
    .await
}

#[test]
fn error_catalogue_is_valid() {
    pf_sdk::errors::check_catalogue(codes::ALL).unwrap();
}

#[tokio::test]
async fn manifest_declares_the_home_page_and_no_widgets() {
    let h = pf_testkit::harness(DashboardModule).await;
    let (status, m) = h.get("/_hb/manifest").await;
    assert_eq!(status, 200);
    assert_eq!(m["id"], "dashboard");
    let nav = &m["nav"][0];
    assert_eq!(nav["space"], "home");
    assert_eq!(nav["section"], "dashboard");
    assert_eq!(nav["path"], "/");
    assert_eq!(nav["order"], 10);
    assert_eq!(nav["icon"], "layout-dashboard");
    assert_eq!(nav["routes"][0], json!({ "pattern": "/", "page": "home" }));
    assert_eq!(m["widgets"], json!([]));
    assert_eq!(m["settings"], json!([]));
}

#[tokio::test]
async fn without_a_layout_the_default_is_generated_from_available_widgets() {
    let h = pf_testkit::harness(DashboardModule).await;
    // No modules running: an empty default.
    let (status, l) = h.get("/layout").await;
    assert_eq!(status, 200);
    assert_eq!(l, json!({ "items": [], "is_default": true }));

    h.host.set_widgets(vec![
        sm("zz.extra"),
        sm("docker.summary"),
        sm("system.cpu"),
        sm("aa.extra"),
    ]);
    let (_, l) = h.get("/layout").await;
    assert_eq!(l["is_default"], true);
    assert_eq!(
        ids(&l),
        ["system.cpu", "docker.summary", "aa.extra", "zz.extra"]
    );
    assert_eq!(
        l["items"][0],
        json!({ "widget_id": "system.cpu", "size": "S", "config": null })
    );

    h.host.set_widgets(three_modules());
    let (_, l) = h.get("/layout").await;
    assert_eq!(
        ids(&l),
        [
            "system.cpu",
            "system.memory",
            "docker.summary",
            "plex.now_playing"
        ]
    );
    assert_eq!(l["items"][3]["size"], "L");
}

#[tokio::test]
async fn put_then_get_round_trips_in_order() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(three_modules());
    let items = json!([
        { "widget_id": "plex.now_playing", "size": "M", "config": { "connection": 2 } },
        { "widget_id": "system.cpu", "size": "M" }
    ]);
    let (status, saved) = put(&h, items).await;
    assert_eq!(status, 200);
    assert_eq!(saved["is_default"], false);
    let (_, l) = h.get("/layout").await;
    assert_eq!(l, saved);
    assert_eq!(ids(&l), ["plex.now_playing", "system.cpu"]);
    assert_eq!(l["items"][0]["config"], json!({ "connection": 2 }));
    assert_eq!(l["items"][1]["config"], Value::Null);

    // An empty saved layout is a real layout, not the default.
    assert_eq!(put(&h, json!([])).await.0, 200);
    assert_eq!(
        h.get("/layout").await.1,
        json!({ "items": [], "is_default": false })
    );
}

#[tokio::test]
async fn put_rejects_unknown_ids_and_unsupported_sizes() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(three_modules());

    let (status, e) = put(&h, json!([{ "widget_id": "system.cpu", "size": "S" }, { "widget_id": "nope.thing", "size": "S" }])).await;
    assert_eq!(status, 400);
    assert_eq!(e["error"]["code"], "DASHBOARD-RT-002");
    assert_eq!(e["error"]["details"]["index"], "1");
    assert_eq!(e["error"]["details"]["widget_id"], "nope.thing");

    let (status, e) = put(&h, json!([{ "widget_id": "system.cpu", "size": "XL" }])).await;
    assert_eq!(status, 400);
    assert_eq!(e["error"]["code"], "DASHBOARD-RT-003");

    let (status, e) = put(&h, json!([{ "widget_id": "system.cpu", "size": "S" }, { "widget_id": "system.cpu", "size": "M" }])).await;
    assert_eq!(status, 400);
    assert_eq!(e["error"]["code"], "DASHBOARD-RT-004");

    let too_many: Vec<Value> = (0..65)
        .map(|n| json!({ "widget_id": "system.cpu", "size": "S", "config": n }))
        .collect();
    let (status, e) = put(&h, Value::Array(too_many)).await;
    assert_eq!(status, 400);
    assert_eq!(e["error"]["code"], "DASHBOARD-RT-001");

    // Not a size at all, or not JSON: the error envelope, not axum's plain text.
    let (status, e) = put(&h, json!([{ "widget_id": "system.cpu", "size": "XXL" }])).await;
    assert_eq!(status, 400);
    assert_eq!(e["error"]["code"], "DASHBOARD-RT-006");

    // Nothing was stored by the failed attempts.
    assert_eq!(h.get("/layout").await.1["is_default"], true);
}

#[tokio::test]
async fn a_disabled_modules_widgets_are_filtered_on_read_kept_in_storage_and_come_back() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(three_modules());
    let items = json!([
        { "widget_id": "system.cpu", "size": "S" },
        { "widget_id": "docker.summary", "size": "M" },
        { "widget_id": "system.memory", "size": "S" }
    ]);
    assert_eq!(put(&h, items).await.0, 200);

    // Docker is disabled.
    h.host
        .set_widgets(vec![sm("system.cpu"), sm("system.memory")]);
    let (_, l) = h.get("/layout").await;
    assert_eq!(ids(&l), ["system.cpu", "system.memory"]);
    assert_eq!(l["is_default"], false);
    let raw = store::load(&h.ctx.db, 1).await.unwrap().unwrap();
    assert_eq!(raw.len(), 3, "the hidden docker item is still stored");

    // The user saves while docker is off (reordered); the docker item is kept in place.
    let items = json!([{ "widget_id": "system.memory", "size": "M" }, { "widget_id": "system.cpu", "size": "S" }]);
    let (_, saved) = put(&h, items).await;
    assert_eq!(ids(&saved), ["system.memory", "system.cpu"]);
    let raw = store::load(&h.ctx.db, 1).await.unwrap().unwrap();
    let raw_ids: Vec<_> = raw.iter().map(|i| i.widget_id.as_str()).collect();
    assert_eq!(raw_ids, ["system.memory", "docker.summary", "system.cpu"]);

    // Docker is enabled again: its tile reappears with its saved size.
    h.host.set_widgets(three_modules());
    let (_, l) = h.get("/layout").await;
    assert_eq!(ids(&l), ["system.memory", "docker.summary", "system.cpu"]);
    assert_eq!(l["items"][1]["size"], "M");
}

#[tokio::test]
async fn layouts_are_per_user() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(three_modules());
    let a = json!({ "items": [{ "widget_id": "system.cpu", "size": "M" }] });
    let b = json!({ "items": [{ "widget_id": "plex.now_playing", "size": "L" }, { "widget_id": "docker.summary", "size": "S" }] });
    assert_eq!(send_as(&h, 7, "PUT", "/layout", Some(a)).await.0, 200);
    assert_eq!(send_as(&h, 8, "PUT", "/layout", Some(b)).await.0, 200);
    assert_eq!(
        ids(&send_as(&h, 7, "GET", "/layout", None).await.1),
        ["system.cpu"]
    );
    assert_eq!(
        ids(&send_as(&h, 8, "GET", "/layout", None).await.1),
        ["plex.now_playing", "docker.summary"]
    );
    // A third user still gets the default.
    assert_eq!(
        send_as(&h, 9, "GET", "/layout", None).await.1["is_default"],
        true
    );
    // Resetting one user leaves the other alone.
    assert_eq!(send_as(&h, 7, "POST", "/layout/reset", None).await.0, 204);
    assert_eq!(
        send_as(&h, 7, "GET", "/layout", None).await.1["is_default"],
        true
    );
    assert_eq!(
        ids(&send_as(&h, 8, "GET", "/layout", None).await.1),
        ["plex.now_playing", "docker.summary"]
    );
}

#[tokio::test]
async fn reset_returns_to_the_default_and_drops_hidden_items() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(three_modules());
    assert_eq!(
        put(&h, json!([{ "widget_id": "docker.summary", "size": "M" }]))
            .await
            .0,
        200
    );
    let (status, _) = h
        .send("POST", "/layout/reset", Some(Role::Viewer), None)
        .await;
    assert_eq!(status, 204);
    let (_, l) = h.get("/layout").await;
    assert_eq!(l["is_default"], true);
    assert_eq!(
        ids(&l),
        [
            "system.cpu",
            "system.memory",
            "docker.summary",
            "plex.now_playing"
        ]
    );
    assert!(store::load(&h.ctx.db, 1).await.unwrap().is_none());
    // Resetting with nothing stored is fine.
    assert_eq!(
        h.send("POST", "/layout/reset", Some(Role::Viewer), None)
            .await
            .0,
        204
    );
}

#[tokio::test]
async fn a_damaged_row_falls_back_to_the_default() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(vec![sm("system.cpu")]);
    pf_sdk::sqlx::query("INSERT INTO dashboard_layouts (user_id, layout_json, updated_at) VALUES (1, 'not json', 0)")
        .execute(&h.ctx.db.write)
        .await
        .unwrap();
    let (status, l) = h.get("/layout").await;
    assert_eq!(status, 200);
    assert_eq!(l["is_default"], true);
    assert_eq!(
        put(&h, json!([{ "widget_id": "system.cpu", "size": "M" }]))
            .await
            .0,
        200
    );
    assert_eq!(h.get("/layout").await.1["items"][0]["size"], "M");
}

#[tokio::test]
async fn every_route_needs_an_identity() {
    let h = pf_testkit::harness(DashboardModule).await;
    h.host.set_widgets(three_modules());
    assert_eq!(h.send("GET", "/layout", None, None).await.0, 401);
    assert_eq!(
        h.send("PUT", "/layout", None, Some(json!({ "items": [] })))
            .await
            .0,
        401
    );
    assert_eq!(h.send("POST", "/layout/reset", None, None).await.0, 401);
    assert_eq!(h.send("GET", "/widgets", None, None).await.0, 401);
}

#[tokio::test]
async fn widgets_and_layouts_are_filtered_by_role() {
    let h = pf_testkit::harness(DashboardModule).await;
    let mut w = three_modules();
    w.push(widget(
        "private.browse",
        &[WidgetSize::M],
        WidgetSize::M,
        Role::Admin,
    ));
    h.host.set_widgets(w);

    let (status, v) = h.send("GET", "/widgets", Some(Role::Viewer), None).await;
    assert_eq!(status, 200);
    assert_eq!(v["next_cursor"], Value::Null);
    let viewer_ids: Vec<_> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    // Sorted by module, then id; the admin-only widget is absent.
    assert_eq!(
        viewer_ids,
        [
            "docker.summary",
            "plex.now_playing",
            "system.cpu",
            "system.memory"
        ]
    );
    assert_eq!(v["items"][0]["module"], "docker");
    assert_eq!(v["items"][0]["sizes"], json!(["S", "M"]));

    let (_, v) = h.send("GET", "/widgets", Some(Role::Admin), None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 5);

    // A viewer cannot place an admin-only widget, and the default omits it for them.
    let (status, e) = put(&h, json!([{ "widget_id": "private.browse", "size": "M" }])).await;
    assert_eq!(status, 400);
    assert_eq!(e["error"]["code"], "DASHBOARD-RT-002");
    assert!(!ids(&h.get("/layout").await.1).contains(&"private.browse".to_owned()));
    let (_, admin_default) = h.send("GET", "/layout", Some(Role::Admin), None).await;
    assert!(ids(&admin_default).contains(&"private.browse".to_owned()));
}
