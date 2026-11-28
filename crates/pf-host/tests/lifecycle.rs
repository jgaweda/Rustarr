//! The P0 exit gate, end to end with a real module process (ARCH 1, task P0.7):
//! on a fresh data directory there is no module on disk; enabling the demo module installs
//! it, adds its nav entry and serves its routes; disabling removes its process, code, nav
//! and routes and keeps its data; re-enabling restores the data; purge removes everything.
//!
//! The demo pack is built from `modules/demo` by running cargo, because the host must not
//! depend on any module crate, not even as a dev-dependency (ARCH 2).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

use axum::{Router, body::Body, http::Request};
use http_body_util::BodyExt;
use pf_core::Clock;
use pf_host::{AppState, Config, auth::hash_token};
use tower::ServiceExt;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// Build pf-mod-demo once per test binary and pack it into a catalog directory.
fn demo_catalog() -> &'static (PathBuf, PathBuf) {
    static CAT: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    CAT.get_or_init(|| {
        let ws = workspace();
        let status = std::process::Command::new(env!("CARGO"))
            .args(["build", "-q", "-p", "pf-mod-demo"])
            .current_dir(&ws)
            .status()
            .unwrap();
        assert!(status.success(), "building pf-mod-demo failed");
        let target = std::env::var("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| ws.join("target"));
        let bin = target.join("debug").join(pf_pack::binary_name("demo"));
        let manifest = pf_pack::parse_manifest(
            &std::fs::read_to_string(ws.join("modules/demo/module.json")).unwrap(),
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("pf-lifecycle-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let input = pf_pack::PackInput {
            manifest: manifest.clone(),
            binary: Some(bin),
            web_dir: None,
        };
        let built = pf_pack::build_pack(&input, &dir, &pf_pack::current_platform()).unwrap();
        let index = pf_pack::make_index(
            0,
            vec![(manifest, pf_pack::current_platform(), built.target)],
        );
        std::fs::write(
            dir.join("index.json"),
            serde_json::to_vec_pretty(&index).unwrap(),
        )
        .unwrap();
        (dir.clone(), dir.join("index.json"))
    })
}

struct Host {
    state: AppState,
    router: Router,
    data: tempfile::TempDir,
    admin: String,
    viewer: String,
}

async fn host(source: &Path, allow_unsigned: bool) -> Host {
    let data = tempfile::tempdir().unwrap();
    let src = format!("file://{}", source.display());
    let vars = [
        ("PF_DATA_DIR", data.path().display().to_string()),
        ("PF_MODULE_SOURCE", src),
        (
            "PF_ALLOW_UNSIGNED",
            if allow_unsigned {
                "1".into()
            } else {
                String::new()
            },
        ),
        ("PF_LOG", "warn".into()),
    ];
    let cfg = Config::from_lookup(|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()))
        .unwrap();
    let state = AppState::new(cfg, Clock::real()).await.unwrap();
    let (l, ep) = pf_ipc::bind_at(&data.path().join("host.sock"))
        .await
        .unwrap();
    state.modules.set_host_api(ep);
    tokio::spawn(pf_ipc::serve(
        l,
        pf_host::hostapi::router(state.clone()),
        std::future::pending(),
    ));
    let router = pf_host::router(state.clone());

    // An admin through the real setup route, and a viewer inserted directly.
    let resp = router
        .clone()
        .oneshot(
            Request::post("/api/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"username":"owner","password":"correct horse"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let cookie = resp.headers()["set-cookie"].to_str().unwrap();
    let admin = cookie
        .split(';')
        .next()
        .unwrap()
        .trim_start_matches("pf_session=")
        .to_owned();
    let vid: i64 = sqlx::query_scalar("INSERT INTO pf_users (username, password_hash, role, created_at) VALUES ('guest', 'x', 'viewer', 0) RETURNING id")
        .fetch_one(&state.db.write).await.unwrap();
    let viewer = "viewer-session-token".to_owned();
    sqlx::query("INSERT INTO pf_sessions (id_hash, user_id, created_at, last_seen_at, expires_at) VALUES (?, ?, 0, 0, ?)")
        .bind(hash_token(&viewer)).bind(vid).bind(i64::MAX).execute(&state.db.write).await.unwrap();
    Host {
        state,
        router,
        data,
        admin,
        viewer,
    }
}

impl Host {
    async fn call(
        &self,
        method: &str,
        uri: &str,
        session: Option<&str>,
    ) -> (u16, serde_json::Value) {
        let mut b = Request::builder()
            .method(method)
            .uri(uri)
            .header("x-pf-request", "1");
        if let Some(s) = session {
            b = b.header("cookie", format!("pf_session={s}"));
        }
        let resp = self
            .router
            .clone()
            .oneshot(b.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }
    async fn admin(&self, method: &str, uri: &str) -> (u16, serde_json::Value) {
        self.call(method, uri, Some(&self.admin.clone())).await
    }
    fn module_dir(&self) -> PathBuf {
        self.data.path().join("modules/demo")
    }
}

#[tokio::test]
async fn enable_installs_and_disable_removes() {
    let (packs, _) = demo_catalog();
    let h = host(packs, true).await;

    // Not enabled: nothing on disk, no nav, routes 404.
    assert!(!h.module_dir().exists());
    assert_eq!(h.admin("GET", "/api/m/demo/summary").await.0, 404);
    let (_, m) = h.admin("GET", "/api/shell/manifest").await;
    assert_eq!(m["nav"], serde_json::json!([]));
    assert_eq!(m["flags"]["allow_unsigned"], true);
    let (_, cat) = h.admin("GET", "/api/shell/catalog").await;
    assert_eq!(cat["modules"][0]["id"], "demo");

    // Only an admin may enable, and only signed in.
    assert_eq!(
        h.call("PUT", "/api/shell/modules/demo", Some(&h.viewer.clone()))
            .await
            .0,
        403
    );
    assert_eq!(h.call("PUT", "/api/shell/modules/demo", None).await.0, 401);

    // Enable: installed, running, proxied, in the nav.
    let (status, body) = h.admin("PUT", "/api/shell/modules/demo").await;
    assert_eq!(status, 204, "{body}");
    assert!(
        h.module_dir()
            .join("versions/0.1.0/bin")
            .join(pf_pack::binary_name("demo"))
            .is_file()
    );
    let (status, _) = h.admin("GET", "/api/m/demo/summary").await;
    assert_eq!(status, 200);
    let (_, m) = h
        .call("GET", "/api/shell/manifest", Some(&h.viewer.clone()))
        .await;
    assert_eq!(m["nav"][0]["path"], "/tools/demo");
    assert_eq!(m["modules"][0]["state"], "running");
    // The private control surface is not reachable through the proxy.
    assert_eq!(h.admin("GET", "/api/m/demo/_hb/manifest").await.0, 404);
    // Identity is forwarded: a viewer cannot use the module's admin route.
    assert_eq!(
        h.call("POST", "/api/m/demo/reset", Some(&h.viewer.clone()))
            .await
            .0,
        403
    );
    // Settings are fronted by the host.
    let (status, s) = h.admin("GET", "/api/settings/demo").await;
    assert_eq!(
        (status, s["values"]["interval_ms"].clone()),
        (200, serde_json::json!(5000))
    );

    // The module's collector published through the host API into the hub.
    let mut seen = false;
    for _ in 0..100 {
        if !h
            .state
            .hub
            .subscribe(vec!["demo.summary".into()])
            .1
            .is_empty()
        {
            seen = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(seen, "demo.summary never reached the hub");
    let total_before: i64 = {
        let (_, b) = h.admin("GET", "/api/m/demo/summary").await;
        b["data"]["total"].as_i64().unwrap()
    };
    assert!(total_before >= 1);

    // Disable: process gone, code gone, data kept, routes gone.
    let (status, body) = h.admin("DELETE", "/api/shell/modules/demo").await;
    assert_eq!(status, 200, "{body}");
    assert!(!h.module_dir().join("versions").exists());
    assert!(h.module_dir().join("data/module.db").is_file());
    assert_eq!(h.admin("GET", "/api/m/demo/summary").await.0, 404);
    assert_eq!(
        h.admin("GET", "/api/shell/manifest").await.1["nav"],
        serde_json::json!([])
    );

    // Re-enable: the previous data is back (the sample count continues).
    assert_eq!(h.admin("PUT", "/api/shell/modules/demo").await.0, 204);
    let (_, b) = h.admin("GET", "/api/m/demo/summary").await;
    let mut total_after = b["data"]["total"].as_i64().unwrap_or(0);
    for _ in 0..100 {
        if total_after > total_before {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        total_after = h.admin("GET", "/api/m/demo/summary").await.1["data"]["total"]
            .as_i64()
            .unwrap_or(0);
    }
    assert!(
        total_after > total_before,
        "data was not kept: {total_before} -> {total_after}"
    );

    // Purge: nothing left.
    assert_eq!(
        h.admin("DELETE", "/api/shell/modules/demo?purge=true")
            .await
            .0,
        200
    );
    assert!(!h.module_dir().exists());

    // The audit log recorded the actions.
    let (_, audit) = h.admin("GET", "/api/audit").await;
    assert!(
        audit["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["action"] == "module.enable")
    );
}

#[tokio::test]
async fn installed_modules_start_on_boot_without_the_source() {
    let (packs, _) = demo_catalog();
    // Copy the catalog so this test can remove it.
    let src = tempfile::tempdir().unwrap();
    for e in std::fs::read_dir(packs).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, src.path().join(p.file_name().unwrap())).unwrap();
    }
    let h = host(src.path(), true).await;
    assert_eq!(h.admin("PUT", "/api/shell/modules/demo").await.0, 204);
    h.state.modules.shutdown_all().await;
    drop(src); // the catalog is gone

    // A new host over the same data directory.
    let cfg = Config::from_lookup(|k| match k {
        "PF_DATA_DIR" => Some(h.data.path().display().to_string()),
        "PF_MODULE_SOURCE" => Some("file:///nonexistent".into()),
        _ => None,
    })
    .unwrap();
    let state = AppState::new(cfg, Clock::real()).await.unwrap();
    state.modules.boot().await;
    let slot = state.modules.slot("demo").expect("demo booted");
    assert_eq!(
        slot.state,
        pf_core::wire::ModuleState::Running,
        "{:?}",
        slot.last_error
    );
    state.modules.shutdown_all().await;
}

#[tokio::test]
async fn an_unsigned_catalog_is_refused() {
    let (packs, _) = demo_catalog();
    let h = host(packs, false).await;
    let (status, body) = h.admin("PUT", "/api/shell/modules/demo").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"]["code"], "HOST-MOD-003");
    assert!(!h.module_dir().exists());
}

#[tokio::test]
async fn a_tampered_pack_is_refused_and_leaves_nothing() {
    let (packs, index) = demo_catalog();
    let src = tempfile::tempdir().unwrap();
    for e in std::fs::read_dir(packs).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, src.path().join(p.file_name().unwrap())).unwrap();
    }
    let text = std::fs::read_to_string(index).unwrap();
    let mut idx: serde_json::Value = serde_json::from_str(&text).unwrap();
    let platform = pf_pack::current_platform();
    idx["modules"][0]["targets"][&platform]["sha256"] = serde_json::json!("00".repeat(32));
    std::fs::write(src.path().join("index.json"), idx.to_string()).unwrap();
    let h = host(src.path(), true).await;
    let (status, body) = h.admin("PUT", "/api/shell/modules/demo").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"]["code"], "PACK-SAFE-003");
    assert!(!h.module_dir().exists());
    assert_eq!(h.admin("GET", "/api/m/demo/summary").await.0, 404);
}
