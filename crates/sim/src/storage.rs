//! Storage work queues. Time is in seconds and work is an operation count.
#[cfg(feature = "replay-state")]
#[path = "replay_state/storage.rs"]
mod replay_state;

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DiskBudget {
    pub foreground_mb_s: f64,
    pub write_mb_s: f64,
    pub background_mb_s: f64,
}

/// LSM compaction consumes disk bandwidth and retains unfinished rewrite work.
/// At the stall bound, new writes wait until background work frees space.
#[derive(Clone, Debug)]
pub(crate) struct Compaction {
    pub debt_mb: f64,
    pub stall_mb: f64,
    rewrite_factor: f64,
    compaction_mb_s: f64,
    disk_mb_s: f64,
}

impl Compaction {
    pub(crate) fn new(
        amplification: f64,
        debt_mb: f64,
        stall_mb: f64,
        compaction_mb_s: f64,
        disk_mb_s: f64,
    ) -> Self {
        Self {
            debt_mb,
            stall_mb,
            rewrite_factor: (amplification - 1.0).max(0.0),
            compaction_mb_s,
            disk_mb_s,
        }
    }

    pub(crate) fn budget(&self, dt: f64, available: bool) -> DiskBudget {
        let background_mb_s = if available {
            self.compaction_mb_s
                .min(self.disk_mb_s)
                .min(self.debt_mb / dt)
        } else {
            0.0
        };
        DiskBudget {
            foreground_mb_s: (self.disk_mb_s - background_mb_s).max(0.0),
            write_mb_s: if self.rewrite_factor > 0.0 {
                ((self.stall_mb - self.debt_mb) / dt + background_mb_s).max(0.0)
                    / self.rewrite_factor
            } else {
                f64::MAX
            },
            background_mb_s,
        }
    }

    pub(crate) fn advance(&mut self, dt: f64, write_mb_s: f64, budget: DiskBudget) {
        self.debt_mb = (self.debt_mb - budget.background_mb_s * dt).max(0.0)
            + write_mb_s * self.rewrite_factor * dt;
    }
}

#[derive(Clone, Copy, Debug)]
struct Batch {
    start: f64,
    end: f64,
    count: f64,
}

/// A bounded FIFO keeps the time of work that is not yet visible. Merging
/// preserves the work count and the oldest time. It can smooth a rate change.
#[derive(Clone, Debug)]
struct WorkLog {
    batches: VecDeque<Batch>,
    count: f64,
}

impl WorkLog {
    fn new() -> Self {
        Self {
            batches: VecDeque::with_capacity(64),
            count: 0.0,
        }
    }

    fn push(&mut self, start: f64, end: f64, count: f64) {
        if count <= 0.0 {
            return;
        }
        self.count += count;
        if self.batches.len() == 64 {
            let first = self.batches.pop_front().unwrap();
            let second = self.batches.front_mut().unwrap();
            second.start = first.start;
            second.count += first.count;
        }
        self.batches.push_back(Batch { start, end, count });
    }

    fn consume(&mut self, count: f64) {
        let mut remaining = count.min(self.count);
        self.count = (self.count - remaining).max(0.0);
        while remaining > 0.0 {
            let Some(batch) = self.batches.front_mut() else {
                break;
            };
            let used = remaining.min(batch.count);
            batch.start += (batch.end - batch.start) * used / batch.count;
            batch.count -= used;
            remaining -= used;
            if batch.count <= 1e-12 {
                self.batches.pop_front();
            }
        }
    }

    fn age(&self, now: f64) -> f64 {
        self.batches
            .front()
            .map_or(0.0, |batch| (now - batch.start).max(0.0))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct IndexEffects {
    pub pending: f64,
    pub lag_s: f64,
}

/// CPU completion builds the index. A refresh makes that work visible to reads.
/// A refresh cannot skip unprocessed writes or clear an overloaded work queue.
#[derive(Clone, Debug)]
pub(crate) struct SearchIndex {
    writes: WorkLog,
    processed: f64,
    refresh_s: f64,
    next_refresh: f64,
    published: f64,
}

impl SearchIndex {
    pub(crate) fn new(refresh_s: f64) -> Self {
        Self {
            writes: WorkLog::new(),
            processed: 0.0,
            refresh_s,
            next_refresh: refresh_s,
            published: 0.0,
        }
    }

    /// The caller has already checked rates and time. Submitted and completed
    /// are write counts for this tick, after request rejection and CPU service.
    pub(crate) fn tick(
        &mut self,
        now: f64,
        dt: f64,
        submitted: f64,
        completed: f64,
        available: bool,
    ) -> IndexEffects {
        let end = now + dt;
        self.writes.push(now, end, submitted);
        if available {
            self.processed = (self.processed + completed).min(self.writes.count);
        }
        let lag_s = self.writes.age(end);
        if available && end + 1e-9 >= self.next_refresh {
            self.writes.consume(self.processed);
            self.published += self.processed;
            self.processed = 0.0;
            self.next_refresh = (libm::floor(end / self.refresh_s) + 1.0) * self.refresh_s;
        }
        IndexEffects {
            pending: self.writes.count,
            lag_s,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_index_work_waits_for_refresh() {
        let mut state = SearchIndex::new(1.0);
        for tick in 0..9 {
            let effects = state.tick(tick as f64 * 0.1, 0.1, 10.0, 10.0, true);
            assert_eq!(state.published, 0.0);
            assert!((effects.lag_s - (tick + 1) as f64 * 0.1).abs() < 1e-9);
        }
        let effects = state.tick(0.9, 0.1, 10.0, 10.0, true);
        assert_eq!(state.published, 100.0);
        assert_eq!(effects.pending, 0.0);
        assert_eq!(state.tick(1.0, 0.1, 0.0, 0.0, true).lag_s, 0.0);
    }

    #[test]
    fn refresh_cannot_hide_an_indexing_backlog() {
        let mut state = SearchIndex::new(1.0);
        let mut effects = IndexEffects::default();
        for tick in 0..1000 {
            effects = state.tick(tick as f64 * 0.1, 0.1, 20.0, 10.0, true);
        }
        assert_eq!(state.published, 10_000.0);
        assert_eq!(effects.pending, 10_000.0);
        assert!(effects.lag_s >= 40.0);
        for tick in 1000..2000 {
            effects = state.tick(tick as f64 * 0.1, 0.1, 0.0, 10.0, true);
        }
        assert_eq!(state.published, 20_000.0);
        assert!(effects.pending < 1e-9);
        assert_eq!(state.tick(200.0, 0.1, 0.0, 0.0, true).lag_s, 0.0);
    }

    #[test]
    fn a_failed_index_cannot_process_or_publish_pending_work() {
        let mut state = SearchIndex::new(1.0);
        state.tick(0.0, 0.1, 10.0, 0.0, true);
        let down = state.tick(0.1, 10.0, 0.0, 10.0, false);
        assert_eq!(state.published, 0.0);
        assert_eq!(down.pending, 10.0);
        let back = state.tick(10.1, 0.1, 0.0, 5.0, true);
        assert_eq!(state.published, 5.0);
        assert_eq!(back.pending, 5.0);
        assert!(back.lag_s >= 10.0);
    }

    #[test]
    fn compaction_debt_limits_writes_and_uses_real_disk_bandwidth() {
        let mut slow = Compaction::new(10.0, 512.0, 1024.0, 20.0, 50.0);
        let mut fast = Compaction::new(10.0, 512.0, 1024.0, 160.0, 200.0);
        let mut slow_writes = 0.0;
        let mut fast_writes = 0.0;
        for _ in 0..600 {
            for (state, total) in [(&mut slow, &mut slow_writes), (&mut fast, &mut fast_writes)] {
                let budget = state.budget(0.1, true);
                let writes = budget.foreground_mb_s.min(budget.write_mb_s).min(10.0);
                assert!(writes + budget.background_mb_s <= state.disk_mb_s);
                state.advance(0.1, writes, budget);
                *total += writes * 0.1;
                assert!(state.debt_mb <= 1024.0 + 1e-9);
            }
        }
        assert!(slow_writes < 200.0);
        assert!((fast_writes - 600.0).abs() < 1e-9);
        assert!(slow.debt_mb > 1000.0);
        assert!(fast.debt_mb < 20.0);
    }

    #[test]
    fn compaction_stops_during_failure_and_keeps_its_debt() {
        let mut state = Compaction::new(10.0, 512.0, 1024.0, 160.0, 200.0);
        state.advance(60.0, 0.0, state.budget(60.0, false));
        assert_eq!(state.debt_mb, 512.0);
        state.advance(60.0, 0.0, state.budget(60.0, true));
        assert_eq!(state.debt_mb, 0.0);
    }
}
