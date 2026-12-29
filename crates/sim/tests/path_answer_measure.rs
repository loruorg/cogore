#![cfg(feature = "labs")]
use cogore_content::{
    LevelType,
    path::{PathSpec, PhysicsHash},
};
use cogore_sim::{SimInput, TestReport, VisualBudget, physical_timing};
use serde_json::{Value, json};
#[path = "../src/labs/path/answer_measure.rs"]
mod answer_measure;
#[allow(dead_code)]
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)]
#[path = "../src/labs/path/identity.rs"]
mod identity;
#[allow(dead_code)]
#[path = "../src/labs/path/output.rs"]
mod output;
use answer_measure::AnswerMeasure;
fn source() -> PathSpec {
    let level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/metal/metal-01.json"
    ))
    .unwrap();
    let mut source = level["lab"]["source"].clone();
    source["horizonPs"] = json!("3600000000000000");
    source["workload"] = json!({"kind":"burst","sources":[{"id":"glass","routeSlot":"read","message":{"kind":"raw","bytes":64},"count":1,"firstReleasePs":"0","intervalPs":"0"},{"id":"microwave","routeSlot":"read","message":{"kind":"raw","bytes":64},"count":1,"firstReleasePs":"0","intervalPs":"0"}]});
    PathSpec::parse_json(source.to_string().as_bytes()).unwrap()
}
fn measure() -> AnswerMeasure {
    AnswerMeasure::parse(
        br#"{"kind":"latencyDifference","minuendSource":"glass","subtrahendSource":"microwave"}"#,
    )
    .unwrap()
}
fn hash() -> PhysicsHash {
    PhysicsHash::new("a".repeat(64)).unwrap()
}
fn reply() -> Value {
    json!({"result":{"identity":{"schema":1,"model":"frameEvents","inputHash":hash(),"pathSetId":"main","complete":true,"pass":true,"totals":{"scheduledMessages":"2","releasedMessages":"2","completedMessages":"2","failedMessages":"0","pendingMessages":"0","notReleasedMessages":"0"},"messages":[{"pathSetId":"main","messageIndex":0,"releasePs":"0","terminalPs":"5876838146","latencyPs":"5876838146","outcome":"completed"},{"pathSetId":"main","messageIndex":1,"releasePs":"0","terminalPs":"4003942459","latencyPs":"4003942459","outcome":"completed"}]}}})
}
#[test]
fn measured_difference_uses_exact_named_records_in_any_result_order() {
    let bound = measure().bind(LevelType::Estimate, &source()).unwrap();
    let mut value = reply();
    assert_eq!(
        bound
            .evaluate(&serde_json::to_vec(&value).unwrap(), &hash())
            .unwrap()
            .get(),
        1_872_895_687
    );
    value["result"]["identity"]["messages"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        bound
            .evaluate(&serde_json::to_vec(&value).unwrap(), &hash())
            .unwrap()
            .get(),
        1_872_895_687
    );
}
#[test]
fn metadata_rejects_unknown_null_repeated_and_ambiguous_fields() {
    for raw in [
        r#"null"#,
        r#"{}"#,
        r#"{"kind":"latencyDifference","minuendSource":"glass","subtrahendSource":"glass"}"#,
        r#"{"kind":"latencyDifference","minuendSource":"glass","minuendSource":"glass","subtrahendSource":"microwave"}"#,
        r#"{"kind":"latencyDifference","minuendSource":"glass","minuend\u0053ource":"glass","subtrahendSource":"microwave"}"#,
        r#"{"kind":"latencyDifference","minuendSource":"glass","subtrahendSource":"microwave","answer":1.8}"#,
    ] {
        assert!(AnswerMeasure::parse(raw.as_bytes()).is_err(), "{raw}");
    }
    assert!(AnswerMeasure::parse(&vec![b' '; 1025]).is_err());
}
#[test]
fn binding_rejects_missing_sources_extra_messages_and_wrong_level_kind() {
    let mut raw = serde_json::to_value(source()).unwrap();
    assert!(measure().bind(LevelType::Tune, &source()).is_err());
    raw["workload"]["sources"][0]["id"] = json!("other");
    let missing: PathSpec = serde_json::from_value(raw.clone()).unwrap();
    assert!(measure().bind(LevelType::Estimate, &missing).is_err());
    raw["workload"]["sources"][0]["id"] = json!("glass");
    raw["workload"]["sources"][0]["count"] = json!(2);
    let extra: PathSpec = serde_json::from_value(raw.clone()).unwrap();
    assert!(measure().bind(LevelType::Estimate, &extra).is_err());
    raw["workload"]["sources"][0]["count"] = json!(1);
    let mut extra = source();
    let mut set = extra.path_sets[0].clone();
    set.id = cogore_content::path::PathId::new("other").unwrap();
    extra.path_sets.push(set);
    assert!(measure().bind(LevelType::Estimate, &extra).is_err());
}
#[test]
fn missing_failed_duplicate_wrong_set_and_extra_records_reject() {
    let bound = measure().bind(LevelType::Estimate, &source()).unwrap();
    let base = reply();
    let m = &base["result"]["identity"]["messages"];
    for messages in [
        json!([m[0]]),
        json!([m[0], m[0]]),
        json!([m[0], m[1], m[1]]),
        {
            let mut rows = m.clone();
            rows[1]["outcome"] = json!("dropped");
            rows
        },
        {
            let mut rows = m.clone();
            rows[1]["pathSetId"] = json!("other");
            rows
        },
        {
            let mut rows = m.clone();
            rows[1].as_object_mut().unwrap().remove("latencyPs");
            rows
        },
        {
            let mut rows = m.clone();
            rows[1]["messageIndex"] = json!(2);
            rows
        },
    ] {
        let mut value = base.clone();
        value["result"]["identity"]["messages"] = messages;
        assert!(
            bound
                .evaluate(&serde_json::to_vec(&value).unwrap(), &hash())
                .is_err()
        );
    }
}
#[test]
fn incomplete_identity_counts_and_event_times_reject() {
    let bound = measure().bind(LevelType::Estimate, &source()).unwrap();
    let base = reply();
    for (key, value) in [
        ("complete", json!(false)),
        ("pass", json!(false)),
        ("model", json!("alphaBeta")),
        ("inputHash", json!("b".repeat(64))),
        ("pathSetId", json!("other")),
    ] {
        let mut raw = base.clone();
        raw["result"]["identity"][key] = value;
        assert!(
            bound
                .evaluate(&serde_json::to_vec(&raw).unwrap(), &hash())
                .is_err()
        );
    }
    for key in [
        "scheduledMessages",
        "releasedMessages",
        "completedMessages",
        "failedMessages",
        "pendingMessages",
        "notReleasedMessages",
    ] {
        let mut raw = base.clone();
        raw["result"]["identity"]["totals"][key] = json!("1");
        assert!(
            bound
                .evaluate(&serde_json::to_vec(&raw).unwrap(), &hash())
                .is_err()
        );
    }
    for (key, value) in [
        ("terminalPs", json!("1")),
        ("latencyPs", json!("18446744073709551616")),
        ("latencyPs", json!(1)),
        ("releasePs", json!("1")),
    ] {
        let mut raw = base.clone();
        raw["result"]["identity"]["messages"][0][key] = value;
        assert!(
            bound
                .evaluate(&serde_json::to_vec(&raw).unwrap(), &hash())
                .is_err()
        );
    }
}
#[test]
fn subtraction_is_checked_and_keeps_zero_and_one_picosecond_exact() {
    let bound = measure().bind(LevelType::Estimate, &source()).unwrap();
    let mut raw = reply();
    for (left, right, expected) in [
        (0, 0, Some(0)),
        (3_599_999_999_999_999u64, 3_599_999_999_999_998, Some(1)),
        (1, 2, None),
    ] {
        for (at, value) in [left, right].into_iter().enumerate() {
            raw["result"]["identity"]["messages"][at]["terminalPs"] = json!(value.to_string());
            raw["result"]["identity"]["messages"][at]["latencyPs"] = json!(value.to_string());
        }
        let result = bound.evaluate(&serde_json::to_vec(&raw).unwrap(), &hash());
        assert_eq!(result.ok().map(|v| v.get()), expected);
    }
}

fn order_fixture() -> (PathSpec, Vec<String>, AnswerMeasure, Value) {
    let mut source = source();
    let cogore_content::path::PathWorkload::Burst { sources } = &mut source.workload else {
        unreachable!()
    };
    let row = sources[0].clone();
    *sources = (0..6)
        .map(|n| {
            let mut row = row.clone();
            row.id = cogore_content::path::PathId::new(format!("source{n}")).unwrap();
            row
        })
        .collect();
    let steps: Vec<_> = (0..6).map(|n| format!("step{n}")).collect();
    let measure=AnswerMeasure::parse(&serde_json::to_vec(&json!({"kind":"latencyOrder","sources":(0..6).map(|n|json!({"stepId":steps[n],"sourceId":format!("source{n}")})).collect::<Vec<_>>()})).unwrap()).unwrap();
    let mut reply = reply();
    let id = &mut reply["result"]["identity"];
    for k in ["scheduledMessages", "releasedMessages", "completedMessages"] {
        id["totals"][k] = json!("6");
    }
    id["messages"]=json!((0..6).map(|n|json!({"pathSetId":"main","messageIndex":n,"releasePs":"0","terminalPs":(6-n).to_string(),"latencyPs":(6-n).to_string(),"outcome":"completed"})).collect::<Vec<_>>());
    (source, steps, measure, reply)
}
#[test]
fn measured_order_binds_all_steps_and_sorts_real_times() {
    let (source, steps, measure, mut reply) = order_fixture();
    let bound = measure
        .bind_order(LevelType::Order, &source, &steps)
        .unwrap();
    let expected: Vec<_> = steps.iter().rev().cloned().collect();
    assert_eq!(
        bound
            .evaluate_order(&serde_json::to_vec(&reply).unwrap(), &hash())
            .unwrap(),
        expected
    );
    reply["result"]["identity"]["messages"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        bound
            .evaluate_order(&serde_json::to_vec(&reply).unwrap(), &hash())
            .unwrap(),
        expected
    );
    assert!(
        bound
            .evaluate(&serde_json::to_vec(&reply).unwrap(), &hash())
            .is_err()
    );
}
#[test]
fn order_rejects_ties_failed_duplicate_missing_and_extra_records() {
    let (source, steps, measure, reply) = order_fixture();
    let bound = measure
        .bind_order(LevelType::Order, &source, &steps)
        .unwrap();
    for mode in 0..6 {
        let mut raw = reply.clone();
        let rows = raw["result"]["identity"]["messages"]
            .as_array_mut()
            .unwrap();
        match mode {
            0 => {
                rows[0]["terminalPs"] = json!("5");
                rows[0]["latencyPs"] = json!("5");
            }
            1 => rows[0]["outcome"] = json!("dropped"),
            2 => rows[0] = rows[1].clone(),
            3 => {
                rows.pop();
            }
            4 => rows.push(rows[0].clone()),
            _ => rows[5]["pathSetId"] = json!("other"),
        }
        assert!(
            bound
                .evaluate_order(&serde_json::to_vec(&raw).unwrap(), &hash())
                .is_err(),
            "{mode}"
        );
    }
}
#[test]
fn order_rejects_unbound_steps_sources_and_wrong_level_type() {
    let (source, steps, measure, _) = order_fixture();
    assert!(measure.bind(LevelType::Order, &source).is_err());
    assert!(
        measure
            .bind_order(LevelType::Estimate, &source, &steps)
            .is_err()
    );
    let mut wrong = steps.clone();
    wrong[0] = "other".into();
    assert!(
        measure
            .bind_order(LevelType::Order, &source, &wrong)
            .is_err()
    );
    wrong[0] = wrong[1].clone();
    assert!(
        measure
            .bind_order(LevelType::Order, &source, &wrong)
            .is_err()
    );
    let mut raw = json!({"kind":"latencyOrder","sources":(0..6).map(|n|json!({"stepId":steps[n],"sourceId":format!("source{n}")})).collect::<Vec<_>>()});
    for key in ["stepId", "sourceId"] {
        let mut raw = raw.clone();
        raw["sources"][0][key] = raw["sources"][1][key].clone();
        assert!(AnswerMeasure::parse(&serde_json::to_vec(&raw).unwrap()).is_err());
    }
    raw["sources"][0]["sourceId"] = json!("missing");
    let missing = AnswerMeasure::parse(&serde_json::to_vec(&raw).unwrap()).unwrap();
    assert!(
        missing
            .bind_order(LevelType::Order, &source, &steps)
            .is_err()
    );
    raw["sources"][0]["unknown"] = json!(true);
    assert!(AnswerMeasure::parse(&serde_json::to_vec(&raw).unwrap()).is_err());
}
#[test]
fn inequality_keeps_both_exact_times_and_detects_the_boundary() {
    let measure = AnswerMeasure::parse(
        br#"{"kind":"latencyLessThan","leftSource":"glass","rightSource":"microwave"}"#,
    )
    .unwrap();
    assert!(measure.bind(LevelType::Estimate, &source()).is_err());
    let bound = measure.bind(LevelType::Tune, &source()).unwrap();
    for (left, right, pass) in [(4u64, 5u64, true), (5, 5, false), (6, 5, false)] {
        let mut raw = reply();
        for (i, t) in [left, right].into_iter().enumerate() {
            raw["result"]["identity"]["messages"][i]["terminalPs"] = json!(t.to_string());
            raw["result"]["identity"]["messages"][i]["latencyPs"] = json!(t.to_string());
        }
        let (a, b) = bound
            .evaluate_less_than(&serde_json::to_vec(&raw).unwrap(), &hash())
            .unwrap();
        assert_eq!((a.get(), b.get()), (left, right));
        assert_eq!(a < b, pass);
        assert!(
            bound
                .evaluate(&serde_json::to_vec(&raw).unwrap(), &hash())
                .is_err()
        );
    }
    assert!(
        AnswerMeasure::parse(
            br#"{"kind":"latencyLessThan","leftSource":"glass","rightSource":"glass"}"#
        )
        .is_err()
    );
}
#[test]
fn order_metadata_keeps_duplicate_escaped_fields_closed() {
    let raw =
        r#"{"kind":"latencyOrder","sources":[{"stepId":"a","step\u0049d":"b","sourceId":"a"}]}"#;
    assert!(AnswerMeasure::parse(raw.as_bytes()).is_err());
    let raw = r#"{"kind":"latencyLessThan","leftSource":"glass","left\u0053ource":"other","rightSource":"microwave"}"#;
    assert!(AnswerMeasure::parse(raw.as_bytes()).is_err());
}
