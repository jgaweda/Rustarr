//! The module side of the event hub (ARCH 6.1). Publishes go to the host in batches, at most
//! one request per 100 ms; within a batch only the latest event per topic is kept.
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::Serialize;
use tokio::sync::mpsc;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{host::SharedHost, wire::PublishRequest};

const BATCH_WINDOW: Duration = Duration::from_millis(100);

#[derive(Clone)]
pub struct EventBus {
    inner: Arc<Inner>,
}

struct Inner {
    module_id: String,
    host: SharedHost,
    last_hash: Mutex<HashMap<String, u64>>,
    tx: mpsc::UnboundedSender<PublishRequest>,
}

impl std::fmt::Debug for EventBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventBus")
            .field("module_id", &self.inner.module_id)
            .finish()
    }
}

impl EventBus {
    /// Starts the batching flusher on `tracker`. It drains and exits when `cancel` fires.
    pub fn new(
        module_id: &str,
        host: SharedHost,
        cancel: CancellationToken,
        tracker: &TaskTracker,
    ) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        tracker.spawn(flusher(rx, host.clone(), cancel));
        Self {
            inner: Arc::new(Inner {
                module_id: module_id.to_owned(),
                host,
                last_hash: Mutex::new(HashMap::new()),
                tx,
            }),
        }
    }

    /// Publish `data` on `topic`. The topic must start with `<module id>.`; anything else is
    /// dropped with a warning (the host would refuse it).
    pub fn publish<T: Serialize + ?Sized>(&self, topic: &str, data: &T) {
        let prefix_ok = topic
            .strip_prefix(self.inner.module_id.as_str())
            .is_some_and(|rest| rest.starts_with('.') && rest.len() > 1);
        if !prefix_ok {
            tracing::warn!(topic, module = %self.inner.module_id, "topic outside the module namespace dropped");
            return;
        }
        let data = serde_json::to_value(data).unwrap_or(serde_json::Value::Null);
        let _ = self.inner.tx.send(PublishRequest {
            topic: topic.to_owned(),
            data,
        });
    }

    /// Publish only when the serialized value differs from the last one published on this
    /// topic. Collectors use this so an idle system sends nothing. Returns true if sent.
    pub fn publish_if_changed<T: Serialize + ?Sized>(&self, topic: &str, data: &T) -> bool {
        let bytes = serde_json::to_vec(data).unwrap_or_default();
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        let hash = h.finish();
        {
            let mut last = self
                .inner
                .last_hash
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            if last.get(topic) == Some(&hash) {
                return false;
            }
            last.insert(topic.to_owned(), hash);
        }
        self.publish(topic, data);
        true
    }

    /// How many browser clients want topics under `prefix`. 0 when the host cannot be asked.
    pub async fn listeners(&self, prefix: &str) -> u32 {
        match self.inner.host.listeners(prefix).await {
            Ok(n) => n,
            Err(e) => {
                tracing::debug!(code = e.code(), "listeners unavailable; assuming 0");
                0
            }
        }
    }

    pub fn module_id(&self) -> &str {
        &self.inner.module_id
    }
}

async fn flusher(
    mut rx: mpsc::UnboundedReceiver<PublishRequest>,
    host: SharedHost,
    cancel: CancellationToken,
) {
    loop {
        let first = tokio::select! {
            ev = rx.recv() => ev,
            () = cancel.cancelled() => None,
        };
        let Some(first) = first else {
            // Cancelled or all senders gone: send whatever is left, then stop.
            let mut rest = Vec::new();
            while let Ok(ev) = rx.try_recv() {
                rest.push(ev);
            }
            send(&host, rest).await;
            return;
        };
        let mut batch = vec![first];
        tokio::select! {
            () = tokio::time::sleep(BATCH_WINDOW) => {},
            () = cancel.cancelled() => {},
        }
        while let Ok(ev) = rx.try_recv() {
            batch.push(ev);
        }
        send(&host, batch).await;
    }
}

/// Keep the latest event per topic, in the order topics were first seen.
fn coalesce(batch: Vec<PublishRequest>) -> Vec<PublishRequest> {
    let mut order: Vec<String> = Vec::new();
    let mut latest: HashMap<String, PublishRequest> = HashMap::new();
    for ev in batch {
        if !latest.contains_key(&ev.topic) {
            order.push(ev.topic.clone());
        }
        latest.insert(ev.topic.clone(), ev);
    }
    order
        .into_iter()
        .filter_map(|t| latest.remove(&t))
        .collect()
}

async fn send(host: &SharedHost, batch: Vec<PublishRequest>) {
    if batch.is_empty() {
        return;
    }
    if let Err(e) = host.publish(coalesce(batch)).await {
        e.log();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: &str, n: i32) -> PublishRequest {
        PublishRequest {
            topic: t.into(),
            data: serde_json::json!(n),
        }
    }

    #[test]
    fn coalesce_keeps_latest_per_topic_in_first_seen_order() {
        let out = coalesce(vec![ev("a.x", 1), ev("a.y", 2), ev("a.x", 3)]);
        assert_eq!(out, vec![ev("a.x", 3), ev("a.y", 2)]);
    }
}
