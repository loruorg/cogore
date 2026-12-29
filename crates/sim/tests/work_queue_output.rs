#![cfg(feature = "labs")]
#[path = "../src/labs/work_queue/output.rs"]
mod output;
#[allow(dead_code)]
#[path = "../src/labs/work_queue/script.rs"]
mod script;
#[allow(dead_code)]
#[path = "../src/labs/work_queue/state.rs"]
mod state;

use cogore_content::work_queue::{WorkQueueSelection, WorkQueueSpec};
use output::*;
use serde_json::{Value, json};
use std::sync::Arc;

fn source() -> Value {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/work-queue-json.json"
    ))
    .unwrap();
    let mut value = corpus["spec"].clone();
    value["expected"]["deadLetters"] = json!([]);
    value
}
fn open(value: &Value) -> (Arc<WorkQueueSpec>, WorkQueueSelection, script::Script) {
    let spec = Arc::new(WorkQueueSpec::parse_json(value.to_string().as_bytes()).unwrap());
    let selection = WorkQueueSelection {
        settings: spec.defaults.clone(),
    };
    let script = script::Script::new(Arc::clone(&spec), selection.clone()).unwrap();
    (spec, selection, script)
}
fn finish(script: &mut script::Script) {
    while script.step(256).unwrap() != 0 {}
}

#[test]
fn each_cursor_has_exact_named_jobs_receipts_counters_and_replay() {
    let (source, selection, mut script) = open(&source());
    let mut saved = Vec::new();
    loop {
        let before = script.snapshot();
        let result = view(&source, &selection.settings, before.clone());
        assert_eq!(result.cursor, before.cursor);
        assert_eq!(result.metrics.reservations, before.counters.reservations);
        assert_eq!(result.metrics.completed, before.counters.completed);
        assert_eq!(result.jobs[0].id.as_str(), "first");
        assert_eq!(result.jobs[1].id.as_str(), "poison");
        assert!(matches!(
            result.jobs[1].state,
            WorkQueueJobState::NotEnqueued {}
        ));
        assert_eq!(result.calls[0].id.as_str(), "call-0");
        assert_eq!(result.calls[0].worker_id.as_str(), "w0");
        assert_eq!(result.trace.len(), before.cursor as usize);
        for row in &result.trace {
            if let WorkQueueOutcome::Reserved { receipt } = &row.outcome {
                assert_eq!(receipt.job_id.as_str(), "first");
                assert_eq!(receipt.worker_id.as_str(), "w0");
                assert_eq!(receipt.attempt, 1);
            }
        }
        assert_eq!(
            serde_json::to_value(&result).unwrap()["modelVersion"],
            "work-queue/1"
        );
        saved.push(result);
        if script.step(1).unwrap() == 0 {
            break;
        }
    }
    let end = view(&source, &selection.settings, script.snapshot());
    assert!(end.pass);
    assert_eq!(end.status, WorkQueueRunStatus::Exhausted);
    assert_eq!(end.time_ms, 20);
    assert_eq!(
        end.metrics,
        WorkQueueMetrics {
            enqueued: 1,
            reservations: 1,
            completed: 1,
            ..Default::default()
        }
    );
    assert!(matches!(
        end.jobs[0].state,
        WorkQueueJobState::Completed { at_ms: 20, .. }
    ));
    for expected in saved {
        assert_eq!(
            view(
                &source,
                &selection.settings,
                script.scrub(expected.cursor).unwrap()
            ),
            expected
        );
    }
}

#[test]
fn unsafe_overlap_keeps_both_real_receipts_and_names_its_commit() {
    let mut value = source();
    value["defaults"]["reservationMode"] = json!("readThenWrite");
    value["operations"] = json!([
        {"id":"e","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
        {"id":"a","atMs":1,"action":{"kind":"reserve","workerId":"w0","reservationId":"first-call","commitDelayMs":1}},
        {"id":"b","atMs":1,"action":{"kind":"reserve","workerId":"w1","reservationId":"second-call","commitDelayMs":1}},
        {"id":"c","atMs":3,"action":{"kind":"complete","workerId":"w1","reservationId":"second-call"}}
    ]);
    let (source, selected, mut script) = open(&value);
    finish(&mut script);
    let result = view(&source, &selected.settings, script.snapshot());
    assert!(!result.pass);
    assert_eq!(result.metrics.reservations, 2);
    assert!(matches!(
        result.calls[0].state,
        WorkQueueCallState::Issued { .. }
    ));
    assert!(matches!(
        result.calls[1].state,
        WorkQueueCallState::Issued { .. }
    ));
    let issue = result
        .trace
        .iter()
        .find(|row| row.violations.contains(&WorkQueueViolation::Overlap))
        .unwrap();
    assert!(
        matches!(&issue.event.action, WorkQueueEventAction::Commit { reservation_id, worker_id }
        if reservation_id.as_str()=="second-call" && worker_id.as_str()=="w1")
    );
    assert_eq!(
        issue.violations,
        [
            WorkQueueViolation::Overlap,
            WorkQueueViolation::AttemptOrder
        ]
    );
}

#[test]
fn horizon_keeps_pending_commit_and_paused_inactive_worker_state() {
    let mut value = source();
    value["horizonMs"] = json!(20);
    value["defaults"]["activeWorkers"] = json!(1);
    value["operations"] = json!([
        {"id":"e","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
        {"id":"start","atMs":1,"action":{"kind":"reserve","workerId":"w0","reservationId":"late","commitDelayMs":60}},
        {"id":"pause","atMs":2,"action":{"kind":"pauseWorker","workerId":"w0","durationMs":60}},
        {"id":"inactive","atMs":3,"action":{"kind":"reserve","workerId":"w1","reservationId":"off","commitDelayMs":0}}
    ]);
    let (source, selected, mut script) = open(&value);
    finish(&mut script);
    let result = view(&source, &selected.settings, script.snapshot());
    assert_eq!(result.status, WorkQueueRunStatus::Horizon);
    assert_eq!(result.time_ms, 20);
    assert!(!result.pass);
    assert_eq!(result.pending_events[0].at_ms, 61);
    assert!(
        matches!(&result.pending_events[0].action, WorkQueueEventAction::Commit { reservation_id, .. } if reservation_id.as_str()=="late")
    );
    assert_eq!(result.workers[0].paused_until_ms, 62);
    assert!(result.workers[0].active);
    assert!(!result.workers[1].active);
    assert!(matches!(
        result.calls[1].state,
        WorkQueueCallState::Rejected {
            reason: WorkQueueRejection::Inactive
        }
    ));
}

#[test]
fn expiry_retry_and_dead_letters_keep_distinct_outcomes_and_exact_counts() {
    let mut value = source();
    value["defaults"]["maxAttempts"] = json!(2);
    value["defaults"]["visibilityTimeoutMs"] = json!(1);
    value["defaults"]["retryDelayMs"] = json!(0);
    value["expected"] = json!({"completed":[],"deadLetters":["first"]});
    value["operations"] = json!([
        {"id":"e","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
        {"id":"a","atMs":0,"action":{"kind":"reserve","workerId":"w0","reservationId":"a","commitDelayMs":0}},
        {"id":"b","atMs":1,"action":{"kind":"reserve","workerId":"w1","reservationId":"b","commitDelayMs":0}}
    ]);
    let (source, selected, mut script) = open(&value);
    finish(&mut script);
    let result = view(&source, &selected.settings, script.snapshot());
    assert!(result.pass);
    assert_eq!(result.metrics.expirations, 2);
    assert_eq!(result.metrics.retries_ready, 1);
    assert_eq!(result.metrics.dead_letters, 1);
    assert_eq!(result.jobs[0].attempts, 2);
    assert!(matches!(
        result.jobs[0].state,
        WorkQueueJobState::DeadLetter { at_ms: 2, .. }
    ));
    assert!(result.trace.iter().any(|row| matches!(
        row.event.action,
        WorkQueueEventAction::Retry { .. }
    ) && matches!(
        row.outcome,
        WorkQueueOutcome::RetryReady {}
    )));
    assert!(result.trace.iter().any(|row| matches!(
        row.event.action,
        WorkQueueEventAction::Expiry { .. }
    ) && matches!(
        row.outcome,
        WorkQueueOutcome::Expired {}
    )));
}

#[test]
fn full8192_event_trace_and_long_names_stay_within_the_serialized_output_bound() {
    let mut value = source();
    let job_name = |i: usize| format!("job-{i:060}");
    value["jobs"] = json!((0..256).map(job_name).collect::<Vec<_>>());
    value["defaults"]["capacityJobs"] = json!(256);
    value["defaults"]["maxAttempts"] = json!(16);
    value["defaults"]["visibilityTimeoutMs"] = json!(1);
    value["defaults"]["retryDelayMs"] = json!(0);
    value["horizonMs"] = json!(600000);
    value["expected"] = json!({"completed":[],"deadLetters":[]});
    let mut operations:Vec<_>=(0..256).map(|i|json!({"id":format!("enq-{i:060}"),"atMs":0,"action":{"kind":"enqueue","jobId":job_name(i)}})).collect();
    for i in 0..1984 {
        operations.push(json!({"id":format!("res-{i:060}"),"atMs":i*2+1,
            "action":{"kind":"reserve","workerId":if i%2==0 {"w0"} else {"w1"},"reservationId":format!("get-{i:060}"),"commitDelayMs":0}}));
    }
    value["operations"] = json!(operations);
    let (source, selected, mut script) = open(&value);
    finish(&mut script);
    let result = view(&source, &selected.settings, script.snapshot());
    assert_eq!(result.cursor, 8192);
    assert_eq!(result.trace.len(), 8192);
    assert_eq!(result.calls.len(), 1984);
    assert_eq!(result.jobs.len(), 256);
    assert_eq!(result.metrics.reservations, 1984);
    assert_eq!(result.metrics.expirations, 1984);
    assert_eq!(result.metrics.retries_ready, 1984);
    assert!(!result.pass); // All work is still ready when the authored calls end.
    let bytes = serde_json::to_vec(&result).unwrap();
    assert!(bytes.len() < 32 * 1024 * 1024, "{} bytes", bytes.len());
}

#[test]
fn output_schema_bounds_all_integers_and_closes_each_record() {
    let schema = serde_json::to_value(schemars::schema_for!(WorkQueueResult)).unwrap();
    fn walk(value: &Value, path: &str) {
        match value {
            Value::Object(map) => {
                let integer = map.get("type").is_some_and(|kind| {
                    kind == "integer"
                        || kind
                            .as_array()
                            .is_some_and(|kinds| kinds.contains(&json!("integer")))
                });
                if integer {
                    assert!(
                        map.get("minimum").is_some_and(Value::is_number),
                        "{path}: minimum"
                    );
                    assert!(
                        map.get("maximum").is_some_and(Value::is_number),
                        "{path}: maximum"
                    );
                    assert_eq!(
                        map.get("x-rejectNegativeZero"),
                        Some(&json!(true)),
                        "{path}: negative zero"
                    );
                }
                if map.contains_key("properties") {
                    assert_eq!(
                        map.get("additionalProperties"),
                        Some(&json!(false)),
                        "{path}: closed record"
                    );
                }
                for (key, child) in map {
                    walk(child, &format!("{path}/{key}"));
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    walk(child, &format!("{path}/{index}"));
                }
            }
            _ => {}
        }
    }
    walk(&schema, "result");
    let defs = &schema["$defs"];
    assert_eq!(
        defs["WorkQueueEvent"]["properties"]["serial"]["maximum"],
        4095
    );
    assert_eq!(
        defs["WorkQueueMetrics"]["properties"]["enqueued"]["maximum"],
        256
    );
    assert_eq!(
        defs["WorkQueueMetrics"]["properties"]["completed"]["maximum"],
        8192
    );
    assert_eq!(
        defs["WorkQueueJobResult"]["properties"]["acceptedOrder"]["maximum"],
        255
    );
    let pending = defs["WorkQueueCallState"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["properties"]["kind"]["const"] == "pending")
        .unwrap();
    assert_eq!(pending["properties"].as_object().unwrap().len(), 2);
    assert!(pending["properties"]["candidate"].is_object());
}
