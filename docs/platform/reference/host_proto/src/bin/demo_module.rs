//! A module is an ordinary executable. The host starts it with PF_SOCKET set,
//! and it serves HTTP on that Unix socket. In the real project `pf_sdk::run(MyModule)`
//! does all of this; a module author never writes this file by hand.
use axum::{Json, Router, routing::get};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let socket = std::env::var("PF_SOCKET")?;
    let data_dir = std::env::var("PF_MODULE_DATA")?;
    std::fs::create_dir_all(&data_dir)?;
    std::fs::write(format!("{data_dir}/touched"), b"1")?; // module-owned data lives here
    let _ = std::fs::remove_file(&socket);
    let app = Router::new()
        .route("/_hb/manifest", get(|| async {
            Json(serde_json::json!({ "id": "demo", "version": "0.1.0",
                "nav": [{ "space": "server", "section": "demo", "label": "Demo", "path": "/server/demo" }] }))
        }))
        .route("/count", get(|| async { Json(42) }));
    let listener = tokio::net::UnixListener::bind(&socket)?;
    axum::serve(listener, app).await?;
    Ok(())
}
