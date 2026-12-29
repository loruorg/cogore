#![cfg(feature = "labs")]
//! Private deployment-pinned Path resource checks. No public loader is mounted.
use cogore_content::{
    BoardSnapshot, EthernetForward, HardwareProfile, LevelSpec, Medium, ParValues, PartCatalog,
    PartSpec, PhysicsCatalog, canonicalize, path::*,
};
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
#[allow(dead_code)]
#[path = "../src/labs/path/choice_sources.rs"]
mod choice_sources;
// This test includes the shared module but uses only its focused entry points.
#[allow(dead_code)]
#[path = "../src/labs/path/loader.rs"]
mod loader;
use cogore_content::PackAsset;
use cogore_sim::resources;
use loader::{DeploymentAuthority, ModuleAssets, TrustedPathPack};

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

// Match the CLI safe-integral pack encoding for the typed base catalog only.
// Splice its raw slice so original Path source and all other core bytes stay exact.
fn exact_catalog_core(core: &Value) -> Vec<u8> {
    fn normalize(value: &mut Value) {
        match value {
            Value::Number(number) if number.is_f64() => {
                let n = number.as_f64().expect("JSON number is finite");
                if n.fract() == 0.0
                    && n.abs() <= 9_007_199_254_740_991.0
                    && !(n == 0.0 && n.is_sign_negative())
                {
                    *number = serde_json::Number::from(n as i64);
                }
            }
            Value::Array(values) => values.iter_mut().for_each(normalize),
            Value::Object(values) => values.values_mut().for_each(normalize),
            _ => {}
        }
    }
    #[derive(serde::Deserialize)]
    struct Catalog<'a> {
        #[serde(borrow)]
        catalog: &'a serde_json::value::RawValue,
    }
    let original = raw(core);
    let borrowed: Catalog<'_> = serde_json::from_slice(&original).unwrap();
    let start = borrowed.catalog.get().as_ptr() as usize - original.as_ptr() as usize;
    let end = start + borrowed.catalog.get().len();
    let mut catalog = core["catalog"].clone();
    normalize(&mut catalog);
    let replacement = raw(&catalog);
    let mut output = Vec::with_capacity(original.len());
    output.extend_from_slice(&original[..start]);
    output.extend_from_slice(&replacement);
    output.extend_from_slice(&original[end..]);
    output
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
#[allow(dead_code)]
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

struct PackFixture {
    files: BTreeMap<String, Vec<u8>>,
    manifest: Value,
    resource: Value,
    modules: ModuleAssets,
    fixed: FixedFixture,
}
fn asset(path: &str, files: &BTreeMap<String, Vec<u8>>) -> PackAsset {
    let bytes = &files[path];
    PackAsset {
        path: path.into(),
        bytes: bytes.len() as u64,
        sha256: cogore_content::sha256(bytes),
    }
}
impl PackFixture {
    fn new() -> Self {
        let mut fixed = FixedFixture::new();
        let base = resources::Resources::builtin();
        let mut effective = base.catalog.clone();
        effective.version = "parts.1".into();
        effective.parts.extend(fixed.parts.parts.clone());
        fixed.map.parts[0].availability = Availability::PathOnly;
        fixed.map.part_catalog.sha256 =
            PhysicsHash::new(expected_sha(b"cogore/path/parts/v1\0", &effective)).unwrap();
        let mut spec = serde_json::to_value(fixed.header()).unwrap();
        spec["lab"] = json!({"kind":"path","source":fixed.source});
        let core = json!({"schema":1,"contentVersion":"test.path.1","simVersion":SIM_VERSION,
            "catalog":base.catalog,"protocols":base.protocols,"network":base.network,
            "prices":{base.prices.version.clone():base.prices},
            "levels":{"private-path":{"spec":spec,"par":{"costUsdMonth":5,"p99Ms":2,"parts":2},"boards":{}}},
            "challenges":{},"concepts":{},"comparisons":{},"dailyReserve":{},"duelPool":[]});
        let mut files = BTreeMap::from([
            ("core.json".into(), exact_catalog_core(&core)),
            ("physics.json".into(), raw(&fixed.physics)),
            ("extension.json".into(), raw(&fixed.parts)),
            ("map.json".into(), raw(&fixed.map)),
            (
                "policies.json".into(),
                raw(&json!({"private-path":fixed.policy})),
            ),
            (
                "modules/core.js".into(),
                b"export const wasm=new URL('core_bg.wasm',import.meta.url);".to_vec(),
            ),
            (
                "modules/labs.js".into(),
                b"export const wasm=new URL('labs_bg.wasm',import.meta.url);".to_vec(),
            ),
            (
                "modules/core_bg.wasm".into(),
                vec![0, 97, 115, 109, 1, 0, 0, 0],
            ),
            (
                "modules/labs_bg.wasm".into(),
                vec![0, 97, 115, 109, 1, 0, 0, 0],
            ),
        ]);
        let modules = ModuleAssets {
            grade: None,
            core_js: asset("modules/core.js", &files),
            core_wasm: asset("modules/core_bg.wasm", &files),
            labs_js: asset("modules/labs.js", &files),
            labs_wasm: asset("modules/labs_bg.wasm", &files),
        };
        let resource = json!({"schema":1,"capability":"path-v1","contentVersion":"test.path.1","simVersion":SIM_VERSION,
            "core":asset("core.json",&files),"catalogVersion":"parts.1","physics":asset("physics.json",&files),
            "partsExtension":asset("extension.json",&files),"partMap":asset("map.json",&files),"boardPolicies":asset("policies.json",&files),"modules":modules});
        files.insert("path.json".into(), raw(&resource));
        let manifest = json!({"schema":1,"contentVersion":"test.path.1","simVersion":SIM_VERSION,"core":asset("core.json",&files),"locales":{},"path":asset("path.json",&files)});
        Self {
            files,
            manifest,
            resource,
            modules,
            fixed,
        }
    }
    fn authority(&self) -> DeploymentAuthority {
        DeploymentAuthority::new(
            PhysicsHash::new(cogore_content::sha256(&raw(&self.manifest))).unwrap(),
            self.modules.clone(),
        )
        .unwrap()
    }
    fn load(&self) -> Result<TrustedPathPack, PathError> {
        TrustedPathPack::load(&self.authority(), &raw(&self.manifest), |asset, limit| {
            let bytes = self
                .files
                .get(&asset.path)
                .ok_or_else(|| PathError::at("test", "Missing file."))?;
            assert!(asset.bytes <= limit as u64);
            Ok(bytes.clone())
        })
    }
    fn read(&self, path: &str) -> Value {
        serde_json::from_slice(&self.files[path]).unwrap()
    }
    fn write(&mut self, path: &str, value: &Value) {
        self.files.insert(path.into(), raw(value));
        self.rebind();
    }
    fn rebind(&mut self) {
        for (field, path) in [
            ("core", "core.json"),
            ("physics", "physics.json"),
            ("partsExtension", "extension.json"),
            ("partMap", "map.json"),
            ("boardPolicies", "policies.json"),
        ] {
            self.resource[field] = serde_json::to_value(asset(path, &self.files)).unwrap();
        }
        self.files.insert("path.json".into(), raw(&self.resource));
        self.manifest["path"] = serde_json::to_value(asset("path.json", &self.files)).unwrap();
        self.manifest["core"] = serde_json::to_value(asset("core.json", &self.files)).unwrap();
    }
    fn request(&self) -> Vec<u8> {
        raw(&json!({"board":self.fixed.policy.baseline}))
    }
}
#[test]
fn checked_assets_issue_only_bound_level_input_and_keep_the_original_core() {
    let fixture = PackFixture::new();
    let pack = fixture.load().unwrap();
    assert!(pack.contains_level("private-path"));
    assert!(!pack.contains_level("missing-level"));
    assert_eq!(pack.retained_core_bytes(), fixture.files["core.json"].len());
    assert_eq!(
        pack.module_assets().labs_wasm.sha256,
        fixture.modules.labs_wasm.sha256
    );
    let run = pack
        .prepare(
            "private-path",
            &fixture.request(),
            PreparationTarget::FullRun,
        )
        .unwrap();
    assert!(run.is_level());
    let value: Value = serde_json::from_slice(run.canonical_input()).unwrap();
    assert_eq!(
        value["source"]["input"]["par"],
        json!({"costUsdMonth":5.0_f64,"p99Ms":2.0_f64,"parts":2})
    );
    assert!(value["boardBinding"].is_object());
    assert!(
        pack.prepare("missing", &fixture.request(), PreparationTarget::FullRun)
            .is_err()
    );
}
#[test]
fn manifest_pin_corrupt_bytes_missing_assets_and_lengths_fail_before_a_context() {
    let fixture = PackFixture::new();
    let mut manifest = raw(&fixture.manifest);
    manifest.push(b' ');
    let mut reads = 0;
    assert!(
        TrustedPathPack::load(&fixture.authority(), &manifest, |_, _| {
            reads += 1;
            Ok(vec![])
        })
        .is_err()
    );
    assert_eq!(reads, 0);
    for path in [
        "core.json",
        "physics.json",
        "extension.json",
        "map.json",
        "policies.json",
        "modules/core.js",
        "modules/labs_bg.wasm",
    ] {
        let mut changed = PackFixture::new();
        changed.files.get_mut(path).unwrap().push(b' ');
        assert!(changed.load().is_err(), "accepted corrupt {path}");
        changed = PackFixture::new();
        changed.files.remove(path);
        assert!(changed.load().is_err(), "accepted missing {path}");
    }
    let mut changed = PackFixture::new();
    changed.resource["physics"]["bytes"] = json!(2 * 1024 * 1024 + 1);
    changed
        .files
        .insert("path.json".into(), raw(&changed.resource));
    changed.manifest["path"] = serde_json::to_value(asset("path.json", &changed.files)).unwrap();
    assert!(changed.load().is_err());
    assert!(fixture.load().is_ok());
}
#[test]
fn extension_base_unused_map_and_same_version_physics_changes_reject() {
    for change in 0..4 {
        let mut fixture = PackFixture::new();
        match change {
            0 => {
                let mut core = fixture.read("core.json");
                core["catalog"]["version"] = json!("changed");
                fixture.write("core.json", &core);
            }
            1 => {
                let mut map = fixture.read("map.json");
                let mut unused = map["parts"][0].clone();
                unused["partType"] = json!("absent.part");
                map["parts"].as_array_mut().unwrap().push(unused);
                fixture.write("map.json", &map);
            }
            2 => {
                let mut extension = fixture.read("extension.json");
                let base = resources::Resources::builtin();
                let (id, part) = base.catalog.parts.iter().next().unwrap();
                extension["parts"][id] = serde_json::to_value(part).unwrap();
                fixture.write("extension.json", &extension);
            }
            _ => {
                let mut physics = fixture.read("physics.json");
                physics["profiles"][0]["fixedPs"] = json!("1");
                fixture.write("physics.json", &physics);
            }
        }
        assert!(fixture.load().is_err(), "accepted change {change}");
    }
}
#[test]
fn policies_and_level_keys_must_match_exactly() {
    for change in 0..5 {
        let mut fixture = PackFixture::new();
        if change == 4 {
            let mut core = fixture.read("core.json");
            core["levels"]["private-path"]["spec"]["id"] = json!("other");
            fixture.write("core.json", &core);
        } else {
            let mut policies = fixture.read("policies.json");
            match change {
                0 => {
                    policies = json!({});
                }
                1 => {
                    let p = policies["private-path"].clone();
                    policies = json!({"other":p});
                }
                2 => {
                    policies["unused"] = policies["private-path"].clone();
                }
                _ => {
                    policies["private-path"]["baseline"]["connections"] = json!([]);
                }
            };
            fixture.write("policies.json", &policies);
        }
        assert!(fixture.load().is_err(), "accepted policy change {change}");
    }
}
#[test]
fn resource_and_module_identity_cannot_be_replaced_by_a_new_manifest_pin() {
    for change in 0..6 {
        let mut fixture = PackFixture::new();
        match change {
            0 => fixture.resource["modules"]["labsWasm"]["sha256"] = json!("0".repeat(64)),
            1 => {
                fixture.resource["modules"]["extra"] = fixture.resource["modules"]["coreJs"].clone()
            }
            2 => fixture.resource["core"]["sha256"] = json!("0".repeat(64)),
            3 => fixture.resource["physics"]["path"] = json!("../physics.json"),
            4 => fixture.resource["simVersion"] = json!("stale"),
            _ => fixture.resource["contentVersion"] = json!("other"),
        }
        fixture
            .files
            .insert("path.json".into(), raw(&fixture.resource));
        fixture.manifest["path"] =
            serde_json::to_value(asset("path.json", &fixture.files)).unwrap();
        assert!(
            fixture.load().is_err(),
            "accepted authority change {change}"
        );
    }
}
#[test]
fn original_nested_path_tokens_are_checked_before_typed_core_parsing() {
    for token in ["1000000.00000000001", "1e-999", "-0", "9007199254740993"] {
        let mut fixture = PackFixture::new();
        let mut core = fixture.read("core.json");
        core["levels"]["private-path"]["spec"]["lab"]["source"]["distances"][0]["distanceUm"] =
            json!("_TOKEN_");
        let bytes = serde_json::to_string(&core)
            .unwrap()
            .replace("\"_TOKEN_\"", token)
            .into_bytes();
        fixture.files.insert("core.json".into(), bytes);
        fixture.rebind();
        assert!(fixture.load().is_err(), "accepted raw source {token}");
    }
    let mut fixture = PackFixture::new();
    let bytes = String::from_utf8(fixture.files["core.json"].clone())
        .unwrap()
        .replace("\"distanceUm\":1000000", "\"distanceUm\":1e6");
    fixture.files.insert("core.json".into(), bytes.into_bytes());
    fixture.rebind();
    assert!(fixture.load().is_ok());
}
#[test]
fn caller_fields_cannot_replace_pack_authority_and_invalid_board_recovers() {
    let fixture = PackFixture::new();
    let pack = fixture.load().unwrap();
    let good = fixture.request();
    let before = pack
        .prepare("private-path", &good, PreparationTarget::FullRun)
        .unwrap();
    for field in [
        "manifest", "level", "lab", "map", "policy", "physics", "par", "modules", "state",
    ] {
        let mut request: Value = serde_json::from_slice(&good).unwrap();
        request[field] = json!({});
        assert!(
            pack.prepare("private-path", &raw(&request), PreparationTarget::FullRun)
                .is_err(),
            "accepted {field}"
        );
    }
    let mut request: Value = serde_json::from_slice(&good).unwrap();
    request["board"]["connections"] = json!([]);
    assert!(
        pack.prepare("private-path", &raw(&request), PreparationTarget::FullRun)
            .is_err()
    );
    assert_eq!(
        before.canonical_input(),
        pack.prepare("private-path", &good, PreparationTarget::FullRun)
            .unwrap()
            .canonical_input()
    );
}

#[allow(dead_code)]
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
#[allow(dead_code)]
#[path = "../src/labs/path/fork.rs"]
mod fork;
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

struct MeasuredAllocator;
thread_local! {
    static MEASURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LIVE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static PEAK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn record_memory(bytes: isize) {
    if MEASURE.try_with(std::cell::Cell::get).unwrap_or(false) {
        LIVE.with(|live| {
            live.set(live.get() + bytes);
            PEAK.with(|peak| peak.set(peak.get().max(live.get().max(0) as usize)));
        });
    }
}
unsafe impl std::alloc::GlobalAlloc for MeasuredAllocator {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        let p = unsafe { std::alloc::GlobalAlloc::alloc(&std::alloc::System, layout) };
        if !p.is_null() {
            record_memory(layout.size() as isize);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: std::alloc::Layout) {
        record_memory(-(layout.size() as isize));
        unsafe { std::alloc::GlobalAlloc::dealloc(&std::alloc::System, p, layout) };
    }
    unsafe fn realloc(&self, p: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        let out = unsafe { std::alloc::GlobalAlloc::realloc(&std::alloc::System, p, layout, size) };
        if !out.is_null() {
            record_memory(size as isize - layout.size() as isize);
        }
        out
    }
}
#[global_allocator]
static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;
#[test]
fn small_loader_host_memory_keeps_core_resources_live_during_candidate_and_reply() {
    LIVE.set(0);
    PEAK.set(0);
    MEASURE.set(true);
    let fixture = PackFixture::new();
    let pack = fixture.load().unwrap();
    let retained_core = pack.retained_core_bytes();
    let run = pack
        .prepare(
            "private-path",
            &fixture.request(),
            PreparationTarget::FullRun,
        )
        .unwrap();
    let mut host = host::PathHost::new(100);
    let open = host.open(run).unwrap();
    let open: Value = serde_json::from_slice(&open).unwrap();
    let id = open["session"].as_str().unwrap();
    let reply = host.step(id, 256).unwrap();
    let live = LIVE.get();
    let peak = PEAK.get();
    MEASURE.set(false);
    assert!(!reply.is_empty());
    assert_eq!(pack.retained_core_bytes(), retained_core);
    assert!(live >= retained_core as isize);
    assert!(peak >= retained_core);
    eprintln!(
        "private Path loader fixture: retained core={retained_core}, tracked live={live}, peak={peak} bytes"
    );
    assert!(peak < 64_000_000, "small private fixture peak {peak}");
    // This includes fixture data and the held loader. It is not a worst-case proof
    // or a measurement of allocations that existed before this test window.
}

#[test]
fn trusted_policy_and_level_board_keep_original_altitude_tokens() {
    for target in ["core.json", "policies.json"] {
        let mut fixture = PackFixture::new();
        let mut value = fixture.read(target);
        let board = if target == "core.json" {
            &mut value["levels"]["private-path"]["spec"]["given"]
        } else {
            &mut value["private-path"]["baseline"]
        };
        board["parts"][0]["props"]["altitudeMm"] = json!("_ALTITUDE_");
        let bytes = serde_json::to_string(&value)
            .unwrap()
            .replace("\"_ALTITUDE_\"", "1000000000000.00001")
            .into_bytes();
        fixture.files.insert(target.into(), bytes);
        fixture.rebind();
        let error = match fixture.load() {
            Ok(_) => panic!("accepted raw altitude in {target}"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("integer"), "{error}");
    }
}

#[test]
fn fixture_core_keeps_exact_catalog_bounds_and_original_source_bytes() {
    #[derive(serde::Deserialize)]
    struct Slices<'a> {
        #[serde(borrow)]
        catalog: &'a serde_json::value::RawValue,
        #[serde(borrow)]
        levels: &'a serde_json::value::RawValue,
    }
    let fixture = PackFixture::new();
    let slices: Slices<'_> = serde_json::from_slice(&fixture.files["core.json"]).unwrap();
    let decoded: PartCatalog = serde_json::from_str(slices.catalog.get()).unwrap();
    let builtin = resources::Resources::builtin();
    assert_eq!(raw(&decoded), raw(&builtin.catalog));
    let value = serde_json::to_value(&decoded).unwrap();
    for property in ["initialEntries", "snapshotEveryEntries"] {
        assert_eq!(
            value["parts"]["log.kafka"]["props"][property]["max"].as_f64(),
            Some(9_007_199_254_740_991.0)
        );
    }
    fixture.load().unwrap();
    let sample = json!({
        "catalog": {"maximum":9_007_199_254_740_991.0_f64,"negativeZero":-0.0_f64,"fraction":0.125_f64},
        "levels": {"original": {"lab": {"kind":"path","source":{"number":9_007_199_254_740_991.0_f64,"negativeZero":-0.0_f64}}}},
        "other": {"number":9_007_199_254_740_991.0_f64}
    });
    let original = raw(&sample);
    let corrected = exact_catalog_core(&sample);
    let before: Slices<'_> = serde_json::from_slice(&original).unwrap();
    let after: Slices<'_> = serde_json::from_slice(&corrected).unwrap();
    assert_eq!(
        before.levels.get().as_bytes(),
        after.levels.get().as_bytes()
    );
    let start_before = before.catalog.get().as_ptr() as usize - original.as_ptr() as usize;
    let start_after = after.catalog.get().as_ptr() as usize - corrected.as_ptr() as usize;
    assert_eq!(&original[..start_before], &corrected[..start_after]);
    assert_eq!(
        &original[start_before + before.catalog.get().len()..],
        &corrected[start_after + after.catalog.get().len()..]
    );
    let checked: Value = serde_json::from_str(after.catalog.get()).unwrap();
    assert_eq!(checked["maximum"].as_u64(), Some(9_007_199_254_740_991));
    assert!(checked["negativeZero"].as_f64().unwrap().is_sign_negative());
    assert_eq!(checked["fraction"].as_f64(), Some(0.125));
}

#[test]
fn raw_zone_properties_reject_escaped_duplicate_keys_before_typed_conversion() {
    for raw in [
        r#"{"parts":[],"zones":[{"props":{"cost":1,"cost":1}}]}"#,
        r#"{"parts":[],"zones":[{"props":{"cost":1,"co\u0073t":1}}]}"#,
    ] {
        let board: &serde_json::value::RawValue = serde_json::from_str(raw).unwrap();
        assert!(request::check_altitude_tokens(board, |_| Ok(None)).is_err());
    }
    let board: &serde_json::value::RawValue =
        serde_json::from_str(r#"{"parts":[],"zones":[{"props":{"cost":0.125,"label":"safe"}}]}"#)
            .unwrap();
    request::check_altitude_tokens(board, |_| Ok(None)).unwrap();
}

#[allow(dead_code)]
#[path = "../src/labs/path/answer_measure.rs"]
mod answer_measure;

#[test]
fn built_catalog_digest_covers_the_complete_typed_encoding() {
    let base = resources::Resources::builtin();
    assert_eq!(
        cogore_content::sha256(&serde_json::to_vec(&base.catalog).unwrap()),
        include_str!(concat!(env!("OUT_DIR"), "/catalog-sha256.txt"))
    );
    PackFixture::new().load().unwrap();
}
#[test]
fn catalog_digest_rejects_field_changes_and_required_omissions() {
    let original = PackFixture::new().read("core.json");
    let key = original["catalog"]["parts"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    let fields: Vec<_> = original["catalog"]["parts"][&key]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    for field in fields {
        let mut fixture = PackFixture::new();
        let mut core = original.clone();
        core["catalog"]["parts"][&key]
            .as_object_mut()
            .unwrap()
            .remove(&field);
        fixture
            .files
            .insert("core.json".into(), exact_catalog_core(&core));
        fixture.rebind();
        assert!(fixture.load().is_err(), "omitted {field}");
    }
    for (path, value) in [
        (vec!["id"], json!("foreign")),
        (vec!["family"], json!("foreign")),
        (vec!["glyph"], json!("foreign")),
        (vec!["tier"], json!(250)),
        (vec!["unlockWorld"], json!("foreign")),
        (vec!["priceItem"], json!("foreign")),
        (vec!["capacity", "vcpu"], json!(99999)),
        (vec!["latency", "median"], json!(99999)),
        (vec!["memory", "baseMb"], json!(99999)),
        (vec!["failure", "mtbfHours"], json!(99999)),
    ] {
        let mut fixture = PackFixture::new();
        let mut core = original.clone();
        let mut at = &mut core["catalog"]["parts"][&key];
        for field in &path {
            at = &mut at[*field];
        }
        *at = value;
        let _: PartCatalog = serde_json::from_value(core["catalog"].clone()).unwrap();
        fixture
            .files
            .insert("core.json".into(), exact_catalog_core(&core));
        fixture.rebind();
        let Err(error) = fixture.load() else {
            panic!("changed {path:?}")
        };
        assert!(error.to_string().contains("fixed base catalog"), "{error}");
    }
}
#[test]
fn omitted_property_defaults_keep_the_same_typed_catalog_identity() {
    let mut fixture = PackFixture::new();
    let mut core = fixture.read("core.json");
    let mut omitted = 0;
    for part in core["catalog"]["parts"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        for prop in part["props"].as_object_mut().unwrap().values_mut() {
            let row = prop.as_object_mut().unwrap();
            if row.get("integer") == Some(&json!(false)) {
                row.remove("integer");
                omitted += 1;
            }
            if row.get("unit") == Some(&Value::Null) {
                row.remove("unit");
                omitted += 1;
            }
            if row.get("values") == Some(&json!([])) {
                row.remove("values");
                omitted += 1;
            }
        }
    }
    assert!(omitted > 0);
    fixture
        .files
        .insert("core.json".into(), exact_catalog_core(&core));
    fixture.rebind();
    fixture.load().unwrap();
}
