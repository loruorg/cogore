#![cfg(feature = "labs")]
#[allow(dead_code)]
#[path = "../src/labs/work_queue/script.rs"]
mod script;
#[allow(dead_code)]
#[path = "../src/labs/work_queue/state.rs"]
mod state;
#[path = "../src/labs/work_queue/workload.rs"]
mod workload;

use cogore_content::{
    Event,
    work_queue::{WorkQueueAction, WorkQueueId, WorkQueueSelection, WorkQueueSpec},
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc};

fn source(operations: Value) -> WorkQueueSpec {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/work-queue-json.json"
    ))
    .unwrap();
    let mut value = corpus["spec"].clone();
    value["operations"] = operations;
    value["expected"]["deadLetters"] = json!([]);
    WorkQueueSpec::parse_json(value.to_string().as_bytes()).unwrap()
}
fn competing() -> WorkQueueSpec {
    source(json!([
        {"id":"e","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
        {"id":"a","atMs":1,"action":{"kind":"reserve","workerId":"w0","reservationId":"a","commitDelayMs":0}},
        {"id":"b","atMs":1,"action":{"kind":"reserve","workerId":"w1","reservationId":"b","commitDelayMs":0}},
        {"id":"ca","atMs":2,"action":{"kind":"complete","workerId":"w0","reservationId":"a"}},
        {"id":"cb","atMs":2,"action":{"kind":"complete","workerId":"w1","reservationId":"b"}}
    ]))
}
fn fault(at: f64, worker: &str, duration: f64) -> Event {
    Event::Fail {
        at,
        part: Some(worker.into()),
        zone: None,
        duration: Some(duration),
    }
}
fn run(source: WorkQueueSpec) -> script::Snapshot {
    let selected = WorkQueueSelection {
        settings: source.defaults.clone(),
    };
    let mut run = script::Script::new(Arc::new(source), selected).unwrap();
    while run.step(256).unwrap() != 0 {}
    run.snapshot()
}

#[test]
fn seed_zero_is_exact_source_and_errors_never_change_it() {
    let source = competing();
    let original = serde_json::to_vec(&source).unwrap();
    assert_eq!(workload::derive(&source, 0, &[]).unwrap(), source);
    assert!(workload::derive(&source, 7, &[fault(0.0, "queue", 1.0)]).is_err());
    assert_eq!(serde_json::to_vec(&source).unwrap(), original);
    let mut invalid = source.clone();
    invalid.schema = 2;
    assert!(workload::derive(&invalid, 0, &[]).is_err());
    assert_eq!(invalid.schema, 2);
}

#[test]
fn seed_order_is_repeatable_and_changes_a_real_competing_owner() {
    let source = competing();
    let original = source.clone();
    let mut owners = BTreeSet::new();
    for seed in 0..32 {
        let derived = workload::derive(&source, seed, &[]).unwrap();
        assert_eq!(derived, workload::derive(&source, seed, &[]).unwrap());
        assert_eq!(derived.operations[0], source.operations[0]);
        assert_eq!(&derived.operations[3..], &source.operations[3..]);
        let end = run(derived);
        assert!(end.pass);
        assert_eq!(end.counters.reservations, 1);
        let state::Receipt { worker, .. } = match end.jobs[0].state {
            script::JobState::Completed { receipt, .. } => receipt,
            _ => panic!("The winning worker must complete the job."),
        };
        owners.insert(worker.0);
    }
    assert_eq!(owners, BTreeSet::from([0, 1]));
    assert_eq!(source, original);
    assert_eq!(
        workload::derive(&source, u64::MAX, &[]).unwrap(),
        workload::derive(&source, u64::MAX, &[]).unwrap()
    );
}

#[test]
fn only_contiguous_same_time_reserve_runs_move() {
    let mut value = serde_json::to_value(competing()).unwrap();
    let first = value["operations"][1].clone();
    let second = value["operations"][2].clone();
    let mut third = first.clone();
    third["id"] = json!("c");
    third["action"]["reservationId"] = json!("c");
    let mut fourth = second.clone();
    fourth["id"] = json!("d");
    fourth["action"]["reservationId"] = json!("d");
    let mut later = first.clone();
    later["id"] = json!("later");
    later["atMs"] = json!(3);
    later["action"]["reservationId"] = json!("later");
    value["operations"] = json!([
        value["operations"][0],first,second,
        {"id":"barrier","atMs":1,"action":{"kind":"enqueue","jobId":"poison"}},
        third,fourth,value["operations"][3],value["operations"][4],later
    ]);
    let source = WorkQueueSpec::parse_json(value.to_string().as_bytes()).unwrap();
    for seed in [1, 2, 3, u64::MAX] {
        let derived = workload::derive(&source, seed, &[]).unwrap();
        for index in [0, 3, 6, 7, 8] {
            assert_eq!(derived.operations[index], source.operations[index]);
        }
        for range in [1..3, 4..6] {
            let names = |ops: &[cogore_content::work_queue::WorkQueueOperation]| {
                ops.iter()
                    .map(|op| op.id.as_str().to_owned())
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(
                names(&derived.operations[range.clone()]),
                names(&source.operations[range])
            );
        }
        for op in &derived.operations {
            assert_eq!(
                op,
                source
                    .operations
                    .iter()
                    .find(|old| old.id == op.id)
                    .unwrap()
            );
        }
        let mut protected = derived;
        protected.operations = source.operations.clone();
        assert_eq!(protected, source);
    }
}

#[test]
fn versioned_blake3_order_uses_original_indices_and_explicit_integer_bytes() {
    let source = competing();
    for seed in [1_u64, 256, u64::MAX] {
        let key = |index: u32| {
            let mut bytes = b"cogore/work-queue/reserve-order/v1\0".to_vec();
            bytes.extend(seed.to_le_bytes());
            bytes.extend(index.to_le_bytes());
            (*blake3::hash(&bytes).as_bytes(), index)
        };
        let mut indices = [1_u32, 2];
        indices.sort_unstable_by_key(|index| key(*index));
        let derived = workload::derive(&source, seed, &[]).unwrap();
        assert_eq!(
            derived.operations[1],
            source.operations[indices[0] as usize]
        );
        assert_eq!(
            derived.operations[2],
            source.operations[indices[1] as usize]
        );
    }
}

#[test]
fn faults_sort_by_time_then_event_order_before_authored_work() {
    let source = competing();
    let events = [
        fault(0.001, "w1", 0.002),
        fault(0.0, "w0", 0.001),
        fault(0.001, "w0", 0.003),
    ];
    let derived = workload::derive(&source, 0, &events).unwrap();
    let at_one: Vec<_> = derived
        .operations
        .iter()
        .filter(|op| op.at_ms == 1)
        .collect();
    assert!(
        matches!(&at_one[0].action,WorkQueueAction::PauseWorker{worker_id,duration_ms:2} if worker_id.as_str()=="w1")
    );
    assert!(
        matches!(&at_one[1].action,WorkQueueAction::PauseWorker{worker_id,duration_ms:3} if worker_id.as_str()=="w0")
    );
    assert_eq!(at_one[2], &source.operations[1]);
    assert_eq!(at_one[3], &source.operations[2]);
    assert!(matches!(
        derived.operations[0].action,
        WorkQueueAction::PauseWorker { .. }
    ));
    assert_eq!(derived.operations[1], source.operations[0]);
    let end = run(derived);
    assert_eq!(end.counters.reservations, 0);
    assert_eq!(end.paused_until, [4, 3]);
}

#[test]
fn pause_is_half_open_and_same_time_failure_precedes_reserve() {
    let source = source(json!([
        {"id":"e","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
        {"id":"a","atMs":5,"action":{"kind":"reserve","workerId":"w0","reservationId":"a","commitDelayMs":0}},
        {"id":"b","atMs":6,"action":{"kind":"reserve","workerId":"w0","reservationId":"b","commitDelayMs":0}},
        {"id":"c","atMs":7,"action":{"kind":"reserve","workerId":"w0","reservationId":"c","commitDelayMs":0}},
        {"id":"cc","atMs":8,"action":{"kind":"complete","workerId":"w0","reservationId":"c"}}
    ]));
    let end = run(workload::derive(&source, 0, &[fault(0.005, "w0", 0.002)]).unwrap());
    assert!(end.pass);
    assert_eq!(end.counters.reservations, 1);
    for call in &end.calls[..2] {
        assert_eq!(
            *call,
            script::CallState::Rejected(script::Rejection::Paused)
        );
    }
    assert!(matches!(
        end.calls[2],
        script::CallState::Issued { at_ms: 7, .. }
    ));
    assert_eq!(
        end.trace
            .iter()
            .find(|row| row.event.at_ms == 5)
            .unwrap()
            .outcome,
        script::Outcome::Paused
    );
}

#[test]
fn generated_ids_do_not_collide_and_future_pause_end_is_retained() {
    let mut source = competing();
    source.operations[0].id = WorkQueueId::new("wq-fault-v1-0-0").unwrap();
    source.operations[1].id = WorkQueueId::new("wq-fault-v1-0-1").unwrap();
    let derived = workload::derive(&source, 0, &[fault(1.0, "w0", 60.0)]).unwrap();
    assert_eq!(
        derived.operations.last().unwrap().id.as_str(),
        "wq-fault-v1-0-2"
    );
    assert_eq!(
        derived
            .operations
            .iter()
            .map(|op| op.id.as_str())
            .collect::<BTreeSet<_>>()
            .len(),
        derived.operations.len()
    );
    let end = run(derived);
    assert_eq!(end.now_ms, 1000);
    assert_eq!(end.paused_until[0], 61000);
}

#[test]
fn exact_combined_operation_bound_precedes_script_expansion() {
    let mut source = competing();
    let enqueue = source.operations[0].clone();
    source.operations = (0..4095)
        .map(|i| {
            let mut op = enqueue.clone();
            op.id = WorkQueueId::new(format!("op-{i}")).unwrap();
            op
        })
        .collect();
    let derived = workload::derive(&source, 0, &[fault(0.0, "w0", 0.001)]).unwrap();
    assert_eq!(derived.operations.len(), 4096);
    assert!(
        workload::derive(
            &source,
            0,
            &[fault(0.0, "w0", 0.001), fault(0.0, "w1", 0.001)]
        )
        .is_err()
    );
    source.operations.push({
        let mut op = enqueue;
        op.id = WorkQueueId::new("last").unwrap();
        op
    });
    assert!(workload::derive(&source, 0, &[]).is_ok());
    assert!(workload::derive(&source, 0, &[fault(0.0, "w0", 0.001)]).is_err());
}

#[test]
fn failure_time_and_duration_are_exact_bounded_milliseconds() {
    let source = competing();
    for at in [0.0, 0.001, 1.0] {
        for duration in [0.001, 60.0] {
            assert!(workload::derive(&source, 0, &[fault(at, "w0", duration)]).is_ok());
        }
    }
    for at in [
        -0.0,
        -1.0,
        0.0005,
        1.000001,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
    ] {
        assert!(
            workload::derive(&source, 0, &[fault(at, "w0", 0.001)]).is_err(),
            "at={at}"
        );
    }
    for duration in [
        -0.0,
        0.0,
        -1.0,
        0.0005,
        60.001,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
    ] {
        assert!(
            workload::derive(&source, 0, &[fault(0.0, "w0", duration)]).is_err(),
            "duration={duration}"
        );
    }
}

#[test]
fn milliseconds_require_the_exact_seconds_round_trip() {
    let mut source = competing();
    source.horizon_ms = 2_000;
    // This canonical seconds value does not have an integral f64 product.
    assert_ne!(1.001_f64 * 1000.0, 1001.0);
    let derived = workload::derive(&source, 0, &[fault(1.001, "w0", 1.001)]).unwrap();
    let pause = derived.operations.last().unwrap();
    assert_eq!(pause.at_ms, 1001);
    assert!(matches!(
        pause.action,
        WorkQueueAction::PauseWorker {
            duration_ms: 1001,
            ..
        }
    ));

    // This adjacent value has an integral product but is not canonical43ms.
    let adjacent = f64::from_bits(0.043_f64.to_bits() + 1);
    assert_eq!(adjacent * 1000.0, 43.0);
    assert_ne!(adjacent, 43.0 / 1000.0);
    assert!(workload::derive(&source, 0, &[fault(adjacent, "w0", 0.001)]).is_err());
    assert!(workload::derive(&source, 0, &[fault(0.0, "w0", adjacent)]).is_err());
    assert!(workload::derive(&source, 0, &[fault(0.043, "w0", 0.043)]).is_ok());
}

#[test]
fn only_explicit_bound_worker_failures_are_supported() {
    let source = competing();
    let events = [
        Event::Recover {
            at: 0.0,
            part: Some("w0".into()),
            zone: None,
        },
        Event::Cut {
            at: 0.0,
            connection: "link".into(),
            duration: Some(1.0),
        },
        Event::Slow {
            at: 0.0,
            part: "w0".into(),
            factor: 2.0,
            duration: 1.0,
        },
        Event::Fail {
            at: 0.0,
            part: None,
            zone: None,
            duration: Some(1.0),
        },
        Event::Fail {
            at: 0.0,
            part: Some("w0".into()),
            zone: Some("zone".into()),
            duration: Some(1.0),
        },
        Event::Fail {
            at: 0.0,
            part: Some("w0".into()),
            zone: None,
            duration: None,
        },
        fault(0.0, "producer", 1.0),
        fault(0.0, "queue", 1.0),
        fault(0.0, "w0-extra", 1.0),
    ];
    for event in events {
        assert!(workload::derive(&source, 0, &[event]).is_err());
    }
    let mut source = source;
    source.defaults.active_workers = 1;
    let end = run(workload::derive(&source, 0, &[fault(0.0, "w1", 0.001)]).unwrap());
    assert_eq!(end.paused_until[1], 0);
    assert!(
        end.trace
            .iter()
            .any(|row| row.outcome == script::Outcome::Rejected(script::Rejection::Inactive))
    );
}

#[test]
fn script_still_enforces_the_expanded_event_bound_after_derivation() {
    let mut source = competing();
    let mut operations = Vec::new();
    for index in 0..2049 {
        let mut op = source.operations[1].clone();
        op.id = WorkQueueId::new(format!("op-{index}")).unwrap();
        if let WorkQueueAction::Reserve { reservation_id, .. } = &mut op.action {
            *reservation_id = WorkQueueId::new(format!("call-{index}")).unwrap();
        }
        operations.push(op);
    }
    source.operations = operations;
    let derived = workload::derive(&source, 3, &[]).unwrap();
    let selected = WorkQueueSelection {
        settings: derived.defaults.clone(),
    };
    assert!(matches!(
        script::Script::new(Arc::new(derived), selected),
        Err(script::Error::EventLimit)
    ));
}
