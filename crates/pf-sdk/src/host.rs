//! Calls from a module to the host API (ARCH 3.4). The real client speaks HTTP over
//! `PF_HOST_SOCKET`; `pf-testkit` has a recording fake for tests.
use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    PfError,
    codes::SDK_HOST_CALL,
    pf_err,
    wire::{
        AuditRequest, HealthReport, ListenersResponse, NotifyRequest, PublishRequest, WidgetInfo,
        headers,
    },
};

#[async_trait]
pub trait HostClient: Send + Sync + 'static {
    /// Publish events to the hub. Every topic must start with `<module id>.`.
    async fn publish(&self, events: Vec<PublishRequest>) -> Result<(), PfError>;
    /// How many browser clients currently want topics under `prefix`.
    async fn listeners(&self, prefix: &str) -> Result<u32, PfError>;
    async fn health(&self, report: &HealthReport) -> Result<(), PfError>;
    async fn notify(&self, n: &NotifyRequest) -> Result<(), PfError>;
    async fn audit(&self, a: &AuditRequest) -> Result<(), PfError>;
    /// Widgets of every running module (for the dashboard module). Host API addition,
    /// see docs/DECISIONS.md L6.
    async fn widgets(&self) -> Result<Vec<WidgetInfo>, PfError>;
}

/// HTTP over the host socket, authenticated with `X-PF-Module-Token`.
pub struct RealHost {
    endpoint: pf_ipc::Endpoint,
    token: String,
}

impl RealHost {
    pub fn new(endpoint: pf_ipc::Endpoint, token: String) -> Self {
        Self { endpoint, token }
    }

    async fn post<B: serde::Serialize + Sync>(&self, path: &str, body: &B) -> Result<(), PfError> {
        pf_ipc::call_json::<B, serde_json::Value>(
            &self.endpoint,
            "POST",
            path,
            &[(headers::MODULE_TOKEN, &self.token)],
            Some(body),
        )
        .await
        .map(|_| ())
        .map_err(|e| pf_err!(SDK_HOST_CALL, "POST {path}"; source = e))
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, PfError> {
        pf_ipc::call_json::<(), T>(
            &self.endpoint,
            "GET",
            path,
            &[(headers::MODULE_TOKEN, &self.token)],
            None,
        )
        .await
        .map_err(|e| pf_err!(SDK_HOST_CALL, "GET {path}"; source = e))
    }
}

#[async_trait]
impl HostClient for RealHost {
    async fn publish(&self, events: Vec<PublishRequest>) -> Result<(), PfError> {
        self.post("/v1/publish", &events).await
    }
    async fn listeners(&self, prefix: &str) -> Result<u32, PfError> {
        let r: ListenersResponse = self
            .get(&format!("/v1/listeners?prefix={}", encode(prefix)))
            .await?;
        Ok(r.listeners)
    }
    async fn health(&self, report: &HealthReport) -> Result<(), PfError> {
        self.post("/v1/health", report).await
    }
    async fn notify(&self, n: &NotifyRequest) -> Result<(), PfError> {
        self.post("/v1/notify", n).await
    }
    async fn audit(&self, a: &AuditRequest) -> Result<(), PfError> {
        self.post("/v1/audit", a).await
    }
    async fn widgets(&self) -> Result<Vec<WidgetInfo>, PfError> {
        self.get("/v1/widgets").await
    }
}

/// Used when a module runs without a host (standalone development). Logs and drops.
pub struct NoHost;

#[async_trait]
impl HostClient for NoHost {
    async fn publish(&self, events: Vec<PublishRequest>) -> Result<(), PfError> {
        for e in events {
            tracing::debug!(topic = %e.topic, "publish (no host)");
        }
        Ok(())
    }
    async fn listeners(&self, _prefix: &str) -> Result<u32, PfError> {
        Ok(0)
    }
    async fn health(&self, _report: &HealthReport) -> Result<(), PfError> {
        Ok(())
    }
    async fn notify(&self, n: &NotifyRequest) -> Result<(), PfError> {
        tracing::info!(title = %n.title, "notify (no host)");
        Ok(())
    }
    async fn audit(&self, a: &AuditRequest) -> Result<(), PfError> {
        tracing::info!(action = %a.action, "audit (no host)");
        Ok(())
    }
    async fn widgets(&self) -> Result<Vec<WidgetInfo>, PfError> {
        Ok(Vec::new())
    }
}

pub type SharedHost = Arc<dyn HostClient>;

/// Minimal percent-encoding for a query value (topic prefixes are `[a-z0-9._*-]`).
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
