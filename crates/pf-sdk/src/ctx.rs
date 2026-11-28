//! `ModuleCtx`: everything a module may touch (ARCH 3.1). Cheap to clone.
use std::{future::Future, path::PathBuf, sync::Arc};

use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    Clock, Db, EventBus, Health, PfError, Settings,
    host::SharedHost,
    wire::{AuditRequest, NotifyLevel, NotifyRequest},
};

/// Where the module may keep files.
#[derive(Clone, Debug)]
pub struct Paths {
    /// `$PF_DATA_DIR/modules/<id>/data`. Kept on disable unless the admin deletes data.
    pub data: PathBuf,
    /// Inside `data`; safe to delete at any time.
    pub cache: PathBuf,
}

#[derive(Clone)]
pub struct ModuleCtx {
    pub module_id: Arc<str>,
    pub version: Arc<str>,
    pub db: Db,
    pub bus: EventBus,
    /// Fires on shutdown. Every background task selects on it.
    pub cancel: CancellationToken,
    pub settings: Settings,
    pub health: Health,
    pub clock: Clock,
    pub paths: Paths,
    pub host: SharedHost,
    /// Tracks background tasks so shutdown can wait for them (up to 10 s).
    pub tasks: TaskTracker,
}

impl std::fmt::Debug for ModuleCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModuleCtx")
            .field("module_id", &self.module_id)
            .finish_non_exhaustive()
    }
}

impl ModuleCtx {
    /// Spawn a background task that shutdown waits for. The task must watch `ctx.cancel`.
    pub fn spawn<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.tasks.spawn(fut);
    }

    /// Raise a host notification (bell and list). `dedupe_key` collapses repeats while unread.
    pub async fn notify(
        &self,
        level: NotifyLevel,
        title: &str,
        body: Option<&str>,
        dedupe_key: Option<&str>,
    ) {
        let n = NotifyRequest {
            level,
            title: title.to_owned(),
            body: body.map(str::to_owned),
            link: None,
            dedupe_key: dedupe_key.map(str::to_owned),
        };
        if let Err(e) = self.host.notify(&n).await {
            e.log();
        }
    }

    /// Append to the host audit log. Every route that changes something outside the module's
    /// own database must call this (README rule 8).
    pub async fn audit(
        &self,
        user_id: Option<i64>,
        action: &str,
        target: Option<&str>,
        detail: serde_json::Value,
        ok: bool,
    ) -> Result<(), PfError> {
        self.host
            .audit(&AuditRequest {
                user_id,
                action: action.to_owned(),
                target: target.map(str::to_owned),
                detail,
                ok,
            })
            .await
    }
}
