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

use cogore_content::{BoardSnapshot, LevelSpec, PartCatalog};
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
    fn load(id: &str) -> Self {
        let raw = read(format!("packages/content/levels/light/{id}.json"));
        let level: LevelSpec = serde_json::from_slice(&raw).unwrap();
        let mut header = value(&raw);
        let source = serde_json::to_vec(&header["lab"]["source"]).unwrap();
        header["lab"] = Value::Null;
        let asset = format!("packages/content/path/{id}");
        let physics = PhysicsCatalog::parse_json(
            std::str::from_utf8(&read(format!("{asset}/physics.json"))).unwrap(),
        )
        .unwrap();
        let ext = root().join(format!("{asset}/extension.json"));
        let ext = if ext.exists() {
            fs::read(ext).unwrap()
        } else {
            read("packages/content/catalog/path/extension.json")
        };
        let extension: PartCatalog = serde_json::from_slice(&ext).unwrap();
        let part_map = PathPartMap::parse_json(&read(format!("{asset}/part-map.json"))).unwrap();
        let map = validate_path_part_map(
            &part_map,
            &resources::Resources::builtin().catalog,
            &extension,
            &PhysicsVersion::new("1-2026-10-path-1").unwrap(),
            &physics,
        )
        .unwrap();
        cogore_content::validate_level(&level, map.parts()).unwrap();
        let mut policy = value(&read(format!("{asset}/board-policies.json")))[id].clone();
        let measure = answer_measure::AnswerMeasure::parse(
            &serde_json::to_vec(
                &policy
                    .as_object_mut()
                    .unwrap()
                    .remove("answerMeasure")
                    .unwrap(),
            )
            .unwrap(),
        )
        .unwrap();
        let policy: FixedBoardPolicy = serde_json::from_value(policy).unwrap();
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
    fn run(
        &self,
        board: &BoardSnapshot,
        selection: Option<Value>,
    ) -> (input::PreparedPathRun, Vec<u8>) {
        let mut request = json!({"board":board});
        if let Some(selection) = selection {
            request["selection"] = selection;
        }
        let input = request::prepare_level_request(
            &self.context,
            &serde_json::to_vec(&request).unwrap(),
            PreparationTarget::FullRun,
        )
        .unwrap();
        let reply = PathHost::run(&input, Detail::Full).unwrap();
        (input, reply)
    }
    fn tune(&self, km: u64, factor: u64) -> (u64, u64) {
        let mut board = self.level.given.clone();
        board
            .connections
            .iter_mut()
            .find(|c| c.id == "lightFiberC7")
            .unwrap()
            .length_m = Some((km * 1000 * factor) as f64 / 1000000.0);
        let selection = json!({"controls":[{"kind":"distance","controlId":"distance","valueUm":km*1000000000},{"kind":"routeFactor","controlId":"fiberFactor","valuePpm":factor}]});
        let (input, reply) = self.run(&board, Some(selection));
        let bound = self
            .measure
            .bind(self.level.level_type, input.design().source())
            .unwrap();
        let (a, b) = bound
            .evaluate_less_than(&reply, input.input_hash())
            .unwrap();
        (a.get(), b.get())
    }
}
#[test]
fn six_routes_have_real_exact_times_and_a_unique_measured_order() {
    let f = Fixture::load("light-02");
    let (input, reply) = f.run(&f.level.given, None);
    let bound = f
        .measure
        .bind_order(
            f.level.level_type,
            input.design().source(),
            &f.level.order_puzzle.as_ref().unwrap().steps,
        )
        .unwrap();
    let order = bound.evaluate_order(&reply, input.input_hash()).unwrap();
    assert_eq!(order, f.level.order_puzzle.as_ref().unwrap().solution);
    let value = value(&reply);
    let rows = value["result"]["identity"]["messages"].as_array().unwrap();
    let expected = [
        4_003_975_094u64,
        5_876_870_775,
        31_370_224_247,
        43_203_448_953,
        74_391_329_535,
        238_788_499_336,
    ];
    for (row, time) in rows.iter().zip(expected) {
        assert_eq!(row["latencyPs"], time.to_string());
    }
    assert_eq!(rows[5]["criticalPath"]["devicePs"], "50000000");
    assert_eq!(rows[5]["criticalPath"]["serializationPs"], "5120");
    if let Some(path) = std::env::var_os("LIGHT02_PHYSICS_REPORT") {
        fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    }
}
#[test]
fn geostationary_altitude_and_two_real_legs_are_sealed() {
    let f = Fixture::load("light-02");
    let sat = f
        .level
        .given
        .parts
        .iter()
        .find(|p| p.part_type == "geo.sat")
        .unwrap();
    assert_eq!(sat.props["altitudeMm"].number(), Some(35_786_000_000.0));
    let mut board = f.level.given.clone();
    let sat = board
        .parts
        .iter_mut()
        .find(|p| p.part_type == "geo.sat")
        .unwrap();
    sat.props.insert(
        "altitudeMm".into(),
        cogore_content::PropertyValue::Number(550_000_000.0),
    );
    assert!(
        request::prepare_level_request(
            &f.context,
            &serde_json::to_vec(&json!({"board":board})).unwrap(),
            PreparationTarget::FullRun
        )
        .is_err()
    );
    let mut board = f.level.given.clone();
    board
        .connections
        .iter_mut()
        .find(|c| c.id == "lightGeoUp01")
        .unwrap()
        .length_m = Some(550000.0);
    assert!(
        request::prepare_level_request(
            &f.context,
            &serde_json::to_vec(&json!({"board":board})).unwrap(),
            PreparationTarget::FullRun
        )
        .is_err()
    );
    assert!(f.run(&f.level.given, None).1.len() > 100);
}
#[test]
fn permitted_distance_and_route_factor_change_the_real_inequality() {
    let f = Fixture::load("light-07");
    for (km, factor, expected, pass) in [
        (1000, 1000000, (7_441_880_163, 4_897_393_166), false),
        (3000, 1000000, (14_664_923_933, 14_692_169_258), true),
        (1500, 1350000, (9_251_473_242, 9_917_215_913), true),
    ] {
        let times = f.tune(km, factor);
        assert_eq!(times, expected);
        assert_eq!(times.0 < times.1, pass);
    }
}
#[test]
fn exact_distance_steps_bracket_both_crossings() {
    let f = Fixture::load("light-07");
    for (km, factor, pass) in [
        (2970, 1000000, false),
        (2980, 1000000, true),
        (1270, 1350000, false),
        (1280, 1350000, true),
    ] {
        let (a, b) = f.tune(km, factor);
        assert_eq!(a < b, pass, "{km} km at {factor}");
    }
}
#[test]
fn physical_controls_reject_off_step_out_of_range_and_missing_mirrors() {
    let f = Fixture::load("light-07");
    for selection in [
        json!({"controls":[{"kind":"distance","controlId":"distance","valueUm":1000000000001u64}]}),
        json!({"controls":[{"kind":"routeFactor","controlId":"fiberFactor","valuePpm":1600000}]}),
        json!({"controls":[{"kind":"distance","controlId":"distance","valueUm":3000000000000u64}]}),
    ] {
        assert!(
            request::prepare_level_request(
                &f.context,
                &serde_json::to_vec(&json!({"board":f.level.given,"selection":selection})).unwrap(),
                PreparationTarget::FullRun
            )
            .is_err()
        );
    }
    assert!(f.tune(3000, 1000000).0 < f.tune(3000, 1000000).1);
}
