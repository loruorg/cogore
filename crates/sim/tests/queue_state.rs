use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
struct CountAllocations;
thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
    static STEP: Cell<usize> = const { Cell::new(0) };
    static FIRST: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}
fn allocated(size: usize) {
    let _ = COUNT.try_with(|count| {
        if let Some(value) = count.get() {
            if value == 0 {
                FIRST.set((STEP.get(), size));
            }
            count.set(Some(value + 1));
        }
    });
}
unsafe impl GlobalAlloc for CountAllocations {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            allocated(layout.size());
        }
        pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe {
            System.dealloc(pointer, layout);
        }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(pointer, layout, size) };
        if !result.is_null() {
            allocated(size);
        }
        result
    }
}
#[global_allocator]
static ALLOCATOR: CountAllocations = CountAllocations;

use cogore_sim::SimError;
#[allow(dead_code)]
#[path = "../src/queue_scan.rs"]
mod queue_scan;
#[cfg(feature = "replay-state")]
use cogore_sim::{replay_codec, replay_fields};
#[allow(dead_code)]
#[path = "../src/queue_merge.rs"]
mod queue_merge;
#[path = "../src/queue_ranges.rs"]
mod queue_ranges;
#[allow(dead_code)]
#[path = "../src/queue_state.rs"]
mod queue_state;
#[allow(dead_code)]
#[path = "../src/rng.rs"]
mod rng;
use queue_state::{Policy, Queue, RangePool, Workload};
fn new_queue(policy: Policy, workload: Workload, seed: u64, id: &str) -> Result<Queue, SimError> {
    Queue::new_shared(policy, workload, seed, id, RangePool::new(1))
}
fn policy() -> Policy {
    Policy {
        capacity: 10_000_000.0,
        durable: true,
        delayed: true,
        max_deliveries: 5,
        visibility_s: 30.0,
        heartbeats: false,
        backoff_s: 0.1,
        max_backoff_s: 30.0,
        jitter: 0.0,
        dead_letters: true,
        idempotency: false,
    }
}
fn queue(policy: Policy, duration_s: f64) -> Queue {
    new_queue(
        policy,
        Workload {
            duration_s,
            ..Workload::default()
        },
        7,
        "jobs",
    )
    .unwrap()
}
fn run(q: &mut Queue, seconds: usize, capacity: f64, prefetch: f64) {
    for time in 0..seconds {
        q.tick(time as f64, 1.0, capacity, prefetch, 0.0, 1.0, 0.0, true)
            .unwrap();
    }
}
#[test]
fn initial_backlog_needs_physical_capacity_and_prefetch() {
    let mut one = queue(policy(), 0.02);
    let mut many = one.clone();
    one.admit(0.0, 2_000_000.0).unwrap();
    many.admit(0.0, 2_000_000.0).unwrap();
    run(&mut one, 600, 5_000.0, 1.0);
    run(&mut many, 600, 5_000.0, 100.0);
    assert_eq!(one.completed, 30_000.0);
    assert_eq!(many.completed, 2_000_000.0);
    assert!(many.completion_time(600.0) <= 400.000001);
    let mut cpu_limited = queue(policy(), 0.02);
    cpu_limited.admit(0.0, 2_000_000.0).unwrap();
    run(&mut cpu_limited, 600, 1_000.0, 1_000.0);
    assert_eq!(cpu_limited.completed, 600_000.0);
}
#[test]
fn poison_is_retained_only_after_the_delivery_limit() {
    let p = Policy {
        max_deliveries: 3,
        ..policy()
    };
    let mut q = new_queue(
        p,
        Workload {
            duration_s: 1.0,
            poison_ratio: 0.01,
            ..Workload::default()
        },
        7,
        "jobs",
    )
    .unwrap();
    q.admit(0.0, 100.0).unwrap();
    run(&mut q, 110, 1_000.0, 1.0);
    assert!(q.complete());
    assert_eq!(q.completed, 99.0);
    assert_eq!(q.dead_letters, 1.0);
    assert_eq!(q.lost, 0.0);
    assert_eq!(q.attempts, 102.0);
}
#[test]
fn visibility_redelivery_consumes_work_and_idempotency_blocks_only_effects() {
    let p = Policy {
        visibility_s: 5.0,
        ..policy()
    };
    let mut raw = queue(p, 10.0);
    let mut safe = queue(
        Policy {
            idempotency: true,
            ..p
        },
        10.0,
    );
    raw.admit(0.0, 100.0).unwrap();
    safe.admit(0.0, 100.0).unwrap();
    run(&mut raw, 30, 1_000.0, 200.0);
    run(&mut safe, 30, 1_000.0, 200.0);
    assert_eq!(raw.completed, 100.0);
    assert!(raw.duplicates >= 100.0);
    assert_eq!(safe.duplicates, 0.0);
    assert_eq!(raw.attempts, safe.attempts);
    assert!(safe.attempts > safe.completed);
    assert!(safe.complete());
}
#[test]
fn heartbeats_and_long_visibility_prevent_redelivery() {
    for p in [
        Policy {
            visibility_s: 5.0,
            heartbeats: true,
            ..policy()
        },
        policy(),
    ] {
        let mut q = queue(p, 30.0);
        q.admit(0.0, 200.0).unwrap();
        run(&mut q, 60, 1_000.0, 200.0);
        assert_eq!(q.completed, 200.0);
        assert_eq!(q.attempts, 200.0);
        assert_eq!(q.duplicates, 0.0);
        assert!(q.complete());
    }
}
#[test]
fn delayed_jobs_do_not_start_before_the_due_time() {
    let w = Workload {
        duration_s: 0.001,
        delay_s: 60.0,
        poison_ratio: 0.0,
    };
    let mut delayed = new_queue(policy(), w, 7, "jobs").unwrap();
    let mut early = new_queue(
        Policy {
            delayed: false,
            ..policy()
        },
        w,
        7,
        "jobs",
    )
    .unwrap();
    delayed.admit(0.0, 10_000_000.0).unwrap();
    early.admit(0.0, 10_000_000.0).unwrap();
    run(&mut delayed, 60, 100_000.0, 100_000.0);
    run(&mut early, 60, 100_000.0, 100_000.0);
    assert_eq!(delayed.attempts, 0.0);
    assert_eq!(early.early, 6_000_000.0);
    for time in 60..161 {
        delayed
            .tick(time as f64, 1.0, 100_000.0, 100_000.0, 0.0, 1.0, 0.0, true)
            .unwrap();
    }
    assert!(delayed.complete());
    assert_eq!(delayed.early, 0.0);
    assert_eq!(delayed.completed, 10_000_000.0);
}
#[test]
fn acknowledgments_can_be_lost_after_a_successful_effect() {
    let mut q = queue(policy(), 0.01);
    q.admit(0.0, 10.0).unwrap();
    q.tick(0.0, 0.1, 1_000.0, 10.0, 0.0, 1.0, 1.0, true)
        .unwrap();
    assert_eq!(q.completed, 0.0);
    for step in 1..10 {
        q.tick(step as f64 * 0.1, 0.1, 1_000.0, 10.0, 0.0, 1.0, 0.0, true)
            .unwrap();
    }
    assert_eq!(q.completed, 10.0);
    assert_eq!(q.duplicates, 10.0);
    assert_eq!(q.attempts, 20.0);
}
#[test]
fn durable_admissions_survive_failure_and_capacity_cannot_grow() {
    let p = Policy {
        capacity: 100.0,
        ..policy()
    };
    let mut durable = queue(p, 1.0);
    let mut volatile = queue(
        Policy {
            durable: false,
            ..p
        },
        1.0,
    );
    assert_eq!(durable.admit(0.0, 120.0).unwrap(), 20.0);
    volatile.admit(0.0, 100.0).unwrap();
    assert_eq!(durable.fail(), 0.0);
    assert_eq!(durable.pending(), 100.0);
    assert_eq!(volatile.fail(), 100.0);
    assert!(volatile.complete());
    assert_eq!(volatile.lost, 100.0);
    run(&mut durable, 2, 100.0, 100.0);
    assert_eq!(durable.completed, 100.0);
}
#[test]
fn retry_seed_is_stable_and_invalid_time_is_rejected() {
    let p = Policy {
        jitter: 0.5,
        ..policy()
    };
    let mut a = queue(p, 0.1);
    let mut b = a.clone();
    a.admit(0.0, 100.0).unwrap();
    b.admit(0.0, 100.0).unwrap();
    for step in 0..100 {
        let success = if step < 4 { 0.0 } else { 1.0 };
        let x = a
            .tick(
                step as f64 * 0.1,
                0.1,
                1_000.0,
                100.0,
                0.0,
                success,
                0.0,
                true,
            )
            .unwrap();
        let y = b
            .tick(
                step as f64 * 0.1,
                0.1,
                1_000.0,
                100.0,
                0.0,
                success,
                0.0,
                true,
            )
            .unwrap();
        assert_eq!(x.completed, y.completed);
        assert_eq!(x.attempts, y.attempts);
    }
    assert!(a.complete());
    assert_eq!(a.attempts, b.attempts);
    assert!(a.tick(0.0, 0.1, 1.0, 1.0, 0.0, 1.0, 0.0, true).is_err());
}

#[test]
fn a_full_global_arena_refuses_before_consuming_a_ready_range() {
    let pool = RangePool::with_flight_capacity(2, 1).unwrap();
    let workload = Workload {
        duration_s: 10.0,
        ..Workload::default()
    };
    let mut a = Queue::new_shared(policy(), workload, 1, "a", pool.clone()).unwrap();
    let mut b = Queue::new_shared(policy(), workload, 2, "b", pool.clone()).unwrap();
    a.admit(0.0, 1.0).unwrap();
    b.admit(0.0, 1.0).unwrap();
    a.tick(0.0, 0.1, 10.0, 1.0, 0.0, 1.0, 0.0, true).unwrap();
    assert!(b.tick(0.0, 0.1, 10.0, 1.0, 0.0, 1.0, 0.0, true).is_err());
    assert_eq!(b.pending(), 1.0);
    assert_eq!(b.attempts, 0.0);
    assert_eq!(b.in_flight(), 0.0);
    // Removing the owner returns its exact slot; retrying the same interval
    // dispatches the retained range once, without a missing or repeated job.
    drop(a);
    b.tick(0.0, 0.1, 10.0, 1.0, 0.0, 1.0, 0.0, true).unwrap();
    b.tick(0.1, 10.0, 0.0, 1.0, 0.0, 1.0, 0.0, true).unwrap();
    assert_eq!(b.attempts, 1.0);
    assert_eq!(b.completed, 1.0);
    assert!(b.complete());
    assert_eq!(pool.flight_usage().used, 0);
}

#[test]
fn one_target_arena_copies_a_graph_without_sharing_mutable_flights() {
    let source = RangePool::with_flight_capacity(2, 4).unwrap();
    let target = RangePool::with_flight_capacity(2, 4).unwrap();
    let workload = Workload {
        duration_s: 2.0,
        ..Workload::default()
    };
    let mut a = Queue::new_shared(policy(), workload, 1, "a", source.clone()).unwrap();
    let mut b = Queue::new_shared(policy(), workload, 2, "b", source.clone()).unwrap();
    a.admit(0.0, 10.0).unwrap();
    b.admit(0.0, 20.0).unwrap();
    a.tick(0.0, 0.1, 100.0, 10.0, 0.0, 1.0, 0.0, true).unwrap();
    b.tick(0.0, 0.1, 200.0, 20.0, 0.0, 1.0, 0.0, true).unwrap();
    let mut x = a.clone_into(&target).unwrap();
    let mut y = b.clone_into(&target).unwrap();
    assert_eq!(source.flight_usage().used, 2);
    assert_eq!(target.flight_usage().used, 2);
    a.tick(0.1, 2.0, 0.0, 10.0, 0.0, 1.0, 0.0, false).unwrap();
    b.tick(0.1, 2.0, 0.0, 20.0, 0.0, 1.0, 0.0, false).unwrap();
    x.tick(0.1, 2.0, 0.0, 10.0, 0.0, 1.0, 0.0, true).unwrap();
    y.tick(0.1, 2.0, 0.0, 20.0, 0.0, 1.0, 0.0, true).unwrap();
    assert_eq!(a.completed + b.completed, 0.0);
    assert_eq!(x.completed + y.completed, 30.0);
    assert_eq!(target.flight_usage().used, 0);
    assert_eq!(a.pending() + b.pending(), 30.0);
}

#[test]
fn more_than_five_hundred_exact_flights_per_queue_allocate_nothing_in_ticks() {
    let pool = RangePool::with_flight_capacity(2, 2048).unwrap();
    let workload = Workload {
        duration_s: 60.0,
        ..Workload::default()
    };
    let p = Policy {
        visibility_s: 120.0,
        ..policy()
    };
    let mut a = Queue::new_shared(p, workload, 1, "a", pool.clone()).unwrap();
    let mut b = Queue::new_shared(p, workload, 2, "b", pool.clone()).unwrap();
    a.admit(0.0, 1000.0).unwrap();
    b.admit(0.0, 1000.0).unwrap();
    COUNT.set(Some(0));
    let result: Result<(), SimError> = (|| {
        for step in 0..2000 {
            STEP.set(step);
            let time = step as f64 * 0.1;
            a.tick(time, 0.1, 10.0, 10_000.0, 0.0, 1.0, 0.0, true)?;
            b.tick(time, 0.1, 10.0, 10_000.0, 0.0, 1.0, 0.0, true)?;
        }
        Ok(())
    })();
    let count = COUNT.replace(None).unwrap();
    result.unwrap();
    assert_eq!(count, 0, "first allocation: {:?}", FIRST.get());
    assert!(pool.flight_usage().peak > 2 * 512);
    assert_eq!(a.completed, 1000.0);
    assert_eq!(b.completed, 1000.0);
    assert!(a.complete() && b.complete());
    assert_eq!(pool.flight_usage().used, 0);
}

#[test]
fn first_range_spill_and_first_flight_use_allocate_only_during_construction() {
    let pool = RangePool::with_flight_capacity(1, 2048).unwrap();
    let mut q = Queue::new_shared(
        Policy {
            backoff_s: 100.0,
            max_backoff_s: 100.0,
            ..policy()
        },
        Workload {
            duration_s: 1.0,
            ..Workload::default()
        },
        1,
        "split-success",
        pool,
    )
    .unwrap();
    q.admit(0.0, 1024.0).unwrap();
    COUNT.set(Some(0));
    let result: Result<(), SimError> = (|| {
        for step in 0..1200 {
            STEP.set(step);
            // One job per dispatch, half succeeds. This retains more than
            // 64 separate exact effect/ack ranges until retry is due at 100s.
            q.tick(
                step as f64 * 0.01,
                0.01,
                100.0,
                10_000.0,
                0.0,
                0.5,
                0.0,
                true,
            )?;
        }
        Ok(())
    })();
    let count = COUNT.replace(None).unwrap();
    result.unwrap();
    assert_eq!(count, 0, "first allocation: {:?}", FIRST.get());
    assert_eq!(q.completed, 512.0);
    assert_eq!(q.pending(), 512.0);
    assert_eq!(q.attempts, 1024.0);
    assert_eq!(q.lost, 0.0);
}
