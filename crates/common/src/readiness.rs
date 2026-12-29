//! The last guard of a long-running service: when its storage checks fail for too long,
//! the service stops with an error, and the container restart policy starts it again.

use std::{
    future::Future,
    time::{Duration, Instant},
};

/// A service that stays not ready for this time stops with an error.
pub const NOT_READY_LIMIT: Duration = Duration::from_secs(5 * 60);

/// Counts the time since the first failed check of an unbroken row of failed checks.
#[derive(Clone, Debug)]
pub struct Guard {
    limit: Duration,
    since: Option<Instant>,
}

impl Guard {
    pub fn new(limit: Duration) -> Self {
        Self { limit, since: None }
    }

    /// The start of the current row of failed checks.
    pub fn not_ready_since(&self) -> Option<Instant> {
        self.since
    }

    /// Records one check. Gives the time not ready when it is longer than the limit.
    pub fn check(&mut self, ready: bool, now: Instant) -> Option<Duration> {
        if ready {
            self.since = None;
            return None;
        }
        let since = *self.since.get_or_insert(now);
        let down = now.saturating_duration_since(since);
        (down > self.limit).then_some(down)
    }
}

/// Runs `probe` each `period`. Returns the time not ready when it is longer than `limit`.
/// `name` identifies the service in the log lines.
pub async fn watch<F, Fut>(name: &str, period: Duration, limit: Duration, mut probe: F) -> Duration
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let mut guard = Guard::new(limit);
    loop {
        let ready = probe().await;
        let now = Instant::now();
        let before = guard.not_ready_since();
        if let Some(down) = guard.check(ready, now) {
            tracing::error!(
                service = name,
                seconds = down.as_secs(),
                "not ready for too long"
            );
            return down;
        }
        match (before, ready) {
            (None, false) => tracing::warn!(service = name, "not ready"),
            (Some(since), true) => tracing::info!(
                service = name,
                seconds = now.saturating_duration_since(since).as_secs(),
                "ready again"
            ),
            _ => {}
        }
        tokio::time::sleep(period).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn only_an_unbroken_row_of_failures_counts() {
        let limit = Duration::from_secs(300);
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut guard = Guard::new(limit);
        assert_eq!(guard.check(true, at(0)), None);
        assert_eq!(guard.check(false, at(10)), None);
        assert_eq!(guard.check(false, at(300)), None);
        // One good check starts the count again.
        assert_eq!(guard.check(true, at(305)), None);
        assert_eq!(guard.not_ready_since(), None);
        assert_eq!(guard.check(false, at(310)), None);
        assert_eq!(guard.check(false, at(610)), None);
        assert_eq!(guard.check(false, at(611)), Some(Duration::from_secs(301)));
    }

    #[tokio::test]
    async fn watch_returns_after_the_limit() {
        let calls = Arc::new(AtomicUsize::new(0));
        let probe = {
            let calls = calls.clone();
            move || {
                let call = calls.fetch_add(1, Ordering::Relaxed);
                // Ready for three checks, then never again.
                async move { call < 3 }
            }
        };
        let down = tokio::time::timeout(
            Duration::from_secs(5),
            watch(
                "test",
                Duration::from_millis(10),
                Duration::from_millis(50),
                probe,
            ),
        )
        .await
        .expect("the guard stops");
        assert!(down > Duration::from_millis(50));
        assert!(calls.load(Ordering::Relaxed) > 4);
    }
}
