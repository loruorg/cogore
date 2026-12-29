#![cfg(feature = "labs")]
//! Independent operation laws for the unmounted named-job queue.
#[path = "../src/labs/work_queue/state.rs"]
mod state;
use state::*;
use std::sync::{Arc, Barrier, Mutex};

struct CountAllocations;
thread_local! {
    static COUNT_ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn count_allocation() {
    let _ = COUNT_ACTIVE.try_with(|active| {
        if active.get() {
            let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        }
    });
}
unsafe impl std::alloc::GlobalAlloc for CountAllocations {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        count_allocation();
        unsafe { std::alloc::GlobalAlloc::alloc(&std::alloc::System, layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        count_allocation();
        unsafe { std::alloc::GlobalAlloc::alloc_zeroed(&std::alloc::System, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        count_allocation();
        unsafe { std::alloc::GlobalAlloc::realloc(&std::alloc::System, ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::GlobalAlloc::dealloc(&std::alloc::System, ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: CountAllocations = CountAllocations;

fn config() -> Config {
    Config {
        capacity: 8,
        visibility_ms: 60,
        max_attempts: 3,
        retry_delay_ms: 10,
        horizon_ms: 1000,
        max_commands: MAX_COMMANDS,
        max_transitions: MAX_TRANSITIONS,
    }
}
fn definition(config: Config, jobs: usize, workers: usize) -> Arc<Definition> {
    Arc::new(
        Definition::new(
            config,
            (0..jobs).map(|i| format!("job-{i}")).collect(),
            (0..workers).map(|i| format!("worker-{i}")).collect(),
        )
        .unwrap(),
    )
}
fn queue(config: Config, jobs: usize, workers: usize) -> Queue {
    Queue::new(definition(config, jobs, workers))
}
fn reserve(queue: &mut Queue, worker: u8) -> Receipt {
    match queue.reserve(WorkerId(worker)).unwrap() {
        Outcome::Reserved(receipt) => receipt,
        other => panic!("Expected a receipt, got {other:?}"),
    }
}
fn unchanged(queue: &mut Queue, command: Command, result: std::result::Result<Outcome, Error>) {
    let before = queue.snapshot();
    assert_eq!(queue.apply(command), result);
    assert_eq!(queue.snapshot(), before);
}
fn conservation(queue: &Queue) {
    let counts = queue.counts();
    let counters = queue.counters();
    assert_eq!(
        counters.enqueued,
        u32::from(counts.unfinished() + counts.completed + counts.dead_letters)
    );
    assert_eq!(counters.completed, u32::from(counts.completed));
    assert_eq!(counters.dead_letters, u32::from(counts.dead_letters));
    assert_eq!(
        counters.reservations,
        queue
            .jobs()
            .iter()
            .map(|job| u32::from(job.attempts))
            .sum::<u32>()
    );
    for job in queue.jobs() {
        if let JobState::Leased {
            receipt,
            reserved_at_ms,
            deadline_ms,
        } = job.state
        {
            assert_eq!(receipt.attempt, job.attempts);
            assert!(reserved_at_ms <= queue.now_ms());
            assert!(deadline_ms > queue.now_ms());
        }
    }
}

#[test]
fn constructor_bounds_and_exact_names_are_checked() {
    let base = config();
    let mut cases = Vec::new();
    for capacity in [0, 257] {
        cases.push(Config { capacity, ..base });
    }
    for visibility_ms in [0, 60_001, u64::MAX] {
        cases.push(Config {
            visibility_ms,
            ..base
        });
    }
    for max_attempts in [0, 17, u8::MAX] {
        cases.push(Config {
            max_attempts,
            ..base
        });
    }
    for retry_delay_ms in [60_001, u64::MAX] {
        cases.push(Config {
            retry_delay_ms,
            ..base
        });
    }
    for horizon_ms in [600_001, u64::MAX] {
        cases.push(Config { horizon_ms, ..base });
    }
    for max_commands in [0, MAX_COMMANDS + 1] {
        cases.push(Config {
            max_commands,
            ..base
        });
    }
    for max_transitions in [0, MAX_TRANSITIONS + 1] {
        cases.push(Config {
            max_transitions,
            ..base
        });
    }
    for bad in cases {
        assert_eq!(
            Definition::new(bad, vec!["a".into()], vec!["w".into()]),
            Err(Error::Config)
        );
    }
    for name in [
        "".to_owned(),
        "bad id".into(),
        "_first".into(),
        "é".into(),
        "x".repeat(65),
    ] {
        assert_eq!(
            Definition::new(base, vec![name.clone()], vec!["w".into()]),
            Err(Error::Binding)
        );
        assert_eq!(
            Definition::new(base, vec!["a".into()], vec![name]),
            Err(Error::Binding)
        );
    }
    for (jobs, workers) in [(0, 1), (257, 1), (1, 0), (1, 9)] {
        assert_eq!(
            Definition::new(
                base,
                (0..jobs).map(|i| format!("j{i}")).collect(),
                (0..workers).map(|i| format!("w{i}")).collect()
            ),
            Err(Error::Binding)
        );
    }
    assert!(Definition::new(base, vec!["a".into(), "a".into()], vec!["w".into()]).is_err());
    assert!(Definition::new(base, vec!["a".into()], vec!["w".into(), "w".into()]).is_err());
    let ids = definition(
        Config {
            capacity: 256,
            horizon_ms: 600_000,
            ..base
        },
        256,
        8,
    );
    assert_eq!(ids.config().capacity, 256);
    assert_eq!(ids.jobs().len(), 256);
    assert_eq!(ids.workers().len(), 8);
    assert_eq!(ids.job_id("job-255"), Some(JobId(255)));
    assert_eq!(ids.worker_id("worker-7"), Some(WorkerId(7)));
    assert_eq!(ids.job_id("Job-255"), None);
    assert_eq!(ids.worker_id("svc.worker"), None);
    assert!(Definition::new(base, vec!["A._-0".into()], vec!["A._-0".into()]).is_ok());
}

#[test]
fn atomic_reserve_has_one_owner_in_both_worker_orders() {
    for order in [[0, 1], [1, 0]] {
        let mut queue = queue(config(), 1, 2);
        queue.enqueue(JobId(0)).unwrap();
        let receipt = reserve(&mut queue, order[0]);
        assert_eq!(
            receipt,
            Receipt {
                job: JobId(0),
                worker: WorkerId(order[0]),
                attempt: 1
            }
        );
        unchanged(
            &mut queue,
            Command::Reserve(WorkerId(order[1])),
            Ok(Outcome::Empty),
        );
        assert_eq!(queue.counters().reservations, 1);
        conservation(&queue);
    }
}

#[test]
fn concurrent_workers_share_one_atomic_state() {
    let mut state = queue(config(), 1, 8);
    state.enqueue(JobId(0)).unwrap();
    let shared = Arc::new(Mutex::new(state));
    let start = Arc::new(Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|worker| {
            let shared = Arc::clone(&shared);
            let start = Arc::clone(&start);
            std::thread::spawn(move || {
                start.wait();
                shared.lock().unwrap().reserve(WorkerId(worker)).unwrap()
            })
        })
        .collect();
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(
        outcomes
            .iter()
            .filter(|out| matches!(out, Outcome::Reserved(_)))
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|out| **out == Outcome::Empty)
            .count(),
        7
    );
    let state = shared.lock().unwrap();
    assert_eq!(state.counters().reservations, 1);
    conservation(&state);
}

#[test]
fn completed_jobs_are_absorbing_and_exact_completion_retry_is_idempotent() {
    let mut queue = queue(config(), 4, 2);
    let mut receipts = Vec::new();
    for job in 0..4 {
        queue.enqueue(JobId(job)).unwrap();
    }
    for worker in [0, 1, 0, 1] {
        let receipt = reserve(&mut queue, worker);
        assert_eq!(queue.complete(receipt), Ok(Outcome::Completed));
        receipts.push(receipt);
    }
    queue.advance_to(1000).unwrap();
    for receipt in receipts {
        unchanged(
            &mut queue,
            Command::Complete(receipt),
            Ok(Outcome::AlreadyCompleted),
        );
        unchanged(
            &mut queue,
            Command::Fail(receipt),
            Err(Error::InvalidReceipt),
        );
        unchanged(
            &mut queue,
            Command::Enqueue(receipt.job),
            Ok(Outcome::AlreadyEnqueued),
        );
    }
    unchanged(
        &mut queue,
        Command::Reserve(WorkerId(0)),
        Ok(Outcome::Empty),
    );
    assert_eq!(queue.counters().completed, 4);
    assert_eq!(queue.counters().expirations, 0);
    conservation(&queue);
}

#[test]
fn transient_failures_complete_six_jobs_with_eight_reservations() {
    let mut queue = queue(config(), 6, 2);
    for job in 0..6 {
        queue.enqueue(JobId(job)).unwrap();
    }
    for index in 0..6 {
        let receipt = reserve(&mut queue, index % 2);
        if index >= 4 {
            queue.fail(receipt).unwrap();
        } else {
            queue.complete(receipt).unwrap();
        }
    }
    assert_eq!(queue.counts().retry_wait, 2);
    queue.advance_to(9).unwrap();
    unchanged(
        &mut queue,
        Command::Reserve(WorkerId(0)),
        Ok(Outcome::Empty),
    );
    queue.advance_to(10).unwrap();
    for worker in [1, 0] {
        let receipt = reserve(&mut queue, worker);
        queue.complete(receipt).unwrap();
    }
    assert_eq!(
        queue.counters(),
        Counters {
            enqueued: 6,
            reservations: 8,
            completed: 6,
            failures: 2,
            expirations: 0,
            retries_ready: 2,
            dead_letters: 0
        }
    );
    conservation(&queue);
}

#[test]
fn completion_before_deadline_passes_but_at_deadline_expires_first() {
    let mut before = queue(config(), 1, 1);
    before.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut before, 0);
    before.advance_to(59).unwrap();
    assert_eq!(before.complete(receipt), Ok(Outcome::Completed));

    let mut exact = queue(config(), 1, 1);
    exact.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut exact, 0);
    exact.advance_to(60).unwrap();
    assert_eq!(
        exact.jobs()[0].state,
        JobState::RetryWait { ready_at_ms: 70 }
    );
    unchanged(
        &mut exact,
        Command::Complete(receipt),
        Err(Error::InvalidReceipt),
    );
    unchanged(
        &mut exact,
        Command::Fail(receipt),
        Err(Error::InvalidReceipt),
    );
    assert_eq!(exact.counters().expirations, 1);
    conservation(&exact);
}

#[test]
fn stale_complete_and_fail_orders_never_change_the_new_lease() {
    for same_worker in [false, true] {
        for fail_first in [false, true] {
            let mut queue = queue(
                Config {
                    retry_delay_ms: 0,
                    ..config()
                },
                1,
                2,
            );
            queue.enqueue(JobId(0)).unwrap();
            let old = reserve(&mut queue, 0);
            queue.advance_to(60).unwrap();
            let new = reserve(&mut queue, if same_worker { 0 } else { 1 });
            assert_eq!(new.attempt, 2);
            for command in if fail_first {
                [Command::Fail(old), Command::Complete(old)]
            } else {
                [Command::Complete(old), Command::Fail(old)]
            } {
                unchanged(&mut queue, command, Err(Error::InvalidReceipt));
            }
            queue.complete(new).unwrap();
            unchanged(
                &mut queue,
                Command::Complete(old),
                Err(Error::InvalidReceipt),
            );
            unchanged(
                &mut queue,
                Command::Complete(new),
                Ok(Outcome::AlreadyCompleted),
            );
            conservation(&queue);
        }
    }
}

#[test]
fn every_receipt_component_and_binding_is_checked_without_mutation() {
    let mut queue = queue(config(), 2, 2);
    queue.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut queue, 0);
    for bad in [
        Receipt {
            worker: WorkerId(1),
            ..receipt
        },
        Receipt {
            job: JobId(1),
            ..receipt
        },
        Receipt {
            attempt: 0,
            ..receipt
        },
        Receipt {
            attempt: 2,
            ..receipt
        },
    ] {
        unchanged(
            &mut queue,
            Command::Complete(bad),
            Err(Error::InvalidReceipt),
        );
        unchanged(&mut queue, Command::Fail(bad), Err(Error::InvalidReceipt));
    }
    unchanged(
        &mut queue,
        Command::Enqueue(JobId(2)),
        Err(Error::UnknownJob),
    );
    unchanged(
        &mut queue,
        Command::Reserve(WorkerId(2)),
        Err(Error::UnknownWorker),
    );
    unchanged(
        &mut queue,
        Command::Complete(Receipt {
            job: JobId(256),
            ..receipt
        }),
        Err(Error::UnknownJob),
    );
    unchanged(
        &mut queue,
        Command::Fail(Receipt {
            worker: WorkerId(255),
            ..receipt
        }),
        Err(Error::UnknownWorker),
    );
}

#[test]
fn failure_and_expiry_share_attempt_limits_and_retain_dead_letters() {
    for by_expiry in [false, true] {
        for limit in [1, 3, 16] {
            let mut queue = queue(
                Config {
                    max_attempts: limit,
                    retry_delay_ms: 0,
                    visibility_ms: 1,
                    ..config()
                },
                1,
                1,
            );
            queue.enqueue(JobId(0)).unwrap();
            let mut last = None;
            for attempt in 1..=limit {
                let receipt = reserve(&mut queue, 0);
                assert_eq!(receipt.attempt, attempt);
                if by_expiry {
                    queue.advance_to(u64::from(attempt)).unwrap();
                } else {
                    queue.fail(receipt).unwrap();
                }
                last = Some(receipt);
            }
            let receipt = last.unwrap();
            assert!(
                matches!(queue.jobs()[0].state, JobState::DeadLetter { receipt: saved, cause, .. }
                if saved == receipt && cause == if by_expiry { Failure::Expired } else { Failure::Failed })
            );
            unchanged(
                &mut queue,
                Command::Reserve(WorkerId(0)),
                Ok(Outcome::Empty),
            );
            unchanged(
                &mut queue,
                Command::Enqueue(JobId(0)),
                Ok(Outcome::AlreadyEnqueued),
            );
            unchanged(
                &mut queue,
                Command::Complete(receipt),
                Err(Error::InvalidReceipt),
            );
            unchanged(
                &mut queue,
                Command::Fail(receipt),
                Err(Error::InvalidReceipt),
            );
            assert_eq!(queue.counters().reservations, u32::from(limit));
            assert_eq!(queue.counters().dead_letters, 1);
            assert_eq!(queue.counters().completed, 0);
            conservation(&queue);
        }
    }
}

#[test]
fn capacity_includes_ready_leased_and_retry_wait_but_not_terminal_jobs() {
    let mut queue = queue(
        Config {
            capacity: 1,
            max_attempts: 1,
            ..config()
        },
        3,
        1,
    );
    queue.enqueue(JobId(0)).unwrap();
    unchanged(
        &mut queue,
        Command::Enqueue(JobId(1)),
        Err(Error::QueueFull),
    );
    let first = reserve(&mut queue, 0);
    unchanged(
        &mut queue,
        Command::Enqueue(JobId(1)),
        Err(Error::QueueFull),
    );
    queue.complete(first).unwrap();
    queue.enqueue(JobId(1)).unwrap();
    let second = reserve(&mut queue, 0);
    queue.fail(second).unwrap();
    queue.enqueue(JobId(2)).unwrap();
    assert_eq!(
        queue.counts(),
        Counts {
            ready: 1,
            completed: 1,
            dead_letters: 1,
            ..Counts::default()
        }
    );
    conservation(&queue);

    let mut waiting = self::queue(
        Config {
            capacity: 1,
            ..config()
        },
        2,
        1,
    );
    waiting.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut waiting, 0);
    waiting.fail(receipt).unwrap();
    unchanged(
        &mut waiting,
        Command::Enqueue(JobId(1)),
        Err(Error::QueueFull),
    );
    assert_eq!(waiting.counts().retry_wait, 1);
}

#[test]
fn ready_order_uses_acceptance_then_due_retry_time_and_acceptance_ties() {
    let mut queue = queue(config(), 4, 1);
    for job in [2, 0, 3, 1] {
        queue.enqueue(JobId(job)).unwrap();
    }
    let first = reserve(&mut queue, 0);
    let second = reserve(&mut queue, 0);
    assert_eq!([first.job, second.job], [JobId(2), JobId(0)]);
    // Reverse failure command order must not reverse a tied retry's accepted order.
    queue.fail(second).unwrap();
    queue.fail(first).unwrap();
    queue.advance_to(10).unwrap();
    let mut order = Vec::new();
    for _ in 0..4 {
        let receipt = reserve(&mut queue, 0);
        order.push(receipt.job);
        queue.complete(receipt).unwrap();
    }
    assert_eq!(order, [JobId(3), JobId(1), JobId(2), JobId(0)]);

    let mut queue = self::queue(config(), 2, 1);
    for job in 0..2 {
        queue.enqueue(JobId(job)).unwrap();
    }
    let first = reserve(&mut queue, 0);
    let second = reserve(&mut queue, 0);
    queue.fail(second).unwrap();
    queue.advance_to(1).unwrap();
    queue.fail(first).unwrap();
    queue.advance_to(11).unwrap();
    assert_eq!(reserve(&mut queue, 0).job, JobId(1));
    assert_eq!(reserve(&mut queue, 0).job, JobId(0));
}

#[test]
fn expiry_phase_precedes_zero_delay_retry_readiness_and_commands() {
    let mut queue = queue(
        Config {
            retry_delay_ms: 0,
            ..config()
        },
        3,
        1,
    );
    for job in [2, 0, 1] {
        queue.enqueue(JobId(job)).unwrap();
    }
    let _ = reserve(&mut queue, 0);
    let _ = reserve(&mut queue, 0);
    queue.advance_to(60).unwrap();
    assert_eq!(queue.counters().expirations, 2);
    assert_eq!(queue.counters().retries_ready, 2);
    assert_eq!(reserve(&mut queue, 0).job, JobId(1));
    assert_eq!(reserve(&mut queue, 0).job, JobId(2));
    assert_eq!(reserve(&mut queue, 0).job, JobId(0));
    conservation(&queue);
}

#[test]
fn time_is_monotone_and_future_deadlines_survive_the_horizon() {
    let mut queue = queue(
        Config {
            horizon_ms: 600_000,
            visibility_ms: 60_000,
            retry_delay_ms: 60_000,
            ..config()
        },
        2,
        1,
    );
    queue.advance_to(600_000).unwrap();
    queue.enqueue(JobId(0)).unwrap();
    queue.enqueue(JobId(1)).unwrap();
    let first = reserve(&mut queue, 0);
    let second = reserve(&mut queue, 0);
    queue.fail(second).unwrap();
    assert!(matches!(
        queue.jobs()[0].state,
        JobState::Leased {
            deadline_ms: 660_000,
            ..
        }
    ));
    assert_eq!(
        queue.jobs()[1].state,
        JobState::RetryWait {
            ready_at_ms: 660_000
        }
    );
    unchanged(
        &mut queue,
        Command::AdvanceTo(599_999),
        Err(Error::TimeReversal),
    );
    unchanged(&mut queue, Command::AdvanceTo(600_001), Err(Error::Horizon));
    unchanged(
        &mut queue,
        Command::AdvanceTo(u64::MAX),
        Err(Error::Horizon),
    );
    unchanged(
        &mut queue,
        Command::AdvanceTo(600_000),
        Ok(Outcome::Unchanged),
    );
    assert_eq!(queue.counters().expirations, 0);
    assert_eq!(queue.jobs()[0].attempts, first.attempt);
    conservation(&queue);
}

#[test]
fn a_multi_deadline_advance_is_atomic_when_its_transition_bound_fails() {
    let mut queue = queue(
        Config {
            max_transitions: 7,
            ..config()
        },
        2,
        1,
    );
    for job in 0..2 {
        queue.enqueue(JobId(job)).unwrap();
    }
    reserve(&mut queue, 0);
    reserve(&mut queue, 0); // Four accepted commands.
    let before = queue.snapshot();
    // Two expirations, two retries and the clock advance require five more.
    assert_eq!(queue.advance_to(70), Err(Error::TransitionLimit));
    assert_eq!(queue.snapshot(), before);
    // Only the two expirations and the clock advance fit exactly.
    queue.advance_to(60).unwrap();
    assert_eq!(queue.snapshot().transitions, 7);
    assert_eq!(queue.counts().retry_wait, 2);
    unchanged(
        &mut queue,
        Command::AdvanceTo(70),
        Err(Error::TransitionLimit),
    );
}

#[test]
fn command_limit_checks_the_whole_change_but_keeps_idempotent_calls_available() {
    let mut queue = queue(
        Config {
            max_commands: 3,
            ..config()
        },
        2,
        1,
    );
    queue.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut queue, 0);
    queue.complete(receipt).unwrap();
    assert_eq!(queue.history().len(), 3);
    unchanged(
        &mut queue,
        Command::Enqueue(JobId(1)),
        Err(Error::CommandLimit),
    );
    unchanged(
        &mut queue,
        Command::AdvanceTo(100),
        Err(Error::CommandLimit),
    );
    unchanged(
        &mut queue,
        Command::Complete(receipt),
        Ok(Outcome::AlreadyCompleted),
    );
    unchanged(
        &mut queue,
        Command::Reserve(WorkerId(0)),
        Ok(Outcome::Empty),
    );
}

#[test]
fn snapshots_replay_every_accepted_cursor_and_continue_with_exact_future_state() {
    let definition = definition(config(), 3, 2);
    let mut queue = Queue::new(Arc::clone(&definition));
    let mut saved = vec![queue.snapshot()];
    let operations = [
        Command::Enqueue(JobId(2)),
        Command::Enqueue(JobId(0)),
        Command::Reserve(WorkerId(0)),
        Command::Reserve(WorkerId(1)),
        Command::AdvanceTo(59),
        Command::Complete(Receipt {
            job: JobId(0),
            worker: WorkerId(1),
            attempt: 1,
        }),
        Command::AdvanceTo(70),
        Command::Reserve(WorkerId(1)),
        Command::Fail(Receipt {
            job: JobId(2),
            worker: WorkerId(1),
            attempt: 2,
        }),
        Command::AdvanceTo(80),
        Command::Reserve(WorkerId(0)),
        Command::Complete(Receipt {
            job: JobId(2),
            worker: WorkerId(0),
            attempt: 3,
        }),
    ];
    for command in operations {
        queue.apply(command).unwrap();
        saved.push(queue.snapshot());
        conservation(&queue);
    }
    for (cursor, snapshot) in saved.iter().enumerate() {
        let mut restored = Queue::restore(Arc::clone(&definition), snapshot).unwrap();
        assert_eq!(&restored.snapshot(), snapshot);
        for &command in &operations[cursor..] {
            restored.apply(command).unwrap();
        }
        assert_eq!(restored.snapshot(), queue.snapshot());
    }
}

#[test]
fn snapshot_binds_all_config_fields_and_both_exact_binding_orders() {
    let base = config();
    let definition = definition(base, 2, 2);
    let snapshot = Queue::new(Arc::clone(&definition)).snapshot();
    let configs = [
        Config {
            capacity: 7,
            ..base
        },
        Config {
            visibility_ms: 59,
            ..base
        },
        Config {
            max_attempts: 2,
            ..base
        },
        Config {
            retry_delay_ms: 9,
            ..base
        },
        Config {
            horizon_ms: 999,
            ..base
        },
        Config {
            max_commands: 4095,
            ..base
        },
        Config {
            max_transitions: 8191,
            ..base
        },
    ];
    for config in configs {
        assert!(matches!(
            Queue::restore(self::definition(config, 2, 2), &snapshot),
            Err(Error::SnapshotDefinition)
        ));
    }
    for (jobs, workers) in [
        (vec!["job-1", "job-0"], vec!["worker-0", "worker-1"]),
        (vec!["job-0", "job-1"], vec!["worker-1", "worker-0"]),
        (vec!["other", "job-1"], vec!["worker-0", "worker-1"]),
        (vec!["job-0", "job-1"], vec!["worker-0", "other"]),
        (vec!["job-0"], vec!["worker-0", "worker-1"]),
    ] {
        let other = Arc::new(
            Definition::new(
                base,
                jobs.into_iter().map(str::to_owned).collect(),
                workers.into_iter().map(str::to_owned).collect(),
            )
            .unwrap(),
        );
        assert!(matches!(
            Queue::restore(other, &snapshot),
            Err(Error::SnapshotDefinition)
        ));
    }
}

#[test]
fn restore_rejects_altered_state_counters_time_and_noncanonical_history() {
    let definition = definition(config(), 1, 1);
    let mut queue = Queue::new(Arc::clone(&definition));
    queue.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut queue, 0);
    let saved = queue.snapshot();
    let mut corruptions = Vec::new();
    let mut bad = saved.clone();
    bad.now_ms = 1;
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.jobs[0].attempts = 2;
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.counters.completed = 1;
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.transitions += 1;
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.next_ready_order += 1;
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.next_accepted_order += 1;
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.jobs.clear();
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.history.push(Command::Enqueue(JobId(0)));
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.history.push(Command::AdvanceTo(u64::MAX));
    corruptions.push(bad);
    let mut bad = saved.clone();
    bad.history.push(Command::Complete(receipt));
    corruptions.push(bad);
    for bad in corruptions {
        assert!(matches!(
            Queue::restore(Arc::clone(&definition), &bad),
            Err(Error::SnapshotState)
        ));
        assert_eq!(queue.snapshot(), saved);
    }
}

#[test]
fn maximum_job_store_keeps_every_terminal_identity_and_capacity_conservation() {
    let mut queue = queue(
        Config {
            capacity: 256,
            max_attempts: 1,
            ..config()
        },
        256,
        8,
    );
    for job in 0..256 {
        queue.enqueue(JobId(job)).unwrap();
    }
    for index in 0..256 {
        let receipt = reserve(&mut queue, (index % 8) as u8);
        if index % 2 == 0 {
            queue.complete(receipt).unwrap();
        } else {
            queue.fail(receipt).unwrap();
        }
    }
    assert_eq!(queue.jobs().len(), 256);
    assert_eq!(
        queue.counts(),
        Counts {
            completed: 128,
            dead_letters: 128,
            ..Counts::default()
        }
    );
    assert_eq!(queue.counters().enqueued, 256);
    conservation(&queue);
}

#[test]
fn a_failed_zero_delay_transition_keeps_its_receipt_and_attempt() {
    let mut queue = queue(
        Config {
            max_transitions: 3,
            retry_delay_ms: 0,
            ..config()
        },
        1,
        1,
    );
    queue.enqueue(JobId(0)).unwrap();
    let receipt = reserve(&mut queue, 0);
    // Retry readiness fits, but the fail command itself would exceed the limit.
    unchanged(
        &mut queue,
        Command::Fail(receipt),
        Err(Error::TransitionLimit),
    );
    assert_eq!(queue.counters().failures, 0);
    assert_eq!(queue.counters().retries_ready, 0);
    assert_eq!(queue.complete(receipt), Ok(Outcome::Completed));
}

#[test]
fn bounded_commands_and_deadline_advances_allocate_no_memory() {
    let mut queue = queue(
        Config {
            capacity: 256,
            visibility_ms: 1,
            retry_delay_ms: 0,
            ..config()
        },
        256,
        8,
    );
    ALLOCATIONS.with(|count| count.set(0));
    COUNT_ACTIVE.with(|active| active.set(true));
    let result = (|| -> std::result::Result<(), Error> {
        for job in 0..256 {
            queue.enqueue(JobId(job))?;
        }
        for worker in (0..256).map(|i| (i % 8) as u8) {
            queue.reserve(WorkerId(worker))?;
        }
        queue.advance_to(1)?; // 256 expirations and 256 immediate retry events.
        for worker in (0..256).map(|i| (i % 8) as u8) {
            if let Outcome::Reserved(receipt) = queue.reserve(WorkerId(worker))? {
                queue.complete(receipt)?;
            }
        }
        Ok(())
    })();
    COUNT_ACTIVE.with(|active| active.set(false));
    assert_eq!(result, Ok(()));
    assert_eq!(ALLOCATIONS.with(|count| count.get()), 0);
    assert_eq!(queue.counters().completed, 256);
    conservation(&queue);
}
