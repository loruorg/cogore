use cogore_sim::backup::{BackupDirection, BackupState};

fn snapshot(state: &mut BackupState, size_mb: f64) {
    assert_eq!(
        state.plan(0.0).unwrap().direction,
        BackupDirection::UploadSnapshot
    );
    assert_eq!(state.advance(0.0, 1.0, size_mb, true).unwrap(), size_mb);
    assert!(state.has_snapshot());
}

#[test]
fn partial_snapshot_cannot_restore_and_cuts_stop_progress() {
    let mut s = BackupState::new(500_000.0, 240.0, true, 2000.0).unwrap();
    assert_eq!(s.plan(0.0).unwrap().pending_mb, 500_000.0);
    assert_eq!(s.advance(0.0, 100.0, 1250.0, true).unwrap(), 125_000.0);
    assert_eq!(s.advance(100.0, 100.0, 1250.0, false).unwrap(), 0.0);
    assert_eq!(s.plan(200.0).unwrap().pending_mb, 375_000.0);
    s.record_writes(200.0, 1_000_000.0).unwrap();
    assert_eq!(s.data_loss(300.0).unwrap(), 500_001_000_000.0);
    assert_eq!(s.plan(300.0).unwrap().direction, BackupDirection::None);
    assert!(s.recovering());
    assert!(!s.recovery_complete());
    assert_eq!(s.rpo_s(), 300.0);
    assert_eq!(s.rto_s(900.0), 600.0);
}

#[test]
fn source_progress_is_captured_at_snapshot_start_not_finish() {
    let mut s = BackupState::new(1000.0, 100.0, false, 800.0).unwrap();
    s.record_writes(0.0, 10_000_000.0).unwrap();
    s.plan(0.0).unwrap();
    s.record_writes(10.0, 20_000_000.0).unwrap();
    s.advance(10.0, 10.0, 100.0, true).unwrap();
    assert_eq!(s.saved_at(), 0.0);
    assert_eq!(s.data_loss(30.0).unwrap(), 20_000_000.0);
    assert_eq!(s.rpo_s(), 30.0);
    assert_eq!(s.plan(30.0).unwrap().pending_mb, 1000.0);
}

#[test]
fn completed_wal_prefix_survives_but_inflight_wal_does_not() {
    let mut s = BackupState::new(1000.0, 10.0, true, 800.0).unwrap();
    snapshot(&mut s, 1000.0);
    s.record_writes(10.0, 20_000_000.0).unwrap();
    assert_eq!(s.plan(10.0).unwrap().direction, BackupDirection::UploadWal);
    s.advance(10.0, 1.0, 20.0, true).unwrap();
    s.record_writes(20.0, 40_000_000.0).unwrap();
    s.plan(20.0).unwrap();
    s.advance(20.0, 1.0, 10.0, true).unwrap();
    s.record_writes(21.0, 5_000_000.0).unwrap();
    assert_eq!(s.data_loss(25.0).unwrap(), 45_000_000.0);
    assert_eq!(s.rpo_s(), 15.0);
    assert_eq!(s.plan(25.0).unwrap().pending_mb, 1020.0);
    // 800 megabits/s is 100 MB/s, even when the path can carry more.
    assert_eq!(s.advance(25.0, 10.0, 1000.0, true).unwrap(), 1000.0);
    assert!(!s.recovery_complete());
    assert_eq!(s.advance(35.0, 1.0, 1000.0, true).unwrap(), 20.0);
    assert!(s.recovery_complete());
    assert!((s.rto_s(1000.0) - 10.2).abs() < 1e-9);
    assert_eq!(s.lost_bytes(), 45_000_000.0);
}

#[test]
fn repeated_failure_restarts_bytes_but_does_not_shorten_the_outage() {
    let mut s = BackupState::new(1000.0, 100.0, false, 800.0).unwrap();
    snapshot(&mut s, 1000.0);
    s.data_loss(10.0).unwrap();
    s.advance(10.0, 5.0, 100.0, true).unwrap();
    assert_eq!(s.data_loss(15.0).unwrap(), 0.0);
    assert_eq!(s.plan(15.0).unwrap().pending_mb, 1000.0);
    s.advance(15.0, 10.0, 100.0, true).unwrap();
    assert_eq!(s.rto_s(25.0), 15.0);
}

#[test]
fn no_wal_requires_a_new_full_copy_and_empty_archive_does_not_add_bytes() {
    let mut full = BackupState::new(1000.0, 10.0, false, 800.0).unwrap();
    let mut wal = BackupState::new(1000.0, 10.0, true, 800.0).unwrap();
    snapshot(&mut full, 1000.0);
    snapshot(&mut wal, 1000.0);
    assert_eq!(full.plan(10.0).unwrap().pending_mb, 1000.0);
    assert_eq!(wal.plan(10.0).unwrap().pending_mb, 0.0);
    wal.advance(10.0, 1.0, 1.0, true).unwrap();
    assert_eq!(wal.data_loss(11.0).unwrap(), 0.0);
    assert_eq!(wal.rpo_s(), 0.0);
    assert_eq!(wal.plan(11.0).unwrap().pending_mb, 1000.0);
}

#[test]
fn backup_replay_is_deterministic_and_rejects_invalid_numbers() {
    fn run() -> (f64, f64, f64) {
        let mut s = BackupState::new(500_000.0, 240.0, true, 2000.0).unwrap();
        for tick in 0..1000 {
            let now = f64::from(tick) * 10.0;
            if tick == 180 {
                s.data_loss(now).unwrap();
            }
            s.record_writes(now, 100_000.0).unwrap();
            s.plan(now).unwrap();
            s.advance(now, 10.0, 1250.0, true).unwrap();
        }
        assert!(s.recovery_complete());
        assert!(s.rpo_s() <= 240.0);
        assert!(s.rto_s(10_000.0) < 2100.0);
        (s.lost_bytes(), s.rpo_s(), s.rto_s(10_000.0))
    }
    assert_eq!(run(), run());
    assert!(BackupState::new(f64::NAN, 1.0, true, 1.0).is_err());
    assert!(BackupState::new(1.0, 0.0, true, 1.0).is_err());
    let mut s = BackupState::new(1.0, 1.0, true, 1.0).unwrap();
    assert!(s.record_writes(0.0, f64::INFINITY).is_err());
    assert!(s.plan(-1.0).is_err());
    s.plan(10.0).unwrap();
    assert!(s.plan(9.0).is_err());
}

#[test]
fn a_later_fast_restore_does_not_erase_the_longest_outage() {
    let mut s = BackupState::new(1000.0, 100.0, false, 800.0).unwrap();
    snapshot(&mut s, 1000.0);
    s.data_loss(10.0).unwrap();
    s.advance(10.0, 20.0, 100.0, false).unwrap();
    s.advance(30.0, 10.0, 100.0, true).unwrap();
    assert_eq!(s.rto_s(40.0), 30.0);
    s.data_loss(50.0).unwrap();
    s.advance(50.0, 10.0, 100.0, true).unwrap();
    assert_eq!(s.rto_s(60.0), 30.0);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]
    #[test]
    fn arbitrary_copy_pauses_preserve_the_exact_completed_prefix(
        wal in proptest::bool::ANY,
        batches in proptest::collection::vec((1_u32..10000, proptest::bool::ANY), 1..64),
    ) {
        let mut s = BackupState::new(100.0, 1.0, wal, 800.0).unwrap();
        snapshot(&mut s, 100.0);
        let mut written = 0.0;
        let mut saved = 0.0;
        let mut captured = None;
        for (i, (bytes, finish)) in batches.iter().enumerate() {
            let now = 2.0 + i as f64 * 2.0;
            written += f64::from(*bytes);
            s.record_writes(now, f64::from(*bytes)).unwrap();
            s.plan(now).unwrap();
            if captured.is_none() { captured = Some(written); }
            s.advance(now, 1.0, 1000.0, *finish).unwrap();
            if *finish { saved = captured.take().unwrap(); }
        }
        let now = 2.0 + batches.len() as f64 * 2.0;
        let lost = s.data_loss(now).unwrap();
        proptest::prop_assert!((lost - (written - saved)).abs() < 1e-6);
        let restore = s.plan(now).unwrap();
        let expected = 100.0 + if wal { saved / 1e6 } else { 0.0 };
        proptest::prop_assert!((restore.pending_mb - expected).abs() < 1e-9);
    }
}
