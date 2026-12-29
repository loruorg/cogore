#![cfg(feature = "replay-state")]
use cogore_content::{Part, TrafficClass};
use cogore_sim::replay_codec;
use cogore_sim::{
    derived::{ChangeQueue, DerivedState},
    log_state::LogState,
    replay_codec::{CodecError, Identity, StateBuffer, StateView},
    replay_fields::{self, State},
    retention::RetentionState,
};
use serde_json::json;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
#[path = "support/replay_edit.rs"]
mod replay_edit;
use replay_edit::Edit;
struct Measured;
thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|value| value.set(value.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;
const LIMIT: usize = 1 << 20;
fn identity() -> Identity {
    Identity {
        run: [37; 32],
        board_state: 1,
        tick: 777,
    }
}
fn buffer() -> StateBuffer {
    StateBuffer::new(LIMIT).unwrap()
}
fn save(state: &impl State, out: &mut StateBuffer) {
    out.encode(identity(), |out| state.save(out)).unwrap();
}
fn restore(state: &mut impl State, from: &StateBuffer) -> Result<(), CodecError> {
    replay_fields::restore(
        state,
        StateView::open(from.bytes(), &[37; 32], LIMIT)?.reader(),
    )
}
fn same(a: &impl State, b: &impl State) {
    let mut a_bytes = buffer();
    let mut b_bytes = buffer();
    save(a, &mut a_bytes);
    save(b, &mut b_bytes);
    assert_eq!(a_bytes.bytes(), b_bytes.bytes());
}
fn part(kind: &str, props: serde_json::Value) -> Part {
    serde_json::from_value(json!({"id":"node","type":kind,"props":props})).unwrap()
}
fn traffic() -> Vec<TrafficClass> {
    (0..4)
        .map(|index| {
            serde_json::from_value(json!({
                "id":format!("class-{index}"),"from":"client","rate":{"base":100},
                "reqBytes":16,"respBytes":16,"readRatio":0,
                "keys":{"count":4,"zipf":0},
                "retention": if index == 3 { serde_json::Value::Null } else {
                    json!({"totalSeconds":150,"rawSeconds":20,"aggregateSeconds":10})
                }
            }))
            .unwrap()
        })
        .collect()
}
fn log() -> LogState {
    LogState::new(
        &part(
            "log.kafka",
            json!({
                "consumerGroups":2,"initialEntries":100,"partitions":8,"retentionHours":150.0/3600.0
            }),
        ),
        &traffic(),
        7,
    )
    .unwrap()
}
fn log_step(state: &mut LogState, tick: usize) {
    let now = tick as f64;
    for class in 0..4 {
        state
            .append(class, now, 1.0 + ((tick + class) % 37) as f64 / 7.0)
            .unwrap();
    }
    if tick == 780 {
        state.request_replay(1, 2, 0.0).unwrap();
    }
    state
        .tick(
            now,
            1.0,
            &[1.0, 0.5, 3.0, 7.0, 0.0, 0.1, 2.0, 4.0],
            4.0,
            !(800..810).contains(&tick),
        )
        .unwrap();
}
fn retention() -> RetentionState {
    RetentionState::new(
        &part(
            "db.timeseries",
            json!({
                "downsampleAfterS":20,"downsampleIntervalS":10
            }),
        ),
        &traffic(),
    )
    .unwrap()
}
fn retention_tick(state: &mut RetentionState, tick: usize) -> f64 {
    let rate = if tick.is_multiple_of(2) { 100.0 } else { 1.0 };
    state
        .tick(tick as f64, 1.0, &[rate, rate / 3.0, rate / 7.0, 5.0])
        .unwrap()
}
fn retention_step(state: &mut RetentionState, tick: usize) -> f64 {
    state
        .set_conversion_budget(if tick.is_multiple_of(3) { 0.0 } else { 0.002 }, 1200.0)
        .unwrap();
    retention_tick(state, tick)
}

#[test]
fn log_restore_keeps_independent_groups_pending_append_expiry_and_replay_exact() {
    let mut source = log();
    for tick in 0..777 {
        log_step(&mut source, tick);
    }
    source.append(0, 777.0, 0.123).unwrap();
    source.request_replay(0, 0, 0.0).unwrap();
    assert!(source.max_time_error_s() > 0.0);
    let mut stored = buffer();
    save(&source, &mut stored);
    let mut target = log();
    restore(&mut target, &stored).unwrap();
    same(&source, &target);
    for tick in 777..1100 {
        log_step(&mut source, tick);
        log_step(&mut target, tick);
        same(&source, &target);
        for group in 0..2 {
            for class in 0..4 {
                assert_eq!(
                    source.group_completed(group, class).unwrap().to_bits(),
                    target.group_completed(group, class).unwrap().to_bits()
                );
            }
        }
        assert_eq!(
            source.retention_error_bytes().to_bits(),
            target.retention_error_bytes().to_bits()
        );
    }
}

#[test]
fn retention_restore_keeps_conversion_debt_remaining_budget_and_error_mass_exact() {
    let mut source = retention();
    for tick in 0..777 {
        retention_step(&mut source, tick);
    }
    assert!(
        source
            .effects()
            .iter()
            .any(|effect| effect.pending_points > 0.0)
    );
    source.set_conversion_budget(0.0037, 2345.0).unwrap();
    let mut stored = buffer();
    save(&source, &mut stored);
    let mut target = retention();
    restore(&mut target, &stored).unwrap();
    same(&source, &target);
    // Use the saved budget directly; setting a fresh one would hide its loss.
    assert_eq!(
        retention_tick(&mut source, 777).to_bits(),
        retention_tick(&mut target, 777).to_bits()
    );
    let mut observed_error = false;
    for tick in 778..1100 {
        assert_eq!(
            retention_step(&mut source, tick).to_bits(),
            retention_step(&mut target, tick).to_bits()
        );
        same(&source, &target);
        observed_error |= source
            .effects()
            .iter()
            .any(|effect| effect.boundary_error_bytes > 0.0);
    }
    assert!(observed_error);
}

fn derived_pair() -> (DerivedState, ChangeQueue) {
    let mut state = DerivedState::new(10000.0, 3).unwrap();
    let mut queue = ChangeQueue::new();
    for index in 0..300 {
        let now = index as f64;
        let batch = if index % 3 == 0 {
            state.commit_delete(now, 0.0001).unwrap()
        } else {
            state
                .commit_writes(now, 1.0 + (index % 13) as f64 / 7.0)
                .unwrap()
        };
        if index == 100 {
            assert!(!state.apply(1, &batch, batch.to_sequence).unwrap());
        }
        queue.push(batch, 1000.0 + index as f64 / 10.0).unwrap();
    }
    assert_eq!(queue.len(), 64);
    (state, queue)
}

#[test]
fn derived_restore_keeps_mixed_changes_partial_deletes_gap_age_and_repair_exact() {
    let (mut source, mut queue) = derived_pair();
    let mut state_bytes = buffer();
    let mut queue_bytes = buffer();
    save(&source, &mut state_bytes);
    save(&queue, &mut queue_bytes);
    let mut target = DerivedState::new(10000.0, 3).unwrap();
    let mut target_queue = ChangeQueue::new();
    restore(&mut target, &state_bytes).unwrap();
    restore(&mut target_queue, &queue_bytes).unwrap();
    same(&source, &target);
    same(&queue, &target_queue);
    let mut saw_mixed_error = false;
    for index in 0..2000 {
        let now = 1100.0 + index as f64;
        let a = queue.take(now, 0.37);
        let b = target_queue.take(now, 0.37);
        match (a, b) {
            (Some(a), Some(b)) => {
                same(&a, &b);
                assert_eq!(
                    source.apply(0, &a, a.to_sequence).unwrap(),
                    target.apply(0, &b, b.to_sequence).unwrap()
                );
                // A duplicate partial delete cannot apply a second effect.
                assert_eq!(
                    source.apply(0, &a, a.to_sequence).unwrap(),
                    target.apply(0, &b, b.to_sequence).unwrap()
                );
                saw_mixed_error |= a.writes > 0.0 && a.deletes > 0.0 && a.time_error_bound_s > 0.0;
            }
            (None, None) => {}
            _ => panic!("restore changed pending change work"),
        }
        if index == 100 {
            source.repair(2).unwrap();
            target.repair(2).unwrap();
        }
        same(&source, &target);
        same(&queue, &target_queue);
        for sink in 0..3 {
            let a = source.effects(sink, now, queue.oldest_time()).unwrap();
            let b = target
                .effects(sink, now, target_queue.oldest_time())
                .unwrap();
            assert_eq!(
                a.wrong_read_fraction.to_bits(),
                b.wrong_read_fraction.to_bits()
            );
            assert_eq!(a.freshness_s.to_bits(), b.freshness_s.to_bits());
        }
    }
    assert!(saw_mixed_error);
    assert!(source.caught_up(0));
    assert!(!source.caught_up(1));
    assert!(source.caught_up(2));
}

fn rejected(target: &mut impl State, payload: &[u8]) {
    let mut before = buffer();
    save(target, &mut before);
    let mut corrupt = buffer();
    corrupt.encode(identity(), |out| out.raw(payload)).unwrap();
    assert!(restore(target, &corrupt).is_err());
    let mut after = buffer();
    save(target, &mut after);
    assert_eq!(before.bytes(), after.bytes());
}
fn structural_failures(target: &mut impl State) {
    let mut bytes = buffer();
    save(target, &mut bytes);
    let payload = &bytes.bytes()[88..];
    for length in [0, 1, payload.len() / 2, payload.len() - 1] {
        rejected(target, &payload[..length]);
    }
    let mut trailing = payload.to_vec();
    trailing.push(0);
    rejected(target, &trailing);
}

#[test]
fn invalid_history_lengths_and_fixed_class_presence_leave_live_state_unchanged() {
    let mut log = log();
    let mut retention = retention();
    for tick in 0..100 {
        log_step(&mut log, tick);
        retention_step(&mut retention, tick);
    }
    structural_failures(&mut log);
    structural_failures(&mut retention);
    let mut bytes = buffer();
    save(&log, &mut bytes);
    let mut edit = Edit::new(bytes.bytes());
    edit.value::<u32>(); // histories
    let history = edit.value::<u32>().1;
    rejected(&mut log, &edit.replace(history, 65u32));
    save(&retention, &mut bytes);
    let mut edit = Edit::new(bytes.bytes());
    let classes = edit.value::<u32>().0;
    let mut first_presence = None;
    let mut first_history = None;
    for _ in 0..classes {
        let (present, span) = edit.value::<bool>();
        if !present {
            continue;
        }
        first_presence.get_or_insert(span);
        let (count, history) = edit.value::<u32>();
        first_history.get_or_insert(history);
        for _ in 0..count {
            edit.floats(6);
            edit.value::<bool>();
        }
        edit.floats(2);
    }
    let effects = edit.value::<u32>().0;
    edit.floats(effects as usize * 9 + 2);
    let disk = edit.value::<f64>().1;
    assert_eq!(edit.reader.remaining(), 0);
    rejected(
        &mut retention,
        &edit.replace(first_presence.unwrap(), false),
    );
    rejected(&mut retention, &edit.replace(first_history.unwrap(), 65u32));
    rejected(&mut retention, &edit.replace(disk, f64::NAN));
}

#[test]
fn invalid_change_counts_sink_progress_and_late_pending_total_are_atomic() {
    let (mut source, mut queue) = derived_pair();
    structural_failures(&mut source);
    structural_failures(&mut queue);
    let mut bytes = buffer();
    save(&source, &mut bytes);
    let mut edit = Edit::new(bytes.bytes());
    let sequence = edit.value::<f64>().1;
    edit.floats(3);
    let sinks = edit.value::<u32>().1;
    let first_sink = edit.value::<f64>().1;
    rejected(&mut source, &edit.replace(sequence, f64::INFINITY));
    rejected(&mut source, &edit.replace(sinks, 4u32));
    rejected(&mut source, &edit.replace(first_sink, 900000.0f64));
    save(&queue, &mut bytes);
    let mut edit = Edit::new(bytes.bytes());
    let (count, batches) = edit.value::<u32>();
    edit.floats(count as usize * 10);
    let pending = edit.value::<f64>().1;
    assert_eq!(edit.reader.remaining(), 0);
    rejected(&mut queue, &edit.replace(batches, 65u32));
    rejected(&mut queue, &edit.replace(pending, -1.0f64));
}

#[test]
fn all_three_data_states_restore_and_continue_without_allocation() {
    let mut log = log();
    let mut retention = retention();
    for tick in 0..777 {
        log_step(&mut log, tick);
        retention_step(&mut retention, tick);
    }
    let (derived, queue) = derived_pair();
    let mut targets = (
        self::log(),
        self::retention(),
        DerivedState::new(10000.0, 3).unwrap(),
        ChangeQueue::new(),
    );
    let mut buffers = [buffer(), buffer(), buffer(), buffer()];
    ALLOCATIONS.with(|value| value.set(0));
    COUNTING.with(|value| value.set(true));
    save(&log, &mut buffers[0]);
    save(&retention, &mut buffers[1]);
    save(&derived, &mut buffers[2]);
    save(&queue, &mut buffers[3]);
    restore(&mut targets.0, &buffers[0]).unwrap();
    restore(&mut targets.1, &buffers[1]).unwrap();
    restore(&mut targets.2, &buffers[2]).unwrap();
    restore(&mut targets.3, &buffers[3]).unwrap();
    log_step(&mut targets.0, 777);
    retention_step(&mut targets.1, 777);
    let batch = targets.3.take(1100.0, 0.37).unwrap();
    targets.2.apply(0, &batch, batch.to_sequence).unwrap();
    COUNTING.with(|value| value.set(false));
    assert_eq!(ALLOCATIONS.with(Cell::get), 0);
}
