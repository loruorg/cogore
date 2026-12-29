#![cfg(feature = "labs")]
#[path = "../src/labs/work_queue/script.rs"]
mod script;
#[allow(dead_code)]
#[path = "../src/labs/work_queue/state.rs"]
mod state;
use cogore_content::work_queue::{WorkQueueSelection, WorkQueueSpec};
use script::*;
use serde_json::{Value, json};
use std::sync::Arc;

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

fn enqueue(at: u64, job: &str) -> Value {
    json!({"atMs":at,"action":{"kind":"enqueue","jobId":job}})
}
fn reserve(at: u64, worker: &str, call: &str, delay: u64) -> Value {
    json!({"atMs":at,"action":{"kind":"reserve","workerId":worker,"reservationId":call,"commitDelayMs":delay}})
}
fn callback(at: u64, kind: &str, worker: &str, call: &str) -> Value {
    json!({"atMs":at,"action":{"kind":kind,"workerId":worker,"reservationId":call}})
}
fn pause(at: u64, worker: &str, duration: u64) -> Value {
    json!({"atMs":at,"action":{"kind":"pauseWorker","workerId":worker,"durationMs":duration}})
}
fn source(operations: Vec<Value>) -> Value {
    let operations: Vec<_> = operations
        .into_iter()
        .enumerate()
        .map(|(at, mut value)| {
            value["id"] = json!(format!("op{at}"));
            value
        })
        .collect();
    json!({"kind":"workQueue","schema":1,"horizonMs":1000,
        "bindings":{"producerId":"producer","queueId":"queue","workerIds":["w0","w1"]},
        "jobs":["j0","j1"],"operations":operations,"expected":{"completed":["j0"],"deadLetters":[]},
        "defaults":{"capacityJobs":8,"visibilityTimeoutMs":60,"maxAttempts":3,"retryDelayMs":10,
            "activeWorkers":2,"deadLetters":true,"reservationMode":"compareAndSet","completionMode":"receipt"},
        "policy":{"capacityJobs":{"min":1,"max":256},"visibilityTimeoutMs":{"min":1,"max":60000},
            "maxAttempts":{"min":1,"max":16},"retryDelayMs":{"min":0,"max":60000},
            "activeWorkers":{"min":1,"max":2},"deadLetters":[true,false],
            "reservationModes":["compareAndSet","readThenWrite"],"completionModes":["receipt","jobId"]}})
}
fn parsed(value: Value) -> (Arc<WorkQueueSpec>, WorkQueueSelection) {
    let source = Arc::new(WorkQueueSpec::parse_json(value.to_string().as_bytes()).unwrap());
    let selection = WorkQueueSelection {
        settings: source.defaults.clone(),
    };
    (source, selection)
}
fn open(value: Value) -> Script {
    let (source, selection) = parsed(value);
    Script::new(source, selection).unwrap()
}
fn finish(script: &mut Script, chunk: u16) -> Snapshot {
    while script.step(chunk).unwrap() != 0 {}
    script.snapshot()
}
fn finish_source(value: Value, chunk: u16) -> Snapshot {
    let (source, selection) = parsed(value);
    let mut script = Script::new(Arc::clone(&source), selection).unwrap();
    let snapshot = finish(&mut script, chunk);
    assert!(script.time_ms() <= source.horizon_ms);
    assert_eq!(script.time_ms(), snapshot.now_ms);
    snapshot
}
fn outcome(snapshot: &Snapshot, serial: u16) -> Outcome {
    snapshot
        .trace
        .iter()
        .find(|row| row.event.kind == EventKind::Authored(serial))
        .unwrap()
        .outcome
}

#[test]
fn fresh_atomic_commits_use_current_readiness_and_never_overlap() {
    let mut value = source(vec![
        reserve(0, "w0", "a", 0),
        enqueue(0, "j0"),
        reserve(0, "w1", "b", 0),
        callback(1, "complete", "w0", "a"),
        callback(1, "complete", "w1", "b"),
    ]);
    let safe = finish(&mut open(value.clone()), 256);
    assert!(safe.pass);
    assert_eq!(safe.counters.reservations, 1);
    assert!(matches!(safe.calls[0], CallState::Issued { .. }));
    assert_eq!(safe.calls[1], CallState::Empty);
    assert_eq!(outcome(&safe, 4), Outcome::Rejected(Rejection::NoReceipt));
    value["defaults"]["reservationMode"] = json!("readThenWrite");
    let stale_read = finish(&mut open(value), 256);
    assert_eq!(stale_read.calls[0], CallState::Empty);
    assert!(matches!(stale_read.calls[1], CallState::Issued { .. }));
    assert!(stale_read.pass); // The mode alone is not a failure.
}

#[test]
fn read_then_write_issues_two_real_receipts_and_records_overlap() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 1),
        reserve(1, "w1", "b", 1),
        callback(3, "complete", "w0", "a"),
        callback(3, "complete", "w1", "b"),
    ]);
    let safe = finish(&mut open(value.clone()), 1);
    assert!(safe.pass);
    assert_eq!(safe.counters.reservations, 1);
    value["defaults"]["reservationMode"] = json!("readThenWrite");
    let unsafe_run = finish(&mut open(value), 1);
    assert!(!unsafe_run.pass);
    assert_eq!(unsafe_run.counters.reservations, 2);
    assert!(
        unsafe_run
            .calls
            .iter()
            .all(|call| matches!(call, CallState::Issued { .. }))
    );
    assert!(
        unsafe_run
            .trace
            .iter()
            .any(|row| row.witnesses.0 & Witnesses::OVERLAP != 0)
    );
    assert!(
        unsafe_run
            .trace
            .iter()
            .any(|row| row.witnesses.0 & Witnesses::ATTEMPT_ORDER != 0)
    );
    assert_eq!(
        outcome(&unsafe_run, 3),
        Outcome::Rejected(Rejection::InvalidReceipt)
    );
    assert_eq!(outcome(&unsafe_run, 4), Outcome::Completed);
}

#[test]
fn all_authored_calls_precede_same_time_commits_including_zero_delay() {
    let value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 0),
        callback(1, "complete", "w0", "a"),
        callback(2, "complete", "w0", "a"),
    ]);
    let state = finish(&mut open(value), 1);
    assert!(state.pass);
    assert_eq!(outcome(&state, 2), Outcome::Rejected(Rejection::NoReceipt));
    let same_time: Vec<_> = state
        .trace
        .iter()
        .filter(|row| row.event.at_ms == 1)
        .map(|row| row.event.phase)
        .collect();
    assert_eq!(same_time, [2, 2, 3]);
}

#[test]
fn expiry_and_retry_run_before_commands_at_the_exact_deadline() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 0),
        callback(61, "complete", "w0", "a"),
        reserve(61, "w1", "b", 0),
        callback(62, "complete", "w1", "b"),
    ]);
    value["defaults"]["retryDelayMs"] = json!(0);
    let state = finish(&mut open(value), 1);
    assert!(state.pass);
    assert_eq!(state.counters.expirations, 1);
    assert_eq!(
        outcome(&state, 2),
        Outcome::Rejected(Rejection::InvalidReceipt)
    );
    let phases: Vec<_> = state
        .trace
        .iter()
        .filter(|row| row.event.at_ms == 61)
        .map(|row| row.event.phase)
        .collect();
    assert_eq!(phases, [0, 1, 2, 2, 3]);
}

#[test]
fn old_complete_and_fail_orders_are_safe_but_job_id_mode_makes_stale_writes() {
    for kinds in [["complete", "fail"], ["fail", "complete"]] {
        for same_worker in [false, true] {
            let next_worker = if same_worker { "w0" } else { "w1" };
            let mut value = source(vec![
                enqueue(0, "j0"),
                reserve(1, "w0", "a", 0),
                reserve(61, next_worker, "b", 0),
                callback(62, kinds[0], "w0", "a"),
                callback(63, kinds[1], "w0", "a"),
                callback(64, "complete", next_worker, "b"),
            ]);
            value["defaults"]["retryDelayMs"] = json!(0);
            let safe = finish(&mut open(value.clone()), 256);
            assert!(safe.pass);
            assert_eq!(
                outcome(&safe, 3),
                Outcome::Rejected(Rejection::InvalidReceipt)
            );
            assert_eq!(
                outcome(&safe, 4),
                Outcome::Rejected(Rejection::InvalidReceipt)
            );
            assert_eq!(outcome(&safe, 5), Outcome::Completed);
            value["defaults"]["completionMode"] = json!("jobId");
            let unsafe_run = finish(&mut open(value), 256);
            assert!(!unsafe_run.pass);
            assert!(
                unsafe_run
                    .trace
                    .iter()
                    .any(|row| row.witnesses.0 & Witnesses::STALE_WRITE != 0)
            );
            assert!(matches!(
                outcome(&unsafe_run, 3),
                Outcome::Completed | Outcome::Retry
            ));
        }
    }
}

#[test]
fn wrong_worker_callbacks_have_real_receipt_and_job_id_results() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 0),
        callback(2, "complete", "w1", "a"),
        callback(3, "complete", "w0", "a"),
    ]);
    let safe = finish(&mut open(value.clone()), 256);
    assert!(safe.pass);
    assert_eq!(
        outcome(&safe, 2),
        Outcome::Rejected(Rejection::InvalidReceipt)
    );
    value["defaults"]["completionMode"] = json!("jobId");
    let bad = finish(&mut open(value), 256);
    assert!(!bad.pass);
    assert_eq!(outcome(&bad, 2), Outcome::Completed);
    assert_ne!(
        bad.trace.iter().fold(0, |all, row| all | row.witnesses.0) & Witnesses::WRONG_WORKER,
        0
    );
}

#[test]
fn duplicate_enqueue_and_exact_complete_retry_do_not_change_totals() {
    let value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 0),
        callback(2, "complete", "w0", "a"),
        callback(3, "complete", "w0", "a"),
        callback(4, "fail", "w0", "a"),
        enqueue(5, "j0"),
        reserve(6, "w1", "b", 0),
    ]);
    let state = finish(&mut open(value), 256);
    assert!(state.pass);
    assert_eq!(state.counters.enqueued, 1);
    assert_eq!(state.counters.reservations, 1);
    assert_eq!(state.counters.completed, 1);
    assert_eq!(state.counters.failures, 0);
    assert_eq!(outcome(&state, 3), Outcome::AlreadyCompleted);
    assert_eq!(outcome(&state, 5), Outcome::Duplicate);
}

#[test]
fn stale_read_can_reopen_a_completed_job_and_exceed_capacity() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "late", 10),
        reserve(2, "w1", "fast", 0),
        callback(3, "complete", "w1", "fast"),
        enqueue(4, "j1"),
        callback(12, "complete", "w0", "late"),
    ]);
    value["defaults"]["capacityJobs"] = json!(1);
    value["defaults"]["reservationMode"] = json!("readThenWrite");
    let state = finish(&mut open(value), 256);
    let issue = state
        .trace
        .iter()
        .find(|row| row.event.kind == EventKind::Commit(0))
        .unwrap();
    assert_eq!(
        issue.witnesses.0 & Witnesses::TERMINAL_REOPENED,
        Witnesses::TERMINAL_REOPENED
    );
    assert_eq!(issue.witnesses.0 & Witnesses::CAPACITY, Witnesses::CAPACITY);
    assert_eq!(state.counters.completed, 2);
    assert!(!state.pass);
}

#[test]
fn pause_skips_a_held_commit_and_never_replays_worker_calls() {
    let value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 5),
        pause(2, "w0", 10),
        pause(3, "w0", 1),
        callback(6, "complete", "w0", "a"),
        reserve(11, "w0", "b", 0),
        reserve(12, "w0", "c", 0),
        callback(13, "complete", "w0", "c"),
        callback(14, "complete", "w0", "a"),
    ]);
    let state = finish(&mut open(value), 1);
    assert!(state.pass);
    assert_eq!(state.paused_until[0], 12);
    assert_eq!(state.calls[0], CallState::Rejected(Rejection::Paused));
    assert_eq!(state.calls[1], CallState::Rejected(Rejection::Paused));
    assert_eq!(outcome(&state, 4), Outcome::Rejected(Rejection::Paused));
    assert_eq!(outcome(&state, 8), Outcome::Rejected(Rejection::NoReceipt));
    assert_eq!(state.counters.reservations, 1);
}

#[test]
fn pause_keeps_the_current_lease_and_exact_future_deadline() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 0),
        pause(2, "w0", 60),
        callback(3, "complete", "w0", "a"),
    ]);
    value["horizonMs"] = json!(20);
    let state = finish_source(value, 256);
    assert_eq!(state.status, Status::Horizon);
    assert_eq!(state.now_ms, 20);
    assert_eq!(state.paused_until[0], 62);
    assert!(matches!(
        state.jobs[0].state,
        JobState::Leased {
            deadline_ms: 61,
            ..
        }
    ));
    assert_eq!(state.pending_events[0].at_ms, 61);
    assert_eq!(state.counters.expirations, 0);
    assert!(!state.pass);
}

#[test]
fn active_workers_use_only_the_protected_prefix() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        pause(1, "w1", 10),
        reserve(2, "w1", "no", 0),
        callback(3, "complete", "w1", "no"),
        reserve(4, "w0", "yes", 0),
        callback(5, "complete", "w0", "yes"),
    ]);
    value["defaults"]["activeWorkers"] = json!(1);
    let state = finish(&mut open(value), 256);
    assert!(state.pass);
    for serial in [1, 2, 3] {
        assert_eq!(
            outcome(&state, serial),
            Outcome::Rejected(Rejection::Inactive)
        );
    }
    assert_eq!(state.paused_until, [0, 0]);
}

#[test]
fn dlq_keeps_exhausted_jobs_and_disabled_dlq_causes_actual_loss() {
    for expiry in [false, true] {
        let mut operations = vec![enqueue(0, "j0"), reserve(1, "w0", "a", 0)];
        if !expiry {
            operations.push(callback(2, "fail", "w0", "a"));
        }
        let mut value = source(operations);
        value["defaults"]["maxAttempts"] = json!(1);
        value["expected"] = json!({"completed":[],"deadLetters":["j0"]});
        let safe = finish(&mut open(value.clone()), 256);
        assert!(safe.pass);
        assert!(matches!(safe.jobs[0].state, JobState::DeadLetter { .. }));
        assert_eq!(safe.counters.reservations, 1);
        value["defaults"]["deadLetters"] = json!(false);
        let lost = finish(&mut open(value), 256);
        assert!(!lost.pass);
        assert!(matches!(lost.jobs[0].state, JobState::Lost { .. }));
        assert_eq!(lost.counters.lost, 1);
        assert!(
            lost.trace
                .iter()
                .any(|row| row.witnesses.0 & Witnesses::LOST_JOB != 0)
        );
    }
}

#[test]
fn future_commit_is_reserved_and_retained_after_the_fixed_horizon() {
    let mut value = source(vec![enqueue(0, "j0"), reserve(10, "w0", "a", 60)]);
    value["horizonMs"] = json!(20);
    let state = finish_source(value, 256);
    assert_eq!(state.status, Status::Horizon);
    assert_eq!(state.pending_events[0].at_ms, 70);
    assert!(matches!(state.calls[0], CallState::Pending { .. }));
    assert_eq!(state.counters.reservations, 0);
    assert!(!state.pass);
}

#[test]
fn every_chunk_and_cursor_preserves_replay_and_private_source_binding() {
    let value = source(vec![
        enqueue(0, "j0"),
        reserve(1, "w0", "a", 0),
        callback(2, "fail", "w0", "a"),
        reserve(12, "w1", "b", 0),
        callback(13, "complete", "w1", "b"),
    ]);
    let (source, selection) = parsed(value.clone());
    let mut baseline = Script::new(Arc::clone(&source), selection.clone()).unwrap();
    let mut states = vec![baseline.snapshot()];
    while baseline.step(1).unwrap() != 0 {
        states.push(baseline.snapshot());
    }
    let expected = baseline.snapshot();
    assert!(expected.pass);
    assert_eq!(baseline.trace(), expected.trace);
    for chunk in 1..=256 {
        assert_eq!(finish(&mut open(value.clone()), chunk), expected);
    }
    for (index, saved) in states.iter().enumerate() {
        assert_eq!(&baseline.scrub(saved.cursor).unwrap(), saved);
        let mut restored = Script::restore(Arc::clone(&source), selection.clone(), saved).unwrap();
        assert_eq!(&restored.snapshot(), saved);
        if let Some(next) = states.get(index + 1) {
            assert_eq!(restored.step(1), Ok(1));
            assert_eq!(&restored.snapshot(), next);
        }
        assert_eq!(finish(&mut restored, 1), expected);
    }
    assert_eq!(baseline.snapshot(), expected);
    assert_eq!(baseline.scrub(expected.cursor + 1), Err(Error::Replay));
    let mut bad = expected.clone();
    bad.counters.completed += 1;
    assert!(matches!(
        Script::restore(Arc::clone(&source), selection.clone(), &bad),
        Err(Error::Replay)
    ));
    let mut different = value.clone();
    different["policy"]["capacityJobs"]["max"] = json!(255);
    let (different, same_selection) = parsed(different);
    assert!(matches!(
        Script::restore(different, same_selection, &expected),
        Err(Error::Replay)
    ));
    let mut different_selection = selection;
    different_selection.settings.capacity_jobs -= 1;
    assert!(matches!(
        Script::restore(source, different_selection, &expected),
        Err(Error::Replay)
    ));
}

#[test]
fn exact_event_bound_counts_reserved_commits_and_all_possible_deadlines() {
    let mut value = source(
        (0..2048)
            .map(|i| reserve(0, "w0", &format!("r{i}"), 0))
            .collect(),
    );
    value["expected"]["completed"] = json!([]);
    let state = finish(&mut open(value), 256);
    assert!(state.pass);
    assert_eq!(state.cursor, 4096); // Empty reserves generate no lease or retry event.
    let mut value = source(
        (0..2049)
            .map(|i| reserve(0, "w0", &format!("r{i}"), 0))
            .collect(),
    );
    value["expected"]["completed"] = json!([]);
    let (source, selection) = parsed(value);
    assert!(matches!(
        Script::new(source, selection),
        Err(Error::EventLimit)
    ));
}

#[test]
fn unsafe_repeated_failure_retries_are_in_the_preflight_bound() {
    let mut ops = vec![enqueue(0, "j0"), reserve(0, "w0", "a", 0)];
    for i in 0..4094 {
        ops.push(callback(i + 1, "fail", "w0", "a"));
    }
    let mut value = source(ops);
    value["horizonMs"] = json!(5000);
    value["defaults"]["completionMode"] = json!("jobId");
    let (source, selection) = parsed(value);
    assert!(matches!(
        Script::new(source, selection),
        Err(Error::EventLimit)
    ));
}

#[test]
fn twelve_job_combined_work_has_exact_retries_capacity_and_terminal_sets() {
    let mut ops = Vec::new();
    for j in 0..4 {
        ops.push(enqueue(0, &format!("j{j}")));
    }
    ops.push(enqueue(0, "j4")); // A real rejected burst, retried later by source.
    for j in 0..4 {
        ops.push(reserve(1, &format!("w{j}"), &format!("r{j}"), 0));
    }
    for j in 0..4 {
        ops.push(callback(2, "complete", &format!("w{j}"), &format!("r{j}")));
    }
    for j in 4..8 {
        ops.push(enqueue(3, &format!("j{j}")));
    }
    for j in 4..8 {
        ops.push(reserve(4, &format!("w{}", j - 4), &format!("r{j}"), 0));
    }
    for j in 4..8 {
        ops.push(callback(
            5,
            if j == 5 { "fail" } else { "complete" },
            &format!("w{}", j - 4),
            &format!("r{j}"),
        ));
    }
    ops.push(reserve(6, "w1", "retry5", 0));
    ops.push(callback(7, "complete", "w1", "retry5"));
    for j in 8..12 {
        ops.push(enqueue(8, &format!("j{j}")));
    }
    for j in 8..12 {
        ops.push(reserve(9, &format!("w{}", j - 8), &format!("r{j}"), 0));
    }
    for j in 8..12 {
        ops.push(callback(
            10,
            if j >= 10 { "fail" } else { "complete" },
            &format!("w{}", j - 8),
            &format!("r{j}"),
        ));
    }
    for attempt in 2..=3 {
        for j in 10..12 {
            ops.push(reserve(
                7 + 2 * attempt,
                &format!("w{}", j - 8),
                &format!("retry{j}-{attempt}"),
                0,
            ));
        }
        for j in 10..12 {
            ops.push(callback(
                8 + 2 * attempt,
                "fail",
                &format!("w{}", j - 8),
                &format!("retry{j}-{attempt}"),
            ));
        }
    }
    let mut value = source(ops);
    value["jobs"] = json!((0..12).map(|j| format!("j{j}")).collect::<Vec<_>>());
    value["bindings"]["workerIds"] = json!(["w0", "w1", "w2", "w3"]);
    value["defaults"]["activeWorkers"] = json!(4);
    value["policy"]["activeWorkers"]["max"] = json!(4);
    value["defaults"]["capacityJobs"] = json!(4);
    value["defaults"]["retryDelayMs"] = json!(1);
    value["expected"] = json!({"completed":(0..10).map(|j|format!("j{j}")).collect::<Vec<_>>(),"deadLetters":["j10","j11"]});
    let state = finish(&mut open(value), 1);
    assert!(state.pass);
    assert_eq!(
        state.counters,
        Counters {
            enqueued: 12,
            reservations: 17,
            completed: 10,
            failures: 7,
            expirations: 0,
            retries_ready: 5,
            dead_letters: 2,
            lost: 0
        }
    );
    assert_eq!(
        state
            .trace
            .iter()
            .filter(|row| row.outcome == Outcome::Rejected(Rejection::QueueFull))
            .count(),
        1
    );
}

#[test]
fn safe_script_matches_the_fixed_state_core_after_real_retry_and_expiry() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        enqueue(0, "j1"),
        reserve(1, "w0", "a", 0),
        reserve(1, "w1", "b", 0),
        callback(2, "fail", "w0", "a"),
        reserve(12, "w1", "c", 0),
        callback(13, "complete", "w1", "c"),
        reserve(71, "w0", "d", 0),
        callback(72, "complete", "w0", "d"),
    ]);
    value["expected"]["completed"] = json!(["j0", "j1"]);
    let state = finish(&mut open(value), 1);
    assert!(state.pass);
    let definition = Arc::new(
        state::Definition::new(
            state::Config {
                capacity: 8,
                visibility_ms: 60,
                max_attempts: 3,
                retry_delay_ms: 10,
                horizon_ms: 1000,
                max_commands: 4096,
                max_transitions: 8192,
            },
            vec!["j0".into(), "j1".into()],
            vec!["w0".into(), "w1".into()],
        )
        .unwrap(),
    );
    let mut core = state::Queue::new(definition);
    core.enqueue(state::JobId(0)).unwrap();
    core.enqueue(state::JobId(1)).unwrap();
    core.advance_to(1).unwrap();
    let state::Outcome::Reserved(a) = core.reserve(state::WorkerId(0)).unwrap() else {
        panic!()
    };
    core.reserve(state::WorkerId(1)).unwrap();
    core.advance_to(2).unwrap();
    core.fail(a).unwrap();
    core.advance_to(12).unwrap();
    let state::Outcome::Reserved(c) = core.reserve(state::WorkerId(1)).unwrap() else {
        panic!()
    };
    core.advance_to(13).unwrap();
    core.complete(c).unwrap();
    core.advance_to(71).unwrap();
    let state::Outcome::Reserved(d) = core.reserve(state::WorkerId(0)).unwrap() else {
        panic!()
    };
    core.advance_to(72).unwrap();
    core.complete(d).unwrap();
    let expected = core.counters();
    assert_eq!(
        state.counters,
        Counters {
            enqueued: expected.enqueued,
            reservations: expected.reservations,
            completed: expected.completed,
            failures: expected.failures,
            expirations: expected.expirations,
            retries_ready: expected.retries_ready,
            dead_letters: expected.dead_letters,
            lost: 0
        }
    );
    for (script, core) in state.jobs.iter().zip(core.jobs()) {
        assert_eq!(script.attempts, core.attempts);
    }
}

#[test]
fn invalid_steps_and_invalid_selected_source_leave_inputs_unchanged() {
    let value = source(vec![enqueue(0, "j0")]);
    let mut script = open(value.clone());
    let before = script.snapshot();
    assert_eq!(script.step(0), Err(Error::StepLimit));
    assert_eq!(script.step(257), Err(Error::StepLimit));
    assert_eq!(script.snapshot(), before);
    let (mut source, mut selection) = parsed(value);
    selection.settings.capacity_jobs = 0;
    assert!(matches!(
        Script::new(Arc::clone(&source), selection),
        Err(Error::Source)
    ));
    Arc::make_mut(&mut source).operations[0].at_ms = 1001;
    let selection = WorkQueueSelection {
        settings: source.defaults.clone(),
    };
    assert!(matches!(Script::new(source, selection), Err(Error::Source)));
}

#[test]
fn a_later_captured_attempt_cannot_skip_a_generation_after_stale_rollback() {
    let mut value = source(vec![
        enqueue(0, "j0"),
        reserve(0, "w0", "old", 10),
        reserve(1, "w1", "first", 0),
        callback(2, "fail", "w1", "first"),
        reserve(3, "w1", "second", 0),
        callback(4, "fail", "w1", "second"),
        reserve(5, "w1", "third", 7),
        callback(13, "complete", "w1", "third"),
    ]);
    value["defaults"]["reservationMode"] = json!("readThenWrite");
    value["defaults"]["retryDelayMs"] = json!(0);
    let state = finish(&mut open(value), 1);
    let rolled_back = state
        .trace
        .iter()
        .find(|row| row.event.kind == EventKind::Commit(0))
        .unwrap();
    assert!(matches!(
        rolled_back.outcome,
        Outcome::Reserved(state::Receipt { attempt: 1, .. })
    ));
    let skipped = state
        .trace
        .iter()
        .find(|row| row.event.kind == EventKind::Commit(3))
        .unwrap();
    assert!(matches!(
        skipped.outcome,
        Outcome::Reserved(state::Receipt { attempt: 3, .. })
    ));
    assert_eq!(
        skipped.witnesses.0 & Witnesses::ATTEMPT_ORDER,
        Witnesses::ATTEMPT_ORDER
    );
    assert_eq!(state.counters.reservations, 4);
    assert!(!state.pass);
}

#[test]
fn successful_steps_allocate_nothing_with_deadlines_rejections_and_unsafe_writes() {
    for mode in 0..3 {
        let mut value = source(vec![
            enqueue(0, "j0"),
            enqueue(0, "j1"),
            reserve(1, "w0", "a", 1),
            reserve(1, "w1", "b", 1),
            callback(3, "fail", "w1", "b"),
            reserve(72, "w0", "c", 0),
            callback(72, "complete", "w0", "a"),
            callback(73, "complete", "w0", "c"),
        ]);
        value["defaults"]["capacityJobs"] = json!(1);
        if mode == 1 {
            value["defaults"]["reservationMode"] = json!("readThenWrite");
        }
        if mode == 2 {
            value["defaults"]["completionMode"] = json!("jobId");
        }
        for chunk in [1, 256] {
            let mut script = open(value.clone());
            ALLOCATIONS.with(|count| count.set(0));
            COUNT_ACTIVE.with(|active| active.set(true));
            let result = (|| -> std::result::Result<(), Error> {
                while script.step(chunk)? != 0 {}
                Ok(())
            })();
            COUNT_ACTIVE.with(|active| active.set(false));
            assert_eq!(result, Ok(()));
            assert_eq!(ALLOCATIONS.with(|count| count.get()), 0);
            let state = script.snapshot();
            assert_eq!(outcome(&state, 1), Outcome::Rejected(Rejection::QueueFull));
            if mode == 0 {
                assert_eq!(state.counters.expirations, 1);
                assert_eq!(state.counters.retries_ready, 1);
            } else {
                assert!(state.trace.iter().any(|row| row.witnesses.0 != 0));
            }
        }
    }
}
