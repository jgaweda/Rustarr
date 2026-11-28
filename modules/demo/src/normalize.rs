//! Pure logic: upstream data in, domain types out. No IO, no async, no clock reads. Most of a
//! module's tests belong here (ARCH 13: aim for 80% of the logic in pure functions).
use crate::model::Summary;

/// Build the summary from recent sample times (any order), the total, and "now".
pub fn summarize(recent: &[i64], total: i64, now_ms: i64) -> Summary {
    let last_minute = recent
        .iter()
        .filter(|&&t| t <= now_ms && now_ms - t < 60_000)
        .count();
    Summary {
        total,
        last_at: recent.iter().copied().max(),
        last_minute: u32::try_from(last_minute).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_gives_an_empty_summary() {
        assert_eq!(
            summarize(&[], 0, 1_000),
            Summary {
                total: 0,
                last_at: None,
                last_minute: 0
            }
        );
    }

    #[test]
    fn counts_only_the_last_minute() {
        let now = 100_000;
        let s = summarize(&[now - 70_000, now - 59_999, now - 1, now], 9, now);
        assert_eq!(
            s,
            Summary {
                total: 9,
                last_at: Some(now),
                last_minute: 3
            }
        );
    }
}
