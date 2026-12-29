#![cfg(feature = "lab-codec")]
use cogore_content::work_queue::*;
use serde_json::{Value, json};

fn source() -> Value {
    json!({
        "kind":"workQueue", "schema":1, "horizonMs":1000,
        "bindings":{"producerId":"producer","queueId":"queue","workerIds":["w0","w1"]},
        "jobs":["first","poison"],
        "operations":[
            {"id":"enqueue","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
            {"id":"start","atMs":1,"action":{"kind":"reserve","workerId":"w0","reservationId":"call-0","commitDelayMs":0}},
            {"id":"finish","atMs":20,"action":{"kind":"complete","workerId":"w0","reservationId":"call-0"}}
        ],
        "expected":{"completed":["first"],"deadLetters":["poison"]},
        "defaults":{"capacityJobs":8,"visibilityTimeoutMs":60,"maxAttempts":3,"retryDelayMs":10,
            "activeWorkers":2,"deadLetters":true,"reservationMode":"compareAndSet","completionMode":"receipt"},
        "policy":{"capacityJobs":{"min":1,"max":256},"visibilityTimeoutMs":{"min":1,"max":60000},
            "maxAttempts":{"min":1,"max":16},"retryDelayMs":{"min":0,"max":60000},
            "activeWorkers":{"min":1,"max":2},"deadLetters":[true,false],
            "reservationModes":["compareAndSet","readThenWrite"],"completionModes":["receipt","jobId"]}
    })
}
fn parse(value: &Value) -> Result<WorkQueueSpec, WorkQueueError> {
    WorkQueueSpec::parse_json(&serde_json::to_vec(value).unwrap())
}
fn bad(value: Value) {
    assert!(parse(&value).is_err(), "accepted {value}");
}
fn selection(value: Value) -> WorkQueueSelection {
    WorkQueueSelection::parse_json(&serde_json::to_vec(&json!({"settings":value})).unwrap())
        .unwrap()
}

#[test]
fn source_round_trip_preserves_protected_work_and_authored_order() {
    let raw = source();
    let spec = parse(&raw).unwrap();
    assert_eq!(serde_json::to_value(&spec).unwrap(), raw);
    assert_eq!(
        spec.select(&selection(raw["defaults"].clone())).unwrap(),
        spec.defaults
    );
    assert_eq!(serde_json::to_value(spec).unwrap(), raw);
}

#[test]
fn selected_settings_change_no_protected_source_field() {
    let raw = source();
    let spec = parse(&raw).unwrap();
    let before = serde_json::to_vec(&spec).unwrap();
    let mut changed = raw["defaults"].clone();
    changed["capacityJobs"] = json!(1);
    changed["visibilityTimeoutMs"] = json!(60_000);
    changed["maxAttempts"] = json!(16);
    changed["retryDelayMs"] = json!(0);
    changed["activeWorkers"] = json!(1);
    changed["deadLetters"] = json!(false);
    changed["reservationMode"] = json!("readThenWrite");
    changed["completionMode"] = json!("jobId");
    let selected = spec.select(&selection(changed.clone())).unwrap();
    assert_eq!(serde_json::to_value(selected).unwrap(), changed);
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
}

#[test]
fn selection_cannot_replace_the_script_time_expected_jobs_or_bindings() {
    for key in [
        "operations",
        "horizonMs",
        "expected",
        "bindings",
        "jobs",
        "policy",
        "schema",
        "seed",
        "stageId",
    ] {
        let mut raw = json!({"settings":source()["defaults"]});
        raw[key] = source()[key].clone();
        assert!(
            WorkQueueSelection::parse_json(raw.to_string().as_bytes()).is_err(),
            "{key}"
        );
        let mut raw = json!({"settings":source()["defaults"]});
        raw["settings"][key] = json!(0);
        assert!(
            WorkQueueSelection::parse_json(raw.to_string().as_bytes()).is_err(),
            "{key}"
        );
    }
}

#[test]
fn every_selected_scalar_has_an_exact_absolute_bound() {
    for (field, lo, hi) in [
        ("capacityJobs", 1, 256),
        ("visibilityTimeoutMs", 1, 60000),
        ("maxAttempts", 1, 16),
        ("retryDelayMs", 0, 60000),
        ("activeWorkers", 1, 8),
    ] {
        for value in [json!(lo), json!(hi)] {
            let mut raw = json!({"settings":source()["defaults"]});
            raw["settings"][field] = value;
            WorkQueueSelection::parse_json(raw.to_string().as_bytes()).unwrap();
        }
        for value in [
            json!(-1),
            json!(hi + 1),
            json!(0.5),
            json!("1"),
            json!(null),
            json!(true),
        ] {
            let mut raw = json!({"settings":source()["defaults"]});
            raw["settings"][field] = value;
            assert!(
                WorkQueueSelection::parse_json(raw.to_string().as_bytes()).is_err(),
                "{field}: {raw}"
            );
        }
        if lo > 0 {
            let mut raw = json!({"settings":source()["defaults"]});
            raw["settings"][field] = json!(0);
            assert!(WorkQueueSelection::parse_json(raw.to_string().as_bytes()).is_err());
        }
    }
}

#[test]
fn authored_policy_and_defaults_are_checked_together() {
    for field in [
        "capacityJobs",
        "visibilityTimeoutMs",
        "maxAttempts",
        "retryDelayMs",
        "activeWorkers",
    ] {
        let mut raw = source();
        let value = raw["defaults"][field].as_u64().unwrap();
        raw["policy"][field] = json!({"min":value,"max":value});
        let spec = parse(&raw).unwrap();
        // Use typed construction so the source policy, not only decoding, is tested.
        let mut candidate = spec.defaults.clone();
        match field {
            "capacityJobs" => candidate.capacity_jobs -= 1,
            "visibilityTimeoutMs" => candidate.visibility_timeout_ms -= 1,
            "maxAttempts" => candidate.max_attempts -= 1,
            "retryDelayMs" => candidate.retry_delay_ms -= 1,
            _ => candidate.active_workers -= 1,
        }
        assert!(
            spec.select(&WorkQueueSelection {
                settings: candidate
            })
            .is_err()
        );
        raw["policy"][field]["min"] = json!(value + 1);
        bad(raw);
    }
    for (field, value) in [
        ("capacityJobs", 257),
        ("visibilityTimeoutMs", 60001),
        ("maxAttempts", 17),
        ("retryDelayMs", 60001),
        ("activeWorkers", 3),
    ] {
        let mut raw = source();
        raw["policy"][field]["max"] = json!(value);
        bad(raw);
    }
}

#[test]
fn closed_mode_policies_reject_repeated_empty_unknown_or_disallowed_choices() {
    for (field, default_field) in [
        ("deadLetters", "deadLetters"),
        ("reservationModes", "reservationMode"),
        ("completionModes", "completionMode"),
    ] {
        let mut raw = source();
        raw["policy"][field] = json!([]);
        bad(raw);
        let mut raw = source();
        let first = raw["policy"][field][0].clone();
        raw["policy"][field] = json!([first, first]);
        bad(raw);
        let mut raw = source();
        let other = raw["policy"][field][1].clone();
        raw["policy"][field] = json!([other]);
        bad(raw);
        let mut raw = source();
        raw["defaults"][default_field] = json!("unknown");
        bad(raw);
    }
    let mut raw = source();
    raw["policy"]["reservationModes"] = json!(["compareAndSet"]);
    let spec = parse(&raw).unwrap();
    let mut s = spec.defaults.clone();
    s.reservation_mode = ReservationMode::ReadThenWrite;
    assert!(spec.select(&WorkQueueSelection { settings: s }).is_err());
}

#[test]
fn names_and_exact_actor_bindings_have_separate_namespaces() {
    for name in ["", "_first", "bad id", "é", "a\n"] {
        assert!(WorkQueueId::new(name).is_err());
    }
    assert!(WorkQueueId::new("a".repeat(64)).is_ok());
    assert!(WorkQueueId::new("a".repeat(65)).is_err());
    let mut raw = source();
    raw["jobs"][0] = json!("queue");
    raw["operations"][0]["action"]["jobId"] = json!("queue");
    raw["expected"]["completed"] = json!(["queue"]);
    parse(&raw).unwrap();
    for id in ["producer", "queue", "w0", "bad.part", &"a".repeat(33)] {
        let mut raw = source();
        raw["bindings"]["workerIds"][1] = json!(id);
        bad(raw);
    }
}

#[test]
fn jobs_workers_operations_and_expected_lists_enforce_uniqueness_and_counts() {
    for path in ["/jobs", "/bindings/workerIds", "/operations"] {
        let mut raw = source();
        *raw.pointer_mut(path).unwrap() = json!([]);
        bad(raw);
        let mut raw = source();
        let first = raw.pointer(path).unwrap()[0].clone();
        *raw.pointer_mut(path).unwrap() = json!([first, first]);
        bad(raw);
    }
    for path in ["/expected/completed", "/expected/deadLetters"] {
        let mut raw = source();
        let first = raw.pointer(path).unwrap()[0].clone();
        *raw.pointer_mut(path).unwrap() = json!([first, first]);
        bad(raw);
    }
    let mut raw = source();
    raw["jobs"] = json!((0..257).map(|i| format!("j{i}")).collect::<Vec<_>>());
    bad(raw);
    let mut raw = source();
    raw["bindings"]["workerIds"] = json!((0..9).map(|i| format!("w{i}")).collect::<Vec<_>>());
    bad(raw);
}

#[test]
fn expected_terminal_sets_are_disjoint_subsets_of_declared_jobs() {
    let mut raw = source();
    raw["expected"]["deadLetters"] = json!(["first"]);
    bad(raw);
    for key in ["completed", "deadLetters"] {
        let mut raw = source();
        raw["expected"][key] = json!(["unknown"]);
        bad(raw);
    }
    let mut raw = source();
    raw["expected"] = json!({"completed":[],"deadLetters":[]});
    parse(&raw).unwrap();
}

#[test]
fn all_action_references_are_exact_and_callbacks_must_follow_declared_calls() {
    for (index, key) in [
        (0, "jobId"),
        (1, "workerId"),
        (2, "workerId"),
        (2, "reservationId"),
    ] {
        let mut raw = source();
        raw["operations"][index]["action"][key] = json!("unknown");
        bad(raw);
    }
    let mut raw = source();
    raw["operations"].as_array_mut().unwrap().swap(1, 2);
    raw["operations"][1]["atMs"] = json!(1);
    raw["operations"][2]["atMs"] = json!(20);
    bad(raw);
    let mut raw = source();
    let mut duplicate = raw["operations"][1].clone();
    duplicate["id"] = json!("second-start");
    duplicate["atMs"] = json!(20);
    raw["operations"].as_array_mut().unwrap().push(duplicate);
    bad(raw);
    // Wrong-worker calls are legal source, so the model can execute their rejection.
    let mut raw = source();
    raw["operations"][2]["action"]["workerId"] = json!("w1");
    parse(&raw).unwrap();
}

#[test]
fn operation_order_is_stable_and_all_authored_times_are_inside_the_horizon() {
    let mut raw = source();
    raw["operations"][2]["atMs"] = json!(0);
    bad(raw);
    let mut raw = source();
    raw["operations"][2]["atMs"] = json!(1001);
    bad(raw);
    let mut raw = source();
    raw["operations"][2]["atMs"] = json!(1000);
    parse(&raw).unwrap();
    let mut raw = source();
    raw["operations"][2]["atMs"] = json!(1);
    let spec = parse(&raw).unwrap();
    assert_eq!(serde_json::to_value(spec).unwrap(), raw);
    for value in [json!(-1), json!(600001), json!(1.5)] {
        let mut raw = source();
        raw["horizonMs"] = value;
        bad(raw);
    }
}

#[test]
fn future_commits_and_pause_ends_survive_the_horizon_without_clamping() {
    let mut raw = source();
    raw["horizonMs"] = json!(600000);
    raw["operations"][1]["atMs"] = json!(600000);
    raw["operations"][1]["action"]["commitDelayMs"] = json!(60000);
    raw["operations"][2] = json!({"id":"pause","atMs":600000,"action":{"kind":"pauseWorker","workerId":"w0","durationMs":60000}});
    let spec = parse(&raw).unwrap();
    assert_eq!(serde_json::to_value(spec).unwrap(), raw);
    for duration in [0, 60001] {
        let mut value = raw.clone();
        value["operations"][2]["action"]["durationMs"] = json!(duration);
        bad(value);
    }
}

#[test]
fn maximum_operation_array_is_accepted_but_one_more_rejects() {
    let mut raw = source();
    raw["operations"]=json!((0..4096).map(|i|json!({"id":format!("op-{i}"),"atMs":0,"action":{"kind":"enqueue","jobId":"first"}})).collect::<Vec<_>>());
    assert_eq!(parse(&raw).unwrap().operations.len(), 4096);
    raw["operations"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"extra","atMs":0,"action":{"kind":"enqueue","jobId":"first"}}));
    bad(raw);
}

#[test]
fn raw_reader_keeps_duplicate_keys_and_exact_numeric_tokens_visible() {
    let valid = source().to_string();
    for replacement in ["-0", "0.00000000000000001", "1e-9999", "9007199254740993"] {
        let raw = valid.replacen("\"atMs\":0", &format!("\"atMs\":{replacement}"), 1);
        assert!(
            WorkQueueSpec::parse_json(raw.as_bytes()).is_err(),
            "{replacement}"
        );
    }
    let raw = valid.replacen("\"schema\":1", "\"schema\":1,\"\\u0073chema\":1", 1);
    assert!(WorkQueueSpec::parse_json(raw.as_bytes()).is_err());
    let raw = valid.replacen("\"schema\":1", "\"schema\":10e-1", 1);
    assert_eq!(
        WorkQueueSpec::parse_json(raw.as_bytes()).unwrap(),
        parse(&source()).unwrap()
    );
}

#[test]
fn raw_byte_depth_and_object_field_limits_precede_typed_input() {
    let mut bytes = source().to_string().into_bytes();
    bytes.resize(2 * 1024 * 1024, b' ');
    WorkQueueSpec::parse_json(&bytes).unwrap();
    bytes.push(b' ');
    assert!(
        WorkQueueSpec::parse_json(&bytes)
            .unwrap_err()
            .message
            .contains("2 MiB")
    );
    let deep = format!("{}0{}", "[".repeat(33), "]".repeat(33));
    assert!(
        WorkQueueSpec::parse_json(deep.as_bytes())
            .unwrap_err()
            .message
            .contains("nesting")
    );
    let fields = (0..33)
        .map(|i| format!("\"k{i}\":0"))
        .collect::<Vec<_>>()
        .join(",");
    assert!(
        WorkQueueSpec::parse_json(format!("{{{fields}}}").as_bytes())
            .unwrap_err()
            .message
            .contains("fields")
    );
}

#[test]
fn unknown_fields_and_null_are_rejected_at_each_source_record() {
    for path in [
        "",
        "/bindings",
        "/operations/0",
        "/operations/0/action",
        "/expected",
        "/defaults",
        "/policy",
        "/policy/capacityJobs",
    ] {
        let mut raw = source();
        raw.pointer_mut(path).unwrap()["extra"] = json!(true);
        bad(raw);
    }
    for key in [
        "kind",
        "schema",
        "horizonMs",
        "bindings",
        "jobs",
        "operations",
        "expected",
        "defaults",
        "policy",
    ] {
        let mut raw = source();
        raw[key] = json!(null);
        bad(raw);
        let mut raw = source();
        raw.as_object_mut().unwrap().remove(key);
        bad(raw);
    }
    let mut raw = source();
    raw["operations"][0]["action"]["kind"] = json!("delete");
    bad(raw);
}

#[test]
fn rust_construction_cannot_bypass_wire_or_policy_bounds() {
    let valid = parse(&source()).unwrap();
    let mut spec = valid.clone();
    spec.schema = 2;
    assert!(spec.validate().is_err());
    let mut spec = valid.clone();
    spec.jobs.clear();
    assert!(spec.validate().is_err());
    let mut spec = valid.clone();
    spec.defaults.max_attempts = 256;
    assert!(spec.validate().is_err());
    let mut spec = valid.clone();
    spec.policy.dead_letters.clear();
    assert!(spec.validate().is_err());
    let mut spec = valid;
    spec.operations[0].at_ms = u64::MAX;
    assert!(spec.validate().is_err());
}

#[test]
fn native_raw_reader_matches_the_shared_browser_corpus() {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/work-queue-json.json"
    ))
    .unwrap();
    assert_eq!(source(), corpus["spec"]);
    for row in corpus["cases"].as_array().unwrap() {
        let raw = row["raw"].as_str().unwrap().as_bytes();
        let result = if row["target"] == "spec" {
            WorkQueueSpec::parse_json(raw).map(|v| serde_json::to_value(v).unwrap())
        } else {
            WorkQueueSelection::parse_json(raw).map(|v| serde_json::to_value(v).unwrap())
        };
        assert_eq!(
            result.is_ok(),
            row["valid"].as_bool().unwrap(),
            "{}: {result:?}",
            row["name"]
        );
        if let Ok(value) = result {
            assert_eq!(value, row["expected"], "{}", row["name"]);
        }
    }
}
