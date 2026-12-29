use cogore_sim::derived::{ChangeQueue, DerivedState};
use proptest::prelude::*;

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-7 * expected.abs().max(1.0),
        "{actual} != {expected}"
    );
}

#[test]
fn source_acknowledgment_does_not_make_a_derived_read_current() {
    let mut state = DerivedState::new(1000.0, 2).unwrap();
    let batch = state.commit_writes(2.0, 100.0).unwrap();
    let before = state.effects(0, 4.0, Some(2.0)).unwrap();
    near(before.missing_writes, 100.0);
    near(before.wrong_read_fraction, 1.0 - (-0.1_f64).exp());
    near(before.freshness_s, 2.0);
    assert!(state.apply(0, &batch, 40.0).unwrap());
    near(
        state.effects(0, 4.0, Some(2.0)).unwrap().missing_writes,
        60.0,
    );
    assert!(!state.caught_up(0));
    assert!(state.apply(0, &batch, 100.0).unwrap());
    assert!(state.caught_up(0));
    assert!(!state.caught_up(1));
    near(
        state.effects(0, 5.0, None).unwrap().wrong_read_fraction,
        0.0,
    );
}

#[test]
fn delete_is_visible_only_after_delivery_and_retry_is_safe() {
    let mut state = DerivedState::new(1000.0, 1).unwrap();
    let deletion = state.commit_delete(10.0, 0.2).unwrap();
    let mut queue = ChangeQueue::new();
    queue.push(deletion, 12.0).unwrap();
    assert!(queue.take(11.99, 1000.0).is_none());
    near(
        state
            .effects(0, 11.0, queue.oldest_time())
            .unwrap()
            .wrong_read_fraction,
        0.2,
    );
    let first = queue.take(12.0, 50.0).unwrap();
    near(first.source_at, 10.0);
    assert!(state.apply(0, &first, first.to_sequence).unwrap());
    // The repeated network batch must not delete another 50 source records.
    assert!(state.apply(0, &first, first.to_sequence).unwrap());
    near(
        state
            .effects(0, 12.0, queue.oldest_time())
            .unwrap()
            .missing_deletes,
        150.0,
    );
    let rest = queue.take(13.0, 1000.0).unwrap();
    near(rest.source_at, 10.0);
    assert!(state.apply(0, &rest, rest.to_sequence).unwrap());
    assert!(state.caught_up(0));
    assert!(queue.is_empty());
    near(
        state.effects(0, 13.0, None).unwrap().wrong_read_fraction,
        0.0,
    );
}

#[test]
fn a_lost_sequence_stays_wrong_until_the_missing_work_or_a_real_reload_arrives() {
    let mut state = DerivedState::new(1000.0, 2).unwrap();
    let missing = state.commit_writes(1.0, 100.0).unwrap();
    let later = state.commit_writes(2.0, 100.0).unwrap();
    assert!(!state.apply(0, &later, later.to_sequence).unwrap());
    let wrong = state.effects(0, 20.0, None).unwrap();
    near(wrong.applied_sequence, 0.0);
    near(wrong.freshness_s, 19.0);
    assert!(wrong.wrong_read_fraction > 0.18);
    assert!(state.apply(0, &missing, missing.to_sequence).unwrap());
    assert!(state.apply(0, &later, later.to_sequence).unwrap());
    assert!(state.caught_up(0));
    assert!(!state.caught_up(1));
    state.repair(1).unwrap();
    assert!(state.caught_up(1));
}

#[test]
fn a_durable_queue_survives_an_outage_and_keeps_the_original_commit_age() {
    let mut state = DerivedState::new(1000.0, 1).unwrap();
    let mut queue = ChangeQueue::new();
    for t in 0..10 {
        queue
            .push(state.commit_writes(t as f64, 10.0).unwrap(), t as f64 + 0.1)
            .unwrap();
    }
    near(queue.pending(), 100.0);
    // No take calls occur while the sink is unavailable.
    near(
        state
            .effects(0, 15.0, queue.oldest_time())
            .unwrap()
            .freshness_s,
        15.0,
    );
    while let Some(batch) = queue.take(15.0, 4.0) {
        assert!(state.apply(0, &batch, batch.to_sequence).unwrap());
    }
    near(queue.pending(), 0.0);
    assert!(state.caught_up(0));
}

#[test]
fn bounded_mixed_queue_conserves_counts_and_never_delivers_before_its_ready_time() {
    let mut state = DerivedState::new(10000.0, 1).unwrap();
    let mut queue = ChangeQueue::new();
    let mut writes = 0.0;
    let mut deletes = 0.0;
    for t in 0..200 {
        let change = if t % 2 == 0 {
            state.commit_writes(t as f64, 7.0).unwrap()
        } else {
            state.commit_delete(t as f64, 0.0003).unwrap()
        };
        writes += change.writes;
        deletes += change.deletes;
        queue.push(change, t as f64 + 10.0).unwrap();
        assert!(queue.len() <= 64);
    }
    assert!(queue.take(9.9, 1e9).is_none());
    let mut seen_writes = 0.0;
    let mut seen_deletes = 0.0;
    let mut bound = 0.0_f64;
    let mut source_range = 0.0_f64;
    while let Some(batch) = queue.take(220.0, 2.5) {
        seen_writes += batch.writes;
        seen_deletes += batch.deletes;
        bound = bound.max(batch.time_error_bound_s);
        source_range = source_range.max(batch.source_end_at - batch.source_at);
        assert!(state.apply(0, &batch, batch.to_sequence).unwrap());
    }
    near(seen_writes, writes);
    near(seen_deletes, deletes);
    assert!(bound > 0.0 && source_range > 0.0);
    assert!(state.caught_up(0));
}

#[test]
fn missing_ranges_cannot_be_hidden_by_a_queue_merge() {
    let mut state = DerivedState::new(1000.0, 1).unwrap();
    let mut queue = ChangeQueue::new();
    for t in 0..64 {
        let delivered = state.commit_writes(t as f64, 1.0).unwrap();
        state.commit_writes(t as f64, 1.0).unwrap();
        queue.push(delivered, 100.0).unwrap();
    }
    let extra = state.commit_writes(64.0, 1.0).unwrap();
    assert!(queue.push(extra, 100.0).is_err());
    near(queue.pending(), 64.0);
    queue.discard();
    near(queue.pending(), 0.0);
    assert!(!state.caught_up(0));
    assert!(state.effects(0, 100.0, None).unwrap().wrong_read_fraction > 0.0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn bounded_delivery_preserves_source_progress(
        values in prop::collection::vec((1_u16..1000, any::<bool>()), 65..400),
        budget in 0.25_f64..500.0
    ) {
        let mut state = DerivedState::new(1_000_000.0, 1).unwrap();
        let mut queue = ChangeQueue::new();
        let mut writes = 0.0;
        let mut deletes = 0.0;
        for (i, (count, delete)) in values.iter().enumerate() {
            let batch = if *delete { state.commit_delete(i as f64, f64::from(*count) / 1_000_000.0).unwrap() }
                else { state.commit_writes(i as f64, f64::from(*count)).unwrap() };
            writes += batch.writes;
            deletes += batch.deletes;
            queue.push(batch, i as f64 + 1.0).unwrap();
        }
        let mut delivered_writes = 0.0;
        let mut delivered_deletes = 0.0;
        while let Some(batch) = queue.take(500.0, budget) {
            delivered_writes += batch.writes;
            delivered_deletes += batch.deletes;
            prop_assert!(state.apply(0, &batch, batch.to_sequence).unwrap());
        }
        near(delivered_writes, writes);
        near(delivered_deletes, deletes);
        prop_assert!(state.caught_up(0));
        near(state.effects(0, 500.0, None).unwrap().wrong_read_fraction, 0.0);
    }
}

#[test]
fn zero_count_commits_do_not_create_work_and_a_later_commit_does_not_reset_gap_age() {
    let mut state = DerivedState::new(1000.0, 1).unwrap();
    let mut queue = ChangeQueue::new();
    queue
        .push(state.commit_writes(1.0, 0.0).unwrap(), 1.0)
        .unwrap();
    queue
        .push(state.commit_delete(1.0, 0.0).unwrap(), 1.0)
        .unwrap();
    assert!(queue.is_empty());
    assert!(state.caught_up(0));
    near(state.effects(0, 10.0, None).unwrap().freshness_s, 0.0);
    state.commit_writes(11.0, 1.0).unwrap();
    let later = state.commit_writes(12.0, 1.0).unwrap();
    assert!(!state.apply(0, &later, later.to_sequence).unwrap());
    state.commit_writes(20.0, 1.0).unwrap();
    near(
        state.effects(0, 21.0, Some(20.0)).unwrap().freshness_s,
        10.0,
    );
    near(state.source_position(), 3.0);
    near(state.applied_position(0).unwrap(), 0.0);
}

#[test]
fn mixed_merge_time_bounds_cover_each_original_batch_and_add_across_edges() {
    let mut state = DerivedState::new(100000.0, 1).unwrap();
    let mut queue = ChangeQueue::new();
    let mut original = vec![];
    for t in 0..200 {
        let mut batch = if t % 2 == 0 {
            state.commit_writes(t as f64, 4.0).unwrap()
        } else {
            state.commit_delete(t as f64, 0.00002).unwrap()
        };
        // A prior physical control edge already reported two seconds of
        // conservative merge delay. The next edge must retain that bound.
        batch.time_error_bound_s = 2.0;
        original.push(batch);
        queue.push(batch, t as f64 + 10.0).unwrap();
    }
    for now in 0..220 {
        while let Some(batch) = queue.take(now as f64, 3.0) {
            let overlap: Vec<_> = original
                .iter()
                .filter(|source| {
                    source.from_sequence < batch.to_sequence - 1e-8
                        && source.to_sequence > batch.from_sequence + 1e-8
                })
                .collect();
            let first = overlap.first().unwrap().source_at;
            let last = overlap.last().unwrap().source_at;
            assert!(batch.source_at <= first);
            assert!(batch.source_end_at >= last);
            assert!(now as f64 >= last + 10.0, "merged work arrived early");
            assert!(batch.time_error_bound_s + 1e-8 >= 2.0 + last - first);
        }
    }
    assert!(queue.is_empty());
}
