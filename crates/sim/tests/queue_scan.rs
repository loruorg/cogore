#[path = "../src/queue_scan.rs"]
mod queue_scan;
use queue_scan::MassCache;

#[test]
fn tail_append_matches_both_original_left_folds_by_bits() {
    let mut records = Vec::with_capacity(65536);
    let mut cache = MassCache::default();
    cache.set(1.25, 0.0, 0.0);
    for index in 0..65536 {
        let count = match index % 6 {
            0 => 1e-12,
            1 => 1.0 / 3.0,
            2 => f64::from(index) / 1000.0,
            3 => 1e6,
            4 => 0.0,
            _ => 7.0 / 13.0,
        };
        records.push((count, false));
        cache.append(count);
        if index < 1024 || index % 1024 == 0 || index == 65535 {
            let leased: f64 = records
                .iter()
                .filter(|(_, redelivered)| !redelivered)
                .map(|(count, _)| *count)
                .sum();
            let active: f64 = records.iter().map(|(count, _)| *count).sum();
            let actual = cache.get(1.25).unwrap();
            assert_eq!(actual.0.to_bits(), leased.to_bits());
            assert_eq!(actual.1.to_bits(), active.to_bits());
        }
    }
    assert!(std::mem::size_of::<MassCache>() <= 32);
}
#[test]
fn every_removal_redelivery_and_time_change_requires_a_new_fold() {
    let mut cache = MassCache::default();
    let mut records = vec![(1e16, false), (1.0, false), (3.0, true), (1.0, false)];
    for action in 0..1000 {
        let at = f64::from(action) / 10.0;
        let leased = records.iter().filter(|(_, r)| !r).map(|(n, _)| *n).sum();
        let active = records.iter().map(|(n, _)| *n).sum();
        cache.set(at, leased, active);
        assert_eq!(cache.get(at), Some((leased, active)));
        assert!(cache.get(at + 0.1).is_none());
        match action % 3 {
            0 => {
                records.remove(0);
            }
            1 => records[0].1 = true,
            _ => records[0].0 *= 0.5,
        }
        cache.invalidate();
        assert!(cache.get(at).is_none());
        records.push((f64::from(action) / 7.0, false));
    }
}
#[test]
fn invalid_numbers_do_not_become_cache_hits_and_time_bits_are_exact() {
    let mut cache = MassCache::default();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        cache.set(value, 0.0, 0.0);
        assert!(cache.get(value).is_none());
        cache.set(0.0, value, 0.0);
        assert!(cache.get(0.0).is_none());
        cache.set(0.0, 0.0, value);
        assert!(cache.get(0.0).is_none());
        cache.set(0.0, 0.0, 0.0);
        cache.append(value);
        assert!(cache.get(0.0).is_none());
    }
    cache.set(-0.0, 0.0, 0.0);
    assert!(cache.get(0.0).is_none());
    assert_eq!(cache.get(-0.0), Some((0.0, 0.0)));
    cache.set(0.0, f64::MAX, f64::MAX);
    cache.append(f64::MAX);
    assert!(cache.get(0.0).is_none());
}
