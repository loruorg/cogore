use cogore_content::{LabSpec, LevelSpec, Metric, Target};
use cogore_sim::{LabAnomalyKind, LabResult, LabValue, SimInput, SimOptions, Simulator, labs};
use serde_json::{Value, json};

fn doctors(serial: bool) -> LabSpec {
    let mut spec = json!({
        "kind":"tx", "isolation":"serializable", "rows":{"a":1,"b":1},
        "transactions":[
            {"id":"a","operations":[{"kind":"read","row":"a"},{"kind":"read","row":"b"},{"kind":"write","row":"a","value":0},{"kind":"commit"}]},
            {"id":"b","operations":[{"kind":"read","row":"a"},{"kind":"read","row":"b"},{"kind":"write","row":"b","value":0},{"kind":"commit"}]}
        ],
        "invariants":[{"kind":"sum_at_least","rows":["a","b"],"minimum":1}]
    });
    let order = if serial {
        vec![
            ("a", 0),
            ("a", 1),
            ("a", 2),
            ("a", 3),
            ("b", 0),
            ("b", 1),
            ("b", 2),
            ("b", 3),
        ]
    } else {
        vec![
            ("a", 0),
            ("a", 1),
            ("b", 0),
            ("b", 1),
            ("a", 2),
            ("b", 2),
            ("a", 3),
            ("b", 3),
        ]
    };
    spec["schedule"] = Value::Array(
        order
            .into_iter()
            .map(
                |(transaction, operation)| json!({"transaction":transaction,"operation":operation}),
            )
            .collect(),
    );
    serde_json::from_value(spec).unwrap()
}
fn mismatches(result: &LabResult) -> f64 {
    labs::metric(result, Metric::DataMismatches).unwrap()
}
fn input(spec: LabSpec) -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.lab = Some(spec);
    level.targets = vec![Target {
        metric: Metric::DataMismatches,
        class: None,
        min: None,
        max: Some(0.0),
    }];
    SimInput {
        seed: level.seed,
        level,
        board: serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.ref.json"
        ))
        .unwrap(),
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn a_serial_doctor_schedule_cannot_pass_with_no_doctor_on_call() {
    let result = labs::run(&doctors(true), 17, &[]).unwrap();
    assert!(result.complete);
    assert!(!result.pass);
    assert_eq!(result.metrics.committed_transactions, 2);
    assert_eq!(labs::metric(&result, Metric::WriteSkew), Some(0.0));
    assert_eq!(mismatches(&result), 1.0);
    let anomaly = result
        .anomalies
        .iter()
        .find(|a| a.kind == LabAnomalyKind::InvariantViolation)
        .unwrap();
    assert_eq!(
        serde_json::to_value(anomaly.kind).unwrap(),
        "invariant_violation"
    );
    assert_eq!(
        result.steps[anomaly.step as usize].state["invariant:0:value"],
        LabValue::Text("0".into())
    );
    let output = Simulator::default().run(&input(doctors(true))).unwrap();
    assert!(!output.report.pass);
    assert_eq!(output.report.targets[0].measured, 1.0);
    assert!(
        output
            .postmortem
            .iter()
            .any(|cause| cause.metric == "invariant_violation")
    );
}

#[test]
fn an_ssi_abort_preserves_the_authored_on_call_invariant() {
    let result = labs::run(&doctors(false), 17, &[]).unwrap();
    assert!(result.pass);
    assert_eq!(result.metrics.aborted_transactions, 1);
    assert_eq!(mismatches(&result), 0.0);
    assert_eq!(
        result.steps.last().unwrap().state["invariant:0:value"],
        LabValue::Text("1".into())
    );
}

#[test]
fn a_serial_booking_schedule_cannot_bypass_the_final_capacity() {
    let spec: LabSpec = serde_json::from_value(json!({
        "kind":"tx", "isolation":"serializable", "rows":{"capacity":1},
        "transactions":[
            {"id":"a","operations":[{"kind":"scan","prefix":"booking:"},{"kind":"write","row":"booking:a","value":1},{"kind":"commit"}]},
            {"id":"b","operations":[{"kind":"scan","prefix":"booking:"},{"kind":"write","row":"booking:b","value":1},{"kind":"commit"}]}
        ],
        "schedule":[{"transaction":"a","operation":0},{"transaction":"a","operation":1},{"transaction":"a","operation":2},{"transaction":"b","operation":0},{"transaction":"b","operation":1},{"transaction":"b","operation":2}],
        "invariants":[{"kind":"row_count_at_most","prefix":"booking:","maximum":1}]
    })).unwrap();
    let result = labs::run(&spec, 17, &[]).unwrap();
    assert!(result.complete);
    assert!(!result.pass);
    assert_eq!(labs::metric(&result, Metric::Phantoms), Some(0.0));
    assert_eq!(mismatches(&result), 1.0);
    assert_eq!(
        result.steps.last().unwrap().state["invariant:0:value"],
        LabValue::Text("2".into())
    );
}

#[test]
fn invariant_sums_are_exact_after_large_value_cancellation() {
    let spec: LabSpec = serde_json::from_value(json!({
        "kind":"tx", "isolation":"serializable", "rows":{"a":9_007_199_254_740_991_i64,"b":2,"c":-9_007_199_254_740_991_i64},
        "transactions":[{"id":"reader","operations":[{"kind":"read","row":"b"},{"kind":"commit"}]},{"id":"other","operations":[{"kind":"read","row":"b"},{"kind":"commit"}]}],
        "schedule":[],
        "invariants":[{"kind":"sum_at_least","rows":["a","b","c"],"minimum":2}]
    })).unwrap();
    let result = labs::run(&spec, 17, &[]).unwrap();
    assert!(result.pass);
    assert_eq!(
        result.steps.last().unwrap().state["invariant:0:value"],
        LabValue::Text("2".into())
    );
}

#[test]
fn player_lab_choices_cannot_remove_or_weaken_fixed_invariants() {
    let simulator = Simulator::default();
    for weaken in [false, true] {
        let mut input = input(doctors(true));
        let mut changed = serde_json::to_value(input.level.lab.as_ref().unwrap()).unwrap();
        if weaken {
            changed["invariants"][0]["minimum"] = json!(0);
        } else {
            changed["invariants"] = json!([]);
        }
        input.lab = Some(serde_json::from_value(changed).unwrap());
        assert!(
            simulator
                .run(&input)
                .unwrap_err()
                .to_string()
                .contains("invariants")
        );
    }
}

#[test]
fn empty_invariants_keep_old_encoding_replay_and_hash() {
    let mut original = serde_json::to_value(doctors(true)).unwrap();
    original.as_object_mut().unwrap().remove("invariants");
    let original: LabSpec = serde_json::from_value(original).unwrap();
    let mut explicit = serde_json::to_value(&original).unwrap();
    assert!(explicit.get("invariants").is_none());
    explicit["invariants"] = json!([]);
    let explicit: LabSpec = serde_json::from_value(explicit).unwrap();
    assert_eq!(
        serde_json::to_vec(&original).unwrap(),
        serde_json::to_vec(&explicit).unwrap()
    );
    assert_eq!(
        labs::run(&original, 17, &[]).unwrap(),
        labs::run(&explicit, 17, &[]).unwrap()
    );
    let simulator = Simulator::default();
    let before = simulator.run(&input(original)).unwrap();
    let after = simulator.run(&input(explicit)).unwrap();
    assert_eq!(before.hash, after.hash);
    assert_eq!(before.report, after.report);
}

#[test]
fn each_failed_invariant_has_its_own_counter_and_replay_value() {
    let mut spec = doctors(true);
    if let LabSpec::Tx { invariants, .. } = &mut spec {
        invariants.push(cogore_content::TransactionInvariant::SumAtLeast {
            rows: vec!["a".into()],
            minimum: 1,
        });
    }
    let result = labs::run(&spec, 17, &[]).unwrap();
    assert_eq!(mismatches(&result), 2.0);
    let final_state = &result.steps.last().unwrap().state;
    assert_eq!(final_state["invariant:0:pass"], LabValue::Flag(false));
    assert_eq!(final_state["invariant:1:pass"], LabValue::Flag(false));
}
