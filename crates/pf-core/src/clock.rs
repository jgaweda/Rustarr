//! Time source. Production uses the system clock; tests inject a fake (ARCH 13).
use std::sync::{
    Arc,
    atomic::{AtomicI64, Ordering},
};

#[derive(Clone, Debug)]
pub struct Clock {
    fake: Option<Arc<AtomicI64>>,
}

impl Default for Clock {
    fn default() -> Self {
        Self::real()
    }
}

impl Clock {
    pub fn real() -> Self {
        Self { fake: None }
    }

    /// A clock frozen at `start_ms` that moves only through [`Clock::advance`].
    pub fn fake(start_ms: i64) -> Self {
        Self {
            fake: Some(Arc::new(AtomicI64::new(start_ms))),
        }
    }

    /// Unix milliseconds, UTC.
    pub fn now_ms(&self) -> i64 {
        match &self.fake {
            Some(t) => t.load(Ordering::SeqCst),
            None => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
                .unwrap_or(0),
        }
    }

    /// Moves a fake clock forward. Does nothing on the real clock.
    pub fn advance(&self, ms: i64) {
        if let Some(t) = &self.fake {
            t.fetch_add(ms, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_clock_advances_and_clones_share_time() {
        let c = Clock::fake(1_000);
        let c2 = c.clone();
        c.advance(500);
        assert_eq!(c2.now_ms(), 1_500);
        assert!(Clock::real().now_ms() > 1_700_000_000_000);
    }
}
