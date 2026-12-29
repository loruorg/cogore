use cogore_sim::replay::ReplayState;

#[test]
fn a_real_snapshot_must_arrive_before_the_unsnapshotted_suffix() {
    let mut s = ReplayState::new(10_050_000.0, 100_000.0, 160_000_000.0).unwrap();
    assert_eq!(s.snapshot_prefix(), 10_000_000.0);
    assert_eq!(s.entries_pending(), 50_000.0);
    assert_eq!(s.apply_snapshot(100_000_000.0, 1.0).unwrap(), 100_000_000.0);
    assert_eq!(s.apply_entries(50_000.0, 1.0).unwrap(), 0.0);
    assert_eq!(s.applied_position(), 0.0);
    s.apply_snapshot(60_000_000.0, 1.6).unwrap();
    s.apply_entries(20_000.0, 2.6).unwrap();
    assert!(!s.complete());
    assert_eq!(s.apply_entries(100_000.0, 4.1).unwrap(), 30_000.0);
    assert!(s.complete());
    assert_eq!(s.applied_position(), s.source_position());
    assert_eq!(s.replay_time_s(1000.0), 4.1);
}

#[test]
fn no_snapshot_replays_the_whole_log_and_live_appends_stay_separate() {
    let mut s = ReplayState::new(100.0, 0.0, 1000.0).unwrap();
    s.record_entries(20.0).unwrap();
    assert_eq!(s.snapshot_bytes_pending(), 0.0);
    s.apply_entries(90.0, 1.0).unwrap();
    assert_eq!(s.initial_entries_pending(), 10.0);
    assert_eq!(s.live_entries_pending(), 20.0);
    assert!(!s.complete());
    s.apply_entries(10.0, 2.0).unwrap();
    assert!(s.complete());
    assert_eq!(s.live_entries_pending(), 20.0);
    s.apply_entries(50.0, 3.0).unwrap();
    assert_eq!(s.applied_position(), 120.0);
    assert_eq!(s.replay_time_s(3.0), 2.0);
}

#[test]
fn a_restart_discards_partial_progress_and_keeps_committed_source_entries() {
    let mut s = ReplayState::new(105.0, 100.0, 1000.0).unwrap();
    s.apply_snapshot(500.0, 1.0).unwrap();
    s.record_entries(20.0).unwrap();
    s.restart(2.0).unwrap();
    assert_eq!(s.snapshot_bytes_pending(), 1000.0);
    s.apply_snapshot(1000.0, 3.0).unwrap();
    s.apply_entries(5.0, 4.0).unwrap();
    assert!(
        !s.complete(),
        "pre-crash committed live entries still need replay"
    );
    s.record_entries(10.0).unwrap();
    s.apply_entries(20.0, 5.0).unwrap();
    assert!(s.complete());
    assert_eq!(s.live_entries_pending(), 10.0);
    assert_eq!(s.replay_time_s(5.0), 5.0);
}

#[test]
fn snapshot_only_recovery_and_later_quick_recovery_keep_real_elapsed_time() {
    let mut s = ReplayState::new(100.0, 100.0, 1000.0).unwrap();
    s.apply_snapshot(1000.0, 20.0).unwrap();
    assert!(s.complete());
    assert_eq!(s.replay_time_s(100.0), 20.0);
    s.restart(30.0).unwrap();
    s.apply_snapshot(1000.0, 31.0).unwrap();
    assert_eq!(s.replay_time_s(31.0), 20.0);
}

#[test]
fn invalid_history_cannot_create_free_or_fractional_initial_snapshots() {
    for args in [
        (1.5, 1.0, 1.0),
        (1.0, 1.5, 1.0),
        (1.0, 1.0, 0.0),
        (f64::NAN, 0.0, 0.0),
        (1.0, 0.0, -1.0),
    ] {
        assert!(ReplayState::new(args.0, args.1, args.2).is_err());
    }
    let mut s = ReplayState::new(10.0, 100.0, 1000.0).unwrap();
    assert_eq!(s.snapshot_prefix(), 0.0);
    assert_eq!(s.snapshot_bytes_pending(), 0.0);
    assert!(s.record_entries(f64::INFINITY).is_err());
    assert!(s.apply_entries(-1.0, 0.0).is_err());
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]
    #[test]
    fn partial_transfers_conserve_the_initial_and_live_source_prefix(
        initial in 1_u32..100000,
        every in 1_u32..10000,
        chunks in proptest::collection::vec(0_u16..1000,1..100),
    ) {
        let mut s=ReplayState::new(f64::from(initial),f64::from(every),1000.0).unwrap();
        let mut live=0.0;
        for (tick,chunk) in chunks.iter().enumerate() {
            let n=f64::from(*chunk);live+=n;s.record_entries(n).unwrap();
            s.apply_snapshot(n,tick as f64).unwrap();
            s.apply_entries(n,tick as f64).unwrap();
            proptest::prop_assert!(s.applied_position()<=s.source_position());
            proptest::prop_assert_eq!(s.source_position(),f64::from(initial)+live);
        }
        let end=chunks.len() as f64;
        s.apply_snapshot(1000.0,end).unwrap();
        s.apply_entries(s.entries_pending(),end).unwrap();
        proptest::prop_assert!(s.complete());
        proptest::prop_assert_eq!(s.applied_position(),s.source_position());
    }
}

#[test]
fn decimal_tick_rounding_keeps_time_monotonic_without_hiding_a_real_reversal() {
    let late_edge = 12.0_f64 * 0.1 + 0.1;
    let next_edge = 13.0_f64 * 0.1;
    assert!(late_edge > next_edge);
    let mut state = ReplayState::new(10.0, 0.0, 0.0).unwrap();
    state.apply_entries(9.0, late_edge).unwrap();
    state.apply_snapshot(0.0, next_edge).unwrap();
    assert!(state.apply_entries(1.0, next_edge - 1e-9).is_err());
    assert_eq!(state.initial_entries_pending(), 1.0);
    state.apply_entries(1.0, next_edge).unwrap();
    assert_eq!(state.replay_time_s(100.0), late_edge);
    for at in [f64::NAN, f64::INFINITY, -f64::EPSILON] {
        assert!(state.apply_entries(0.0, at).is_err());
    }
}
