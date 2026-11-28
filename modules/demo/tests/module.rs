//! Module tests: the real router and a real ModuleCtx on a temp database, with the
//! recording fake host from pf-testkit. No host process, no network.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use pf_mod_demo::{DemoModule, codes, model::TOPIC_SUMMARY};
use pf_sdk::wire::Role;

#[test]
fn error_catalogue_is_valid() {
    pf_sdk::errors::check_catalogue(codes::ALL).unwrap();
}

#[tokio::test]
async fn manifest_declares_nav_route_widget_and_settings() {
    let h = pf_testkit::harness(DemoModule::default()).await;
    let (status, m) = h.get("/_hb/manifest").await;
    assert_eq!(status, 200);
    assert_eq!(m["id"], "demo");
    assert_eq!(m["nav"][0]["routes"][0]["page"], "main");
    assert_eq!(m["widgets"][0]["id"], "demo.summary");
    assert_eq!(m["settings"][0]["key"], "interval_ms");
}

#[tokio::test]
async fn collector_fills_the_snapshot_and_publishes_once_per_change() {
    let module = DemoModule::default();
    let h = pf_testkit::harness(DemoModule {
        summary: module.summary.clone(),
    })
    .await;
    assert_eq!(h.get("/summary").await.1["data"], serde_json::Value::Null);
    h.start(&module).await.unwrap();
    // The first run happens immediately on start.
    for _ in 0..200 {
        if module.summary.get().is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let (status, body) = h.get("/summary").await;
    assert_eq!(status, 200);
    assert_eq!(body["data"]["total"], 1);
    assert_eq!(body["stale"], false);
    h.shutdown().await; // also flushes the event bus
    assert_eq!(h.host.published_on(TOPIC_SUMMARY).len(), 1);
}

#[tokio::test]
async fn reset_is_admin_only_and_audited() {
    let h = pf_testkit::harness(DemoModule::default()).await;
    assert_eq!(
        h.send("POST", "/reset", Some(Role::Viewer), None).await.0,
        403
    );
    assert_eq!(h.send("POST", "/reset", None, None).await.0, 401);
    assert_eq!(
        h.send("POST", "/reset", Some(Role::Admin), None).await.0,
        204
    );
    let audit = h.host.audit_rows();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].action, "demo.reset");
}

#[tokio::test]
async fn settings_are_validated_and_admin_only() {
    let h = pf_testkit::harness(DemoModule::default()).await;
    let bad = serde_json::json!({ "value": 5 });
    assert_eq!(
        h.send(
            "PUT",
            "/_hb/settings/interval_ms",
            Some(Role::Admin),
            Some(bad)
        )
        .await
        .0,
        400
    );
    let good = serde_json::json!({ "value": 250 });
    assert_eq!(
        h.send(
            "PUT",
            "/_hb/settings/interval_ms",
            Some(Role::Viewer),
            Some(good.clone())
        )
        .await
        .0,
        403
    );
    assert_eq!(
        h.send(
            "PUT",
            "/_hb/settings/interval_ms",
            Some(Role::Admin),
            Some(good)
        )
        .await
        .0,
        204
    );
    let (_, s) = h
        .send("GET", "/_hb/settings", Some(Role::Admin), None)
        .await;
    assert_eq!(s["values"]["interval_ms"], 250);
}
