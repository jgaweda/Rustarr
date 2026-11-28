use axum::{body::Body, http::{Request, StatusCode}};
use host_proto::{CatalogEntry, Host};
use http_body_util::BodyExt;
use sha2::{Digest, Sha256};
use tower::ServiceExt;

async fn send(r: &axum::Router, method: &str, uri: &str) -> (StatusCode, String) {
    let resp = r.clone().oneshot(Request::builder().method(method).uri(uri).body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn enable_installs_and_disable_removes() {
    let pack = std::path::PathBuf::from(env!("CARGO_BIN_EXE_demo_module"));
    let sha = Sha256::digest(std::fs::read(&pack).unwrap()).iter().map(|b| format!("{b:02x}")).collect::<String>();
    let data = std::env::temp_dir().join(format!("pf-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let host = Host::new(&data, vec![CatalogEntry { id: "demo".into(), version: "0.1.0".into(), binary: pack.clone(), sha256: sha }]);
    let r = host.router();

    // Not enabled: nothing on disk, no nav, routes 404.
    assert!(!data.join("modules/demo").exists());
    assert_eq!(send(&r, "GET", "/api/m/demo/count").await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&r, "GET", "/api/shell/manifest").await.1, "[]");

    // Enable: installed, running, proxied, nav present.
    assert_eq!(send(&r, "PUT", "/api/shell/modules/demo").await.0, StatusCode::NO_CONTENT);
    assert!(host.is_installed("demo"));
    assert_eq!(send(&r, "GET", "/api/m/demo/count").await, (StatusCode::OK, "42".into()));
    assert!(send(&r, "GET", "/api/shell/manifest").await.1.contains("/server/demo"));
    // The private control surface is not reachable through the proxy.
    assert_eq!(send(&r, "GET", "/api/m/demo/_hb/manifest").await.0, StatusCode::NOT_FOUND);

    // Disable: process gone, code gone, data kept.
    assert_eq!(send(&r, "DELETE", "/api/shell/modules/demo").await.0, StatusCode::NO_CONTENT);
    assert!(!host.is_installed("demo"));
    assert!(data.join("modules/demo/data/touched").exists());
    assert_eq!(send(&r, "GET", "/api/m/demo/count").await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&r, "GET", "/api/shell/manifest").await.1, "[]");

    // A tampered pack is refused and leaves nothing running.
    let bad = Host::new(&data, vec![CatalogEntry { id: "demo".into(), version: "0.1.0".into(), binary: pack, sha256: "00".into() }]);
    assert!(bad.enable("demo").await.is_err());

    host.disable("demo", true).await.unwrap();
    assert!(!data.join("modules/demo").exists());
}
