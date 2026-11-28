//! Static assets (ARCH 10): the SPA shell with `index.html` fallback, and each installed
//! module's web bundle at `/m/<id>/<version>/*` (exists only while the module is installed).
//!
//! The shell is read from `PF_SHELL_DIR` (or `web/shell/build`) on disk. Embedding it into the
//! release binary with rust-embed is task P1.1. Without a built shell a small placeholder page
//! is served so the API can be exercised.
use std::path::{Path, PathBuf};

use axum::{
    body::Body,
    extract::{Path as UrlPath, State},
    http::{HeaderValue, StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
};

use crate::{app::AppState, auth::AuthUser, error::HostError};

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

/// Map a URL path to a file under `root`, refusing anything but plain relative parts.
pub fn safe_join(root: &Path, url_path: &str) -> Option<PathBuf> {
    let rel = Path::new(url_path.trim_start_matches('/'));
    if url_path.contains('\\') || !pf_pack::safe_relative(rel) {
        return None;
    }
    Some(root.join(rel))
}

async fn file_response(path: &Path, cache: &'static str) -> Option<Response> {
    let bytes = tokio::fs::read(path).await.ok()?;
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut resp = Response::new(Body::from(bytes));
    let h = resp.headers_mut();
    if let Ok(v) = HeaderValue::from_str(mime.as_ref()) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    Some(resp)
}

/// `GET /m/{id}/{version}/{*path}`
pub async fn module_asset(
    State(app): State<AppState>,
    _u: AuthUser,
    UrlPath((id, version, path)): UrlPath<(String, String, String)>,
) -> Response {
    let Some(root) = app.modules.web_dir(&id, &version) else {
        return HostError::not_found().into_response();
    };
    match safe_join(&root, &path) {
        Some(p) => file_response(&p, IMMUTABLE)
            .await
            .unwrap_or_else(|| HostError::not_found().into_response()),
        None => HostError::bad_request("bad_path", "Invalid asset path.").into_response(),
    }
}

/// Everything else: a file of the built shell, or `index.html` for SPA routes.
pub async fn spa(State(app): State<AppState>, uri: Uri) -> Response {
    let path = uri.path();
    if path.starts_with("/api/") || path == "/api" || path.starts_with("/m/") {
        return HostError::not_found().into_response();
    }
    let Some(root) = app.cfg.shell_dir.clone() else {
        return Html(PLACEHOLDER).into_response();
    };
    if path != "/"
        && let Some(p) = safe_join(&root, path)
        && p.is_file()
    {
        let cache = if path.starts_with("/_app/immutable/") {
            IMMUTABLE
        } else {
            "no-cache"
        };
        if let Some(r) = file_response(&p, cache).await {
            return r;
        }
    }
    index_response(&root).await
}

/// `index.html` with a policy that also allows its own inline boot script, by hash. The page
/// is built once and the hashes are derived from the file actually served, so a rebuild needs
/// no host change (this closes DECISIONS L20).
async fn index_response(root: &Path) -> Response {
    let Some(mut resp) = file_response(&root.join("index.html"), "no-cache").await else {
        return (StatusCode::NOT_FOUND, "shell index.html missing").into_response();
    };
    if let Ok(html) = tokio::fs::read_to_string(root.join("index.html")).await {
        let hashes = inline_script_hashes(&html);
        if !hashes.is_empty() {
            let scripts = hashes
                .iter()
                .map(|h| format!("'sha256-{h}'"))
                .collect::<Vec<_>>()
                .join(" ");
            let csp = crate::auth::BASE_CSP.replacen(
                "default-src 'self';",
                &format!("default-src 'self'; script-src 'self' {scripts};"),
                1,
            );
            if let Ok(v) = HeaderValue::from_str(&csp) {
                resp.headers_mut()
                    .insert(header::CONTENT_SECURITY_POLICY, v);
            }
        }
    }
    resp
}

/// Base64 SHA-256 of the body of every inline `<script>` (one without a `src` attribute).
pub fn inline_script_hashes(html: &str) -> Vec<String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha256};
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<script") {
        let open = at + i;
        let Some(gt) = lower[open..].find('>') else {
            break;
        };
        let tag = &lower[open..open + gt];
        let body_start = open + gt + 1;
        let Some(end) = lower[body_start..].find("</script") else {
            break;
        };
        if !tag.contains(" src=") && !tag.contains("\tsrc=") && !tag.contains("\nsrc=") {
            let body = &html[body_start..body_start + end];
            out.push(STANDARD.encode(Sha256::digest(body.as_bytes())));
        }
        at = body_start + end;
    }
    out
}

const PLACEHOLDER: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>the platform</title>
<style>body{font:16px system-ui;background:#16181d;color:#eee;max-width:40rem;margin:4rem auto;padding:0 1rem}code{color:#e9c46a}</style>
</head><body>
<h1>The host is running</h1>
<p>The web shell is not built, so this placeholder is shown instead.</p>
<p>Build it with <code>pnpm -C web/shell build</code>, or set <code>PF_SHELL_DIR</code>.</p>
<p>The API answers at <code>/api/shell/manifest</code> and <code>/healthz</code>.</p>
</body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_scripts_are_hashed_and_external_ones_are_not() {
        let html = "<script src=\"/a.js\"></script><script>x=1</script><SCRIPT type=\"module\">y=2</SCRIPT>";
        let hs = inline_script_hashes(html);
        assert_eq!(hs.len(), 2);
        assert_eq!(hs[0], "HyBrEcI+KMwlDe1/wAmNOCOoRnpUNA8axOU1y4VEST8=");
        assert_ne!(hs[0], hs[1]);
    }

    #[test]
    fn traversal_is_rejected() {
        let root = Path::new("/srv/web");
        assert_eq!(safe_join(root, "/entry.js"), Some(root.join("entry.js")));
        assert_eq!(
            safe_join(root, "assets/a.css"),
            Some(root.join("assets/a.css"))
        );
        assert_eq!(safe_join(root, "../secret"), None);
        assert_eq!(safe_join(root, "a/../../b"), None);
        assert_eq!(safe_join(root, "..\\b"), None);
        assert_eq!(safe_join(root, ""), None);
    }
}
