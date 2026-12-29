#![allow(dead_code)]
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
#[path = "../src/labs/path/request.rs"]
mod request;
use input::*;
use part_map::*;
#[path = "../src/labs/path/answer.rs"]
mod answer;
#[allow(dead_code)]
#[path = "../src/labs/path/choice_sources.rs"]
mod choice_sources;
#[allow(dead_code)]
#[path = "../src/labs/path/header.rs"]
mod header;
#[path = "../src/labs/path/loader.rs"]
mod loader;
use cogore_content::PackAsset;
use cogore_sim::labs::path::{CheckedPathPack, PathDeployment, PathRunDetail};
use cogore_sim::resources;
use loader::{DeploymentAuthority, ModuleAssets, TrustedPathPack};

fn public_deployment(fixture: &PackFixture) -> PathDeployment {
    PathDeployment::from_build(
        PhysicsHash::new(cogore_content::sha256(&raw(&fixture.manifest))).unwrap(),
        serde_json::from_value(serde_json::to_value(&fixture.modules).unwrap()).unwrap(),
    )
    .unwrap()
}

fn public_pack(fixture: &PackFixture) -> CheckedPathPack {
    let mut reads = Vec::new();
    let pack = public_deployment(fixture)
        .load(&raw(&fixture.manifest), |asset, limit| {
            assert!(asset.bytes <= limit as u64);
            reads.push(asset.path.clone());
            Ok(fixture.files.get(&asset.path).unwrap().clone())
        })
        .unwrap();
    reads.sort();
    assert_eq!(reads, fixture.files.keys().cloned().collect::<Vec<_>>());
    assert_eq!(pack.retained_core_bytes(), fixture.files["core.json"].len());
    assert_eq!(raw(&pack.module_assets()), raw(&fixture.modules));
    pack
}

#[test]
fn public_library_entry_matches_the_checked_bridge_for_frames_and_alpha() {
    for fixture in [PackFixture::new(), alpha_fixture()] {
        let pack = public_pack(&fixture);
        let mut native = pack.session("private-path", 1).unwrap();
        let (a, m, i, p) = bootstrap(&fixture);
        let mut bridge = browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 1).unwrap();
        let request = fixture.request();
        assert_eq!(
            native.open(&request, "main").unwrap(),
            bridge.open("private-path", &request, "main").unwrap()
        );
        let mut cursor = 0;
        loop {
            let command = br#"{"kind":"step","session":"p1_1","maxEvents":1}"#;
            let expected = bridge.command(command).unwrap();
            let actual = native.command(command).unwrap();
            assert_eq!(actual, expected);
            let value: Value = serde_json::from_slice(&actual).unwrap();
            cursor += 1;
            assert!(cursor <= 100);
            if matches!(
                value["state"]["status"].as_str(),
                Some("allTerminal" | "horizon")
            ) {
                break;
            }
        }
        for cursor in [0, 1] {
            let command = raw(&json!({"kind":"scrub","session":"p1_1","cursor":cursor}));
            assert_eq!(
                native.command(&command).unwrap(),
                bridge.command(&command).unwrap()
            );
        }
        for (detail, label) in [
            (PathRunDetail::Full, "full"),
            (PathRunDetail::Summary, "summary"),
        ] {
            assert_eq!(
                native.run(&request, detail).unwrap(),
                bridge.run("private-path", &request, label).unwrap()
            );
        }
    }
}

#[test]
fn public_library_entry_keeps_pack_level_and_host_generation_bound() {
    let fixture = PackFixture::new();
    let pack = public_pack(&fixture);
    assert!(pack.session("missing", 1).is_err());
    assert!(pack.session("private-path", 0).is_err());
    let mut first = pack.session("private-path", 1).unwrap();
    let mut second = pack.session("private-path", 2).unwrap();
    drop(pack);
    let a: Value =
        serde_json::from_slice(&first.open(&fixture.request(), "main").unwrap()).unwrap();
    let b: Value =
        serde_json::from_slice(&second.open(&fixture.request(), "main").unwrap()).unwrap();
    assert_eq!(a["session"], "p1_1");
    assert_eq!(b["session"], "p2_1");
    assert!(
        second
            .command(br#"{"kind":"step","session":"p1_1","maxEvents":1}"#)
            .is_err()
    );
    for field in [
        "level",
        "source",
        "manifest",
        "resources",
        "partMap",
        "par",
        "generation",
    ] {
        let mut request: Value = serde_json::from_slice(&fixture.request()).unwrap();
        request[field] = json!({});
        assert!(first.open(&raw(&request), "main").is_err(), "{field}");
    }
    let step = br#"{"kind":"step","session":"p1_1","maxEvents":1}"#;
    let (a, m, i, p) = bootstrap(&fixture);
    let mut bridge = browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 1).unwrap();
    bridge
        .open("private-path", &fixture.request(), "main")
        .unwrap();
    assert_eq!(first.command(step).unwrap(), bridge.command(step).unwrap());
}

#[test]
fn public_library_entry_rejects_each_corrupt_asset_and_replaced_module_authority() {
    let fixture = PackFixture::new();
    let authority = public_deployment(&fixture);
    assert!(
        authority
            .load(b"{}", |_, _| panic!(
                "A bad manifest must fail before asset reads."
            ))
            .is_err()
    );
    for corrupt in fixture.files.keys() {
        assert!(
            authority
                .load(&raw(&fixture.manifest), |asset, limit| {
                    assert!(asset.bytes <= limit as u64);
                    let mut bytes = fixture.files[&asset.path].clone();
                    if &asset.path == corrupt {
                        bytes[0] ^= 1;
                    }
                    Ok(bytes)
                })
                .is_err(),
            "{corrupt}"
        );
    }
    let mut changed: cogore_content::PathModuleAssets =
        serde_json::from_value(serde_json::to_value(&fixture.modules).unwrap()).unwrap();
    changed.labs_wasm.sha256 = "0".repeat(64);
    let authority = PathDeployment::from_build(
        PhysicsHash::new(cogore_content::sha256(&raw(&fixture.manifest))).unwrap(),
        changed,
    )
    .unwrap();
    assert!(
        authority
            .load(&raw(&fixture.manifest), |asset, _| Ok(fixture.files
                [&asset.path]
                .clone()))
            .is_err()
    );
    public_pack(&fixture);
}

#[test]
fn public_library_entry_checks_original_source_tokens_before_typed_level_decoding() {
    for token in [
        "1000000.0000000000000001",
        "-0",
        "1e-999",
        "1000000,\"distanceUm\":2000000",
    ] {
        let mut fixture = PackFixture::new();
        let text = String::from_utf8(fixture.files["core.json"].clone()).unwrap();
        let needle = "\"distanceUm\":1000000";
        assert_eq!(text.matches(needle).count(), 1);
        fixture.files.insert(
            "core.json".into(),
            text.replace(needle, &format!("\"distanceUm\":{token}"))
                .into_bytes(),
        );
        fixture.rebind();
        assert!(
            public_deployment(&fixture)
                .load(&raw(&fixture.manifest), |asset, _| Ok(fixture.files
                    [&asset.path]
                    .clone()))
                .is_err(),
            "{token}"
        );
    }
    public_pack(&PackFixture::new());
}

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
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
#[path = "../src/labs/path/browser_bridge.rs"]
mod browser_bridge;
#[path = "../src/labs/path/fork.rs"]
mod fork;
#[path = "../src/labs/path/host.rs"]
mod host;
#[path = "../src/labs/path/project_alpha.rs"]
mod project_alpha;
#[path = "../src/labs/path/project_frames.rs"]
mod project_frames;
#[path = "../src/labs/path/runtime_alpha.rs"]
mod runtime_alpha;
#[path = "../src/labs/path/runtime_frames.rs"]
mod runtime_frames;
fn bootstrap(f: &PackFixture) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let authority = raw(
        &json!({"manifestSha256":cogore_content::sha256(&raw(&f.manifest)),"modules":f.modules}),
    );
    let mut payload = Vec::new();
    let mut assets = Vec::new();
    for (path, bytes) in &f.files {
        assets.push(json!({"path":path,"start":payload.len(),"bytes":bytes.len()}));
        payload.extend_from_slice(bytes);
    }
    (
        authority,
        raw(&f.manifest),
        raw(&json!({"schema":1,"assets":assets})),
        payload,
    )
}
#[test]
fn bridge_uses_checked_levels_original_requests_and_distinct_generations() {
    let f = PackFixture::new();
    let (a, m, i, p) = bootstrap(&f);
    let mut first = browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 1).unwrap();
    let mut second = browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 2).unwrap();
    first.select_level("private-path").unwrap();
    assert!(first.select_level("caller-level").is_err());
    let one: Value =
        serde_json::from_slice(&first.open("private-path", &f.request(), "main").unwrap()).unwrap();
    let two: Value =
        serde_json::from_slice(&second.open("private-path", &f.request(), "main").unwrap())
            .unwrap();
    assert_ne!(one["session"], two["session"]);
    let command = raw(&json!({"kind":"step","session":one["session"],"maxEvents":1}));
    assert!(second.command(&command).is_err());
    assert!(first.command(&command).is_ok());
}
#[test]
fn bootstrap_rejects_corrupt_assets_before_host_creation() {
    let f = PackFixture::new();
    let (a, m, i, p) = bootstrap(&f);
    let index: Value = serde_json::from_slice(&i).unwrap();
    for asset in index["assets"].as_array().unwrap() {
        let mut bad = p.clone();
        bad[asset["start"].as_u64().unwrap() as usize] ^= 1;
        assert!(browser_bridge::BrowserPathHost::new(&a, &m, &i, &bad, 1).is_err());
    }
}
#[test]
fn bootstrap_rejects_unknown_fields_repeated_paths_and_bad_ranges() {
    let f = PackFixture::new();
    let (a, m, i, p) = bootstrap(&f);
    let index: Value = serde_json::from_slice(&i).unwrap();
    for mutate in [0, 1, 2, 3, 4] {
        let mut value = index.clone();
        match mutate {
            0 => value["extra"] = json!(true),
            1 => value["assets"][1]["path"] = value["assets"][0]["path"].clone(),
            2 => value["assets"][1]["start"] = json!(0),
            3 => {
                value["assets"].as_array_mut().unwrap().pop();
            }
            _ => value["assets"][0]["bytes"] = json!(0),
        }
        assert!(browser_bridge::BrowserPathHost::new(&a, &m, &raw(&value), &p, 1).is_err());
    }
    let mut extra = p.clone();
    extra.push(0);
    assert!(browser_bridge::BrowserPathHost::new(&a, &m, &i, &extra, 1).is_err());
    assert!(browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 0).is_err());
}
#[test]
fn player_fields_cannot_replace_source_or_restore_state() {
    let f = PackFixture::new();
    let (a, m, i, p) = bootstrap(&f);
    let mut host = browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 1).unwrap();
    for key in [
        "manifest", "source", "level", "policy", "map", "par", "state",
    ] {
        let mut request: Value = serde_json::from_slice(&f.request()).unwrap();
        request[key] = json!({});
        assert!(host.open("private-path", &raw(&request), "main").is_err());
    }
    assert!(host.open("private-path", &f.request(), "main").is_ok());
    assert!(host.command(br#"{"kind":"restore","state":{}}"#).is_err());
    assert!(host.run("private-path", &f.request(), "summary").is_ok());
}
fn alpha_fixture() -> PackFixture {
    let mut f = PackFixture::new();
    let mut physics = f.read("physics.json");
    physics["profiles"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"rawPort","id":"raw.peer","rateBps":8000000000000_u64,"fixedPs":"0"}));
    let typed: PhysicsCatalog = serde_json::from_value(physics.clone()).unwrap();
    let binding = json!({"version":typed.version,"sha256":physics_catalog_hash(&typed).unwrap()});
    let mut core = f.read("core.json");
    let source = &mut core["levels"]["private-path"]["spec"]["lab"]["source"];
    source["physics"] = binding.clone();
    source["controls"] = json!([]);
    source["resources"] = json!([{"kind":"rawEgress","id":"egress","ownerNode":"a","port":"out","profileId":"raw.peer","queue":{"capacityBytes":0,"maxFrames":0}}]);
    source["workload"] = json!({"kind":"pipeline","microbatches":3,"firstReleasePs":"0","stages":[{"id":"first","compute":{"kind":"fixed","durationPs":"1"},"output":{"routeSlot":"send","bytes":1}},{"id":"last","compute":{"kind":"fixed","durationPs":"5"}}]});
    let mut map = f.read("map.json");
    map["physics"] = binding;
    map["parts"][0]["configuration"] = json!({"kind":"fixed","value":{"ports":[{"portId":"out","egress":{"kind":"raw","profileId":"raw.peer","queue":{"capacityBytes":0,"maxFrames":0}}},{"portId":"in","receive":"raw"}],"delays":[]}});
    let mut policy = f.read("policies.json");
    policy["private-path"]["controlMirrors"] = json!([]);
    for (path, value) in [
        ("physics.json", physics),
        ("core.json", core),
        ("map.json", map),
        ("policies.json", policy),
    ] {
        f.files.insert(path.into(), raw(&value));
    }
    f.rebind();
    f
}
#[test]
#[ignore = "Requires the matching private WASM build and an explicit output directory."]
fn emit_real_browser_cases() {
    use std::path::PathBuf;
    let output = PathBuf::from(
        std::env::var("COGORE_PATH_BROWSER_FIXTURES")
            .expect("Set the private fixture output path."),
    );
    let core = PathBuf::from(
        std::env::var("COGORE_PATH_CORE_MODULES").expect("Set the checked core module directory."),
    );
    let labs = PathBuf::from(
        std::env::var("COGORE_PATH_LABS_MODULES").expect("Set the private labs module directory."),
    );
    for (name, mut f) in [("frame", PackFixture::new()), ("alpha", alpha_fixture())] {
        for asset in [
            &f.modules.core_js,
            &f.modules.core_wasm,
            &f.modules.labs_js,
            &f.modules.labs_wasm,
        ] {
            f.files.remove(&asset.path);
        }
        for (path, file) in [
            (
                "modules/cogore_sim_wasm.js",
                core.join("cogore_sim_wasm.js"),
            ),
            (
                "modules/cogore_sim_wasm_bg.wasm",
                core.join("cogore_sim_wasm_bg.wasm"),
            ),
            (
                "modules/labs/cogore_sim_labs_wasm.js",
                labs.join("cogore_sim_labs_wasm.js"),
            ),
            (
                "modules/labs/cogore_sim_labs_wasm_bg.wasm",
                labs.join("cogore_sim_labs_wasm_bg.wasm"),
            ),
        ] {
            f.files.insert(path.into(), std::fs::read(file).unwrap());
        }
        f.modules = ModuleAssets {
            grade: None,
            core_js: asset("modules/cogore_sim_wasm.js", &f.files),
            core_wasm: asset("modules/cogore_sim_wasm_bg.wasm", &f.files),
            labs_js: asset("modules/labs/cogore_sim_labs_wasm.js", &f.files),
            labs_wasm: asset("modules/labs/cogore_sim_labs_wasm_bg.wasm", &f.files),
        };
        f.resource["modules"] = serde_json::to_value(&f.modules).unwrap();
        f.rebind();
        let (a, m, i, p) = bootstrap(&f);
        let mut native = browser_bridge::BrowserPathHost::new(&a, &m, &i, &p, 1).unwrap();
        native.select_level("private-path").unwrap();
        let request = String::from_utf8(f.request()).unwrap();
        let full = String::from_utf8(
            native
                .run("private-path", request.as_bytes(), "full")
                .unwrap(),
        )
        .unwrap();
        let summary = String::from_utf8(
            native
                .run("private-path", request.as_bytes(), "summary")
                .unwrap(),
        )
        .unwrap();
        let open = String::from_utf8(
            native
                .open("private-path", request.as_bytes(), "main")
                .unwrap(),
        )
        .unwrap();
        let opened: Value = serde_json::from_str(&open).unwrap();
        let session = opened["session"].as_str().unwrap();
        let mut steps = Vec::new();
        let mut cursor = 0;
        for _ in 0..512 {
            let command = raw(&json!({"kind":"step","session":session,"maxEvents":1}));
            let reply = String::from_utf8(native.command(&command).unwrap()).unwrap();
            let state: Value = serde_json::from_str(&reply).unwrap();
            cursor = state["state"]["cursor"].as_u64().unwrap();
            let terminal = matches!(
                state["state"]["status"].as_str(),
                Some("allTerminal" | "horizon")
            );
            steps.push(reply);
            if terminal {
                break;
            }
        }
        assert!(steps.len() < 512);
        let scrub = |at: u64| raw(&json!({"kind":"scrub","session":session,"cursor":at}));
        let early = String::from_utf8(native.command(&scrub(0)).unwrap()).unwrap();
        let final_state = String::from_utf8(native.command(&scrub(cursor)).unwrap()).unwrap();
        let next = String::from_utf8(
            native
                .command(&raw(
                    &json!({"kind":"step","session":session,"maxEvents":1}),
                ))
                .unwrap(),
        )
        .unwrap();
        let directory = output.join(name);
        std::fs::create_dir_all(&directory).unwrap();
        for (path, bytes) in &f.files {
            let file = directory.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        std::fs::write(directory.join("manifest.json"), &m).unwrap();
        let manifest = PackAsset {
            path: "manifest.json".into(),
            sha256: cogore_content::sha256(&m),
            bytes: m.len() as u64,
        };
        std::fs::write(directory.join("proof.json"),raw(&json!({"manifest":manifest,"modules":f.modules,"request":request,"levelId":"private-path","pathSetId":"main","open":open,"steps":steps,"scrubEarly":early,"scrubFinal":final_state,"next":next,"full":full,"summary":summary,"cursor":cursor}))).unwrap();
    }
}

#[test]
fn private_header_matches_shared_fields_defaults_and_rejections() {
    let base = serde_json::to_value(FixedFixture::new().header()).unwrap();
    let compare = |value: &Value| {
        let bytes = raw(value);
        let shared = serde_json::from_slice::<LevelSpec>(&bytes);
        let private = header::path_level(&bytes);
        assert_eq!(shared.is_ok(), private.is_ok(), "header: {value}");
        if let (Ok(shared), Ok(private)) = (shared, private) {
            // Traffic classes are JSON values in the Path header: compare
            // sorted values (the canonical identity also sorts keys).
            assert_eq!(
                serde_json::to_value(&shared).unwrap(),
                serde_json::to_value(&private).unwrap()
            );
        }
    };
    compare(&base);
    for field in base.as_object().unwrap().keys() {
        let mut missing = base.clone();
        missing.as_object_mut().unwrap().remove(field);
        compare(&missing);
        let mut null = base.clone();
        null[field] = Value::Null;
        compare(&null);
    }
    for (field, value) in [
        ("unknown", json!(1)),
        ("geo", Value::Null),
        ("seed", json!(9007199254740991_u64)),
        ("seed", json!("18446744073709551615")),
        ("seed", json!("18446744073709551616")),
        ("seed", json!("01")),
        ("seed", json!("1e2")),
        ("span", json!("chip")),
        ("span", json!("invalid")),
        ("order", json!(-1)),
        ("difficulty", json!(256)),
        ("events", json!({})),
        ("replicationTiming", Value::Null),
        ("isolationRules", Value::Null),
    ] {
        let mut changed = base.clone();
        changed[field] = value;
        compare(&changed);
    }
    let source = String::from_utf8(raw(&base)).unwrap();
    let duplicate = source.replacen("{", "{\"id\":\"other\",", 1);
    assert!(serde_json::from_str::<LevelSpec>(&duplicate).is_err());
    assert!(header::path_level(duplicate.as_bytes()).is_err());
}

#[test]
fn private_header_never_grants_an_unrelated_lab_path_execution() {
    let mut fixture = PackFixture::new();
    let mut core = fixture.read("core.json");
    let mut other = serde_json::to_value(fixture.fixed.header()).unwrap();
    other["id"] = json!("unrelated");
    // Deliberate scope: another engine checks this body in the trusted pack build.
    other["lab"] = json!({"kind":"workQueue","source":{"notAPathSource":true}});
    assert!(header::path_level(&raw(&other)).is_err());
    assert_eq!(header::other_level(&raw(&other)).unwrap().id, "unrelated");
    core["levels"]["unrelated"] =
        json!({"spec":other,"par":{"costUsdMonth":1,"p99Ms":1,"parts":2},"boards":{}});
    fixture.write("core.json", &core);
    let (authority, manifest, index, payload) = bootstrap(&fixture);
    let host =
        browser_bridge::BrowserPathHost::new(&authority, &manifest, &index, &payload, 1).unwrap();
    assert!(host.select_level("private-path").is_ok());
    assert!(host.select_level("unrelated").is_err());
    for value in [json!(42), json!({"kind":"unknown"}), json!({"source":{}})] {
        let mut invalid = other.clone();
        invalid["lab"] = value;
        assert!(header::other_level(&raw(&invalid)).is_err());
    }
    // Another engine owns the other fields; the Path module reads only the ID and lab kind.
    let mut extra = other;
    extra["unknown"] = json!(1);
    assert_eq!(header::other_level(&raw(&extra)).unwrap().id, "unrelated");
}

#[test]
fn nested_pack_records_stay_raw_and_path_headers_stay_closed() {
    // The Path module skips typed challenge and concept records (the pack
    // digest binds them; their own engines check them). A Path level header
    // stays closed.
    let level = serde_json::to_value(FixedFixture::new().header()).unwrap();
    let challenge = json!({"id":"private-challenge","product":"test","focus":"test","prerequisites":[],"stages":[{"id":"first","level":level,"carryBoard":false}],"burnIn":{"seed":"42","events":[]}});
    assert!(serde_json::from_slice::<cogore_content::ChallengeSpec>(&raw(&challenge)).is_ok());
    let mut invalid = level.clone();
    invalid["unknown"] = json!(1);
    assert!(header::path_level(&raw(&invalid)).is_err());
    // Traffic classes stay JSON values; the grade rejects any class.
    let mut classes = level.clone();
    classes["traffic"]["classes"] = json!([{"id": "x"}]);
    assert_eq!(
        header::path_level(&raw(&classes))
            .unwrap()
            .traffic
            .classes
            .len(),
        1
    );
    let mut typo = level;
    typo["traffic"]["primary"] = json!("x");
    assert!(header::path_level(&raw(&typo)).is_err());
}

#[test]
fn private_owned_input_matches_shared_bytes_defaults_and_rejections() {
    let fixture = FixedFixture::new();
    let shared = cogore_sim::SimInput {
        level: fixture.header(),
        board: fixture.policy.baseline,
        seed: u64::MAX,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(ParValues {
            cost_usd_month: 5.0,
            p99_ms: 2.0,
            parts: 2,
        }),
    };
    let bytes = raw(&shared);
    let private: header::LevelInput = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        serde_json::to_value(&private).unwrap(),
        serde_json::from_slice::<Value>(&bytes).unwrap()
    );
    let base: Value = serde_json::from_slice(&bytes).unwrap();
    for field in base.as_object().unwrap().keys() {
        for remove in [false, true] {
            let mut changed = base.clone();
            if remove {
                changed.as_object_mut().unwrap().remove(field);
            } else {
                changed[field] = Value::Null;
            }
            let bytes = raw(&changed);
            let old = serde_json::from_slice::<cogore_sim::SimInput>(&bytes);
            let new = serde_json::from_slice::<header::LevelInput>(&bytes);
            assert_eq!(old.is_ok(), new.is_ok(), "field {field}, remove {remove}");
            if let (Ok(old), Ok(new)) = (old, new) {
                assert_eq!(
                    serde_json::to_value(&old).unwrap(),
                    serde_json::to_value(&new).unwrap()
                );
            }
        }
    }
}

#[test]
fn typed_map_byte_round_trip_matches_prior_value_boundary_checks() {
    let map = FixedFixture::new().map;
    let base = serde_json::to_value(&map).unwrap();
    let compare = |value: Value| {
        let old = serde_json::from_value::<PathPartMap>(value.clone());
        let new = serde_json::from_slice::<PathPartMap>(&raw(&value));
        assert_eq!(old.is_ok(), new.is_ok(), "map: {value}");
        if let (Ok(old), Ok(new)) = (old, new) {
            assert_eq!(old, new);
            assert_eq!(raw(&old), raw(&new));
        }
    };
    compare(base.clone());
    for schema in [0_u64, 1, 2, u64::MAX] {
        let mut value = base.clone();
        value["schema"] = json!(schema);
        compare(value);
    }
    for altitude in [
        0_u64,
        1,
        1_000_000_000_000,
        1_000_000_000_001,
        9_007_199_254_740_991,
        9_007_199_254_740_993,
        u64::MAX,
    ] {
        let mut value = base.clone();
        value["parts"][0]["altitude"] = json!({"kind":"fixed","altitudeMm":altitude});
        compare(value);
    }
    for mtu in [0_u64, 45, 46, 1500, 9000, 9001, u64::MAX] {
        let mut value = base.clone();
        value["parts"][0]["configuration"]["cases"][0]["configuration"]["ports"][0]["egress"]["mtuPayloadBytes"] =
            json!(mtu);
        compare(value);
    }
    for count in [0, 1, 64, 65] {
        let mut value = base.clone();
        let one = value["parts"][0]["configuration"]["cases"][0].clone();
        value["parts"][0]["configuration"]["cases"] = Value::Array(vec![one; count]);
        compare(value);
    }
    let bytes = raw(&map);
    assert_eq!(PathPartMap::parse_json(&bytes).unwrap(), map);
    assert_eq!(raw(&map), bytes);
}

#[allow(dead_code)]
#[path = "../src/labs/path/answer_measure.rs"]
mod answer_measure;
