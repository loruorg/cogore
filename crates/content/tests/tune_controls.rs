use cogore_content::*;
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Deserialize)]
struct Fixture {
    given: BoardSnapshot,
    policy: TuneControls,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    board: BoardSnapshot,
    expected: Vec<String>,
}
fn fixture() -> Fixture {
    serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/tune-controls.json"
    ))
    .unwrap()
}
fn catalog() -> PartCatalog {
    let mut result = PartCatalog {
        version: "1".into(),
        ..Default::default()
    };
    for path in fs::read_dir(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/catalog/parts"),
    )
    .unwrap()
    {
        let part: PartSpec =
            serde_json::from_slice(&fs::read(path.unwrap().path()).unwrap()).unwrap();
        result.parts.insert(part.id.clone(), part);
    }
    result
}
fn level() -> LevelSpec {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let fixture = fixture();
    level.given = fixture.given;
    level.level_type = LevelType::Tune;
    level.tune_controls = Some(fixture.policy);
    level
}
#[test]
fn shared_golden_checks_canonical_defaults_and_each_control_leaf() {
    let data = fixture();
    let catalog = catalog();
    let given = canonicalize(&data.given, &catalog).unwrap();
    for case in data.cases {
        let board = canonicalize(&case.board, &catalog).unwrap();
        assert_eq!(
            tune_control_violations(&data.policy, &given, &board),
            case.expected,
            "{}",
            case.name
        );
    }
}
#[test]
fn policy_lists_only_known_editable_settings_on_given_entities() {
    let good = level();
    let catalog = catalog();
    validate_tune_controls(&good, &catalog).unwrap();
    for field in ["bootS", "absent", ""] {
        let mut bad = good.clone();
        bad.tune_controls
            .as_mut()
            .unwrap()
            .parts
            .insert("db".into(), vec![field.into()]);
        assert!(validate_tune_controls(&bad, &catalog).is_err(), "{field}");
    }
    for id in ["absent", "has.dot", ""] {
        let mut bad = good.clone();
        bad.tune_controls
            .as_mut()
            .unwrap()
            .parts
            .insert(id.into(), vec!["replicas".into()]);
        assert!(validate_tune_controls(&bad, &catalog).is_err());
    }
    for fields in [vec![], vec!["replicas".into(), "replicas".into()]] {
        let mut bad = good.clone();
        bad.tune_controls
            .as_mut()
            .unwrap()
            .parts
            .insert("db".into(), fields);
        assert!(validate_tune_controls(&bad, &catalog).is_err());
    }
    for fields in [
        vec![],
        vec![TuneConnectionField::Tls, TuneConnectionField::Tls],
    ] {
        let mut bad = good.clone();
        bad.tune_controls
            .as_mut()
            .unwrap()
            .connections
            .insert("users-api".into(), fields);
        assert!(validate_tune_controls(&bad, &catalog).is_err());
    }
    let mut bad = good.clone();
    bad.tune_controls
        .as_mut()
        .unwrap()
        .connections
        .insert("absent".into(), vec![TuneConnectionField::Cut]);
    assert!(validate_tune_controls(&bad, &catalog).is_err());
    let mut bad = good.clone();
    bad.level_type = LevelType::Fix;
    assert!(validate_tune_controls(&bad, &catalog).is_err());
    let lab: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-03.json"
    ))
    .unwrap();
    let mut bad = good;
    bad.lab = lab.lab;
    assert!(validate_tune_controls(&bad, &catalog).is_err());
}
#[test]
fn absent_and_null_policies_keep_old_serialized_bytes() {
    let mut level = level();
    level.tune_controls = None;
    let old = serde_json::to_value(&level).unwrap();
    assert!(old.get("tuneControls").is_none());
    let mut explicit_null = old.clone();
    explicit_null["tuneControls"] = serde_json::Value::Null;
    let parsed: LevelSpec = serde_json::from_value(explicit_null).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), old);
}
#[test]
fn unknown_link_control_and_unknown_policy_fields_are_rejected() {
    for raw in [
        r#"{"parts":{},"connections":{"link":["protocol"]}}"#,
        r#"{"parts":{},"connections":{},"zones":{}}"#,
    ] {
        assert!(serde_json::from_str::<TuneControls>(raw).is_err());
    }
}

#[test]
fn replica_timing_has_fixed_supported_members_and_finite_bounded_seconds() {
    let mut good = level();
    let catalog = catalog();
    good.replication_timing.insert(
        "db".into(),
        ReplicaTiming {
            apply_delay_seconds: vec![0.0, 0.05, 0.15],
        },
    );
    validate_replication_timing(&good, &catalog).unwrap();
    for delays in [
        vec![],
        vec![0.0],
        vec![0.0; 101],
        vec![0.0, -0.01, 0.1],
        vec![0.0, 3600.01, 0.1],
        vec![0.0, f64::NAN, 0.1],
        vec![0.0, f64::INFINITY, 0.1],
    ] {
        let mut bad = good.clone();
        bad.replication_timing
            .get_mut("db")
            .unwrap()
            .apply_delay_seconds = delays;
        assert!(validate_replication_timing(&bad, &catalog).is_err());
    }
    for id in ["users", "absent", "bad.id"] {
        let mut bad = good.clone();
        let value = bad.replication_timing.remove("db").unwrap();
        bad.replication_timing.insert(id.into(), value);
        assert!(validate_replication_timing(&bad, &catalog).is_err());
    }
    for kind in [LevelType::Build, LevelType::Fix, LevelType::Tune] {
        let mut allowed = good.clone();
        allowed.level_type = kind;
        validate_replication_timing(&allowed, &catalog).unwrap();
    }
    for kind in [
        LevelType::Estimate,
        LevelType::Order,
        LevelType::Choose,
        LevelType::Survive,
    ] {
        let mut bad = good.clone();
        bad.level_type = kind;
        assert!(validate_replication_timing(&bad, &catalog).is_err());
    }
    let lab: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-03.json"
    ))
    .unwrap();
    let mut bad = good.clone();
    bad.lab = lab.lab;
    assert!(validate_replication_timing(&bad, &catalog).is_err());
    let mut bad = good.clone();
    bad.given
        .parts
        .iter_mut()
        .find(|part| part.id == "db")
        .unwrap()
        .part_type = "db.search".into();
    assert!(validate_replication_timing(&bad, &catalog).is_err());
    let given = canonicalize(&good.given, &catalog).unwrap();
    for (kind, value) in [
        ("replicas", PropertyValue::Number(1.0)),
        ("replicas", PropertyValue::Number(4.0)),
    ] {
        let mut board = given.clone();
        board
            .parts
            .iter_mut()
            .find(|part| part.id == "db")
            .unwrap()
            .props
            .insert(kind.into(), value);
        assert_eq!(
            replication_timing_violations(&good, &given, &board),
            vec!["db"]
        );
    }
    let mut board = given.clone();
    board
        .parts
        .iter_mut()
        .find(|part| part.id == "db")
        .unwrap()
        .id = "renamed".into();
    assert_eq!(
        replication_timing_violations(&good, &given, &board),
        vec!["db"]
    );
    assert!(replication_timing_violations(&good, &given, &given).is_empty());
}
#[test]
fn empty_replica_timing_does_not_change_old_serialized_bytes() {
    let old = serde_json::to_value(level()).unwrap();
    assert!(old.get("replicationTiming").is_none());
    let mut input = old.clone();
    input["replicationTiming"] = serde_json::json!({});
    let parsed: LevelSpec = serde_json::from_value(input).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), old);
}
