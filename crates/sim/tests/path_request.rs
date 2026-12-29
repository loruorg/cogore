#![cfg(feature = "labs")]
//! Raw private player request checks. Immutable pack authority is still separate.
use cogore_content::{
    BoardSnapshot, EthernetForward, HardwareProfile, LevelSpec, Medium, ParValues, PartCatalog,
    PartSpec, PhysicsCatalog, canonicalize, path::*,
};
use cogore_sim::resources;
use cogore_sim::{
    SIM_VERSION, SimInput, SimOptions, TestReport, VisualBudget, geo, physical_timing,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
// This test includes the shared module but uses only its focused entry points.
#[allow(dead_code)]
#[path = "../src/labs/path/request.rs"]
mod request;
use input::*;
use part_map::*;
use request::prepare_level_request;

const EMPTY: &[u8] = br#"{"controls":[]}"#;
fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}
fn raw(value: &impl serde::Serialize) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}
// This independent byte oracle uses serde_json's sorted Value maps. It does not
// call the native Path canonical writer or read a prepared result to make expected data.
fn expected_bytes(value: &Value) -> Vec<u8> {
    fn sorted(value: &Value) -> Value {
        match value {
            Value::Object(values) => {
                let ordered: BTreeMap<_, _> = values.iter().map(|(k, v)| (k, sorted(v))).collect();
                Value::Object(ordered.into_iter().map(|(k, v)| (k.clone(), v)).collect())
            }
            Value::Array(values) => Value::Array(values.iter().map(sorted).collect()),
            value => value.clone(),
        }
    }
    raw(&sorted(value))
}
fn expected_sha(domain: &[u8], value: &impl serde::Serialize) -> String {
    let mut digest = Sha256::new();
    digest.update(domain);
    digest.update(expected_bytes(&serde_json::to_value(value).unwrap()));
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn physics() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth.fast","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.slow","rateBps":100000000000_u64,"fixedPs":"10","forward":{"kind":"source"}},
        {"kind":"deviceDelay","id":"wait","fixedPs":"5"}
    ]);
    serde_json::from_value(value).unwrap()
}

fn ethernet(physics: &PhysicsCatalog) -> Value {
    json!({
        "kind":"path","schema":1,
        "physics":{"version":physics.version,"sha256":physics_catalog_hash(physics).unwrap()},
        "horizonPs":"1000000000",
        "nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[{"kind":"literal","id":"distance","distanceUm":1000000}],
        "geometries":[{"kind":"surface","id":"line","distanceId":"distance","routeFactorPpm":1000000}],
        "resources":[{"kind":"ethernetEgress","id":"egress","ownerNode":"a","port":"out","profileId":"eth.fast","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}],
        "segments":[{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"egress","geometryId":"line","medium":"vacuum"}],
        "routes":[{"id":"route","segments":["wire"]}],
        "pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"ethernetFrame","bytes":64},"releasePs":"0"},
        "controls":[
            {"kind":"profile","id":"rate","target":{"kind":"resource","resourceId":"egress"},"allowedProfileIds":["eth.fast","eth.slow"]},
            {"kind":"distance","id":"length","distanceId":"distance","minUm":1000000,"maxUm":3000000,"stepUm":1000000}
        ]
    })
}

struct FixedFixture {
    physics: PhysicsCatalog,
    parts: PartCatalog,
    map: PathPartMap,
    source: PathSpec,
    policy: FixedBoardPolicy,
}
impl FixedFixture {
    fn new() -> Self {
        let physics = physics();
        let mut source = ethernet(&physics);
        source["nodes"][0]["boardPartId"] = json!("part_a");
        source["nodes"][1]["boardPartId"] = json!("part_b");
        source["segments"][0]["boardConnectionId"] = json!("edge");
        let mut part: Value = serde_json::from_str(include_str!(
            "../../../packages/content/catalog/parts/host.gpu.h100.json"
        ))
        .unwrap();
        part["id"] = json!("part.endpoint");
        part["props"] = json!({"mode":{"type":"string","default":"fast","values":["fast","slow"],"editable":true},"altitudeMm":{"type":"number","default":0,"min":0,"max":1000000000000_u64,"integer":true,"editable":false}});
        part["ports"] = json!([{"id":"out","dir":"out","protocols":["tcp"],"maxLinks":256,"defaultSide":"right"},{"id":"in","dir":"in","protocols":["tcp"],"maxLinks":256,"defaultSide":"left"}]);
        let part: PartSpec = serde_json::from_value(part).unwrap();
        let parts = PartCatalog {
            version: "parts.1".into(),
            parts: BTreeMap::from([(part.id.clone(), part)]),
        };
        let case = |mode: &str, profile: &str| json!({"value":mode,"configuration":{"ports":[{"portId":"out","egress":{"kind":"ethernet","profileId":profile,"mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}},{"portId":"in","receive":"ethernet"}],"delays":[]}});
        let map: PathPartMap = serde_json::from_value(json!({"schema":1,"version":"map.1","partCatalog":{"version":"parts.1","sha256":expected_sha(b"cogore/path/parts/v1\0",&parts)},"physics":source["physics"],"parts":[{"partType":"part.endpoint","availability":"shared","deviceKind":"endpoint","configuration":{"kind":"property","key":"mode","cases":[case("fast","eth.fast"),case("slow","eth.slow")]},"altitude":{"kind":"property","key":"altitudeMm"}}]})).unwrap();
        let board: BoardSnapshot = serde_json::from_value(json!({"schema":1,"catalogVersion":"parts.1","parts":[{"id":"part_a","type":"part.endpoint","props":{"lat":0,"lon":0}},{"id":"part_b","type":"part.endpoint","props":{"lat":0,"lon":1}}],"connections":[{"id":"edge","from":{"node":"part_a","port":"out"},"to":{"node":"part_b","port":"in"},"protocol":"tcp","dir":"one","tls":false,"medium":"vacuum","lengthM":1}]})).unwrap();
        let policy = FixedBoardPolicy {
            schema: 1,
            kind: FixedPolicyKind::FixedTopology,
            baseline: canonicalize(&board, &parts).unwrap(),
            delay_owners: vec![],
            connections: vec![ConnectionBinding {
                connection_id: id("edge"),
                segment_id: id("wire"),
                length: LengthPolicy::Explicit,
            }],
            control_mirrors: vec![
                ControlMirror::Configuration {
                    control_id: id("rate"),
                    part_ids: vec![id("part_a")],
                },
                ControlMirror::Length {
                    control_id: id("length"),
                    connection_ids: vec![id("edge")],
                },
            ],
            free_props: vec![],
        };
        Self {
            physics,
            parts,
            map,
            source: serde_json::from_value(source).unwrap(),
            policy,
        }
    }
    fn checked_map(&self) -> Result<ValidatedPathPartMap, PathError> {
        validate_path_part_map(
            &self.map,
            &self.parts,
            &PartCatalog {
                version: "empty.1".into(),
                parts: BTreeMap::new(),
            },
            &PhysicsVersion::new("parts.1").unwrap(),
            &self.physics,
        )
    }
    fn header(&self) -> LevelSpec {
        let mut level: LevelSpec = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.json"
        ))
        .unwrap();
        level.id = "private-path".into();
        level.slug = "private-path".into();
        level.sim_version = SIM_VERSION.into();
        level.given = self.policy.baseline.clone();
        level.price_table = level.given.price_table.clone();
        level.seed = 42;
        level
    }
    fn context_with(
        &self,
        header: &LevelSpec,
        par: Option<ParValues>,
    ) -> Result<TrustedPathRunContext, PathError> {
        TrustedPathRunContext::from_checked_content(
            &raw(header),
            &raw(&self.source),
            par,
            &self.policy,
            self.checked_map()?,
        )
    }
    fn context(&self) -> TrustedPathRunContext {
        self.context_with(&self.header(), None).unwrap()
    }
}

fn encoded(board: &BoardSnapshot, extra: &str) -> Vec<u8> {
    format!(
        "{{\"board\":{}{extra}}}",
        serde_json::to_string(board).unwrap()
    )
    .into_bytes()
}

#[test]
fn omitted_request_fields_keep_exact_prepared_defaults_and_fractional_layout() {
    let fixture = FixedFixture::new();
    let context = fixture.context();
    let mut board = fixture.policy.baseline.clone();
    board.parts[0].x = 1.25;
    let expected = prepare_level(
        &context,
        LevelRunRequest {
            board: &board,
            seed: None,
            options: SimOptions::default(),
        },
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    let actual =
        prepare_level_request(&context, &encoded(&board, ""), PreparationTarget::FullRun).unwrap();
    assert_eq!(actual.canonical_input(), expected.canonical_input());
    assert_eq!(actual.input_hash(), expected.input_hash());
    let source: Value = serde_json::from_slice(actual.canonical_input()).unwrap();
    assert_eq!(source["source"]["input"]["seed"], "42");
    assert_eq!(source["source"]["input"]["board"]["parts"][0]["x"], 1.25);
    assert!(source["boardBinding"].is_object());
}

#[test]
fn null_authority_unknown_fields_and_level_replacement_reject_then_recover() {
    let fixture = FixedFixture::new();
    let context = fixture.context();
    let board = &fixture.policy.baseline;
    let good = encoded(board, "");
    let before = prepare_level_request(&context, &good, PreparationTarget::FullRun).unwrap();
    for extra in [
        ",\"seed\":null",
        ",\"selection\":null",
        ",\"options\":null",
        ",\"level\":{}",
        ",\"lab\":{}",
        ",\"par\":{}",
        ",\"physics\":{}",
        ",\"policy\":{}",
        ",\"resolvedSpec\":{}",
        ",\"state\":{}",
        ",\"kind\":\"sandbox\"",
        ",\"options\":{\"sandbox\":true}",
        ",\"options\":{\"stopOnFail\":true}",
        ",\"options\":{\"par\":{}}",
        ",\"options\":{\"visualBudget\":{\"extra\":0}}",
        ",\"seed\":\"1\",\"s\\u0065ed\":\"2\"",
        ",\"selection\":{\"controls\":[],\"contr\\u006fls\":[]}",
        ",\"options\":{\"hintTier\":0,\"hintT\\u0069er\":1}",
    ] {
        assert!(
            prepare_level_request(&context, &encoded(board, extra), PreparationTarget::FullRun)
                .is_err(),
            "accepted {extra}"
        );
        let after = prepare_level_request(&context, &good, PreparationTarget::FullRun).unwrap();
        assert_eq!(before.canonical_input(), after.canonical_input());
    }
    assert!(
        prepare_level_request(&context, br#"{"board":null}"#, PreparationTarget::FullRun).is_err()
    );
}

#[test]
fn raw_selection_tokens_are_checked_before_any_float_conversion() {
    let fixture = FixedFixture::new();
    let context = fixture.context();
    let board = &fixture.policy.baseline;
    let valid = ",\"selection\":{\"controls\":[{\"kind\":\"distance\",\"controlId\":\"length\",\"valueUm\":1e6}]}";
    let exact = prepare_level_request(&context, &encoded(board, valid), PreparationTarget::FullRun)
        .unwrap();
    let integer = valid.replace("1e6", "1000000");
    let same = prepare_level_request(
        &context,
        &encoded(board, &integer),
        PreparationTarget::FullRun,
    )
    .unwrap();
    assert_eq!(exact.canonical_input(), same.canonical_input());
    for token in ["1000000.00000000001", "1e-999", "-0", "9007199254740993"] {
        assert!(
            prepare_level_request(
                &context,
                &encoded(board, &valid.replace("1e6", token)),
                PreparationTarget::FullRun
            )
            .is_err(),
            "accepted {token}"
        );
    }
    for extra in [
        ",\"options\":{\"hintTier\":-0}",
        ",\"options\":{\"samplesPerClass\":48.00000000000000001}",
    ] {
        assert!(
            prepare_level_request(&context, &encoded(board, extra), PreparationTarget::FullRun)
                .is_err()
        );
    }
}

#[test]
fn required_board_cannot_change_fixed_topology_or_fall_back_to_sandbox() {
    let fixture = FixedFixture::new();
    let context = fixture.context();
    let mut board = fixture.policy.baseline.clone();
    board.connections.clear();
    assert!(
        prepare_level_request(&context, &encoded(&board, ""), PreparationTarget::FullRun).is_err()
    );
    board = fixture.policy.baseline.clone();
    board.connections[0].cut = true;
    assert!(
        prepare_level_request(&context, &encoded(&board, ""), PreparationTarget::FullRun).is_err()
    );
    let run = prepare_level_request(
        &context,
        &encoded(&fixture.policy.baseline, ""),
        PreparationTarget::FullRun,
    )
    .unwrap();
    assert!(run.is_level());
    assert!(run.design().board_binding().is_some());
}

#[test]
fn seed_strings_keep_full_u64_and_request_byte_limit_is_checked_first() {
    let fixture = FixedFixture::new();
    let context = fixture.context();
    let board = &fixture.policy.baseline;
    let value = prepare_level_request(
        &context,
        &encoded(board, ",\"seed\":\"18446744073709551615\""),
        PreparationTarget::FullRun,
    )
    .unwrap();
    let value: Value = serde_json::from_slice(value.canonical_input()).unwrap();
    assert_eq!(value["source"]["input"]["seed"], "18446744073709551615");
    for seed in [
        "0",
        "\"00\"",
        "\"-0\"",
        "\"+1\"",
        "\"1e0\"",
        "\"18446744073709551616\"",
    ] {
        assert!(
            prepare_level_request(
                &context,
                &encoded(board, &format!(",\"seed\":{seed}")),
                PreparationTarget::FullRun
            )
            .is_err(),
            "accepted {seed}"
        );
    }
    let too_large = vec![b' '; MAX_PATH_INPUT_BYTES + 1];
    let error =
        prepare_level_request(&context, &too_large, PreparationTarget::FullRun).unwrap_err();
    assert!(error.message.contains("2 MiB"));
}

#[test]
fn mapped_altitude_uses_original_integer_tokens_and_keeps_fractional_coordinates() {
    let fixture = FixedFixture::new();
    let context = fixture.context();
    let mut board = serde_json::to_value(&fixture.policy.baseline).unwrap();
    board["parts"][0]["x"] = json!(1.25);
    board["parts"][0]["props"]["altitudeMm"] = json!("_ALTITUDE_");
    let template = serde_json::to_string(&json!({"board":board})).unwrap();
    let run = |token: &str| {
        prepare_level_request(
            &context,
            template.replace("\"_ALTITUDE_\"", token).as_bytes(),
            PreparationTarget::FullRun,
        )
    };
    let expected = run("0").unwrap();
    for token in ["0.0", "0e8", "0.00e-1"] {
        assert_eq!(
            run(token).unwrap().canonical_input(),
            expected.canonical_input()
        );
    }
    for token in [
        "1000000000000.00001",
        "0.0000000000000000001",
        "1e-999",
        "-0",
        "-0.0",
        "-0e8",
        "1000000000001",
        "\"0\"",
    ] {
        assert!(run(token).is_err(), "accepted altitude {token}");
    }
    let duplicate = template.replace(
        "\"altitudeMm\":\"_ALTITUDE_\"",
        "\"altitudeMm\":0,\"altitudeM\\u006d\":0",
    );
    assert!(
        prepare_level_request(&context, duplicate.as_bytes(), PreparationTarget::FullRun).is_err()
    );
    assert_eq!(
        run("0").unwrap().canonical_input(),
        expected.canonical_input()
    );
}
