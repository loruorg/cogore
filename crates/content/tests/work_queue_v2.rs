#![cfg(feature = "lab-codec")]
use cogore_content::work_queue_v2::*;
use serde_json::{Value, json};

fn source() -> Value {
    json!({
        "kind":"workQueue", "schema":2, "horizonMs":100,
        "bindings":{"producerId":"wqProducer01", "queueId":"wqInbox00001", "workerIds":["wqWorker0000","wqWorker0001"]},
        "jobs":["one"],
        "operations":[
            {"id":"admit", "atMs":0, "action":{"kind":"enqueue", "jobId":"one"}},
            {"id":"claim", "atMs":1, "action":{"kind":"reserve", "workerId":"wqWorker0000", "reservationId":"call", "commitDelayMs":0}},
            {"id":"close", "atMs":10, "action":{"kind":"complete", "workerId":"wqWorker0000", "reservationId":"call"}}
        ],
        "expected":{"completed":["one"], "deadLetters":[]},
        "defaults":{"inbox":{"capacityJobs":8,"maxAttempts":3},"dispatcher":{"visibilityTimeoutMs":60},"timer":{"retryDelayMs":10}},
        "policy":{"allowedRoles":["producer","worker","inbox","dispatcher","store","timer"],"maxParts":24,"maxLinks":64,
            "capacityJobs":{"min":1,"max":256},"maxAttempts":{"min":1,"max":16},
            "visibilityTimeoutMs":{"min":1,"max":60000},"retryDelayMs":{"min":0,"max":60000}}
    })
}
fn parse(value: &Value) -> Result<WorkQueueSpecV2, WorkQueueError> {
    WorkQueueSpecV2::parse_json(value.to_string().as_bytes())
}
fn bad(value: Value) {
    assert!(parse(&value).is_err(), "accepted {value}");
}

#[test]
fn v2_raw_source_round_trip_keeps_named_work_and_closed_role_defaults() {
    let raw = source();
    let spec = parse(&raw).unwrap();
    assert_eq!(serde_json::to_value(&spec).unwrap(), raw);
    spec.validate().unwrap();
    assert!(
        cogore_content::work_queue::WorkQueueSpec::parse_json(raw.to_string().as_bytes()).is_err()
    );
    let mut old_schema = raw;
    old_schema["schema"] = json!(1);
    bad(old_schema);
}

#[test]
fn source_rejects_duplicate_unknown_and_concept_switch_fields() {
    let raw = source().to_string();
    assert!(
        WorkQueueSpecV2::parse_json(
            raw.replacen("\"schema\":2", "\"schema\":2,\"schema\":2", 1)
                .as_bytes()
        )
        .is_err()
    );
    for path in [
        "",
        "/defaults/inbox",
        "/defaults/dispatcher",
        "/defaults/timer",
        "/policy",
        "/bindings",
    ] {
        for field in [
            "reservationMode",
            "completionMode",
            "deadLetters",
            "activeWorkers",
            "source",
        ] {
            let mut value = source();
            let target = if path.is_empty() {
                &mut value
            } else {
                value.pointer_mut(path).unwrap()
            };
            target[field] = json!(true);
            bad(value);
        }
    }
}

#[test]
fn integer_tokens_are_checked_before_serde_rounding() {
    let raw = source().to_string();
    for token in [
        "2.00000000000000000001",
        "1.99999999999999999999",
        "-0",
        "1e-9999",
        "9007199254740993",
        "2.5",
    ] {
        let value = raw.replacen("\"schema\":2", &format!("\"schema\":{token}"), 1);
        assert!(
            WorkQueueSpecV2::parse_json(value.as_bytes()).is_err(),
            "{token}"
        );
    }
    for token in ["2e0", "20e-1", "0.2e1", "2.000"] {
        let value = raw.replacen("\"schema\":2", &format!("\"schema\":{token}"), 1);
        assert_eq!(
            WorkQueueSpecV2::parse_json(value.as_bytes()).unwrap(),
            parse(&source()).unwrap()
        );
    }
    for key in [
        "capacityJobs",
        "maxAttempts",
        "visibilityTimeoutMs",
        "retryDelayMs",
    ] {
        let (path, number) = match key {
            "capacityJobs" => ("inbox", 8),
            "maxAttempts" => ("inbox", 3),
            "visibilityTimeoutMs" => ("dispatcher", 60),
            _ => ("timer", 10),
        };
        let value = raw.replacen(
            &format!("\"{key}\":{number}"),
            &format!("\"{key}\":{number}.00000000000000000001"),
            1,
        );
        assert!(
            WorkQueueSpecV2::parse_json(value.as_bytes()).is_err(),
            "{path}/{key}"
        );
    }
}

#[test]
fn programmatic_sources_recheck_bounds_and_policy_before_encoding_large_arrays() {
    let valid = parse(&source()).unwrap();
    let mut source = valid.clone();
    source.jobs = vec![WorkQueueId::new("job").unwrap(); 257];
    assert!(source.validate().is_err());
    let mut source = valid.clone();
    source.operations = vec![source.operations[0].clone(); 4097];
    assert!(source.validate().is_err());
    let mut source = valid.clone();
    source.policy.max_parts = 25;
    assert!(source.validate().is_err());
    let mut source = valid.clone();
    source.policy.max_links = 65;
    assert!(source.validate().is_err());
    let mut source = valid.clone();
    source.defaults.inbox.capacity_jobs = 0;
    assert!(source.validate().is_err());
    let mut source = valid;
    source.policy.retry_delay_ms.min = 100;
    assert!(source.validate().is_err());
}

#[test]
fn source_expected_sets_partition_all_named_jobs() {
    let mut value = source();
    value["jobs"].as_array_mut().unwrap().push(json!("missing"));
    bad(value);
    let mut value = source();
    value["expected"]["deadLetters"] = json!(["one"]);
    bad(value);
    let mut value = source();
    value["expected"]["completed"] = json!(["one", "one"]);
    bad(value);
    let mut value = source();
    value["expected"]["completed"] = json!(["unknown"]);
    bad(value);
    let mut value = source();
    value["expected"] = json!({"completed":[],"deadLetters":["one"]});
    parse(&value).unwrap();
}

#[test]
fn actors_policy_and_operation_references_are_protected() {
    for (path, value) in [
        ("/bindings/producerId", json!("wqInbox00001")),
        ("/bindings/queueId", json!("invalid.id")),
        (
            "/bindings/workerIds",
            json!(["wqWorker0000", "wqWorker0000"]),
        ),
        (
            "/policy/allowedRoles",
            json!(["worker", "inbox", "dispatcher"]),
        ),
        (
            "/policy/allowedRoles",
            json!(["producer", "worker", "inbox", "inbox"]),
        ),
        ("/policy/maxParts", json!(3)),
        ("/operations/0/action/jobId", json!("not-declared")),
        ("/operations/1/action/workerId", json!("not-declared")),
        ("/operations/2/action/reservationId", json!("not-called")),
        ("/operations/2/atMs", json!(101)),
    ] {
        let mut raw = source();
        *raw.pointer_mut(path).unwrap() = value;
        bad(raw);
    }
    let mut raw = source();
    raw["operations"].as_array_mut().unwrap().swap(0, 1);
    bad(raw);
    let mut raw = source();
    raw["operations"][2] = raw["operations"][1].clone();
    bad(raw);
}

#[test]
fn raw_bytes_depth_and_field_array_limits_stay_bounded() {
    assert!(WorkQueueSpecV2::parse_json(&vec![b' '; 2 * 1024 * 1024 + 1]).is_err());
    let nested = format!("{}0{}", "[".repeat(33), "]".repeat(33));
    assert!(WorkQueueSpecV2::parse_json(nested.as_bytes()).is_err());
    let mut raw = source();
    raw["operations"] = Value::Array(vec![raw["operations"][0].clone(); 4097]);
    bad(raw);
    let mut raw = source();
    raw["jobs"] = Value::Array((0..257).map(|i| json!(format!("job{i}"))).collect());
    bad(raw);
    let mut raw = source();
    raw["bindings"]["workerIds"] =
        Value::Array((0..9).map(|i| json!(format!("worker{i}"))).collect());
    bad(raw);
}

#[test]
fn role_ports_define_actual_message_pairs_instead_of_safety_modes() {
    use WorkQueueActorRoleV2 as R;
    use WorkQueueMessageKindV2 as M;
    use WorkQueuePortV2 as P;
    let pairs = [
        (
            R::Worker,
            P::Reserve,
            R::Inbox,
            P::Reserve,
            M::DirectReserve,
        ),
        (R::Worker, P::Reserve, R::Dispatcher, P::Reserve, M::Reserve),
        (R::Worker, P::Complete, R::Store, P::Write, M::DirectWrite),
        (
            R::Worker,
            P::Complete,
            R::Dispatcher,
            P::Complete,
            M::Complete,
        ),
        (
            R::Dispatcher,
            P::Records,
            R::Store,
            P::Transaction,
            M::Transaction,
        ),
        (R::Dispatcher, P::Expired, R::Timer, P::Schedule, M::Expired),
        (R::Timer, P::Ready, R::Inbox, P::Retry, M::Ready),
        (R::Store, P::Released, R::Inbox, P::Release, M::Release),
        (R::Dispatcher, P::Exhausted, R::Store, P::Append, M::Append),
    ];
    for (from, port, to, input, message) in pairs {
        assert_eq!(
            work_queue_route_kind_v2(from, port, to, input),
            Some(message)
        );
        assert_eq!(port.output_for(from), Some(true));
        assert_eq!(input.output_for(to), Some(false));
        assert_eq!(work_queue_route_kind_v2(to, input, from, port), None);
    }
    assert_eq!(
        work_queue_route_kind_v2(R::Worker, P::Complete, R::Store, P::Transaction),
        None
    );
    assert_eq!(
        work_queue_route_kind_v2(R::Store, P::Released, R::Timer, P::Schedule),
        None
    );
    assert_eq!(WorkQueuePortV2::from_id("completionMode"), None);
    assert_eq!(WorkQueueActorRoleV2::from_catalog_id("queue.work"), None);
}

#[test]
fn selection_is_closed_bounded_and_does_not_replace_source() {
    let raw = json!({"nodes":[{"id":"wqInbox00001","settings":{"role":"inbox","capacityJobs":8,"maxAttempts":3}}],"routes":[]});
    let selected = WorkQueueSelectionV2::parse_json(raw.to_string().as_bytes()).unwrap();
    assert_eq!(serde_json::to_value(selected).unwrap(), raw);
    for field in [
        "source",
        "operations",
        "expected",
        "bindings",
        "seed",
        "schema",
        "policy",
    ] {
        let mut invalid = raw.clone();
        invalid[field] = json!(0);
        assert!(WorkQueueSelectionV2::parse_json(invalid.to_string().as_bytes()).is_err());
    }
    let mut invalid = raw.clone();
    invalid["nodes"][0]["settings"]["completionMode"] = json!("receipt");
    assert!(WorkQueueSelectionV2::parse_json(invalid.to_string().as_bytes()).is_err());
    let mut invalid = raw.clone();
    invalid["nodes"] = Value::Array(vec![raw["nodes"][0].clone(); 25]);
    assert!(WorkQueueSelectionV2::parse_json(invalid.to_string().as_bytes()).is_err());
    let mut invalid = raw;
    invalid["nodes"][0]["id"] = json!("bad.id");
    assert!(WorkQueueSelectionV2::parse_json(invalid.to_string().as_bytes()).is_err());
}

#[test]
fn serde_value_is_not_a_raw_token_validation_boundary() {
    // A prior generic Value parse irreversibly removes this fractional tail.
    let bytes =
        source()
            .to_string()
            .replacen("\"schema\":2", "\"schema\":2.00000000000000000001", 1);
    assert!(WorkQueueSpecV2::parse_json(bytes.as_bytes()).is_err());
    let buffered: Value = serde_json::from_str(&bytes).unwrap();
    assert!(serde_json::from_value::<WorkQueueSpecV2>(buffered).is_ok());
}
