//! Host side: install a module pack, run it as a child process, proxy to it, uninstall it.
use std::{collections::HashMap, path::{Path, PathBuf}, process::Stdio, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path as UrlPath, Request, State},
    http::{StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, delete, get, put},
};
use http_body_util::BodyExt;
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::{net::UnixStream, process::{Child, Command}, sync::RwLock};

/// One entry of the catalog (index.json). `path` is a local file here; a URL in the real host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub version: String,
    pub binary: PathBuf,
    pub sha256: String,
}

struct Running {
    child: Child,
    socket: PathBuf,
    manifest: serde_json::Value,
}

#[derive(Clone)]
pub struct Host {
    root: PathBuf, // <data>/modules
    catalog: Arc<HashMap<String, CatalogEntry>>,
    running: Arc<RwLock<HashMap<String, Running>>>,
}

fn err(status: StatusCode, code: &str) -> Response {
    (status, Json(serde_json::json!({ "error": { "code": code } }))).into_response()
}

impl Host {
    pub fn new(data_dir: &Path, catalog: Vec<CatalogEntry>) -> Self {
        Self {
            root: data_dir.join("modules"),
            catalog: Arc::new(catalog.into_iter().map(|c| (c.id.clone(), c)).collect()),
            running: Arc::default(),
        }
    }
    fn dir(&self, id: &str) -> PathBuf { self.root.join(id) }
    pub fn is_installed(&self, id: &str) -> bool { self.dir(id).join("bin").exists() }

    /// Enable = verify, install, start. Nothing of the module exists on disk before this.
    pub async fn enable(&self, id: &str) -> anyhow::Result<()> {
        let entry = self.catalog.get(id).ok_or_else(|| anyhow::anyhow!("unknown module {id}"))?;
        if self.running.read().await.contains_key(id) { return Ok(()); }
        let bytes = tokio::fs::read(&entry.binary).await?;
        let digest = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
        anyhow::ensure!(digest == entry.sha256, "checksum mismatch for {id}");
        let bin_dir = self.dir(id).join("bin");
        tokio::fs::create_dir_all(&bin_dir).await?;
        let bin = bin_dir.join(format!("pf-mod-{id}"));
        tokio::fs::write(&bin, &bytes).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tokio::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).await?;
        }
        self.start(id, &bin).await
    }

    async fn start(&self, id: &str, bin: &Path) -> anyhow::Result<()> {
        let socket = self.dir(id).join("module.sock");
        let child = Command::new(bin)
            .env_clear()
            .env("PF_SOCKET", &socket)
            .env("PF_MODULE_DATA", self.dir(id).join("data"))
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        // Ready when the module answers its manifest. Give up after 5 seconds.
        let mut manifest = None;
        for _ in 0..100 {
            if let Ok(resp) = call(&socket, Request::get("/_hb/manifest").body(Body::empty())?).await {
                let body = resp.into_body().collect().await?.to_bytes();
                manifest = Some(serde_json::from_slice(&body)?);
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let manifest = manifest.ok_or_else(|| anyhow::anyhow!("module {id} did not become ready"))?;
        self.running.write().await.insert(id.to_owned(), Running { child, socket, manifest });
        Ok(())
    }

    /// Disable = stop and remove code. Data is kept unless `purge` is set.
    pub async fn disable(&self, id: &str, purge: bool) -> anyhow::Result<()> {
        if let Some(mut r) = self.running.write().await.remove(id) {
            let _ = r.child.kill().await;
            let _ = tokio::fs::remove_file(&r.socket).await;
        }
        let _ = tokio::fs::remove_dir_all(self.dir(id).join("bin")).await;
        if purge { let _ = tokio::fs::remove_dir_all(self.dir(id)).await; }
        Ok(())
    }

    pub async fn nav(&self) -> Vec<serde_json::Value> {
        self.running.read().await.values()
            .flat_map(|r| r.manifest["nav"].as_array().cloned().unwrap_or_default()).collect()
    }

    pub fn router(&self) -> Router {
        Router::new()
            .route("/api/shell/manifest", get(|State(h): State<Host>| async move { Json(h.nav().await) }))
            .route("/api/shell/modules/{id}", put(|State(h): State<Host>, UrlPath(id): UrlPath<String>| async move {
                match h.enable(&id).await { Ok(()) => StatusCode::NO_CONTENT.into_response(), Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response() }
            }))
            .route("/api/shell/modules/{id}", delete(|State(h): State<Host>, UrlPath(id): UrlPath<String>| async move {
                let _ = h.disable(&id, false).await; StatusCode::NO_CONTENT
            }))
            .route("/api/m/{id}/{*rest}", any(proxy))
            .with_state(self.clone())
    }
}

/// One HTTP/1 request over the module's Unix socket.
async fn call(socket: &Path, req: Request) -> anyhow::Result<hyper::Response<hyper::body::Incoming>> {
    let stream = UnixStream::connect(socket).await?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(conn);
    Ok(sender.send_request(req).await?)
}

async fn proxy(State(h): State<Host>, UrlPath((id, rest)): UrlPath<(String, String)>, mut req: Request) -> Response {
    // `/_hb/*` is the host's private control surface on a module; never reachable from outside.
    if rest.starts_with("_hb") { return err(StatusCode::NOT_FOUND, "not_found"); }
    let socket = match h.running.read().await.get(&id) {
        Some(r) => r.socket.clone(),
        None => return err(StatusCode::NOT_FOUND, "module_not_installed"),
    };
    let query = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
    let Ok(uri) = format!("/{rest}{query}").parse::<Uri>() else { return err(StatusCode::BAD_REQUEST, "bad_path") };
    *req.uri_mut() = uri;
    req.headers_mut().insert("host", axum::http::HeaderValue::from_static("module"));
    // The real host strips client auth here and adds X-PF-User / X-PF-Role.
    match call(&socket, req).await {
        Ok(resp) => resp.map(Body::new).into_response(),
        Err(_) => err(StatusCode::BAD_GATEWAY, "module_unreachable"),
    }
}
