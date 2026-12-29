#![cfg(feature = "replay-state")]
// The internal proof feature does not change the production host.
use cogore_sim::{hist, replay_codec, replay_fields, rng};

use replay_codec::{CodecError, Identity, StateBuffer, StateView};
use replay_fields::State;

fn identity() -> Identity {
    Identity {
        run: [3; 32],
        board_state: 0,
        tick: 100,
    }
}

fn restore<T: State>(target: &mut T, buffer: &StateBuffer) -> replay_codec::Result<()> {
    replay_fields::restore(
        target,
        StateView::open(buffer.bytes(), &[3; 32], 1 << 20)?.reader(),
    )
}

#[test]
fn restored_random_stream_keeps_every_future_bit_after_mixed_draws() {
    let mut source = rng::Stream::new(u64::MAX, "worker-3", "latency");
    for _ in 0..137 {
        source.lognormal(2.0, 0.3);
    }
    let mut buffer = StateBuffer::new(1024).unwrap();
    buffer.encode(identity(), |out| source.save(out)).unwrap();
    let mut target = rng::Stream::new(1, "wrong", "stream");
    restore(&mut target, &buffer).unwrap();
    for _ in 0..1000 {
        assert_eq!(source.uniform().to_bits(), target.uniform().to_bits());
        assert_eq!(
            source.exponential(3.7).to_bits(),
            target.exponential(3.7).to_bits()
        );
        assert_eq!(
            source.lognormal(17.0, 0.25).to_bits(),
            target.lognormal(17.0, 0.25).to_bits()
        );
    }
    let mut before = target.clone();
    buffer.encode(identity(), |out| out.raw(&[0; 32])).unwrap();
    assert_eq!(restore(&mut target, &buffer), Err(CodecError::InvalidValue));
    assert_eq!(before.uniform().to_bits(), target.uniform().to_bits());
}

#[test]
fn histogram_preserves_weight_bits_and_future_percentiles_without_spare_bins() {
    let mut source = hist::Histogram::default();
    for index in 1..1000 {
        source.record_weighted(index as f64 / 17.0, index as f64 / 13.0);
    }
    let mut target = hist::Histogram::default();
    target.record(1e20);
    let mut buffer = StateBuffer::new(40000).unwrap();
    buffer.encode(identity(), |out| source.save(out)).unwrap();
    assert!(
        buffer.bytes().len() < 10000,
        "Spare bins must not be stored"
    );
    restore(&mut target, &buffer).unwrap();
    for index in 1..1000 {
        let value = index as f64 / 7.0;
        source.record_weighted(value, 0.13);
        target.record_weighted(value, 0.13);
        for fraction in [0.0, 0.5, 0.99, 1.0] {
            assert_eq!(
                source.percentile(fraction).to_bits(),
                target.percentile(fraction).to_bits()
            );
        }
    }
    let mut comparison = StateBuffer::new(40000).unwrap();
    buffer.encode(identity(), |out| source.save(out)).unwrap();
    comparison
        .encode(identity(), |out| target.save(out))
        .unwrap();
    assert_eq!(buffer.bytes(), comparison.bytes());
    source.clear();
    buffer.encode(identity(), |out| source.save(out)).unwrap();
    // Empty count and two range bounds only; no spare bins. Version 2 uses
    // one zero tag and three total varint bytes for these fixed bounds.
    let empty_payload = if cfg!(feature = "replay-compact") {
        4
    } else {
        16
    };
    assert_eq!(buffer.bytes().len(), 88 + empty_payload);
    restore(&mut target, &buffer).unwrap();
    assert_eq!(target.percentile(0.99), 0.0);
}

#[test]
fn invalid_histogram_ranges_leave_live_counts_and_bins_unchanged() {
    let mut target = hist::Histogram::default();
    target.record(3.0);
    let before = target.percentile(0.99).to_bits();
    let mut buffer = StateBuffer::new(40000).unwrap();
    for (count, first, last, bin) in [
        (-1.0, 1, 1, 1.0),
        (f64::INFINITY, 1, 1, 1.0),
        (1.0, 3, 2, 1.0),
        (1.0, 4096, 4096, 1.0),
        (0.0, 0, 0, 1.0),
        (1.0, 1, 1, f64::NAN),
        (1.0, 1, 1, 0.0),
    ] {
        buffer
            .encode(identity(), |out| {
                out.f64(count)?;
                out.u32(first)?;
                out.u32(last)?;
                out.f64(bin)
            })
            .unwrap();
        assert_eq!(restore(&mut target, &buffer), Err(CodecError::InvalidValue));
        assert_eq!(target.percentile(0.99).to_bits(), before);
    }
}

fn same_state<T: State>(a: &T, b: &T) {
    let mut first = StateBuffer::new(40000).unwrap();
    let mut second = StateBuffer::new(40000).unwrap();
    first.encode(identity(), |out| a.save(out)).unwrap();
    second.encode(identity(), |out| b.save(out)).unwrap();
    assert_eq!(first.bytes(), second.bytes());
}

#[test]
fn backup_state_keeps_partial_transfer_wal_loss_and_restore_progress() {
    use cogore_sim::backup::BackupState;
    let mut source = BackupState::new(100.0, 10.0, true, 800.0).unwrap();
    source.record_writes(0.0, 10e6).unwrap();
    source.plan(0.0).unwrap();
    source.advance(0.0, 1.0, 25.0, true).unwrap();
    let mut buffer = StateBuffer::new(4096).unwrap();
    buffer.encode(identity(), |out| source.save(out)).unwrap();
    let mut target = BackupState::new(100.0, 10.0, true, 800.0).unwrap();
    restore(&mut target, &buffer).unwrap();
    same_state(&source, &target);
    for tick in 1..15 {
        let now = f64::from(tick);
        if tick == 12 {
            assert_eq!(
                source.data_loss(now).unwrap().to_bits(),
                target.data_loss(now).unwrap().to_bits()
            );
        } else {
            source.record_writes(now, 1e6).unwrap();
            target.record_writes(now, 1e6).unwrap();
        }
        assert_eq!(source.plan(now).unwrap(), target.plan(now).unwrap());
        assert_eq!(
            source.advance(now, 1.0, 25.0, tick != 7).unwrap().to_bits(),
            target.advance(now, 1.0, 25.0, tick != 7).unwrap().to_bits()
        );
        same_state(&source, &target);
        // Saving during restore must preserve the earlier measured RPO/RTO.
        if tick == 12 {
            buffer.encode(identity(), |out| source.save(out)).unwrap();
            target = BackupState::new(100.0, 10.0, true, 800.0).unwrap();
            restore(&mut target, &buffer).unwrap();
        }
    }
}

#[test]
fn event_replay_state_keeps_initial_goal_separate_from_live_work_after_restart() {
    use cogore_sim::replay::ReplayState;
    let mut source = ReplayState::new(100.0, 60.0, 800.0).unwrap();
    source.apply_snapshot(320.0, 1.0).unwrap();
    source.record_entries(7.0).unwrap();
    let mut buffer = StateBuffer::new(4096).unwrap();
    buffer.encode(identity(), |out| source.save(out)).unwrap();
    let mut target = ReplayState::new(100.0, 60.0, 800.0).unwrap();
    restore(&mut target, &buffer).unwrap();
    same_state(&source, &target);
    for tick in 2..30 {
        let now = f64::from(tick) * 0.7;
        if tick == 10 {
            source.restart(now).unwrap();
            target.restart(now).unwrap();
        }
        source.record_entries(0.13).unwrap();
        target.record_entries(0.13).unwrap();
        assert_eq!(
            source.apply_snapshot(160.0, now).unwrap().to_bits(),
            target.apply_snapshot(160.0, now).unwrap().to_bits()
        );
        assert_eq!(
            source.apply_entries(9.1, now).unwrap().to_bits(),
            target.apply_entries(9.1, now).unwrap().to_bits()
        );
        same_state(&source, &target);
    }
}
