#![cfg(feature = "labs")]
//! Private native host tests. No public Path or WASM mount is used.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, path::*};
use cogore_sim::resources;
use cogore_sim::{
    SIM_VERSION, SimInput, SimOptions, TestReport, VisualBudget, geo, physical_timing,
};
use serde_json::{Value, json};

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
use input::{PreparationTarget, TrustedPathRunContext};

#[allow(dead_code)]
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
#[allow(dead_code)]
#[path = "../src/labs/path/host.rs"]
mod host;
#[allow(dead_code)]
#[path = "../src/labs/path/project_alpha.rs"]
mod project_alpha;
#[allow(dead_code)]
#[path = "../src/labs/path/project_frames.rs"]
mod project_frames;
#[allow(dead_code)]
#[path = "../src/labs/path/runtime_alpha.rs"]
mod runtime_alpha;
#[allow(dead_code)]
#[path = "../src/labs/path/runtime_frames.rs"]
mod runtime_frames;
use host::{Detail, PathHost};

#[allow(dead_code)]
#[path = "../src/labs/path/fork.rs"]
mod fork;

#[allow(dead_code)]
#[path = "../src/labs/path/answer_measure.rs"]
mod answer_measure;
#[allow(dead_code)]
#[path = "../src/labs/path/request.rs"]
mod request;

use cogore_content::{BoardSnapshot, LevelSpec, PartCatalog, Ps};
use part_map::{FixedBoardPolicy, PathPartMap, validate_path_part_map};

use std::{fs, path::PathBuf};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: impl AsRef<std::path::Path>) -> Vec<u8> {
    fs::read(root().join(path)).unwrap()
}
fn value(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
struct Fixture {
    level: LevelSpec,
    context: TrustedPathRunContext,
    measure: answer_measure::AnswerMeasure,
}
impl Fixture {
    fn load() -> Self {
        let raw = read("packages/content/levels/light/light-01.json");
        let level: LevelSpec = serde_json::from_slice(&raw).unwrap();
        let mut header = value(&raw);
        let source = serde_json::to_vec(&header["lab"]["source"]).unwrap();
        header["lab"] = Value::Null;
        let physics = PhysicsCatalog::parse_json(
            std::str::from_utf8(&read("packages/content/path/light-01/physics.json")).unwrap(),
        )
        .unwrap();
        let extension: PartCatalog =
            serde_json::from_slice(&read("packages/content/catalog/path/extension.json")).unwrap();
        let part_map =
            PathPartMap::parse_json(&read("packages/content/path/light-01/part-map.json")).unwrap();
        let map = validate_path_part_map(
            &part_map,
            &resources::Resources::builtin().catalog,
            &extension,
            &PhysicsVersion::new("1-2026-10-path-1").unwrap(),
            &physics,
        )
        .unwrap();
        cogore_content::validate_level(&level, map.parts()).unwrap();
        let mut policies: Value =
            value(&read("packages/content/path/light-01/board-policies.json"));
        let measure = answer_measure::AnswerMeasure::parse(
            &serde_json::to_vec(
                &policies["light-01"]
                    .as_object_mut()
                    .unwrap()
                    .remove("answerMeasure")
                    .unwrap(),
            )
            .unwrap(),
        )
        .unwrap();
        let policy: FixedBoardPolicy =
            serde_json::from_value(policies["light-01"].clone()).unwrap();
        let context = TrustedPathRunContext::from_checked_content(
            &serde_json::to_vec(&header).unwrap(),
            &source,
            None,
            &policy,
            map,
        )
        .unwrap();
        Self {
            level,
            context,
            measure,
        }
    }
    fn run(&self, board: &BoardSnapshot, distance: Option<u64>) -> (Vec<u8>, Ps) {
        let mut raw = json!({"board":board});
        if let Some(value) = distance {
            raw["selection"] =
                json!({"controls":[{"kind":"distance","controlId":"distance","valueUm":value}]});
        }
        let prepared = request::prepare_level_request(
            &self.context,
            &serde_json::to_vec(&raw).unwrap(),
            PreparationTarget::FullRun,
        )
        .unwrap();
        let measure = self
            .measure
            .bind(self.level.level_type, prepared.design().source())
            .unwrap();
        let reply = PathHost::run(&prepared, Detail::Full).unwrap();
        let ps = measure.evaluate(&reply, prepared.input_hash()).unwrap();
        (reply, ps)
    }
}
#[test]
fn glass_and_microwave_use_real_profiles_and_exact_1200_km_propagation() {
    let f = Fixture::load();
    let (reply, measure) = f.run(&f.level.given, None);
    let reply = value(&reply);
    let rows = reply["result"]["identity"]["messages"].as_array().unwrap();
    let expected = [5_876_870_775u64, 4_003_975_094];
    for (row, expected) in rows.iter().zip(expected) {
        assert_eq!(row["latencyPs"], expected.to_string());
        assert_eq!(row["criticalPath"]["serializationPs"], "5120");
    }
    assert_eq!(measure.get(), 1_872_895_681);
    assert_eq!(
        f.level.estimate.as_ref().unwrap().answer,
        measure.get() as f64 / 1_000_000_000.0
    );
    assert_eq!(f.level.concepts, ["propagation", "latency"]);
    if let Some(path) = std::env::var_os("LIGHT01_PHYSICS_REPORT") {
        std::fs::write(path, serde_json::to_vec_pretty(&reply).unwrap()).unwrap();
    }
}
#[test]
fn alternative_distance_has_a_distinct_real_physical_result() {
    let f = Fixture::load();
    let board: BoardSnapshot =
        serde_json::from_slice(&read("packages/content/levels/light/light-01.alt.json")).unwrap();
    let (reply, measure) = f.run(&board, Some(1_000_000_000_000));
    let reply = value(&reply);
    let expected = [4_897_393_166u64, 3_336_646_765];
    for (row, expected) in reply["result"]["identity"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .zip(expected)
    {
        assert_eq!(row["latencyPs"], expected.to_string());
    }
    assert_eq!(measure.get(), 1_560_746_401);
    assert_ne!(measure.get(), f.run(&f.level.given, None).1.get());
}
#[test]
fn sealed_route_and_source_reject_player_override_and_recover() {
    let f = Fixture::load();
    for key in [
        "source",
        "physics",
        "policy",
        "answerMeasure",
        "catalog",
        "prices",
    ] {
        let mut raw = json!({"board":f.level.given});
        raw[key] = json!({});
        assert!(
            request::prepare_level_request(
                &f.context,
                &serde_json::to_vec(&raw).unwrap(),
                PreparationTarget::FullRun
            )
            .is_err(),
            "{key}"
        );
    }
    let mut board = f.level.given.clone();
    board.connections.clear();
    assert!(
        request::prepare_level_request(
            &f.context,
            &serde_json::to_vec(&json!({"board":board})).unwrap(),
            PreparationTarget::FullRun
        )
        .is_err()
    );
    assert_eq!(f.run(&f.level.given, None).1.get(), 1_872_895_681);
}
