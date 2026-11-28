//! The one poller every collector uses (ARCH 6.2), so behaviour is uniform:
//! run under a timeout; on success store the snapshot, publish if changed, report health ok;
//! on error keep the old snapshot, report degraded, back off exponentially (to 5 minutes, with
//! 20% jitter); poll fast only while a browser listens; stop when `ctx.cancel` fires.
use std::{future::Future, time::Duration};

use serde::Serialize;

use crate::{ModuleCtx, PfError, Snapshot, codes::SDK_COL_TIMEOUT, pf_err, wire::HealthStatus};

#[derive(Debug, Clone)]
pub struct PollSpec {
    /// Health component name, for example `"ticks"`.
    pub name: &'static str,
    /// Interval while at least one browser listens to `topic`.
    pub active: Duration,
    /// Interval otherwise.
    pub idle: Duration,
    /// Full topic, `<module>.<noun>`.
    pub topic: String,
    pub timeout: Duration,
}

const MAX_BACKOFF: Duration = Duration::from_secs(300);

/// The wait after `failures` consecutive failures (pure; `jitter` in -1.0..=1.0).
pub fn backoff(base: Duration, failures: u32, jitter: f64) -> Duration {
    let exp = 2u32.saturating_pow(failures.saturating_sub(1).min(16));
    let raw = base
        .max(Duration::from_secs(1))
        .saturating_mul(exp)
        .min(MAX_BACKOFF);
    raw.mul_f64(1.0 + 0.2 * jitter.clamp(-1.0, 1.0))
}

pub fn spawn_poller<T, F, Fut>(ctx: &ModuleCtx, spec: PollSpec, snapshot: Snapshot<T>, f: F)
where
    T: Serialize + Send + Sync + 'static,
    F: Fn(ModuleCtx) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<T, PfError>> + Send,
{
    snapshot.set_stale_after(spec.idle.saturating_mul(3));
    let ctx2 = ctx.clone();
    ctx.spawn(async move {
        let ctx = ctx2;
        let mut failures: u32 = 0;
        loop {
            let outcome = tokio::select! {
                r = tokio::time::timeout(spec.timeout, f(ctx.clone())) => r,
                () = ctx.cancel.cancelled() => break,
            };
            let result = match outcome {
                Ok(r) => r,
                Err(_) => Err(pf_err!(SDK_COL_TIMEOUT, "{} took longer than {:?}", spec.name, spec.timeout; collector = spec.name)),
            };
            match result {
                Ok(value) => {
                    failures = 0;
                    snapshot.set(value, ctx.clock.now_ms());
                    if let Some(s) = snapshot.get() {
                        ctx.bus.publish_if_changed(&spec.topic, &s.value);
                    }
                    ctx.health.report(spec.name, HealthStatus::Ok, "").await;
                }
                Err(e) => {
                    failures = failures.saturating_add(1);
                    e.log();
                    ctx.health.report(spec.name, HealthStatus::Degraded, e.def.title).await;
                }
            }
            let wait = if failures > 0 {
                backoff(spec.active, failures, rand::random_range(-1.0..=1.0))
            } else if ctx.bus.listeners(&spec.topic).await > 0 {
                spec.active
            } else {
                spec.idle
            };
            tokio::select! {
                () = tokio::time::sleep(wait) => {},
                () = ctx.cancel.cancelled() => break,
            }
        }
        tracing::debug!(collector = spec.name, "poller stopped");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_caps_and_jitters() {
        let b = Duration::from_secs(1);
        assert_eq!(backoff(b, 1, 0.0), Duration::from_secs(1));
        assert_eq!(backoff(b, 3, 0.0), Duration::from_secs(4));
        assert_eq!(backoff(b, 30, 0.0), MAX_BACKOFF);
        assert_eq!(backoff(b, 30, 1.0), MAX_BACKOFF.mul_f64(1.2));
        // Sub-second active intervals still back off from one second.
        assert_eq!(
            backoff(Duration::from_millis(50), 1, 0.0),
            Duration::from_secs(1)
        );
    }
}
