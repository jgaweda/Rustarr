//! Local transport between the host and module processes (ARCH 1, 3.2, 3.4).
//!
//! In production (Linux) every module serves HTTP/1 on a Unix socket created with mode 0600,
//! and the host serves its host API on another. Tokio has no Unix sockets on Windows, so on
//! non-Unix platforms the same code binds `127.0.0.1:0` and writes the chosen address into the
//! file at the socket path. Either way the caller only ever handles a path and an
//! [`Endpoint`]. Loopback TCP is reachable by any local process, so every request also carries
//! a per-start token (`X-PF-Control` host to module, `X-PF-Module-Token` module to host).
//! See docs/DECISIONS.md, L3.
use std::{fmt, future::Future, net::SocketAddr, path::Path, str::FromStr};

use axum::{Router, body::Body};
use http_body_util::BodyExt;
use hyper::{Request, Response, body::Incoming};
use hyper_util::rt::TokioIo;
use pf_core::{PfError, pf_err};
use serde::{Serialize, de::DeserializeOwned};
use tokio::io::{AsyncRead, AsyncWrite};

pub mod codes {
    pf_core::define_errors! {
        IPC_CFG_ENDPOINT = ("IPC-CFG-001", "Invalid local endpoint", "The endpoint must look like unix:/path or tcp:127.0.0.1:port. This is set by the host; restart the module.", Error, 500);
        IPC_FS_BIND = ("IPC-FS-001", "Could not open the local socket", "Check that the data directory is writable and not on a network share.", Error, 500);
        IPC_FS_ADDR = ("IPC-FS-002", "Could not write the local address file", "Check that the data directory is writable.", Error, 500);
        IPC_CONN_CONNECT = ("IPC-CONN-001", "Could not connect to the local process", "The module may have stopped. Check its logs under Settings, Modules.", Error, 502);
        IPC_HTTP_HANDSHAKE = ("IPC-HTTP-001", "Local HTTP handshake failed", "The module may have stopped. Check its logs under Settings, Modules.", Error, 502);
        IPC_HTTP_SEND = ("IPC-HTTP-002", "Local request failed", "The module may have stopped or crashed while answering. Check its logs.", Error, 502);
        IPC_HTTP_BODY = ("IPC-HTTP-003", "Could not read the local response", "The module closed the connection early. Check its logs.", Error, 502);
        IPC_HTTP_JSON = ("IPC-HTTP-004", "Unexpected local response", "The module and host versions may not match. Update both.", Error, 502);
        IPC_HTTP_BUILD = ("IPC-HTTP-005", "Could not build a local request", "This is a bug. Report it with the request id.", Error, 500);
        IPC_HTTP_STATUS = ("IPC-HTTP-006", "The local process refused the request", "See the chained details. Check the module or host logs.", Error, 502);
    }
}
use codes::*;

/// Where a local HTTP server listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
    #[cfg(unix)]
    Unix(std::path::PathBuf),
    Tcp(SocketAddr),
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(unix)]
            Endpoint::Unix(p) => write!(f, "unix:{}", p.display()),
            Endpoint::Tcp(a) => write!(f, "tcp:{a}"),
        }
    }
}

impl FromStr for Endpoint {
    type Err = PfError;
    fn from_str(s: &str) -> Result<Self, PfError> {
        if let Some(rest) = s.strip_prefix("tcp:") {
            return rest
                .parse::<SocketAddr>()
                .map(Endpoint::Tcp)
                .map_err(|e| pf_err!(IPC_CFG_ENDPOINT, "bad tcp endpoint {s}"; source = e));
        }
        #[cfg(unix)]
        if let Some(rest) = s.strip_prefix("unix:") {
            return Ok(Endpoint::Unix(rest.into()));
        }
        Err(pf_err!(IPC_CFG_ENDPOINT, "unsupported endpoint {s}"))
    }
}

/// A bound listener of either kind.
#[derive(Debug)]
pub enum Listener {
    #[cfg(unix)]
    Unix(tokio::net::UnixListener),
    Tcp(tokio::net::TcpListener),
}

/// Bind a local server "at" `path`. On Unix this is a socket file with mode 0600. Elsewhere
/// it is loopback TCP on a free port, and `path` receives the address as text.
pub async fn bind_at(path: &Path) -> Result<(Listener, Endpoint), PfError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::remove_file(path);
        let l = tokio::net::UnixListener::bind(path)
            .map_err(|e| pf_err!(IPC_FS_BIND, "bind {}", path.display(); source = e))?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| pf_err!(IPC_FS_BIND, "chmod {}", path.display(); source = e))?;
        Ok((Listener::Unix(l), Endpoint::Unix(path.to_owned())))
    }
    #[cfg(not(unix))]
    {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(
            |e| pf_err!(IPC_FS_BIND, "bind loopback for {}", path.display(); source = e),
        )?;
        let addr = l
            .local_addr()
            .map_err(|e| pf_err!(IPC_FS_BIND, "local_addr"; source = e))?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, addr.to_string())
            .and_then(|()| std::fs::rename(&tmp, path))
            .map_err(|e| pf_err!(IPC_FS_ADDR, "write {}", path.display(); source = e))?;
        Ok((Listener::Tcp(l), Endpoint::Tcp(addr)))
    }
}

/// The endpoint a process bound with [`bind_at`] at `path`, if it is there yet.
pub fn resolve_at(path: &Path) -> Option<Endpoint> {
    #[cfg(unix)]
    {
        path.exists().then(|| Endpoint::Unix(path.to_owned()))
    }
    #[cfg(not(unix))]
    {
        std::fs::read_to_string(path)
            .ok()?
            .trim()
            .parse::<SocketAddr>()
            .ok()
            .map(Endpoint::Tcp)
    }
}

/// Serve `app` until `shutdown` resolves.
pub async fn serve<F>(listener: Listener, app: Router, shutdown: F) -> std::io::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    match listener {
        #[cfg(unix)]
        Listener::Unix(l) => axum::serve(l, app).with_graceful_shutdown(shutdown).await,
        Listener::Tcp(l) => axum::serve(l, app).with_graceful_shutdown(shutdown).await,
    }
}

/// Send one HTTP/1 request to a local endpoint. The body streams in both directions.
pub async fn call(ep: &Endpoint, req: Request<Body>) -> Result<Response<Incoming>, PfError> {
    match ep {
        #[cfg(unix)]
        Endpoint::Unix(p) => {
            let s = tokio::net::UnixStream::connect(p)
                .await
                .map_err(|e| pf_err!(IPC_CONN_CONNECT, "connect {ep}"; source = e))?;
            send(s, req).await
        }
        Endpoint::Tcp(a) => {
            let s = tokio::net::TcpStream::connect(a)
                .await
                .map_err(|e| pf_err!(IPC_CONN_CONNECT, "connect {ep}"; source = e))?;
            let _ = s.set_nodelay(true);
            send(s, req).await
        }
    }
}

async fn send<S>(stream: S, req: Request<Body>) -> Result<Response<Incoming>, PfError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| pf_err!(IPC_HTTP_HANDSHAKE, "handshake"; source = e))?;
    tokio::spawn(async move {
        let _ = conn.await;
    });
    sender
        .send_request(req)
        .await
        .map_err(|e| pf_err!(IPC_HTTP_SEND, "send"; source = e))
}

/// Convenience for small JSON control calls. `headers` are added as given.
/// A non-2xx answer is an error carrying the status and body text.
pub async fn call_json<B: Serialize, T: DeserializeOwned>(
    ep: &Endpoint,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&B>,
) -> Result<T, PfError> {
    let (status, bytes) = call_raw(ep, method, path, headers, body).await?;
    if !(200..300).contains(&status) {
        return Err(
            pf_err!(IPC_HTTP_STATUS, "{method} {path} answered {status}: {}",
            String::from_utf8_lossy(&bytes).chars().take(300).collect::<String>(); status = status),
        );
    }
    let bytes = if bytes.is_empty() {
        b"null".to_vec()
    } else {
        bytes
    };
    serde_json::from_slice(&bytes)
        .map_err(|e| pf_err!(IPC_HTTP_JSON, "{method} {path} returned bad JSON"; source = e))
}

/// Like [`call_json`] but returns the status and raw body without judging either.
pub async fn call_raw<B: Serialize>(
    ep: &Endpoint,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&B>,
) -> Result<(u16, Vec<u8>), PfError> {
    let mut b = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "local");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let body = match body {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(
                serde_json::to_vec(v)
                    .map_err(|e| pf_err!(IPC_HTTP_BUILD, "serialize body"; source = e))?,
            )
        }
        None => Body::empty(),
    };
    let req = b
        .body(body)
        .map_err(|e| pf_err!(IPC_HTTP_BUILD, "build {method} {path}"; source = e))?;
    let resp = call(ep, req).await?;
    let status = resp.status().as_u16();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| pf_err!(IPC_HTTP_BODY, "{method} {path}"; source = e))?
        .to_bytes()
        .to_vec();
    Ok((status, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, routing::get};

    #[test]
    fn catalogue_is_valid() {
        pf_core::errors::check_catalogue(ALL).unwrap();
    }

    #[test]
    fn endpoint_parses_and_prints() {
        let e: Endpoint = "tcp:127.0.0.1:9".parse().unwrap();
        assert_eq!(e.to_string(), "tcp:127.0.0.1:9");
        assert_eq!(
            "bogus".parse::<Endpoint>().unwrap_err().code(),
            "IPC-CFG-001"
        );
    }

    #[tokio::test]
    async fn bind_resolve_call_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.sock");
        assert!(resolve_at(&path).is_none());
        let (l, ep) = bind_at(&path).await.unwrap();
        assert_eq!(resolve_at(&path), Some(ep.clone()));
        let app = Router::new().route("/n", get(|| async { Json(42) }));
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(serve(l, app, async move {
            let _ = rx.await;
        }));
        let n: i32 = call_json::<(), _>(&ep, "GET", "/n", &[], None)
            .await
            .unwrap();
        assert_eq!(n, 42);
        let err = call_json::<(), i32>(&ep, "GET", "/missing", &[], None)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "IPC-HTTP-006");
        let _ = tx.send(());
        server.await.unwrap().unwrap();
    }
}
