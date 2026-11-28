//! The event hub (ARCH 6.1): one broadcast channel with a global revision, the last event
//! per topic for new subscribers, and listener interest tracking so collectors poll fast only
//! while someone watches. No history replay.
use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    extract::{Query, State},
    response::sse::{Event, KeepAlive, Sse},
};
use futures::{Stream, StreamExt, stream};
use pf_core::wire::BusEvent;
use serde::Deserialize;
use tokio::sync::broadcast;
use tokio_stream::wrappers::{BroadcastStream, errors::BroadcastStreamRecvError};

use crate::{app::AppState, auth::AuthUser};

#[derive(Clone)]
pub struct Hub {
    inner: Arc<Inner>,
}

struct Inner {
    tx: broadcast::Sender<BusEvent>,
    rev: AtomicU64,
    last: Mutex<HashMap<String, BusEvent>>,
    subs: Mutex<HashMap<u64, Vec<String>>>,
    next_sub: AtomicU64,
}

impl Default for Hub {
    fn default() -> Self {
        Self::new(1024)
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// `a.b` matches only `a.b`; `a.*` (or `a*`) matches every topic starting with `a.` (`a`).
pub fn topic_matches(pattern: &str, topic: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => topic.starts_with(prefix),
        None => pattern == topic,
    }
}

/// Does a subscriber with `patterns` want any topic under `prefix`?
pub fn wants_prefix(patterns: &[String], prefix: &str) -> bool {
    patterns.iter().any(|p| match p.strip_suffix('*') {
        Some(base) => base.starts_with(prefix) || prefix.starts_with(base),
        None => p.starts_with(prefix),
    })
}

/// Removes the subscriber's interest when dropped.
pub struct Subscription {
    hub: Hub,
    id: u64,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        lock(&self.hub.inner.subs).remove(&self.id);
    }
}

impl Hub {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Inner {
                tx: broadcast::channel(capacity).0,
                rev: AtomicU64::new(0),
                last: Mutex::new(HashMap::new()),
                subs: Mutex::new(HashMap::new()),
                next_sub: AtomicU64::new(1),
            }),
        }
    }

    pub fn publish(&self, topic: &str, data: serde_json::Value) -> u64 {
        let rev = self.inner.rev.fetch_add(1, Ordering::SeqCst) + 1;
        let ev = BusEvent {
            topic: topic.to_owned(),
            rev,
            data,
        };
        lock(&self.inner.last).insert(topic.to_owned(), ev.clone());
        let _ = self.inner.tx.send(ev);
        rev
    }

    /// Register interest, and return the receiver plus the last event of every matching topic.
    pub fn subscribe(
        &self,
        patterns: Vec<String>,
    ) -> (broadcast::Receiver<BusEvent>, Vec<BusEvent>, Subscription) {
        let rx = self.inner.tx.subscribe();
        let mut last: Vec<BusEvent> = lock(&self.inner.last)
            .values()
            .filter(|e| patterns.iter().any(|p| topic_matches(p, &e.topic)))
            .cloned()
            .collect();
        last.sort_by_key(|e| e.rev);
        let id = self.inner.next_sub.fetch_add(1, Ordering::SeqCst);
        lock(&self.inner.subs).insert(id, patterns);
        (
            rx,
            last,
            Subscription {
                hub: self.clone(),
                id,
            },
        )
    }

    pub fn listeners(&self, prefix: &str) -> u32 {
        let n = lock(&self.inner.subs)
            .values()
            .filter(|p| wants_prefix(p, prefix))
            .count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// Forget the retained event of every topic under `<module>.` (on disable).
    pub fn forget_module(&self, module: &str) {
        let prefix = format!("{module}.");
        lock(&self.inner.last).retain(|t, _| !t.starts_with(&prefix));
    }
}

#[derive(Deserialize)]
pub struct EventsQuery {
    #[serde(default)]
    topics: String,
}

/// Unnamed events (`message`): a browser `EventSource` cannot listen to wildcard event
/// names, and the topic is inside the data anyway. Only `resync` is a named event.
fn sse_event(e: &BusEvent) -> Event {
    Event::default()
        .id(e.rev.to_string())
        .data(serde_json::to_string(e).unwrap_or_default())
}

/// `GET /api/events?topics=a.b,c.*`. Requires a signed-in user (the auth layer guarantees it).
pub async fn events(
    State(app): State<AppState>,
    _user: AuthUser,
    Query(q): Query<EventsQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let patterns: Vec<String> = q
        .topics
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    let (rx, last, guard) = app.hub.subscribe(patterns.clone());
    let initial = stream::iter(last.into_iter().map(|e| Ok(sse_event(&e))));
    let live = BroadcastStream::new(rx).filter_map(move |r| {
        let _keep = &guard; // dropping the stream drops the subscription
        let out = match r {
            Ok(e) if patterns.iter().any(|p| topic_matches(p, &e.topic)) => Some(Ok(sse_event(&e))),
            Ok(_) => None,
            // A slow client missed events: tell it to refetch, then carry on.
            Err(BroadcastStreamRecvError::Lagged(_)) => {
                Some(Ok(Event::default().event("resync").data("{}")))
            }
        };
        futures::future::ready(out)
    });
    Sse::new(initial.chain(live)).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_and_prefix_interest() {
        assert!(topic_matches("docker.*", "docker.containers"));
        assert!(!topic_matches("docker.*", "dockerx.containers"));
        assert!(topic_matches("a.b", "a.b"));
        assert!(!topic_matches("a.b", "a.bc"));
        let p = vec!["docker.*".to_owned(), "plex.sessions".to_owned()];
        assert!(wants_prefix(&p, "docker.containers"));
        assert!(wants_prefix(&p, "docker."));
        assert!(wants_prefix(&p, "plex."));
        assert!(!wants_prefix(&p, "system."));
    }

    #[tokio::test]
    async fn last_event_per_topic_and_listener_counts() {
        let hub = Hub::new(16);
        hub.publish("demo.a", serde_json::json!(1));
        hub.publish("demo.a", serde_json::json!(2));
        hub.publish("other.b", serde_json::json!(3));
        assert_eq!(hub.listeners("demo."), 0);
        let (mut rx, last, guard) = hub.subscribe(vec!["demo.*".into()]);
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].data, serde_json::json!(2));
        assert_eq!(hub.listeners("demo.a"), 1);
        hub.publish("demo.c", serde_json::json!(4));
        assert_eq!(rx.recv().await.unwrap().topic, "demo.c");
        drop(guard);
        assert_eq!(hub.listeners("demo."), 0);
        hub.forget_module("demo");
        assert!(hub.subscribe(vec!["demo.*".into()]).1.is_empty());
    }

    #[tokio::test]
    async fn a_lagging_receiver_is_detected() {
        let hub = Hub::new(2);
        let (rx, _, _g) = hub.subscribe(vec!["x.*".into()]);
        for i in 0..5 {
            hub.publish("x.y", serde_json::json!(i));
        }
        let mut s = BroadcastStream::new(rx);
        assert!(matches!(
            s.next().await,
            Some(Err(BroadcastStreamRecvError::Lagged(_)))
        ));
    }
}
