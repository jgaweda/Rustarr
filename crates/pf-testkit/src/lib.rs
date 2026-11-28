//! Test helpers (ARCH 13). `pf_testkit::harness(module)` gives a real `ModuleCtx` on a temp
//! database, the module's real router (with its `/_hb/*` routes), and a [`FakeHost`] that
//! records every publish, health report, notification and audit row for assertions.
//!
//! ```ignore
//! let h = pf_testkit::harness(MyModule::default()).await;
//! let (status, body) = h.get("/summary").await;
//! assert_eq!(status, 200);
//! ```
use std::sync::{Arc, Mutex};

use http_body_util::BodyExt;
use pf_sdk::{
    Clock, Module, ModuleCtx, PfError, async_trait,
    axum::{Router, body::Body, http::Request},
    host::HostClient,
    wire::{AuditRequest, HealthReport, NotifyRequest, PublishRequest, Role, WidgetInfo, headers},
};
use tower::ServiceExt;

/// Records every host API call. Set `listeners` and `widgets` to steer the module.
#[derive(Default)]
pub struct FakeHost {
    pub published: Mutex<Vec<PublishRequest>>,
    pub health: Mutex<Vec<HealthReport>>,
    pub notifications: Mutex<Vec<NotifyRequest>>,
    pub audit: Mutex<Vec<AuditRequest>>,
    pub listeners: Mutex<u32>,
    pub widgets: Mutex<Vec<WidgetInfo>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl FakeHost {
    pub fn published_on(&self, topic: &str) -> Vec<serde_json::Value> {
        lock(&self.published)
            .iter()
            .filter(|e| e.topic == topic)
            .map(|e| e.data.clone())
            .collect()
    }
    pub fn set_listeners(&self, n: u32) {
        *lock(&self.listeners) = n;
    }
    pub fn set_widgets(&self, w: Vec<WidgetInfo>) {
        *lock(&self.widgets) = w;
    }
    pub fn last_health(&self) -> Option<HealthReport> {
        lock(&self.health).last().cloned()
    }
    pub fn audit_rows(&self) -> Vec<AuditRequest> {
        lock(&self.audit).clone()
    }
}

#[async_trait]
impl HostClient for FakeHost {
    async fn publish(&self, events: Vec<PublishRequest>) -> Result<(), PfError> {
        lock(&self.published).extend(events);
        Ok(())
    }
    async fn listeners(&self, _prefix: &str) -> Result<u32, PfError> {
        Ok(*lock(&self.listeners))
    }
    async fn health(&self, report: &HealthReport) -> Result<(), PfError> {
        lock(&self.health).push(report.clone());
        Ok(())
    }
    async fn notify(&self, n: &NotifyRequest) -> Result<(), PfError> {
        lock(&self.notifications).push(n.clone());
        Ok(())
    }
    async fn audit(&self, a: &AuditRequest) -> Result<(), PfError> {
        lock(&self.audit).push(a.clone());
        Ok(())
    }
    async fn widgets(&self) -> Result<Vec<WidgetInfo>, PfError> {
        Ok(lock(&self.widgets).clone())
    }
}

pub struct Harness {
    pub ctx: ModuleCtx,
    pub host: Arc<FakeHost>,
    pub router: Router,
    pub clock: Clock,
    /// Kept alive for the test; deleted on drop.
    pub dir: tempfile::TempDir,
}

/// A harness with a fake clock at 2026-01-01T00:00:00Z. `start` is NOT called: call
/// `h.start(&module)` when the test wants collectors running.
pub async fn harness<M: Module>(module: M) -> Harness {
    try_harness(Arc::new(module), Clock::fake(1_767_225_600_000))
        .await
        .unwrap_or_else(|e| {
            // Tests want a loud failure with the code.
            #[allow(clippy::panic)]
            {
                panic!("harness failed: {e}")
            }
        })
}

pub async fn try_harness(module: Arc<dyn Module>, clock: Clock) -> Result<Harness, PfError> {
    let dir = tempfile::tempdir()
        .map_err(|e| pf_sdk::pf_err!(pf_sdk::codes::SDK_RT_DATA_DIR, "tempdir"; source = e))?;
    let host = Arc::new(FakeHost::default());
    let manifest = pf_sdk::runtime::parse_manifest(&*module)?;
    let ctx = pf_sdk::runtime::build_ctx(
        &*module,
        &manifest,
        &dir.path().join("data"),
        host.clone(),
        clock.clone(),
    )
    .await?;
    let router = pf_sdk::router_for(module, &ctx, None);
    Ok(Harness {
        ctx,
        host,
        router,
        clock,
        dir,
    })
}

impl Harness {
    pub async fn start(&self, module: &dyn Module) -> Result<(), PfError> {
        module.start(self.ctx.clone()).await
    }

    /// Send a request as `role` (identity headers set the way the host sets them).
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        role: Option<Role>,
        body: Option<serde_json::Value>,
    ) -> (u16, serde_json::Value) {
        self.send_as(1, method, path, role, body).await
    }

    /// Like [`Harness::send`] as user `user_id` (for per-user behaviour).
    pub async fn send_as(
        &self,
        user_id: i64,
        method: &str,
        path: &str,
        role: Option<Role>,
        body: Option<serde_json::Value>,
    ) -> (u16, serde_json::Value) {
        let mut b = Request::builder().method(method).uri(path);
        if let Some(role) = role {
            b = b
                .header(headers::USER_ID, user_id.to_string())
                .header(headers::USER, format!("user{user_id}"))
                .header(headers::ROLE, role.as_str());
        }
        let body = match body {
            Some(v) => {
                b = b.header("content-type", "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let Ok(req) = b.body(body) else {
            return (0, serde_json::Value::Null);
        };
        let Ok(resp) = self.router.clone().oneshot(req).await;
        let status = resp.status().as_u16();
        let bytes = resp
            .into_body()
            .collect()
            .await
            .map(|c| c.to_bytes())
            .unwrap_or_default();
        let v = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, v)
    }

    pub async fn get(&self, path: &str) -> (u16, serde_json::Value) {
        self.send("GET", path, Some(Role::Viewer), None).await
    }

    /// Stop background tasks and wait for them.
    pub async fn shutdown(&self) {
        self.ctx.cancel.cancel();
        self.ctx.tasks.close();
        self.ctx.tasks.wait().await;
    }
}
