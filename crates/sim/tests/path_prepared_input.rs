#![cfg(feature = "labs")]
//! Private native input proof. No public Path host or ranked load is mounted.
use cogore_content::{
    BoardSnapshot, EthernetForward, HardwareProfile, LevelSpec, Medium, ParValues, PartCatalog,
    PartSpec, PhysicsCatalog, PropertyValue, Ps, canonicalize, path::*,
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
// This test includes the shared module but uses only its focused entry points.
#[path = "../src/labs/path/build_choice.rs"]
#[allow(dead_code, unused_imports)]
mod build_choice;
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
use input::*;
use part_map::*;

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
fn assert_identity(run: &PreparedPathRun, expected: &Value) {
    let bytes = expected_bytes(expected);
    assert_eq!(run.canonical_input(), bytes);
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"cogore/path/input/v1\0");
    hasher.update(&bytes);
    assert_eq!(
        run.input_hash().as_str(),
        hasher.finalize().to_hex().as_str()
    );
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

fn delay_source(physics: &PhysicsCatalog) -> Value {
    json!({
        "kind":"path","schema":1,
        "physics":{"version":physics.version,"sha256":physics_catalog_hash(physics).unwrap()},
        "horizonPs":"100", "nodes":[{"id":"a","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[],"resources":[],
        "segments":[{"kind":"delay","id":"wait","from":"a","to":"a","delay":{"kind":"device","profileId":"wait"}}],
        "routes":[{"id":"route","segments":["wait"]}],
        "pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"raw","bytes":1},"releasePs":"0"},
        "controls":[]
    })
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

fn alpha_source(physics: &PhysicsCatalog) -> Value {
    let mut value = delay_source(physics);
    value["pathSets"] = json!([{"id":"main","bindings":[]}]);
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"compute","compute":{"kind":"fixed","durationPs":"7"}}],"microbatches":2,"firstReleasePs":"0"});
    value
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
    fn run(&self, board: &BoardSnapshot, selection: &[u8]) -> Result<PreparedPathRun, PathError> {
        prepare_level(
            &self.context(),
            LevelRunRequest {
                board,
                seed: None,
                options: SimOptions::default(),
            },
            selection,
            PreparationTarget::FullRun,
        )
    }
    fn expected(&self, header: &LevelSpec, board: &BoardSnapshot, par: Option<ParValues>) -> Value {
        let mut level = serde_json::to_value(header).unwrap();
        level["lab"] = json!({"kind":"path","source":self.source});
        let mut resolved = serde_json::to_value(&self.source).unwrap();
        resolved["nodes"][0]["position"] =
            json!({"latMicrodegrees":0,"lonMicrodegrees":0,"altitudeMm":0});
        resolved["nodes"][1]["position"] =
            json!({"latMicrodegrees":0,"lonMicrodegrees":1000000,"altitudeMm":0});
        json!({
            "schema":1,"simVersion":SIM_VERSION,"capability":"path-v1","physics":self.source.physics,
            "source":{"kind":"level","input":{
                "level":level,"board":board,"seed":"42",
                "options":{"sandbox":false,"samplesPerClass":48,"visual":false,"visualBudget":{"perConnectionPerSecond":24,"globalPerSecond":1200},"stopOnFail":false,"timeline":true,"edits":null,"hintTier":0},
                "answer":null,"checkpoints":[],"lab":null,"par":par
            },"selection":{"controls":[]}},
            "resolvedSpec":resolved,"execution":{"kind":"pathSet","pathSetId":"main"},
            "boardBinding":{"version":"map.1","sha256":expected_sha(b"cogore/path/part-map/v1\0",&self.map),"policySha256":expected_sha(b"cogore/path/board-policy/v1\0",&self.policy)}
        })
    }
}

#[test]
fn sandbox_literal_bytes_and_one_nul_domain_are_exact() {
    let physics = physics();
    let source = delay_source(&physics);
    let run = prepare_sandbox(
        &physics,
        &raw(&source),
        Count64::new(0),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    let literal_spec = format!(
        r#"{{"controls":[],"distances":[],"geometries":[],"horizonPs":"100","kind":"path","nodes":[{{"device":{{"kind":"endpoint"}},"id":"a"}}],"pathSets":[{{"bindings":[{{"routeId":"route","slot":"send"}}],"id":"main"}}],"physics":{{"sha256":"{}","version":"{}"}},"resources":[],"routes":[{{"id":"route","segments":["wait"]}}],"schema":1,"segments":[{{"delay":{{"kind":"device","profileId":"wait"}},"from":"a","id":"wait","kind":"delay","to":"a"}}],"workload":{{"kind":"oneWay","message":{{"bytes":1,"kind":"raw"}},"releasePs":"0","routeSlot":"send"}}}}"#,
        physics_catalog_hash(&physics).unwrap(),
        physics.version
    );
    let expected = format!(
        r#"{{"capability":"path-v1","execution":{{"kind":"pathSet","pathSetId":"main"}},"physics":{{"sha256":"{}","version":"{}"}},"resolvedSpec":{},"schema":1,"simVersion":"{}","source":{{"kind":"sandbox","seed":"0","selection":{{"controls":[]}},"spec":{}}}}}"#,
        physics_catalog_hash(&physics).unwrap(),
        physics.version,
        literal_spec,
        SIM_VERSION,
        literal_spec
    );
    assert_eq!(run.canonical_input(), expected.as_bytes());
    let mut digest = blake3::Hasher::new();
    digest.update(b"cogore/path/input/v1\0");
    digest.update(expected.as_bytes());
    assert_eq!(
        run.input_hash().as_str(),
        digest.finalize().to_hex().as_str()
    );
    for domain in [
        b"cogore/path/input/v1".as_slice(),
        b"cogore/path/input/v1\\0",
        b"cogore/path/result/v1\0",
    ] {
        let mut wrong = blake3::Hasher::new();
        wrong.update(domain);
        wrong.update(expected.as_bytes());
        assert_ne!(
            run.input_hash().as_str(),
            wrong.finalize().to_hex().as_str()
        );
    }
    assert!(!run.is_level());
    assert_eq!(run.path_set_id(), &id("main"));
    assert_eq!(run.set_index(), 0);
    assert!(run.design().board_binding().is_none());
}

#[test]
fn fixed_identity_matches_native_level_defaults_and_complete_checked_binding() {
    let f = FixedFixture::new();
    let run = f.run(&f.policy.baseline, EMPTY).unwrap();
    assert!(run.is_level());
    assert_identity(&run, &f.expected(&f.header(), &f.policy.baseline, None));
    let parsed: Value = serde_json::from_slice(run.canonical_input()).unwrap();
    let level = &parsed["source"]["input"]["level"];
    for absent in [
        "span",
        "geo",
        "tuneControls",
        "replicationTiming",
        "isolationRules",
    ] {
        assert!(level.get(absent).is_none(), "{absent}");
    }
    for present_null in ["estimate", "orderPuzzle", "choose", "survive"] {
        assert_eq!(level[present_null], Value::Null);
        assert!(level.get(present_null).is_some());
    }
}

#[test]
fn level_adapter_preserves_optional_span_geo_and_trusted_par() {
    let f = FixedFixture::new();
    let mut header = f.header();
    header.span = cogore_content::Span::Planet;
    header.geo = Some(cogore_content::GeoMode::Distance);
    let par = ParValues {
        cost_usd_month: 12.5,
        p99_ms: 0.125,
        parts: 2,
    };
    let context = f.context_with(&header, Some(par.clone())).unwrap();
    let run = prepare_level(
        &context,
        LevelRunRequest {
            board: &f.policy.baseline,
            seed: None,
            options: SimOptions::default(),
        },
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    assert_identity(&run, &f.expected(&header, &f.policy.baseline, Some(par)));
    assert_ne!(
        run.input_hash(),
        f.run(&f.policy.baseline, EMPTY).unwrap().input_hash()
    );
}

#[test]
fn frames_and_alpha_get_sealed_static_products_from_the_same_source() {
    let physics = physics();
    for (source, alpha) in [(ethernet(&physics), false), (alpha_source(&physics), true)] {
        let run = prepare_sandbox(
            &physics,
            &raw(&source),
            Count64::new(8),
            EMPTY,
            PreparationTarget::FullRun,
        )
        .unwrap();
        assert_eq!(
            matches!(run.design().work_plan(), compile_design::WorkPlan::Bulk(_)),
            alpha
        );
        let expected = json!({"schema":1,"simVersion":SIM_VERSION,"capability":"path-v1","physics":source["physics"],"source":{"kind":"sandbox","spec":source,"seed":"8","selection":{"controls":[]}},"resolvedSpec":source,"execution":{"kind":"pathSet","pathSetId":"main"}});
        assert_identity(&run, &expected);
    }
}

#[test]
fn only_visual_settings_are_neutral_and_seed_layout_options_par_remain_bound() {
    let f = FixedFixture::new();
    let context = f.context();
    let baseline = f.run(&f.policy.baseline, EMPTY).unwrap();
    let mut visual = SimOptions {
        visual: true,
        ..SimOptions::default()
    };
    visual.visual_budget = VisualBudget {
        per_connection_per_second: 1,
        global_per_second: 2,
    };
    let same = prepare_level(
        &context,
        LevelRunRequest {
            board: &f.policy.baseline,
            seed: None,
            options: visual,
        },
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    assert_eq!(same.canonical_input(), baseline.canonical_input());
    for variant in 0..6 {
        let mut board = f.policy.baseline.clone();
        let mut options = SimOptions::default();
        let mut seed = None;
        match variant {
            0 => seed = Some(Count64::new(43)),
            1 => board.parts[0].x = 16.0,
            2 => options.hint_tier = 1,
            3 => options.edits = Some(3),
            4 => options.timeline = false,
            _ => options.samples_per_class = 64,
        }
        let changed = prepare_level(
            &context,
            LevelRunRequest {
                board: &board,
                seed,
                options,
            },
            EMPTY,
            PreparationTarget::FullRun,
        )
        .unwrap();
        assert_ne!(
            changed.canonical_input(),
            baseline.canonical_input(),
            "{variant}"
        );
        assert_ne!(changed.input_hash(), baseline.input_hash(), "{variant}");
    }
}

#[test]
fn physical_selection_source_order_and_policy_stay_in_the_identity() {
    let f = FixedFixture::new();
    let mut board = f.policy.baseline.clone();
    board.parts[0]
        .props
        .insert("mode".into(), PropertyValue::Text("slow".into()));
    board.connections[0].length_m = Some(2.0);
    let edits = json!({"controls":[{"kind":"profile","controlId":"rate","profileId":"eth.slow"},{"kind":"distance","controlId":"length","valueUm":2000000}]});
    let run = f.run(&board, &raw(&edits)).unwrap();
    let mut expected = f.expected(&f.header(), &board, None);
    expected["source"]["selection"] = edits.clone();
    expected["resolvedSpec"]["resources"][0]["profileId"] = json!("eth.slow");
    expected["resolvedSpec"]["distances"][0]["distanceUm"] = json!(2000000);
    assert_identity(&run, &expected);
    let mut reversed = edits;
    reversed["controls"].as_array_mut().unwrap().reverse();
    let other = f.run(&board, &raw(&reversed)).unwrap();
    assert_eq!(run.design().resolved(), other.design().resolved());
    assert_ne!(run.input_hash(), other.input_hash());

    let physics = physics();
    let source = ethernet(&physics);
    let selected = json!({"controls":[{"kind":"distance","controlId":"length","valueUm":2000000}]});
    let original = prepare_sandbox(
        &physics,
        &raw(&source),
        Count64::new(0),
        &raw(&selected),
        PreparationTarget::FullRun,
    )
    .unwrap();
    let mut changed = source;
    changed["distances"][0]["distanceUm"] = json!(3000000);
    let changed = prepare_sandbox(
        &physics,
        &raw(&changed),
        Count64::new(0),
        &raw(&selected),
        PreparationTarget::FullRun,
    )
    .unwrap();
    assert_eq!(original.design().resolved(), changed.design().resolved());
    assert_ne!(original.input_hash(), changed.input_hash());
}

#[test]
fn invalid_fixed_board_cannot_fall_back_and_keeps_prior_context_usable() {
    let f = FixedFixture::new();
    let context = f.context();
    let good = f.run(&f.policy.baseline, EMPTY).unwrap();
    for variant in 0..9 {
        let mut board = f.policy.baseline.clone();
        match variant {
            0 => board.connections.clear(),
            1 => board.connections[0].id = "renamed".into(),
            2 => board.connections[0].to.node = "missing".into(),
            3 => {
                let link = &mut board.connections[0];
                std::mem::swap(&mut link.from, &mut link.to);
            }
            4 => board.parts[0]
                .props
                .insert("mode".into(), PropertyValue::Text("slow".into()))
                .map(|_| ())
                .unwrap_or(()),
            5 => board.connections[0].length_m = Some(2.0),
            6 => board.catalog_version = "stale".into(),
            7 => board.parts[0]
                .props
                .insert("altitudeMm".into(), PropertyValue::Number(0.5))
                .map(|_| ())
                .unwrap_or(()),
            _ => board.parts[0]
                .props
                .insert("altitudeMm".into(), PropertyValue::Number(-0.0))
                .map(|_| ())
                .unwrap_or(()),
        }
        assert!(
            prepare_level(
                &context,
                LevelRunRequest {
                    board: &board,
                    seed: None,
                    options: SimOptions::default()
                },
                EMPTY,
                PreparationTarget::FullRun
            )
            .is_err(),
            "{variant}"
        );
        let later = prepare_level(
            &context,
            LevelRunRequest {
                board: &f.policy.baseline,
                seed: None,
                options: SimOptions::default(),
            },
            EMPTY,
            PreparationTarget::FullRun,
        )
        .unwrap();
        assert_eq!(later.canonical_input(), good.canonical_input());
    }
}

#[test]
fn sandbox_rejects_board_bindings_and_same_version_physics_replacement() {
    let f = FixedFixture::new();
    assert!(
        prepare_sandbox(
            &f.physics,
            &raw(&f.source),
            Count64::new(0),
            EMPTY,
            PreparationTarget::FullRun
        )
        .is_err()
    );
    let source = ethernet(&f.physics);
    let mut replacement = f.physics.clone();
    let HardwareProfile::EthernetPort { fixed_ps, .. } = &mut replacement.profiles[0] else {
        panic!("ethernet fixture")
    };
    *fixed_ps = Ps::new(99);
    assert!(
        prepare_sandbox(
            &replacement,
            &raw(&source),
            Count64::new(0),
            EMPTY,
            PreparationTarget::FullRun
        )
        .is_err()
    );
    let mut connection_only = source;
    connection_only["segments"][0]["boardConnectionId"] = json!("edge");
    assert!(
        prepare_sandbox(
            &f.physics,
            &raw(&connection_only),
            Count64::new(0),
            EMPTY,
            PreparationTarget::FullRun
        )
        .is_err()
    );
}

#[test]
fn checked_context_rejects_changed_policy_map_and_fixed_profile_or_queue() {
    for variant in 0..4 {
        let mut f = FixedFixture::new();
        match variant {
            0 => f.policy.connections.clear(),
            1 => f.map.physics.sha256 = PhysicsHash::new("0".repeat(64)).unwrap(),
            2 => {
                let PathResource::EthernetEgress { profile_id, .. } = &mut f.source.resources[0]
                else {
                    unreachable!()
                };
                *profile_id = ProfileId::new("eth.slow").unwrap();
            }
            _ => {
                let PathResource::EthernetEgress { queue, .. } = &mut f.source.resources[0] else {
                    unreachable!()
                };
                queue.max_frames += 1;
            }
        }
        assert!(f.context_with(&f.header(), None).is_err(), "{variant}");
    }
}

#[test]
fn context_and_request_reject_unsupported_authority_and_options() {
    let f = FixedFixture::new();
    for variant in 0..6 {
        let mut header = f.header();
        match variant {
            0 => header.sim_version = "other".into(),
            1 => header.given.parts[0].x += 1.0,
            2 => header.price_table = "other".into(),
            3 => header.events.push(cogore_content::Event::Fail { at: 0.0, part: Some("part_a".into()), zone: None, duration: None }),
            4 => header.lab = Some(serde_json::from_str(r#"{"kind":"tx","isolation":"serializable","rows":{},"transactions":[],"schedule":[],"invariants":[]}"#).unwrap()),
            _ => header.level_type = cogore_content::LevelType::Survive,
        }
        assert!(f.context_with(&header, None).is_err(), "{variant}");
    }
    for number in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(
            f.context_with(
                &f.header(),
                Some(ParValues {
                    cost_usd_month: number,
                    p99_ms: 0.0,
                    parts: 0
                })
            )
            .is_err()
        );
        assert!(
            f.context_with(
                &f.header(),
                Some(ParValues {
                    cost_usd_month: 0.0,
                    p99_ms: number,
                    parts: 0
                })
            )
            .is_err()
        );
    }
    for variant in 0..5 {
        let mut options = SimOptions::default();
        match variant {
            0 => options.sandbox = true,
            1 => options.stop_on_fail = true,
            2 => options.samples_per_class = 0,
            3 => options.samples_per_class = 257,
            _ => options.hint_tier = 4,
        }
        assert!(
            prepare_level(
                &f.context(),
                LevelRunRequest {
                    board: &f.policy.baseline,
                    seed: None,
                    options
                },
                EMPTY,
                PreparationTarget::FullRun
            )
            .is_err(),
            "{variant}"
        );
    }
}

#[test]
fn execution_scope_is_resolved_not_caller_authority() {
    let physics = physics();
    let source = delay_source(&physics);
    let full = prepare_sandbox(
        &physics,
        &raw(&source),
        Count64::new(0),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    let opened = prepare_sandbox(
        &physics,
        &raw(&source),
        Count64::new(0),
        EMPTY,
        PreparationTarget::OpenSet(&id("main")),
    )
    .unwrap();
    assert_eq!(full.canonical_input(), opened.canonical_input());
    assert!(
        prepare_sandbox(
            &physics,
            &raw(&source),
            Count64::new(0),
            EMPTY,
            PreparationTarget::OpenSet(&id("missing"))
        )
        .is_err()
    );
    let mut comparison = source.clone();
    let mut second = comparison["pathSets"][0].clone();
    second["id"] = json!("second");
    comparison["pathSets"].as_array_mut().unwrap().push(second);
    comparison["comparison"] =
        json!({"leftPathSetId":"main","rightPathSetId":"second","metric":"oneWay"});
    assert!(
        prepare_sandbox(
            &physics,
            &raw(&comparison),
            Count64::new(0),
            EMPTY,
            PreparationTarget::FullRun
        )
        .is_err()
    );
    let left = prepare_sandbox(
        &physics,
        &raw(&comparison),
        Count64::new(0),
        EMPTY,
        PreparationTarget::OpenSet(&id("main")),
    )
    .unwrap();
    let right = prepare_sandbox(
        &physics,
        &raw(&comparison),
        Count64::new(0),
        EMPTY,
        PreparationTarget::OpenSet(&id("second")),
    )
    .unwrap();
    assert_ne!(left.input_hash(), right.input_hash());
    assert_eq!(right.set_index(), 1);
    for field in [
        "execution",
        "resolvedSpec",
        "boardBinding",
        "pendingState",
        "sample",
    ] {
        let mut invalid = source.clone();
        invalid[field] = json!({});
        assert!(
            prepare_sandbox(
                &physics,
                &raw(&invalid),
                Count64::new(0),
                EMPTY,
                PreparationTarget::FullRun
            )
            .is_err(),
            "{field}"
        );
    }
}

#[test]
fn raw_source_numbers_keep_exact_tokens_before_typed_decode() {
    let physics = physics();
    let source = String::from_utf8(raw(&delay_source(&physics))).unwrap();
    let ordinary = prepare_sandbox(
        &physics,
        source.as_bytes(),
        Count64::new(0),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    for token in ["1.0", "1e0", "10e-1", "0.001e3"] {
        let changed = source.replace("\"bytes\":1", &format!("\"bytes\":{token}"));
        let same = prepare_sandbox(
            &physics,
            changed.as_bytes(),
            Count64::new(0),
            EMPTY,
            PreparationTarget::FullRun,
        )
        .unwrap();
        assert_eq!(
            ordinary.canonical_input(),
            same.canonical_input(),
            "{token}"
        );
    }
    for token in [
        "1.00000000000000001",
        "1e-999",
        "9007199254740992",
        "-0",
        "-0.0",
        "-0e999",
        "1e999",
    ] {
        let changed = source.replace("\"bytes\":1", &format!("\"bytes\":{token}"));
        assert!(
            prepare_sandbox(
                &physics,
                changed.as_bytes(),
                Count64::new(0),
                EMPTY,
                PreparationTarget::FullRun
            )
            .is_err(),
            "{token}"
        );
    }
}

#[test]
fn raw_selection_numbers_and_duplicate_decoded_keys_reject_without_rounding() {
    let physics = physics();
    let source = raw(&ethernet(&physics));
    let normal = br#"{"controls":[{"kind":"distance","controlId":"length","valueUm":2000000}]}"#;
    let baseline = prepare_sandbox(
        &physics,
        &source,
        Count64::new(0),
        normal,
        PreparationTarget::FullRun,
    )
    .unwrap();
    for token in ["2e6", "2000000.0", "20000000e-1"] {
        let selection = format!(
            r#"{{"controls":[{{"kind":"distance","controlId":"length","valueUm":{token}}}]}}"#
        );
        let same = prepare_sandbox(
            &physics,
            &source,
            Count64::new(0),
            selection.as_bytes(),
            PreparationTarget::FullRun,
        )
        .unwrap();
        assert_eq!(same.canonical_input(), baseline.canonical_input());
    }
    for token in ["2000000.00000000001", "1e-999", "9007199254740992", "-0"] {
        let selection = format!(
            r#"{{"controls":[{{"kind":"distance","controlId":"length","valueUm":{token}}}]}}"#
        );
        assert!(
            prepare_sandbox(
                &physics,
                &source,
                Count64::new(0),
                selection.as_bytes(),
                PreparationTarget::FullRun
            )
            .is_err(),
            "{token}"
        );
    }
    for invalid in [
        br#"{"controls":[],"contr\u006fls":[]}"#.as_slice(),
        br#"{"controls":null}"#,
        br#"{"controls":[],"execution":{}}"#,
        br#"{"controls":[{"kind":"distance","controlId":"length","valueUm":1000000,"value\u0055m":2000000}]}"#,
        br#"{"controls":["\ud800"]}"#,
    ] {
        assert!(prepare_sandbox(&physics, &source, Count64::new(0), invalid, PreparationTarget::FullRun).is_err());
    }
}

#[test]
fn raw_structural_limits_apply_to_source_and_selection() {
    let physics = physics();
    let source = raw(&delay_source(&physics));
    let valid = String::from_utf8(source.clone()).unwrap();
    let duplicate = valid.replacen("\"schema\":1", "\"schema\":1,\"schem\\u0061\":1", 1);
    let deep = format!("{}0{}", "[".repeat(33), "]".repeat(33));
    let wide = format!(
        "[{}]",
        vec!["0"; cogore_content::path::MAX_PATH_ARRAY_ITEMS + 1].join(",")
    );
    let fields = format!(
        "{{{}}}",
        (0..33)
            .map(|n| format!("\"f{n}\":0"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let cases = [
        duplicate.as_bytes(),
        deep.as_bytes(),
        wide.as_bytes(),
        fields.as_bytes(),
        b"\xff",
        br#"{"kind":"\ud800"}"#,
    ];
    for bytes in cases {
        assert!(
            prepare_sandbox(
                &physics,
                bytes,
                Count64::new(0),
                EMPTY,
                PreparationTarget::FullRun
            )
            .is_err()
        );
        assert!(
            prepare_sandbox(
                &physics,
                &source,
                Count64::new(0),
                bytes,
                PreparationTarget::FullRun
            )
            .is_err()
        );
    }
    for (bytes, message) in [
        (deep.as_bytes(), "nesting exceeds"),
        (wide.as_bytes(), "array items exceed"),
        (fields.as_bytes(), "object fields exceed"),
    ] {
        for source_input in [false, true] {
            let result = if source_input {
                prepare_sandbox(
                    &physics,
                    bytes,
                    Count64::new(0),
                    EMPTY,
                    PreparationTarget::FullRun,
                )
            } else {
                prepare_sandbox(
                    &physics,
                    &source,
                    Count64::new(0),
                    bytes,
                    PreparationTarget::FullRun,
                )
            };
            assert!(result.unwrap_err().message.contains(message), "{message}");
        }
    }
    let baseline = prepare_sandbox(
        &physics,
        &source,
        Count64::new(0),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    for source_input in [false, true] {
        let mut padded = if source_input {
            source.clone()
        } else {
            EMPTY.to_vec()
        };
        padded.resize(MAX_PATH_INPUT_BYTES, b' ');
        let run = |bytes: &[u8]| {
            if source_input {
                prepare_sandbox(
                    &physics,
                    bytes,
                    Count64::new(0),
                    EMPTY,
                    PreparationTarget::FullRun,
                )
            } else {
                prepare_sandbox(
                    &physics,
                    &source,
                    Count64::new(0),
                    bytes,
                    PreparationTarget::FullRun,
                )
            }
        };
        assert_eq!(
            run(&padded).unwrap().canonical_input(),
            baseline.canonical_input()
        );
        padded.push(b' ');
        assert!(run(&padded).unwrap_err().message.contains("exceeds 2 MiB"));
    }
}

#[test]
fn seeds_use_full_u64_strings_and_level_default_is_exact() {
    let physics = physics();
    let source = raw(&delay_source(&physics));
    for (bytes, value) in [
        (br#""0""#.as_slice(), 0),
        (br#""18446744073709551615""#, u64::MAX),
    ] {
        let seed = parse_seed(bytes).unwrap();
        assert_eq!(seed.get(), value);
        let run =
            prepare_sandbox(&physics, &source, seed, EMPTY, PreparationTarget::FullRun).unwrap();
        let record: Value = serde_json::from_slice(run.canonical_input()).unwrap();
        assert_eq!(record["source"]["seed"], value.to_string());
    }
    for bytes in [
        br#"0"#.as_slice(),
        br#""00""#,
        br#""-0""#,
        br#""+1""#,
        br#""1e0""#,
        br#"" 1""#,
        br#""1 ""#,
        br#""18446744073709551616""#,
        b"null",
        b"",
    ] {
        assert!(parse_seed(bytes).is_err(), "{:?}", bytes);
    }
    let f = FixedFixture::new();
    let implicit = f.run(&f.policy.baseline, EMPTY).unwrap();
    let explicit = prepare_level(
        &f.context(),
        LevelRunRequest {
            board: &f.policy.baseline,
            seed: Some(Count64::new(42)),
            options: SimOptions::default(),
        },
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    assert_eq!(implicit.canonical_input(), explicit.canonical_input());
}

#[test]
fn saved_byte_limit_rejects_without_publishing_a_partial_run() {
    let physics = physics();
    let source = raw(&delay_source(&physics));
    let good = sandbox_with_byte_limit(&physics, &source, identity::MAX_OUTPUT_BYTES).unwrap();
    let size = good.canonical_input().len();
    assert!(sandbox_with_byte_limit(&physics, &source, 0).is_err());
    assert!(sandbox_with_byte_limit(&physics, &source, size - 1).is_err());
    assert!(sandbox_with_byte_limit(&physics, &source, identity::MAX_OUTPUT_BYTES + 1).is_err());
    let exact = sandbox_with_byte_limit(&physics, &source, size).unwrap();
    assert_eq!(exact.canonical_input(), good.canonical_input());
    assert_eq!(exact.input_hash(), good.input_hash());
}
