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

// This test includes the shared module but uses only its focused entry points.
#[allow(dead_code)]
#[path = "../src/labs/path/choice_sources.rs"]
mod choice_sources;
#[allow(dead_code)]
#[path = "../src/labs/path/request.rs"]
mod request;
use choice_sources::{CheckedChoiceSources, split_policy};
use cogore_content::{BoardSnapshot, LevelSpec, LevelText, LevelType, PartCatalog};
use part_map::{FixedBoardPolicy, PathPartMap, ValidatedPathPartMap, validate_path_part_map};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fs, path::PathBuf};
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
    header: Value,
    raw_policy: Vec<u8>,
    boards: BTreeMap<String, BoardSnapshot>,
    map: ValidatedPathPartMap,
}
impl Fixture {
    fn load() -> Self {
        let raw = read("packages/content/levels/fabric/fabric-03.json");
        let level: LevelSpec = serde_json::from_slice(&raw).unwrap();
        let mut header = value(&raw);
        header["lab"] = Value::Null;
        let folder = "packages/content/path/fabric-03";
        let physics = PhysicsCatalog::parse_json(
            std::str::from_utf8(&read(format!("{folder}/physics.json"))).unwrap(),
        )
        .unwrap();
        let extension: PartCatalog =
            serde_json::from_slice(&read(format!("{folder}/extension.json"))).unwrap();
        let part_map = PathPartMap::parse_json(&read(format!("{folder}/part-map.json"))).unwrap();
        let map = validate_path_part_map(
            &part_map,
            &resources::Resources::builtin().catalog,
            &extension,
            &PhysicsVersion::new("1-2026-10-path-1").unwrap(),
            &physics,
        )
        .unwrap();
        cogore_content::validate_level(&level, map.parts()).unwrap();
        let boards = level
            .choose
            .as_ref()
            .unwrap()
            .simulate
            .values()
            .map(|v| {
                (
                    v.board.board.clone(),
                    serde_json::from_slice(&read(format!(
                        "packages/content/levels/fabric/{}",
                        v.board.board
                    )))
                    .unwrap(),
                )
            })
            .collect();
        let policies = read(format!("{folder}/board-policies.json"));
        let rows: BTreeMap<String, Box<RawValue>> = serde_json::from_slice(&policies).unwrap();
        let raw_policy = rows["fabric-03"].get().as_bytes().to_vec();
        Self {
            level,
            header,
            raw_policy,
            boards,
            map,
        }
    }
    fn context(
        &self,
        source: &[u8],
        policy: &FixedBoardPolicy,
        board: &BoardSnapshot,
    ) -> Result<TrustedPathRunContext, PathError> {
        let mut header = self.header.clone();
        header["given"] = serde_json::to_value(board).unwrap();
        TrustedPathRunContext::from_checked_content(
            &serde_json::to_vec(&header).unwrap(),
            source,
            None,
            policy,
            self.map.clone(),
        )
    }
    fn check(&self, raw: &RawValue) -> Result<CheckedChoiceSources, PathError> {
        CheckedChoiceSources::check(
            raw,
            LevelType::Choose,
            self.level.choose.as_ref(),
            &self.boards,
            |board| request::check_altitude_tokens(board, |_| Ok(None)),
            |source, policy, board| self.context(source, policy, board).map(|_| ()),
        )
    }
    fn choices(&self) -> CheckedChoiceSources {
        let (_, raw) = split_policy(&self.raw_policy).unwrap();
        self.check(raw.as_ref().unwrap()).unwrap()
    }
    fn run(&self, row: &choice_sources::CheckedChoiceSource) -> Vec<u8> {
        let context = self.context(&row.source, &row.policy, &row.board).unwrap();
        let prepared = request::prepare_level_request(
            &context,
            &serde_json::to_vec(&json!({"board":row.board})).unwrap(),
            PreparationTarget::FullRun,
        )
        .unwrap();
        PathHost::run(&prepared, Detail::Full).unwrap()
    }
}
fn exact_time(terms: &[(u128, u128)]) -> u64 {
    fn gcd(mut a: u128, mut b: u128) -> u128 {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    }
    let (mut num, mut den) = (0, 1);
    for &(n, d) in terms {
        let g = gcd(den, d);
        num = num * (d / g) + n * (den / g);
        den *= d / g;
        let g = gcd(num, den);
        num /= g;
        den /= g;
    }
    u64::try_from(num.div_ceil(den)).unwrap()
}
#[test]
fn three_real_workloads_keep_literal_hbm_peer_network_and_pcie_costs() {
    let f = Fixture::load();
    let choices = f.choices();
    let propagation = (1_000_000_000_000u128).div_ceil(299_792_458);
    let hbm = (70_000_000_000 * 1_000_000_000_000, 3_350_000_000_000);
    let expected = [
        (
            "tensor",
            exact_time(&[
                hbm,
                (2 * 524_288 * 1_000_000_000_000, 450_000_000_000),
                (2 * propagation, 1),
            ]),
        ),
        (
            "pipeline",
            exact_time(&[
                hbm,
                hbm,
                (16384 * 1_000_000_000_000, 450_000_000_000),
                (16384 * 8 * 1_000_000_000_000, 400_000_000_000),
                (2 * propagation + 130_000, 1),
            ]),
        ),
        (
            "offload",
            exact_time(&[
                hbm,
                hbm,
                (
                    70_000_000_000 * 8 * 130 * 1_000_000_000_000,
                    32_000_000_000 * 16 * 128,
                ),
                (50_000, 1),
            ]),
        ),
    ];
    let mut evidence = BTreeMap::new();
    for (option, expected) in expected {
        let bytes = f.run(choices.get(option).unwrap());
        let result = value(&bytes);
        let message = &result["result"]["identity"]["messages"][0];
        let actual = message["latencyPs"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        assert_eq!(actual, expected, "{option}");
        assert_eq!(actual <= 30_000_000_000, option == "tensor");
        evidence.insert(option, result);
    }
    if let Some(out) = std::env::var_os("FABRIC03_REPORT") {
        fs::write(out, serde_json::to_vec_pretty(&evidence).unwrap()).unwrap();
    }
}
#[test]
fn the_fabric_extension_allows_one_incoming_and_one_outgoing_peer_transfer() {
    let f = Fixture::load();
    let choices = f.choices();
    let row = choices.get("tensor").unwrap();
    assert_eq!(row.board_reference, "./fabric-03.tensor.json");
    let original: PartCatalog =
        serde_json::from_slice(&read("packages/content/catalog/path/extension.json")).unwrap();
    assert_eq!(
        original.parts["hw.gpu.h100"]
            .ports
            .iter()
            .find(|p| p.id == "peer")
            .unwrap()
            .max_links,
        1
    );
    assert_eq!(
        f.map.parts().parts["hw.gpu.h100"]
            .ports
            .iter()
            .find(|p| p.id == "peer")
            .unwrap()
            .max_links,
        2
    );
    for part in &row.board.parts {
        assert_eq!(
            row.board
                .connections
                .iter()
                .filter(|c| c.from.node == part.id && c.from.port == "peer")
                .count(),
            1
        );
        assert_eq!(
            row.board
                .connections
                .iter()
                .filter(|c| c.to.node == part.id && c.to.port == "peer")
                .count(),
            1
        );
    }
    let reply = value(&f.run(row));
    assert!(
        reply["result"]["identity"]["messages"][0]["latencyPs"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            < 21_000_000_000
    );
}
#[test]
fn two_outgoing_resources_cannot_claim_independent_peer_bandwidth() {
    let f = Fixture::load();
    let choices = f.choices();
    let row = choices.get("tensor").unwrap();
    assert_eq!(row.board_reference, "./fabric-03.tensor.json");
    let mut source = value(&row.source);
    let mut policy = row.policy.clone();
    source["resources"][1]["ownerNode"] = json!("gpu1");
    source["segments"][1]["from"] = json!("gpu1");
    source["segments"][1]["to"] = json!("gpu2");
    let first = policy.baseline.connections[0].clone();
    let second = &mut policy.baseline.connections[1];
    second.from = first.from;
    second.to = first.to;
    let error = f
        .context(
            &serde_json::to_vec(&source).unwrap(),
            &policy,
            &policy.baseline,
        )
        .unwrap_err();
    assert!(
        error
            .message
            .contains("physical output port can have only one resource"),
        "{error:?}"
    );
    assert!(!f.run(row).is_empty());
}
#[test]
fn old_board_only_choose_keeps_exact_run_bytes_and_caller_overrides_reject() {
    let f = Fixture::load();
    let choices = f.choices();
    let row = choices.get("tensor").unwrap();
    assert_eq!(row.board_reference, "./fabric-03.tensor.json");
    let old = serde_json::to_vec_pretty(&row.policy).unwrap();
    let (split, extension) = split_policy(&old).unwrap();
    assert_eq!(old, split);
    assert!(extension.is_none());
    let policy: FixedBoardPolicy = serde_json::from_slice(&split).unwrap();
    let context = f.context(&row.source, &policy, &row.board).unwrap();
    let raw = serde_json::to_vec(&json!({"board":row.board})).unwrap();
    let prepared =
        request::prepare_level_request(&context, &raw, PreparationTarget::FullRun).unwrap();
    assert_eq!(f.run(row), PathHost::run(&prepared, Detail::Full).unwrap());
    for key in [
        "source", "workload", "policy", "physics", "catalog", "prices", "par",
    ] {
        let mut raw = json!({"board":row.board});
        raw[key] = json!({});
        assert!(
            request::prepare_level_request(
                &context,
                &serde_json::to_vec(&raw).unwrap(),
                PreparationTarget::FullRun
            )
            .is_err()
        );
    }
    assert!(request::prepare_level_request(&context, &raw, PreparationTarget::FullRun).is_ok());
}
#[test]
fn fabric_content_has_the_exact_concepts_text_and_browser_ids() {
    let f = Fixture::load();
    assert_eq!(
        f.level.concepts,
        ["distributed-compute", "memory-hierarchy"]
    );
    let text: LevelText = serde_json::from_slice(&read(
        "packages/content/text/en/levels/fabric/fabric-03.json",
    ))
    .unwrap();
    cogore_content::validate::validate_level_text(&f.level, &text).unwrap();
    for board in f.boards.values() {
        for id in board
            .parts
            .iter()
            .map(|p| &p.id)
            .chain(board.connections.iter().map(|c| &c.id))
        {
            assert_eq!(id.len(), 12, "{id}");
            assert!(id.bytes().all(|b| b.is_ascii_alphanumeric()));
        }
    }
}

#[allow(dead_code)]
#[path = "../src/labs/path/answer_measure.rs"]
mod answer_measure;
