#![cfg(feature = "replay-state")]

use cogore_content::{Part, TrafficClass};
use cogore_sim::replay_codec;
use cogore_sim::{
    cache::CacheState,
    replay_codec::{CodecError, Identity, StateBuffer, StateView},
    replay_fields::{self, State},
    replication::ReplicationState,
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
        run: [27; 32],
        board_state: 2,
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
        StateView::open(from.bytes(), &[27; 32], LIMIT)?.reader(),
    )
}
fn part(kind: &str, props: serde_json::Value) -> Part {
    serde_json::from_value(json!({"id":"node","type":kind,"props":props})).unwrap()
}
fn traffic() -> Vec<TrafficClass> {
    (0..4)
        .map(|index| {
            serde_json::from_value(json!({
                "id":format!("class-{index}"),"from":"client","rate":{"base":1000},
                "reqBytes":64,"respBytes":1000,"readRatio":0.9,
                "keys":{"count":1000 + 1000 * index,"zipf":1,"missingRatio":0.1}
            }))
            .unwrap()
        })
        .collect()
}
fn cache(policy: &str) -> CacheState {
    CacheState::new(
        &part(
            "cache.redis",
            json!({
                "sizeGb":0.01,"ttlS":2,"staleWhileRevalidateS":2,"writePolicy":policy,
                "coalescing":true,"eviction":"lfu","negativeCaching":true
            }),
        ),
        &traffic(),
    )
    .unwrap()
}
fn cache_step(state: &mut CacheState, tick: usize) {
    match tick {
        50 | 800 => state.hot_key(1, 0.8).unwrap(),
        73 | 810 => state.observe_origin_writes(1, 30.0).unwrap(),
        89 | 820 => state.invalidate_keys(1, 12.0).unwrap(),
        130 => state.set_origin(false, 0.53).unwrap(),
        170 => state.set_origin(true, 0.53).unwrap(),
        250 => state.clock_skew(-300.0).unwrap(),
        350 => state.clock_skew(200.0).unwrap(),
        500 => state.expire(2).unwrap(),
        750 => state.fail(),
        755 => state.recover(),
        _ => {}
    }
    let rate = 100.0 + (tick % 43) as f64 / 7.0;
    state
        .tick(
            tick as f64 * 0.01,
            0.01,
            &[rate, 17.0, 83.0, 2.0],
            &[rate / 13.0, 3.0, 0.1, 0.0],
        )
        .unwrap();
}
fn replica() -> ReplicationState {
    let mut state = ReplicationState::new(
        &part(
            "db.kv",
            json!({
                "replicas":3,"replication":"async","readQuorum":2,"writeQuorum":1,
                "writesPerVcpu":17,"vcpu":1,"fencing":false,"clockMode":"vector"
            }),
        ),
        &traffic(),
    )
    .unwrap();
    state.set_apply_delays(&[0.05, 0.1, 0.7]).unwrap();
    state
}
fn replica_step(state: &mut ReplicationState, tick: usize) {
    let now = tick as f64 * 0.01;
    match tick {
        10 => state.clock_skew(1, -300.0).unwrap(),
        90 => state.clock_skew(2, 700.0).unwrap(),
        180 | 790 => state.partition(1).unwrap(),
        390 | 850 => state.heal(),
        500 => state.fail_primary(now).unwrap(),
        620 => state.recover_replica(0).unwrap(),
        860 => state.fail_primary(now).unwrap(),
        870 => state.recover_replica(1).unwrap(),
        _ => {}
    }
    let write = 10.0 + (tick % 41) as f64 / 3.0;
    state
        .tick(
            now,
            0.01,
            &[100.0, 0.1, 33.0, 2.0],
            &[write, write / 3.0, 13.0, 0.0],
        )
        .unwrap();
}

#[test]
fn cache_restore_keeps_pending_fills_dirty_writes_faults_and_next_ticks_exact() {
    for policy in ["aside", "through", "back"] {
        let mut source = cache(policy);
        source.set_origin(true, 0.53).unwrap();
        for tick in 0..750 {
            cache_step(&mut source, tick);
        }
        // Save the failure before the next tick consumes its loss delta.
        source.fail();
        let mut target = cache(policy);
        let mut original = buffer();
        let mut comparison = buffer();
        save(&source, &mut original);
        restore(&mut target, &original).unwrap();
        save(&target, &mut comparison);
        assert_eq!(original.bytes(), comparison.bytes(), "{policy}");
        for tick in 750..1000 {
            cache_step(&mut source, tick);
            cache_step(&mut target, tick);
            save(&source, &mut original);
            save(&target, &mut comparison);
            assert_eq!(original.bytes(), comparison.bytes(), "{policy}/{tick}");
        }
    }
}

#[test]
fn replica_restore_keeps_clock_sentinels_indexed_delays_branches_and_failover_exact() {
    let mut source = replica();
    let mut target = replica();
    let mut original = buffer();
    let mut comparison = buffer();
    // Both branch clocks start at negative infinity. This valid sentinel must
    // survive the exact binary format without a JSON number conversion.
    save(&source, &mut original);
    restore(&mut target, &original).unwrap();
    save(&target, &mut comparison);
    assert_eq!(original.bytes(), comparison.bytes());
    for tick in 0..777 {
        replica_step(&mut source, tick);
    }
    save(&source, &mut original);
    restore(&mut target, &original).unwrap();
    save(&target, &mut comparison);
    assert_eq!(original.bytes(), comparison.bytes());
    for tick in 777..1100 {
        replica_step(&mut source, tick);
        replica_step(&mut target, tick);
        save(&source, &mut original);
        save(&target, &mut comparison);
        assert_eq!(original.bytes(), comparison.bytes(), "tick {tick}");
        assert_eq!(source.primary_index(), target.primary_index());
        assert_eq!(source.live_replicas(), target.live_replicas());
    }
}

fn corrupt_is_atomic(target: &mut impl State, payload: &[u8]) {
    let mut before = buffer();
    save(target, &mut before);
    let mut corrupt = buffer();
    corrupt.encode(identity(), |out| out.raw(payload)).unwrap();
    assert!(restore(target, &corrupt).is_err());
    let mut after = buffer();
    save(target, &mut after);
    assert_eq!(before.bytes(), after.bytes());
}

#[test]
fn cache_rejects_invalid_numbers_indices_lengths_and_truncation_before_mutation() {
    let mut target = cache("back");
    for tick in 0..777 {
        cache_step(&mut target, tick);
    }
    let mut valid = buffer();
    save(&target, &mut valid);
    let payload = &valid.bytes()[88..];
    for cut in [0, 1, 4, 128, payload.len() / 2, payload.len() - 1] {
        corrupt_is_atomic(&mut target, &payload[..cut]);
    }
    let mut edit = Edit::new(valid.bytes());
    let (classes, class_count) = edit.value::<u32>();
    let mut capacity = None;
    for _ in 0..classes {
        let span = edit.value::<f64>().1;
        capacity.get_or_insert(span);
        // Cache cohorts are a compiled array of 128 records, with no length field.
        for _ in 0..128 {
            edit.floats(4);
            edit.optional_float();
        }
        edit.value::<f64>(); // hot_share
        edit.value::<bool>(); // hot_cached
        edit.value::<bool>(); // hot_fresh
        edit.optional_float();
        edit.floats(2); // hot_inserted, hot_expires
        edit.optional_float();
        for _ in 0..2 {
            let batches = edit.value::<u32>().0;
            edit.floats(batches as usize * 3 + 1);
        }
        edit.value::<f64>(); // lost
    }
    let effects = edit.value::<u32>().0;
    edit.floats(effects as usize * 11);
    edit.float_vec(); // allocation
    let order = edit.value::<u32>().0;
    let first_order = edit.value::<u32>().1;
    for _ in 1..order {
        edit.value::<u32>();
    }
    let available = edit.value::<bool>().1;
    edit.value::<bool>();
    edit.floats(2); // fill_seconds, clock_offset
    let last_end = edit.value::<f64>().1;
    assert_eq!(edit.reader.remaining(), 0);
    for changed in [
        edit.replace(class_count, u32::MAX),
        edit.replace(capacity.unwrap(), f64::NAN),
        edit.replace(last_end, -1.0f64),
        edit.replace(available, 2u8),
        edit.replace(first_order, 4u32),
    ] {
        corrupt_is_atomic(&mut target, &changed);
    }
}

#[test]
fn replica_rejects_invalid_primary_fixed_lengths_and_late_numbers_atomically() {
    let mut target = replica();
    for tick in 0..777 {
        replica_step(&mut target, tick);
    }
    let mut valid = buffer();
    save(&target, &mut valid);
    let payload = &valid.bytes()[88..];
    for cut in [0, 1, 4, 128, payload.len() / 2, payload.len() - 1] {
        corrupt_is_atomic(&mut target, &payload[..cut]);
    }
    let mut edit = Edit::new(valid.bytes());
    let (classes, class_count) = edit.value::<u32>();
    let mut first_history = None;
    for _ in 0..classes {
        let (batches, span) = edit.value::<u32>();
        first_history.get_or_insert(span);
        edit.floats(batches as usize * 3 + 2); // log records, base and end
        edit.float_vec(); // applied
        edit.floats(7);
    }
    let effects = edit.value::<u32>().0;
    for _ in 0..effects {
        edit.floats(3);
        edit.value::<bool>();
        edit.floats(4);
        edit.value::<u32>();
        edit.floats(6);
    }
    edit.float_vec(); // versions
    edit.float_vec(); // due_work
    let live = edit.value::<u32>().0;
    for _ in 0..live {
        edit.value::<bool>();
    }
    edit.float_vec(); // offsets
    assert!(edit.value::<bool>().0);
    let primary = edit.value::<u32>().1;
    let sides = edit.value::<u32>().0;
    for _ in 0..sides {
        edit.value::<bool>();
    }
    let last_end = edit.value::<f64>().1;
    assert_eq!(edit.reader.remaining(), 0);
    for changed in [
        edit.replace(class_count, u32::MAX),
        edit.replace(first_history.unwrap(), u32::MAX),
        edit.replace(last_end, f64::INFINITY),
        edit.replace(primary, 3u32),
    ] {
        corrupt_is_atomic(&mut target, &changed);
    }
}

#[test]
fn cache_and_replica_encode_restore_and_first_future_tick_allocate_nothing() {
    let mut a = cache("back");
    let mut b = replica();
    a.set_origin(true, 0.53).unwrap();
    for tick in 0..777 {
        cache_step(&mut a, tick);
        replica_step(&mut b, tick);
    }
    let mut a_target = cache("back");
    let mut b_target = replica();
    let mut a_bytes = buffer();
    let mut b_bytes = buffer();
    ALLOCATIONS.with(|value| value.set(0));
    COUNTING.with(|value| value.set(true));
    save(&a, &mut a_bytes);
    save(&b, &mut b_bytes);
    restore(&mut a_target, &a_bytes).unwrap();
    restore(&mut b_target, &b_bytes).unwrap();
    cache_step(&mut a_target, 777);
    replica_step(&mut b_target, 777);
    COUNTING.with(|value| value.set(false));
    assert_eq!(ALLOCATIONS.with(Cell::get), 0);
}

#[test]
fn valid_signed_zero_and_empty_states_round_trip_without_normalization() {
    let mut cache_source = cache("aside");
    let mut replica_source = replica();
    cache_source.clock_skew(-0.0).unwrap();
    replica_source.clock_skew(1, -0.0).unwrap();
    let mut cache_target = cache("aside");
    let mut replica_target = replica();
    let mut source_bytes = buffer();
    let mut target_bytes = buffer();
    save(&cache_source, &mut source_bytes);
    restore(&mut cache_target, &source_bytes).unwrap();
    save(&cache_target, &mut target_bytes);
    assert_eq!(source_bytes.bytes(), target_bytes.bytes());
    // The encoded state must differ from a fresh positive-zero clock.
    let mut positive = buffer();
    save(&cache("aside"), &mut positive);
    assert_ne!(source_bytes.bytes(), positive.bytes());
    save(&replica_source, &mut source_bytes);
    restore(&mut replica_target, &source_bytes).unwrap();
    save(&replica_target, &mut target_bytes);
    assert_eq!(source_bytes.bytes(), target_bytes.bytes());
    save(&replica(), &mut positive);
    assert_ne!(source_bytes.bytes(), positive.bytes());
}
