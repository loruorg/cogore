use cogore_sim::{SimOptions, VisualBudget, report::TestReport, seed_string};
use serde::{Deserialize, Serialize};

fn run_input() -> serde_json::Value {
    serde_json::json!({
        "level": {
            "id": "signal-01", "slug": "first-run", "world": "signal", "order": 1,
            "type": "build", "difficulty": 1, "concepts": ["capacity"],
            "priceTable": "2026-10", "simVersion": "1", "seed": "1",
            "time": {"ticks": 600, "tickSeconds": 0.1},
            "traffic": {"classes": [{"id": "read", "from": "users", "rate": {"base": 100}, "reqBytes": 100, "respBytes": 1000, "readRatio": 1}], "primaryClass": "read"},
            "limits": {}, "targets": [{"metric": "p99", "max": 200}],
            "given": {"parts": [{"id": "users", "type": "client.web", "locked": true}]},
            "stars": {"third": {"metric": "p99", "max": "par"}},
            "reference": {"board": "./signal-01.ref.json"}, "naive": {"board": "./signal-01.naive.json"}
        },
        "board": {}, "seed": "1"
    })
}

#[test]
fn older_board_runs_need_no_answer_checkpoint_or_lab() {
    let input: cogore_sim::SimInput = serde_json::from_value(run_input()).unwrap();
    assert!(input.answer.is_none());
    assert!(input.checkpoints.is_empty());
    assert!(input.lab.is_none());
}

#[test]
fn native_input_keeps_puzzle_answers_and_survive_boards() {
    for answer in [
        serde_json::json!({"type": "estimate", "value": 36.5, "unit": "TB"}),
        serde_json::json!({"type": "order", "steps": ["connect", "send", "reply"]}),
        serde_json::json!({"type": "choose", "option": "replica"}),
    ] {
        let mut wire = run_input();
        wire["answer"] = answer.clone();
        wire["checkpoints"] = serde_json::json!([{ "tick": 200, "board": {"parts": [{"id": "api", "type": "svc.api.fast"}]} }]);
        wire["options"] = serde_json::json!({"hintTier": 3, "edits": 2});
        let input: cogore_sim::SimInput = serde_json::from_value(wire).unwrap();
        assert_eq!(input.options.hint_tier, 3);
        assert_eq!(input.options.edits, Some(2));
        assert_eq!(input.checkpoints[0].tick, 200);
        assert_eq!(input.checkpoints[0].board.parts[0].id, "api");
        assert_eq!(serde_json::to_value(&input).unwrap()["answer"], answer);
    }
}

#[test]
fn native_input_keeps_the_players_lab_settings() {
    let mut wire = run_input();
    wire["lab"] = serde_json::json!({ "kind": "tx", "isolation": "serializable", "rows": {"balance": 10}, "transactions": [{"id": "a", "operations": [{"kind": "read", "row": "balance"}, {"kind": "commit"}]}], "schedule": [{"transaction": "a", "operation": 0}, {"transaction": "a", "operation": 1}] });
    let input: cogore_sim::SimInput = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(input).unwrap()["lab"], wire["lab"]);
}

#[derive(Debug, Serialize, Deserialize)]
struct SeedFixture {
    #[serde(with = "seed_string")]
    seed: u64,
}

#[test]
fn seed_keeps_all_bits_over_json() {
    let fixture = SeedFixture { seed: u64::MAX };
    let json = serde_json::to_string(&fixture).unwrap();
    assert_eq!(json, r#"{"seed":"18446744073709551615"}"#);
    assert_eq!(
        serde_json::from_str::<SeedFixture>(&json).unwrap().seed,
        u64::MAX
    );
    assert!(serde_json::from_str::<SeedFixture>(r#"{"seed":18446744073709551615}"#).is_err());
}

#[test]
fn seeds_have_one_canonical_wire_form() {
    for invalid in ["", "+1", "01", "-1", " 1", "18446744073709551616"] {
        let json = serde_json::json!({ "seed": invalid });
        assert!(
            serde_json::from_value::<SeedFixture>(json).is_err(),
            "accepted {invalid}"
        );
    }
    let json = serde_json::json!({ "seed": "0" });
    assert_eq!(serde_json::from_value::<SeedFixture>(json).unwrap().seed, 0);
}

#[test]
fn lab_results_keep_localized_replay_data_for_all_three_labs() {
    use cogore_sim::{
        LabAnomaly, LabAnomalyKind, LabKind, LabMetrics, LabResult, LabStep, LabValue,
    };
    for (kind, anomaly) in [
        (LabKind::Tx, LabAnomalyKind::WriteSkew),
        (LabKind::Raft, LabAnomalyKind::StaleLeaderWrite),
        (LabKind::Clock, LabAnomalyKind::ClockConflict),
    ] {
        let result = LabResult {
            kind,
            steps: vec![LabStep {
                step: 1,
                time_ms: 100.0,
                actor: "a".into(),
                action: "write".into(),
                text_key: "lab.write".into(),
                state: [
                    ("balance".into(), LabValue::Number(12.0)),
                    ("leader".into(), LabValue::Null),
                ]
                .into(),
            }],
            anomalies: vec![LabAnomaly {
                kind: anomaly,
                step: 1,
                actors: vec!["a".into(), "b".into()],
                text_key: "lab.conflict".into(),
            }],
            metrics: LabMetrics::default(),
            complete: true,
            pass: false,
        };
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["steps"][0]["state"]["balance"], 12.0);
        assert!(json["steps"][0]["state"]["leader"].is_null());
        assert_eq!(serde_json::from_value::<LabResult>(json).unwrap(), result);
    }
}

#[test]
fn empty_options_use_the_plan_defaults() {
    let options: SimOptions = serde_json::from_str("{}").unwrap();
    assert_eq!(options.samples_per_class, 48);
    assert_eq!(
        options.visual_budget,
        VisualBudget {
            per_connection_per_second: 24,
            global_per_second: 1_200
        }
    );
    assert!(!options.visual);
    assert!(!options.stop_on_fail);
    assert!(options.timeline);
}

#[test]
fn report_contract_contains_all_correctness_counters() {
    let report = TestReport::default();
    let value = serde_json::to_value(&report).unwrap();
    for key in [
        "lostWrites",
        "staleReads",
        "readYourWritesViolations",
        "duplicates",
        "doubleSpends",
        "doubleBookings",
        "outOfOrder",
        "lateEventsDropped",
        "splitBrainWrites",
    ] {
        assert!(
            value["correctness"][key].is_number(),
            "missing counter {key}"
        );
    }
    let round_trip: TestReport = serde_json::from_value(value).unwrap();
    assert_eq!(report, round_trip);
}
