use super::super::{RangePool, Workload};
use super::*;
use crate::replay_codec::{Identity, StateBuffer, StateView};
#[path = "../../tests/support/replay_edit.rs"]
mod replay_edit;
use replay_edit::Edit;

const LIMIT: usize = 1 << 20;
fn identity() -> Identity {
    Identity {
        run: [73; 32],
        board_state: 9,
        tick: 150,
    }
}
fn buffer() -> StateBuffer {
    StateBuffer::new(LIMIT).unwrap()
}
fn save(state: &impl State, bytes: &mut StateBuffer) {
    bytes.encode(identity(), |out| state.save(out)).unwrap();
}
fn restore(state: &mut impl State, bytes: &StateBuffer) -> Result<()> {
    replay_fields::restore(
        state,
        StateView::open(bytes.bytes(), &[73; 32], LIMIT)?.reader(),
    )
}
fn same(a: &impl State, b: &impl State) {
    let (mut x, mut y) = (buffer(), buffer());
    save(a, &mut x);
    save(b, &mut y);
    assert_eq!(x.bytes(), y.bytes());
}
fn policy() -> Policy {
    Policy {
        capacity: 1e6,
        durable: true,
        delayed: true,
        max_deliveries: 4,
        visibility_s: 0.2,
        heartbeats: false,
        backoff_s: 0.3,
        max_backoff_s: 10.0,
        jitter: 0.8,
        dead_letters: true,
        idempotency: false,
    }
}
fn graph(pool: &RangePool) -> [Queue; 2] {
    std::array::from_fn(|index| {
        Queue::new_shared(
            policy(),
            Workload {
                duration_s: 0.5,
                delay_s: 0.1,
                poison_ratio: 0.2,
            },
            72,
            &format!("queue-{index}"),
            pool.clone(),
        )
        .unwrap()
    })
}
fn flight(index: usize) -> Flight {
    Flight {
        batch: Batch {
            lo: index as f64,
            hi: index as f64 + 1.0,
            born: 0.0,
            due: 0.1,
            ready: 0.2,
            attempt: 2,
            poison: index.is_multiple_of(3),
        },
        finish: 3.0 + index as f64 / 100.0,
        visible_until: 2.0,
        redelivered: index.is_multiple_of(2),
        success: 0.75,
        ack_loss: 0.25,
    }
}
fn fill(q: &mut Queue, count: usize) {
    for index in 0..count {
        q.flights.push_exact(flight(index)).unwrap();
    }
    q.next_id = count as f64;
    q.admitted = count as f64;
    q.initial_cutoff = count as f64;
}
fn large(ranges: &mut Ranges, count: usize) {
    let storage = ranges.pool.take().unwrap();
    ranges.small = Some(std::mem::replace(&mut ranges.items, storage));
    for index in 0..count {
        ranges
            .items
            .push((index as f64 * 2.0, index as f64 * 2.0 + 1.0));
    }
}

#[test]
fn complete_graph_restore_redistributes_full_flight_and_range_pools_before_apply() {
    let source_pool = RangePool::with_capacities(2, 8);
    let mut source = graph(&source_pool);
    fill(&mut source[0], 8);
    source[0].policy.heartbeats = true;
    // Keep a large borrow with fewer than 64 items: its ownership flag is state.
    large(&mut source[0].terminal, 2);
    large(&mut source[0].applied, 2);
    source[0].terminal.floor = -0.0;
    source[0].max_merge_delay_s = f64::from_bits(1.0_f64.to_bits() + 1);
    let target_pool = RangePool::with_capacities(2, 8);
    let mut target = graph(&target_pool);
    fill(&mut target[1], 8);
    large(&mut target[1].terminal, 2);
    large(&mut target[1].applied, 2);
    let mut bytes = buffer();
    save(&source, &mut bytes);
    restore(&mut target, &bytes).unwrap();
    same(&source, &target);
    assert_eq!(target_pool.flight_usage().used, 8);
    assert_eq!(target_pool.ranges.lock().unwrap().ranges.len(), 0);
    assert!(target[0].terminal.small.is_some());
    assert!(target[1].terminal.small.is_none());
    assert_eq!(target[0].terminal.floor.to_bits(), (-0.0_f64).to_bits());
    let mut roundtrip = buffer();
    save(&target, &mut roundtrip);
    assert_eq!(bytes.bytes(), roundtrip.bytes());
    for tick in 0..30 {
        for index in 0..2 {
            let now = f64::from(tick) * 0.5;
            let a = source[index]
                .tick(now, 0.5, 10.0, 8.0, 0.0, 0.7, 0.2, true)
                .unwrap();
            let b = target[index]
                .tick(now, 0.5, 10.0, 8.0, 0.0, 0.7, 0.2, true)
                .unwrap();
            same(&a, &b);
        }
        same(&source, &target);
    }
}

#[test]
fn global_flight_or_range_overflow_rejects_before_any_queue_changes() {
    for range_overflow in [false, true] {
        let source_pool = RangePool::with_capacities(4, 10);
        let mut source = graph(&source_pool);
        fill(&mut source[0], 5);
        fill(&mut source[1], 5);
        if range_overflow {
            for queue in &mut source {
                large(&mut queue.terminal, 1);
                large(&mut queue.applied, 1);
            }
        }
        let target_pool = RangePool::with_capacities(2, if range_overflow { 10 } else { 8 });
        let mut target = graph(&target_pool);
        fill(&mut target[1], 3);
        let oracle_pool = target_pool.empty_copy();
        let mut oracle = [
            target[0].clone_into(&oracle_pool).unwrap(),
            target[1].clone_into(&oracle_pool).unwrap(),
        ];
        let mut bytes = buffer();
        save(&source, &mut bytes);
        assert_eq!(restore(&mut target, &bytes), Err(CodecError::Capacity));
        same(&target, &oracle);
        assert_eq!(target_pool.flight_usage().used, 3);
        for tick in 0..20 {
            for index in 0..2 {
                let now = f64::from(tick);
                let a = target[index]
                    .tick(now, 1.0, 2.0, 3.0, 0.0, 0.5, 0.2, true)
                    .unwrap();
                let b = oracle[index]
                    .tick(now, 1.0, 2.0, 3.0, 0.0, 0.5, 0.2, true)
                    .unwrap();
                same(&a, &b);
            }
            same(&target, &oracle);
        }
    }
}

#[test]
fn queue_restore_keeps_random_retry_order_policy_changes_and_exhausted_work() {
    let source_pool = RangePool::with_capacities(4, 512);
    let mut source = graph(&source_pool);
    for tick in 0..30 {
        let now = f64::from(tick) / 10.0;
        for queue in &mut source {
            queue.admit(now, 2.75).unwrap();
            queue
                .tick(now, 0.1, 20.0, 8.0, 0.1, 0.6, 0.5, true)
                .unwrap();
        }
    }
    source[0].mark_initial();
    source[1].set_worker_limit(1.25);
    let mut changed = policy();
    changed.max_deliveries = 1;
    changed.idempotency = true;
    source[0].set_policy(changed);
    // An exhausted cohort can wait for a still-active copy of the same job.
    source[0]
        .exhausted
        .push(source[0].flights.iter().next().unwrap().batch);
    let target_pool = RangePool::with_capacities(4, 512);
    let mut target = graph(&target_pool);
    let mut bytes = buffer();
    save(&source, &mut bytes);
    restore(&mut target, &bytes).unwrap();
    same(&source, &target);
    for tick in 30..200 {
        let now = f64::from(tick) / 10.0;
        for index in 0..2 {
            let available = !(50..60).contains(&tick);
            let a = source[index]
                .tick(now, 0.1, 20.0, 8.0, 0.1, 0.8, 0.1, available)
                .unwrap();
            let b = target[index]
                .tick(now, 0.1, 20.0, 8.0, 0.1, 0.8, 0.1, available)
                .unwrap();
            same(&a, &b);
        }
        same(&source, &target);
    }
}

#[test]
fn malformed_queue_late_fields_lengths_ranges_and_rng_leave_all_state_unchanged() {
    let pool = RangePool::with_capacities(2, 8);
    let mut target = graph(&pool);
    fill(&mut target[0], 3);
    let mut original = buffer();
    save(&target, &mut original);
    let payload = &original.bytes()[88..];
    let mut edit = Edit::new(original.bytes());
    edit.value::<Policy>();
    let ready = edit.value::<u32>().1;
    let mut policy = Edit::new(original.bytes());
    policy.value::<f64>(); // capacity
    policy.value::<bool>(); // durable
    policy.value::<bool>(); // delayed
    policy.value::<u32>(); // max_deliveries
    let visibility = policy.value::<f64>().1;
    let mut trailing = payload.to_vec();
    trailing.push(0);
    for (mode, broken) in [
        edit.replace_tail(target[1].max_merge_delay_s, f64::NAN),
        edit.replace(ready, u32::MAX),
        policy.replace(visibility, 0.0f64),
        payload[..payload.len() - 1].to_vec(),
        trailing,
    ]
    .into_iter()
    .enumerate()
    {
        let mut bytes = buffer();
        bytes.encode(identity(), |out| out.raw(&broken)).unwrap();
        assert!(restore(&mut target, &bytes).is_err(), "mode {mode}");
        let mut after = buffer();
        save(&target, &mut after);
        assert_eq!(original.bytes(), after.bytes());
        assert_eq!(pool.flight_usage().used, 3);
    }
}

#[test]
fn different_pool_roots_are_rejected_before_prepare() {
    let p = RangePool::with_capacities(2, 8);
    let mut source = graph(&p);
    fill(&mut source[0], 1);
    let mut bytes = buffer();
    save(&source, &mut bytes);
    let a = RangePool::with_capacities(2, 8);
    let b = RangePool::with_capacities(2, 8);
    let mut target = [
        graph(&a).into_iter().next().unwrap(),
        graph(&b).into_iter().next().unwrap(),
    ];
    fill(&mut target[1], 1);
    assert_eq!(restore(&mut target, &bytes), Err(CodecError::InvalidValue));
    assert_eq!(b.flight_usage().used, 1);
}

#[test]
fn partial_root_rejects_an_omitted_live_flight_or_borrow_before_prepare() {
    for omitted_range in [false, true] {
        let source_pool = RangePool::with_capacities(2, 8);
        let source = graph(&source_pool);
        let mut bytes = buffer();
        save(&source[0], &mut bytes);
        let target_pool = RangePool::with_capacities(2, 8);
        let mut target = graph(&target_pool);
        fill(&mut target[0], 1);
        if omitted_range {
            large(&mut target[1].terminal, 1);
            target[1].next_id = 1.0;
        } else {
            fill(&mut target[1], 1);
        }
        let mut before = buffer();
        save(&target, &mut before);
        assert_eq!(
            restore(&mut target[0], &bytes),
            Err(CodecError::InvalidValue)
        );
        let mut after = buffer();
        save(&target, &mut after);
        assert_eq!(before.bytes(), after.bytes());
    }
}

#[test]
fn full_bounded_records_and_invalid_ranges_or_rng_keep_exact_bytes() {
    let source_pool = RangePool::with_capacities(2, 8);
    let mut source = graph(&source_pool);
    source[0].next_id = 10000.0;
    source[0].admitted = 10000.0;
    for i in 0..BATCHES {
        source[0].ready.push(flight(i).batch);
        source[0].exhausted.push(flight(i + BATCHES).batch);
    }
    large(&mut source[0].terminal, RANGES);
    large(&mut source[0].applied, RANGES);
    let mut bytes = buffer();
    save(&source, &mut bytes);
    let target_pool = RangePool::with_capacities(2, 8);
    let mut target = graph(&target_pool);
    restore(&mut target, &bytes).unwrap();
    same(&source, &target);
    // A changed last range must not alter either queue on refusal.
    source[0].applied.items[RANGES - 1].0 = 0.0;
    let mut bad = buffer();
    save(&source, &mut bad);
    assert_eq!(restore(&mut target, &bad), Err(CodecError::InvalidValue));
    let mut after = buffer();
    save(&target, &mut after);
    assert_eq!(bytes.bytes(), after.bytes());
    // Locate the RNG through the current typed policy and empty collections.
    let empty = graph(&source_pool);
    let mut empty_bytes = buffer();
    save(&empty, &mut empty_bytes);
    let mut edit = Edit::new(empty_bytes.bytes());
    edit.value::<Policy>();
    for _ in 0..3 {
        assert_eq!(edit.value::<u32>().0, 0);
    }
    for _ in 0..2 {
        edit.value::<f64>();
        edit.value::<bool>();
        assert_eq!(edit.value::<u32>().0, 0);
    }
    let rng_start = edit.value::<u64>().1.start;
    edit.value::<u64>();
    edit.value::<u64>();
    let rng_end = edit.value::<u64>().1.end;
    assert_eq!(rng_end - rng_start, 32);
    let mut payload = empty_bytes.bytes()[88..].to_vec();
    payload[rng_start..rng_end].fill(0);
    bad.encode(identity(), |out| out.raw(&payload)).unwrap();
    assert_eq!(restore(&mut target, &bad), Err(CodecError::InvalidValue));
    save(&target, &mut after);
    assert_eq!(bytes.bytes(), after.bytes());
}
