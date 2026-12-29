//! Derived queue numbers only. Every rebuild and append follows the linked
//! insertion order; no removed mass is subtracted and no tree sums are used.
use super::EPS;

#[derive(Debug)]
pub(super) struct FlightCache {
    active: f64,
    leased: f64,
    next: f64,
    threshold: f64,
    heartbeats: bool,
    valid: bool,
}

#[derive(Debug)]
pub(super) struct FlightValues {
    pub active: f64,
    pub leased: f64,
    pub next: f64,
}

impl Default for FlightCache {
    fn default() -> Self {
        Self {
            active: -0.0,
            leased: -0.0,
            next: f64::INFINITY,
            threshold: 0.0,
            heartbeats: false,
            valid: false,
        }
    }
}

impl FlightCache {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Start an exact rebuild. The caller must append every current record
    /// in linked-list order before it uses lookup. A clone/restore starts cold.
    pub fn rebuild(&mut self, at: f64, heartbeats: bool) {
        self.active = -0.0;
        self.leased = -0.0;
        self.next = f64::INFINITY;
        self.threshold = at + EPS;
        self.heartbeats = heartbeats;
        self.valid = at.is_finite() && at >= 0.0 && self.threshold.is_finite();
    }

    /// Install a complete linked-order fold. With finite nonnegative counts,
    /// a finite final sum proves that no earlier sum overflowed. A failed
    /// validity check keeps the cache cold; it does not change the fold result.
    pub fn install_rebuilt(
        &mut self,
        at: f64,
        heartbeats: bool,
        values: FlightValues,
        counts_valid: bool,
    ) {
        self.rebuild(at, heartbeats);
        self.active = values.active;
        self.leased = values.leased;
        self.next = values.next;
        self.valid &= counts_valid && self.active.is_finite() && self.leased.is_finite();
    }

    /// Extend only a valid insertion-order fold. count is the exact stored
    /// range count, including its signed-zero bits.
    pub fn append(&mut self, count: f64, redelivered: bool, finish: f64, visible_until: f64) {
        if !self.valid {
            return;
        }
        if !count.is_finite() || count < 0.0 {
            self.valid = false;
            return;
        }
        self.active += count;
        if !redelivered {
            self.leased += count;
        }
        self.valid = self.active.is_finite() && self.leased.is_finite();
        let candidate = if !redelivered && !self.heartbeats {
            finish.min(visible_until)
        } else {
            finish
        };
        if candidate > self.threshold {
            self.next = self.next.min(candidate);
        }
    }

    pub fn invalidate_remove(&mut self) {
        self.valid = false;
    }

    pub fn invalidate_redelivery(&mut self) {
        self.valid = false;
    }

    /// Only finite, nonnegative query bounds are cached. Unsupported bounds,
    /// backward thresholds, a changed heartbeat mode, or a crossed candidate
    /// return a whole miss, so the caller can use its original exact scan.
    pub fn lookup(&mut self, at: f64, end: f64, heartbeats: bool) -> Option<FlightValues> {
        let threshold = at + EPS;
        if !self.valid
            || !at.is_finite()
            || at < 0.0
            || !end.is_finite()
            || end < 0.0
            || !threshold.is_finite()
            || heartbeats != self.heartbeats
            || (threshold.to_bits() != self.threshold.to_bits()
                && !(threshold > self.threshold && threshold < self.next))
        {
            self.valid = false;
            return None;
        }
        self.threshold = threshold;
        Some(FlightValues {
            active: self.active,
            leased: self.leased,
            next: end.min(self.next),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Record = (f64, bool, f64, f64);

    fn oracle(records: &[Record], at: f64, end: f64, heartbeats: bool) -> FlightValues {
        FlightValues {
            active: records.iter().map(|record| record.0).sum(),
            leased: records
                .iter()
                .filter(|record| !record.1)
                .map(|record| record.0)
                .sum(),
            next: records
                .iter()
                .map(|record| {
                    if !record.1 && !heartbeats {
                        record.2.min(record.3)
                    } else {
                        record.2
                    }
                })
                .filter(|time| *time > at + EPS)
                .fold(end, f64::min),
        }
    }

    fn bits(value: FlightValues) -> [u64; 3] {
        [
            value.active.to_bits(),
            value.leased.to_bits(),
            value.next.to_bits(),
        ]
    }

    fn rebuild(cache: &mut FlightCache, records: &[Record], at: f64, heartbeats: bool) {
        cache.rebuild(at, heartbeats);
        for &(count, redelivered, finish, visible_until) in records {
            cache.append(count, redelivered, finish, visible_until);
        }
    }

    #[test]
    fn cold_empty_reset_and_size_are_exact() {
        assert_eq!(std::mem::size_of::<FlightCache>(), 40);
        let mut cache = FlightCache::default();
        assert!(cache.lookup(0.0, 1.0, false).is_none());
        cache.rebuild(0.0, false);
        assert_eq!(
            bits(cache.lookup(0.0, 1.0, false).unwrap()),
            bits(oracle(&[], 0.0, 1.0, false))
        );
        cache.reset();
        cache.append(1.0, false, 2.0, 3.0);
        assert!(cache.lookup(0.0, 1.0, false).is_none());
    }

    #[test]
    fn append_keeps_original_sum_order_and_per_leaf_time_filter() {
        let times = [
            -0.0,
            0.0,
            EPS,
            1.0,
            2.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ];
        for heartbeats in [false, true] {
            for finish in times {
                for lease in times {
                    let records = [
                        (-0.0, true, 8.0, 9.0),
                        (1e16, false, finish, lease),
                        (1.0, true, 3.0, 1.0),
                        (1.0, false, 4.0, 2.0),
                    ];
                    for at in [0.0, 0.5, 2.0, 1e16] {
                        let mut cache = FlightCache::default();
                        rebuild(&mut cache, &records, at, heartbeats);
                        for end in [-0.0, 0.25, 5.0, f64::MAX] {
                            assert_eq!(
                                bits(cache.lookup(at, end, heartbeats).unwrap()),
                                bits(oracle(&records, at, end, heartbeats))
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn time_advance_then_append_uses_current_threshold_and_end() {
        let mut cache = FlightCache::default();
        let mut records = [
            (1.0, false, 5.0, 9.0),
            (2.0, false, 10.0, 1.0),
            (3.0, false, 4.0, 8.0),
        ];
        rebuild(&mut cache, &records[..2], 0.0, false);
        // The second leaf's expired lease hides its finish in the old fold.
        rebuild(&mut cache, &records[..2], 2.0, false);
        assert_eq!(
            bits(cache.lookup(3.0, 3.5, false).unwrap()),
            bits(oracle(&records[..2], 3.0, 3.5, false))
        );
        let record = records[2];
        cache.append(record.0, record.1, record.2, record.3);
        assert_eq!(
            bits(cache.lookup(3.0, 8.0, false).unwrap()),
            bits(oracle(&records, 3.0, 8.0, false))
        );
        assert!(cache.lookup(4.0, 8.0, false).is_none());
        records[2].1 = true;
        rebuild(&mut cache, &records, 4.0, false);
        assert_eq!(
            bits(cache.lookup(4.0, 8.0, false).unwrap()),
            bits(oracle(&records, 4.0, 8.0, false))
        );
    }

    #[test]
    fn eps_threshold_bits_and_rounded_large_time_control_reuse() {
        for at in [0.0, 1.0, 1e16] {
            let threshold = at + EPS;
            let after = f64::from_bits(threshold.to_bits() + 1);
            let records = [
                (1.0, false, threshold, threshold),
                (1.0, false, after, after),
            ];
            let mut cache = FlightCache::default();
            rebuild(&mut cache, &records, at, false);
            assert_eq!(
                bits(cache.lookup(at, f64::MAX, false).unwrap()),
                bits(oracle(&records, at, f64::MAX, false))
            );
            assert!(cache.lookup(after, f64::MAX, false).is_none());
        }
    }

    #[test]
    fn mutation_or_query_change_requires_an_exact_rebuild() {
        let records = [(1.0, false, 4.0, 3.0), (2.0, false, 5.0, 6.0)];
        let mut cache = FlightCache::default();
        rebuild(&mut cache, &records, 1.0, false);
        cache.invalidate_remove();
        assert!(cache.lookup(1.0, 6.0, false).is_none());
        rebuild(&mut cache, &records[1..], 1.0, false);
        assert_eq!(
            bits(cache.lookup(1.0, 6.0, false).unwrap()),
            bits(oracle(&records[1..], 1.0, 6.0, false))
        );
        cache.invalidate_redelivery();
        assert!(cache.lookup(1.0, 6.0, false).is_none());
        rebuild(&mut cache, &records, 1.0, false);
        assert!(cache.lookup(1.0, 6.0, true).is_none());
        rebuild(&mut cache, &records, 2.0, false);
        assert!(cache.lookup(1.0, 6.0, false).is_none());
        cache.append(4.0, false, 10.0, 10.0);
        assert!(cache.lookup(2.0, 6.0, false).is_none());
    }

    #[test]
    fn unsupported_bounds_and_nonfinite_sums_stay_cold() {
        let mut cache = FlightCache::default();
        for bound in [-1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            cache.rebuild(bound, false);
            assert!(cache.lookup(bound, 1.0, false).is_none());
            cache.rebuild(0.0, false);
            assert!(cache.lookup(0.0, bound, false).is_none());
        }
        for count in [-1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            cache.rebuild(0.0, false);
            cache.append(count, false, 1.0, 2.0);
            assert!(cache.lookup(0.0, 1.0, false).is_none());
        }
        cache.rebuild(0.0, false);
        cache.append(f64::MAX, false, 1.0, 2.0);
        cache.append(f64::MAX, false, 1.0, 2.0);
        assert!(cache.lookup(0.0, 1.0, false).is_none());
    }

    #[test]
    fn completed_fold_install_matches_incremental_validity_and_exact_bits() {
        let counts = [
            -0.0,
            0.0,
            f64::from_bits(1),
            1.0 / 3.0,
            1e16,
            f64::MAX,
            -1.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::from_bits(0x7ff8_0000_0000_1234),
        ];
        for &first in &counts {
            for &second in &counts {
                for heartbeats in [false, true] {
                    let records = [
                        (first, false, 1.0 + EPS, 0.5),
                        (second, true, 2.0, 0.0),
                        (1.0 / 7.0, false, 3.0, 2.5),
                    ];
                    let mut prior = FlightCache::default();
                    rebuild(&mut prior, &records, 1.0, heartbeats);
                    let mut installed = FlightCache::default();
                    installed.install_rebuilt(
                        1.0,
                        heartbeats,
                        oracle(&records, 1.0, f64::INFINITY, heartbeats),
                        records.iter().all(|r| r.0.is_finite() && r.0 >= 0.0),
                    );
                    for at in [1.0, 1.25, 1.5, 2.0] {
                        for end in [-0.0, 0.0, 1.0, f64::MAX] {
                            assert_eq!(
                                installed.lookup(at, end, heartbeats).map(bits),
                                prior.lookup(at, end, heartbeats).map(bits)
                            );
                        }
                        installed.append(0.5, false, at + 4.0, at + 3.0);
                        prior.append(0.5, false, at + 4.0, at + 3.0);
                    }
                    installed.invalidate_remove();
                    prior.invalidate_remove();
                    assert_eq!(installed.lookup(2.0, 8.0, heartbeats).map(bits), None);
                    assert_eq!(prior.lookup(2.0, 8.0, heartbeats).map(bits), None);
                }
            }
        }
    }
}
