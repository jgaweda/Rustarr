//! Background collection: upstream -> normalize -> snapshot. The template "upstream" just
//! records a sample each run; a real module calls its upstream client here (through pf-http,
//! against a connection) and never from a route handler (decision D6).
use std::time::Duration;

use pf_sdk::prelude::*;

use crate::{
    model::{Summary, TOPIC_SUMMARY},
    normalize, store,
};

pub const SETTING_INTERVAL: &str = "interval_ms";

pub async fn start(ctx: &ModuleCtx, summary: Snapshot<Summary>) -> Result<(), PfError> {
    // Read once at start. A module that must react to setting changes subscribes to
    // `<id>.settings` and restarts its poller with a child CancellationToken.
    let interval: u64 = ctx.settings.get(SETTING_INTERVAL).await?;
    let spec = PollSpec {
        name: "summary",
        active: Duration::from_millis(interval),
        idle: Duration::from_millis(interval.saturating_mul(6)),
        topic: TOPIC_SUMMARY.to_owned(),
        timeout: Duration::from_secs(10),
    };
    spawn_poller(ctx, spec, summary, |ctx| async move { collect(&ctx).await });
    Ok(())
}

/// One collection run.
pub async fn collect(ctx: &ModuleCtx) -> Result<Summary, PfError> {
    let now = ctx.clock.now_ms();
    store::record(&ctx.db, now).await?;
    let recent = store::recent(&ctx.db, 500).await?;
    let total = store::count(&ctx.db).await?;
    Ok(normalize::summarize(&recent, total, now))
}
