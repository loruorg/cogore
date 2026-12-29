#![cfg(feature = "labs")]
//! Private deployment-pinned Path resource checks. No public loader is mounted.
use cogore_content::{
    BoardSnapshot, ChoosePuzzle, EthernetForward, HardwareProfile, LevelType, Medium, PartCatalog,
    PhysicsCatalog, path::*,
};
use cogore_sim::{
    SIM_VERSION, SimInput, SimOptions, TestReport, VisualBudget, geo, physical_timing, resources,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[allow(dead_code)]
#[path = "../src/labs/path/answer.rs"]
mod answer;
#[allow(dead_code)]
#[path = "../src/labs/path/bind_board.rs"]
mod bind_board;
#[path = "../src/labs/path/build_choice.rs"]
#[allow(dead_code, unused_imports)]
mod build_choice;
#[allow(dead_code)]
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_bulk.rs"]
mod compile_bulk;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_design.rs"]
mod compile_design;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_frames.rs"]
mod compile_frames;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_geometry.rs"]
mod compile_geometry;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_resources.rs"]
mod compile_resources;
#[path = "../../content/src/path/validate_controls.rs"]
mod controls;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "../src/labs/path/header.rs"]
mod header;
#[allow(dead_code)]
#[path = "../src/labs/path/identity.rs"]
mod identity;
#[allow(dead_code)]
#[path = "../src/labs/path/input.rs"]
mod input;
#[allow(dead_code)]
#[path = "../src/labs/path/output.rs"]
mod output;
#[allow(dead_code)]
#[path = "../src/labs/path/part_map.rs"]
mod part_map;
#[path = "../src/labs/path/scenario.rs"]
#[allow(dead_code, unused_imports)]
mod scenario;
#[path = "../src/labs/path/training.rs"]
#[allow(dead_code, unused_imports)]
mod training;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;
use compile_geometry as geometry;
#[allow(dead_code)]
#[path = "../src/labs/path/request.rs"]
mod request;
use input::*;
use part_map::*;
#[path = "../src/labs/path/choice_sources.rs"]
mod choice_sources;
use choice_sources::{CheckedChoiceSources, split_policy};
use serde_json::value::RawValue;
use std::{fs, path::PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: &str) -> Value {
    serde_json::from_slice(&fs::read(root().join(path)).unwrap()).unwrap()
}
struct Fixture {
    header: Value,
    source: String,
    policy: Value,
    choose: ChoosePuzzle,
    boards: BTreeMap<String, BoardSnapshot>,
    map: ValidatedPathPartMap,
}
impl Fixture {
    fn new() -> Self {
        let folder = "packages/content/path/metal-01/";
        let mut header = read("packages/content/levels/metal/metal-01.json");
        let source = serde_json::to_string(&header["lab"]["source"]).unwrap();
        header["lab"] = Value::Null;
        header["estimate"] = Value::Null;
        header["type"] = json!("choose");
        let choose = json!({"options":["tensor","pipeline","offload"],"correct":"tensor","simulate":{
          "tensor":{"board":{"board":"./tensor.json"},"reasonKey":"option.tensor"},
          "pipeline":{"board":{"board":"./pipeline.json"},"reasonKey":"option.pipeline"},
          "offload":{"board":{"board":"./offload.json"},"reasonKey":"option.offload"}}});
        header["choose"] = choose.clone();
        let choose: ChoosePuzzle = serde_json::from_value(choose).unwrap();
        let policy = read(&format!("{folder}board-policies.json"))["metal-01"].clone();
        let boards = choose
            .simulate
            .values()
            .map(|v| {
                (
                    v.board.board.clone(),
                    serde_json::from_value(header["given"].clone()).unwrap(),
                )
            })
            .collect();
        let physics = PhysicsCatalog::parse_json(
            &fs::read_to_string(root().join(format!("{folder}physics.json"))).unwrap(),
        )
        .unwrap();
        let ext: PartCatalog =
            serde_json::from_value(read("packages/content/catalog/path/extension.json")).unwrap();
        let part_map = PathPartMap::parse_json(
            &fs::read(root().join(format!("{folder}part-map.json"))).unwrap(),
        )
        .unwrap();
        let map = validate_path_part_map(
            &part_map,
            &cogore_sim::resources::Resources::builtin().catalog,
            &ext,
            &PhysicsVersion::new("1-2026-10-path-1").unwrap(),
            &physics,
        )
        .unwrap();
        Self {
            header,
            source,
            policy,
            choose,
            boards,
            map,
        }
    }
    fn records(&self) -> Value {
        Value::Object(self.choose.simulate.iter().map(|(id,v)|(id.clone(),json!({"board":v.board.board,"source":serde_json::from_str::<Value>(&self.source).unwrap(),"policy":self.policy}))).collect())
    }
    fn check(&self, raw: &str) -> Result<CheckedChoiceSources, PathError> {
        let raw: Box<RawValue> = serde_json::from_str(raw).unwrap();
        CheckedChoiceSources::check(
            &raw,
            LevelType::Choose,
            Some(&self.choose),
            &self.boards,
            |board| request::check_altitude_tokens(board, |_| Ok(None)),
            |source, policy, board| {
                let mut header = self.header.clone();
                header["given"] = serde_json::to_value(board).unwrap();
                TrustedPathRunContext::from_checked_content(
                    &serde_json::to_vec(&header).unwrap(),
                    source,
                    None,
                    policy,
                    self.map.clone(),
                )
                .map(|_| ())
            },
        )
    }
}
#[test]
fn absent_extension_keeps_exact_policy_bytes_and_checks_duplicate_keys() {
    let f = Fixture::new();
    let raw = serde_json::to_vec_pretty(&f.policy).unwrap();
    let (base, choices) = split_policy(&raw).unwrap();
    assert_eq!(base, raw);
    assert!(choices.is_none());
    assert!(split_policy(br#"{ "schema":1, "schema":1 }"#).is_err());
    assert!(split_policy(br#"{ "schema":1, "sch\u0065ma":1 }"#).is_err());
    assert!(split_policy(&vec![b' '; 8 * 1024 * 1024 + 1]).is_err());
}
#[test]
fn exact_option_sources_are_checked_before_selection_and_keep_raw_bytes() {
    let f = Fixture::new();
    let records = serde_json::to_string(&f.records()).unwrap();
    let source = f.records()["tensor"]["source"].to_string();
    let records = records.replace(&source, &source.replace("\"schema\":1", "\"schema\":1e0"));
    let checked = f.check(&records).unwrap();
    for id in &f.choose.options {
        let row = checked.get(id).unwrap();
        assert_eq!(row.board_reference, f.choose.simulate[id].board.board);
        assert_eq!(row.board, f.boards[&row.board_reference]);
        assert_eq!(row.policy.baseline, row.board);
        assert!(
            std::str::from_utf8(&row.source)
                .unwrap()
                .contains("\"schema\":1e0")
        );
    }
    assert!(checked.get("unknown").is_err());
    let mut extended = f.policy.clone();
    extended["choiceSources"] = serde_json::from_str(&records).unwrap();
    let (base, choice) = split_policy(&serde_json::to_vec(&extended).unwrap()).unwrap();
    assert_eq!(
        serde_json::from_slice::<FixedBoardPolicy>(&base)
            .unwrap()
            .baseline,
        f.boards["./tensor.json"]
    );
    assert!(f.check(choice.unwrap().get()).is_ok());
}
#[test]
fn incomplete_unknown_duplicate_and_unsupported_options_reject() {
    let f = Fixture::new();
    let good = f.records();
    for bad in [
        json!(null),
        json!({}),
        {
            let mut v = good.clone();
            v.as_object_mut().unwrap().remove("offload");
            v
        },
        {
            let mut v = good.clone();
            v["extra"] = v["tensor"].clone();
            v
        },
    ] {
        assert!(f.check(&bad.to_string()).is_err());
    }
    let tensor = good["tensor"].to_string();
    for key in ["tensor", r"tens\u006fr"] {
        let raw = format!(
            "{{\"tensor\":{tensor},\"{key}\":{tensor},\"pipeline\":{},\"offload\":{}}}",
            good["pipeline"], good["offload"]
        );
        assert!(f.check(&raw).is_err());
    }
    let raw: Box<RawValue> = serde_json::from_str(&good.to_string()).unwrap();
    assert!(
        CheckedChoiceSources::check(
            &raw,
            LevelType::Build,
            Some(&f.choose),
            &f.boards,
            |_| Ok(()),
            |_, _, _| Ok(())
        )
        .is_err()
    );
    assert!(f.check(&good.to_string()).is_ok());
}
#[test]
fn sealed_board_policy_source_and_record_authority_rejects_mismatch() {
    let f = Fixture::new();
    let good = f.records();
    for bad in [
        {
            let mut v = good.clone();
            v["offload"]["board"] = json!("./tensor.json");
            v
        },
        {
            let mut v = good.clone();
            v["pipeline"]["policy"]["baseline"]["parts"][0]["x"] = json!(1);
            v
        },
        {
            let mut v = good.clone();
            v["offload"]["source"]["physics"]["sha256"] = json!("0".repeat(64));
            v
        },
        {
            let mut v = good.clone();
            v["offload"]["physics"] = json!({});
            v
        },
        {
            let mut v = good.clone();
            v["tensor"]["policy"]["unknown"] = json!(1);
            v
        },
    ] {
        assert!(f.check(&bad.to_string()).is_err());
    }
    assert!(f.check(&good.to_string()).is_ok());
}
#[test]
fn original_number_tokens_reject_near_integers_before_typed_conversion() {
    let f = Fixture::new();
    let good = f.records().to_string();
    assert!(
        f.check(&good.replace("\"schema\":1", "\"schema\":1.00000000000000000001"))
            .is_err()
    );
    assert!(
        f.check(&good.replace("\"schema\":1", "\"schema\":-0"))
            .is_err()
    );
    assert!(f.check(&good).is_ok());
}

#[test]
fn null_extension_missing_board_and_empty_option_ids_reject() {
    let mut f = Fixture::new();
    let mut policy = f.policy.clone();
    policy["choiceSources"] = Value::Null;
    let (_, choices) = split_policy(&serde_json::to_vec(&policy).unwrap()).unwrap();
    assert!(f.check(choices.unwrap().get()).is_err());
    let good = f.records().to_string();
    f.boards.remove("./offload.json");
    assert!(f.check(&good).is_err());
    let mut f = Fixture::new();
    f.choose.options[0] = String::new();
    assert!(f.check(&good).is_err());
}
#[test]
fn duplicate_record_and_policy_fields_reject_even_when_the_values_agree() {
    let f = Fixture::new();
    let good = f.records().to_string();
    let bad = good.replacen(
        "\"board\":\"./offload.json\"",
        "\"board\":\"./offload.json\",\"board\":\"./offload.json\"",
        1,
    );
    assert_ne!(good, bad);
    assert!(f.check(&bad).is_err());
    let bad = good.replacen("\"schema\":1", "\"schema\":1,\"schema\":1", 1);
    assert_ne!(good, bad);
    assert!(f.check(&bad).is_err());
    assert!(f.check(&good).is_ok());
}

#[test]
fn raw_board_altitude_is_checked_before_policy_conversion() {
    let f = Fixture::new();
    let mut records = f.records();
    records["offload"]["policy"]["baseline"]["parts"][0]["props"]["altitudeMm"] = json!(4);
    let raw = records
        .to_string()
        .replace("\"altitudeMm\":4", "\"altitudeMm\":4.000000000000000001");
    let raw: Box<RawValue> = serde_json::from_str(&raw).unwrap();
    let mut boards = f.boards.clone();
    boards.get_mut("./offload.json").unwrap().parts[0]
        .props
        .insert(
            "altitudeMm".into(),
            serde_json::from_value(json!(4)).unwrap(),
        );
    assert!(
        CheckedChoiceSources::check(
            &raw,
            LevelType::Choose,
            Some(&f.choose),
            &boards,
            |board| request::check_altitude_tokens(board, |_| Ok(Some("altitudeMm"))),
            |_, _, _| Ok(())
        )
        .is_err()
    );
}

#[allow(dead_code)]
#[path = "../src/labs/path/answer_measure.rs"]
mod answer_measure;

#[test]
fn raw_measure_boundary_matches_typed_shapes_and_keeps_exact_bytes() {
    use answer_measure::AnswerMeasure;
    use choice_sources::{check_answer_measure, split_answer_measure};
    let pair =
        r#"{"kind":"latencyDifference","minuendSource":"glass","subtrahendSource":"microwave"}"#;
    let order = serde_json::json!({"kind":"latencyOrder","sources":(0..6).map(|n|serde_json::json!({"stepId":format!("step{n}"),"sourceId":format!("source{n}")})).collect::<Vec<_>>()});
    let mut cases = vec![
        pair.to_owned(),
        order.to_string(),
        pair.replace("latencyDifference", "latencyLessThan")
            .replace("minuendSource", "leftSource")
            .replace("subtrahendSource", "rightSource"),
    ];
    cases.extend(
        [
            "null",
            "{}",
            "[]",
            r#"{"kind":"unknown"}"#,
            r#"{"kind":null}"#,
        ]
        .into_iter()
        .map(str::to_owned),
    );
    for change in [
        pair.replace("glass", "microwave"),
        pair.replace("glass", ""),
        pair.replace("glass", &"x".repeat(33)),
        pair.replace("glass", "bad id"),
        pair.replace("\"minuendSource\":", "\"extra\":"),
        pair.replace("\"kind\":", "\"kind\":\"latencyDifference\",\"kind\":"),
        pair.replace("\"glass\"", "null"),
    ] {
        cases.push(change);
    }
    for count in [0, 5, 7] {
        let mut x = order.clone();
        x["sources"] = serde_json::json!(
            (0..count)
                .map(|n| serde_json::json!({"stepId":format!("s{n}"),"sourceId":format!("r{n}")}))
                .collect::<Vec<_>>()
        );
        cases.push(x.to_string());
    }
    for field in ["stepId", "sourceId"] {
        let mut x = order.clone();
        x["sources"][1][field] = x["sources"][0][field].clone();
        cases.push(x.to_string());
    }
    for raw in cases {
        assert_eq!(
            check_answer_measure(raw.as_bytes()).is_ok(),
            AnswerMeasure::parse(raw.as_bytes()).is_ok(),
            "{raw}"
        );
    }
    for raw in [
        pair.replace(
            "\"kind\":",
            "\"ki\\u006ed\":\"latencyDifference\",\"kind\":",
        ),
        order
            .to_string()
            .replace("\"stepId\":", "\"step\\u0049d\":\"repeated\",\"stepId\":"),
    ] {
        assert!(check_answer_measure(raw.as_bytes()).is_err());
    }
    assert!(check_answer_measure(&[b' '; 1025]).is_err());
    let raw = format!("{{\"answerMeasure\": {pair} ,\"schema\":1}}");
    let (_, saved) = split_answer_measure(raw.as_bytes()).unwrap();
    assert_eq!(saved.unwrap().get(), pair);
    assert_eq!(
        split_answer_measure(br#"{ "schema": 1 }"#).unwrap().0,
        br#"{ "schema": 1 }"#
    );
}
