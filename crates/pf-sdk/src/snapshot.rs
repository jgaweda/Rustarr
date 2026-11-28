//! Snapshots: the latest state a collector produced, served by GET handlers without touching
//! an upstream (decision D6, ARCH 6.2).
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
    time::Duration,
};

use arc_swap::ArcSwapOption;
use axum::{
    Json,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{Clock, wire::SnapshotResponse};

#[derive(Debug)]
pub struct Stored<T> {
    pub value: T,
    pub updated_at: i64,
    pub etag: String,
}

/// Cheap to clone; all clones share one value.
#[derive(Debug)]
pub struct Snapshot<T> {
    inner: Arc<ArcSwapOption<Stored<T>>>,
    stale_after: Arc<std::sync::atomic::AtomicU64>,
}

impl<T> Clone for Snapshot<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            stale_after: self.stale_after.clone(),
        }
    }
}

impl<T: Serialize> Default for Snapshot<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Serialize> Snapshot<T> {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(ArcSwapOption::empty()),
            stale_after: Arc::new(std::sync::atomic::AtomicU64::new(u64::MAX)),
        }
    }

    pub fn set(&self, value: T, now_ms: i64) {
        let bytes = serde_json::to_vec(&value).unwrap_or_default();
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        let etag = format!("W/\"{:016x}\"", h.finish());
        self.inner.store(Some(Arc::new(Stored {
            value,
            updated_at: now_ms,
            etag,
        })));
    }

    pub fn get(&self) -> Option<Arc<Stored<T>>> {
        self.inner.load_full()
    }

    /// After this long without a successful update the snapshot reports `stale: true`.
    /// The poller sets it to three idle intervals.
    pub fn set_stale_after(&self, d: Duration) {
        let ms = u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
        self.stale_after
            .store(ms, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn is_stale(&self, now_ms: i64) -> bool {
        let after = self.stale_after.load(std::sync::atomic::Ordering::Relaxed);
        match self.get() {
            None => true,
            Some(s) => {
                let age = u64::try_from(now_ms.saturating_sub(s.updated_at)).unwrap_or(0);
                age > after
            }
        }
    }

    /// `{ data, updated_at, stale }` with a weak ETag; answers 304 to a matching
    /// `If-None-Match`. Use this as the whole body of a snapshot GET handler.
    pub fn respond(&self, req_headers: &HeaderMap, clock: &Clock) -> Response {
        let now = clock.now_ms();
        let stale = self.is_stale(now);
        match self.get() {
            None => Json(SnapshotResponse::<()> {
                data: None,
                updated_at: None,
                stale: true,
            })
            .into_response(),
            Some(s) => {
                // The ETag covers the value only; `stale` changing alone does not bust caches,
                // so include it in the tag to keep 304s honest.
                let etag = if stale {
                    format!("{}s", s.etag)
                } else {
                    s.etag.clone()
                };
                if req_headers
                    .get(header::IF_NONE_MATCH)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v == etag)
                {
                    return StatusCode::NOT_MODIFIED.into_response();
                }
                let body = SnapshotResponse {
                    data: Some(&s.value),
                    updated_at: Some(s.updated_at),
                    stale,
                };
                let mut resp = Json(body).into_response();
                if let Ok(v) = HeaderValue::from_str(&etag) {
                    resp.headers_mut().insert(header::ETAG, v);
                }
                resp
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn respond_wraps_sets_etag_and_honours_if_none_match() {
        let clock = Clock::fake(10_000);
        let snap: Snapshot<Vec<i32>> = Snapshot::new();
        let empty = snap.respond(&HeaderMap::new(), &clock);
        let v: serde_json::Value =
            serde_json::from_slice(&empty.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "data": null, "updated_at": null, "stale": true })
        );

        snap.set(vec![1, 2], clock.now_ms());
        snap.set_stale_after(Duration::from_secs(3));
        let resp = snap.respond(&HeaderMap::new(), &clock);
        let etag = resp.headers()[header::ETAG].clone();
        let v: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "data": [1, 2], "updated_at": 10_000, "stale": false })
        );

        let mut h = HeaderMap::new();
        h.insert(header::IF_NONE_MATCH, etag);
        assert_eq!(snap.respond(&h, &clock).status(), StatusCode::NOT_MODIFIED);

        clock.advance(3_001);
        assert!(snap.is_stale(clock.now_ms()));
        // Stale changes the tag, so the client gets the new `stale` flag.
        assert_eq!(snap.respond(&h, &clock).status(), StatusCode::OK);
    }
}
