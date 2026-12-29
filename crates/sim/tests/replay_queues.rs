#![cfg(feature = "replay-state")]
use cogore_sim::{SimError, replay_codec, replay_fields};
#[allow(dead_code)]
#[path = "../src/queue_merge.rs"]
mod queue_merge;
#[path = "../src/queue_ranges.rs"]
mod queue_ranges;
#[allow(dead_code)]
#[path = "../src/queue_scan.rs"]
mod queue_scan;
#[allow(dead_code)]
#[path = "../src/queue_state.rs"]
mod queue_state;
#[allow(dead_code)]
#[path = "../src/rng.rs"]
mod rng;
use queue_state::{Policy, Queue, RangePool, Workload};
use replay_codec::{CodecError, Identity, StateBuffer, StateView};
use replay_fields::State;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
struct Measured;
thread_local! { static COUNTING: Cell<bool> = const { Cell::new(false) }; static ALLOCATIONS: Cell<usize> = const { Cell::new(0) }; }
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|value| value.set(value.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|value| value.set(value.get() + 1));
        }
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;

fn policy() -> Policy {
    Policy {
        capacity: 1e6,
        durable: true,
        delayed: true,
        max_deliveries: 5,
        visibility_s: 0.2,
        heartbeats: false,
        backoff_s: 0.1,
        max_backoff_s: 1.0,
        jitter: 0.8,
        dead_letters: true,
        idempotency: true,
    }
}
fn graph(pool: &RangePool) -> [Queue; 2] {
    std::array::from_fn(|index| {
        Queue::new_shared(
            policy(),
            Workload {
                duration_s: 1.0,
                delay_s: 0.1,
                poison_ratio: 0.05,
            },
            91,
            &format!("queue-{index}"),
            pool.clone(),
        )
        .unwrap()
    })
}
const LIMIT: usize = 1 << 20;
fn identity() -> Identity {
    Identity {
        run: [12; 32],
        board_state: 2,
        tick: 50,
    }
}
fn restore(state: &mut impl State, bytes: &StateBuffer) -> Result<(), CodecError> {
    replay_fields::restore(
        state,
        StateView::open(bytes.bytes(), &[12; 32], LIMIT)?.reader(),
    )
}

#[test]
fn queue_encode_shared_restore_and_first_future_tick_allocate_nothing() {
    let p = RangePool::with_flight_capacity(2, 4096).unwrap();
    let q = RangePool::with_flight_capacity(2, 4096).unwrap();
    let mut source = graph(&p);
    let mut target = graph(&q);
    for tick in 0..20 {
        let now = f64::from(tick) * 0.1;
        for queue in &mut source {
            queue.admit(now, 7.3).unwrap();
            queue
                .tick(now, 0.1, 60.0, 40.0, 0.1, 0.7, 0.1, true)
                .unwrap();
        }
    }
    for queue in &mut target {
        queue.admit(0.0, 20.0).unwrap();
        queue
            .tick(0.0, 0.1, 60.0, 40.0, 0.1, 0.7, 0.1, true)
            .unwrap();
    }
    let mut bytes = StateBuffer::new(LIMIT).unwrap();
    let mut restored = StateBuffer::new(LIMIT).unwrap();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    let encoded = bytes.encode(identity(), |out| source.save(out));
    let reset = restore(&mut target, &bytes);
    let mut good = true;
    for index in 0..2 {
        let a = source[index].tick(2.0, 0.1, 60.0, 40.0, 0.1, 0.7, 0.1, true);
        let b = target[index].tick(2.0, 0.1, 60.0, 40.0, 0.1, 0.7, 0.1, true);
        good &= a.is_ok() && b.is_ok();
    }
    let source_bytes = bytes.encode(identity(), |out| source.save(out));
    let target_bytes = restored.encode(identity(), |out| target.save(out));
    COUNTING.set(false);
    assert!(encoded.is_ok());
    assert!(reset.is_ok());
    assert!(good);
    assert!(source_bytes.is_ok());
    assert!(target_bytes.is_ok());
    assert_eq!(ALLOCATIONS.get(), 0);
    assert_eq!(bytes.bytes(), restored.bytes());
}

#[test]
fn shared_restore_moves_large_range_borrows_without_allocation() {
    let make = || {
        let pool = RangePool::with_flight_capacity(2, 2048).unwrap();
        std::array::from_fn::<_, 2, _>(|index| {
            Queue::new_shared(
                Policy {
                    visibility_s: 30.0,
                    backoff_s: 100.0,
                    max_backoff_s: 100.0,
                    jitter: 0.0,
                    ..policy()
                },
                Workload {
                    duration_s: 1.0,
                    ..Workload::default()
                },
                91,
                &format!("queue-{index}"),
                pool.clone(),
            )
            .unwrap()
        })
    };
    let mut source = make();
    let mut target = make();
    source[0].admit(0.0, 1024.0).unwrap();
    target[1].admit(0.0, 1024.0).unwrap();
    for step in 0..1200 {
        for queue in [&mut source[0], &mut target[1]] {
            queue
                .tick(
                    f64::from(step) * 0.01,
                    0.01,
                    100.0,
                    10_000.0,
                    0.0,
                    0.5,
                    0.0,
                    true,
                )
                .unwrap();
        }
    }
    // Half of each physical one-job range is complete. The 1,024 separated
    // completion/effect ranges each require the shared large buffer reserve.
    assert_eq!(source[0].completed, 512.0);
    assert_eq!(source[0].pending(), 512.0);
    let mut bytes = StateBuffer::new(LIMIT).unwrap();
    let mut after = StateBuffer::new(LIMIT).unwrap();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    let encoded = bytes.encode(identity(), |out| source.save(out));
    let reset = restore(&mut target, &bytes);
    let mut good = true;
    for index in 0..2 {
        good &= source[index]
            .tick(12.0, 0.1, 100.0, 10_000.0, 0.0, 0.5, 0.0, true)
            .is_ok();
        good &= target[index]
            .tick(12.0, 0.1, 100.0, 10_000.0, 0.0, 0.5, 0.0, true)
            .is_ok();
    }
    let a = bytes.encode(identity(), |out| source.save(out));
    let b = after.encode(identity(), |out| target.save(out));
    COUNTING.set(false);
    assert!(encoded.is_ok());
    assert!(reset.is_ok());
    assert!(good);
    assert!(a.is_ok() && b.is_ok());
    assert_eq!(ALLOCATIONS.get(), 0);
    assert_eq!(bytes.bytes(), after.bytes());
}
