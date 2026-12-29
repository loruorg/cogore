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
use input::{LevelRunRequest, PreparationTarget, TrustedPathRunContext, prepare_level};

#[allow(dead_code)]
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
#[allow(dead_code)]
#[path = "../src/labs/path/host.rs"]
mod host;
#[allow(dead_code)]
#[path = "../src/labs/path/project_alpha.rs"]
mod project_alpha;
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

use cogore_content::{BoardSnapshot, LevelSpec, PartCatalog, canonicalize};
use part_map::*;
use std::{fs, path::PathBuf};
fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/catalog/path")
}
fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
    serde_json::from_slice(&fs::read(directory().join(name)).unwrap()).unwrap()
}
fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}
fn map() -> (PathPartMap, PartCatalog, PhysicsCatalog) {
    let extension: PartCatalog = read("extension.json");
    let physics: PhysicsCatalog = read("physics.json");
    let mut effective = resources::Resources::builtin().catalog.clone();
    effective.version = "1-2026-10-path-1".into();
    effective.parts.extend(extension.parts.clone());
    let map:PathPartMap=serde_json::from_value(json!({"schema":1,"version":"2026-10-path-1",
        "partCatalog":{"version":effective.version,"sha256":digest(b"cogore/path/parts/v1\0",&effective).unwrap()},
        "physics":{"version":physics.version,"sha256":physics_catalog_hash(&physics).unwrap()},
        "parts":read::<Value>("part-map.entries.json")})).unwrap();
    (map, extension, physics)
}
fn checked(
    map: &PathPartMap,
    extension: &PartCatalog,
    physics: &PhysicsCatalog,
) -> Result<ValidatedPathPartMap, PathError> {
    validate_path_part_map(
        map,
        &resources::Resources::builtin().catalog,
        extension,
        &PhysicsVersion::new("1-2026-10-path-1").unwrap(),
        physics,
    )
}
fn configuration<'a>(row: &'a PartMapping, name: Option<&str>) -> &'a PartConfiguration {
    match &row.configuration {
        ConfigurationSource::Fixed { value } => value,
        ConfigurationSource::Property { cases, .. } => {
            &cases
                .iter()
                .find(|case| Some(case.value.as_str()) == name)
                .unwrap()
                .configuration
        }
    }
}
struct Fixture {
    map: ValidatedPathPartMap,
    source: PathSpec,
    policy: FixedBoardPolicy,
}
impl Fixture {
    fn new(
        mapping: &PartMapping,
        case: Option<&str>,
        operation: usize,
        map: ValidatedPathPartMap,
    ) -> Self {
        let cfg = configuration(mapping, case);
        let device = if let Some(profile) = &cfg.gpu_profile_id {
            json!({"kind":"gpu","profileId":profile})
        } else {
            json!({"kind":mapping.device_kind})
        };
        let mut props = json!({"lat":0,"lon":0});
        if let ConfigurationSource::Property { key, .. } = &mapping.configuration {
            props[key.as_str()] = json!(case.unwrap());
        }
        let mut board:BoardSnapshot=serde_json::from_value(json!({"catalogVersion":map.parts().version,"priceTable":"2026-10-path-1",
            "parts":[{"id":"part_a","type":mapping.part_type,"props":props},{"id":"part_b","type":mapping.part_type,"props":props}]})).unwrap();
        let mut source = json!({"kind":"path","schema":1,"physics":map.map().physics,"horizonPs":"1000000000",
            "nodes":[{"id":"a","boardPartId":"part_a","device":device},{"id":"b","boardPartId":"part_b","device":device}],
            "distances":[],"geometries":[],"resources":[],"segments":[],
            "routes":[{"id":"route","segments":["step"]}],"pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"route"}]}],
            "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"raw","bytes":4096},"releasePs":"0"},"controls":[]});
        let mut delay_owners = vec![];
        let mut connections = vec![];
        if operation >= cfg.ports.len() {
            let slot = &cfg.delays[operation - cfg.ports.len()];
            source["segments"] =
                json!([{"kind":"delay","id":"step","from":"a","to":"b","delay":slot.action}]);
            let owner = if matches!(
                slot.action,
                DelayAction::NicReceive { .. }
                    | DelayAction::Stack {
                        direction: StackDirection::Receive,
                        ..
                    }
            ) {
                "part_b"
            } else {
                "part_a"
            };
            delay_owners.push(DelayOwner {
                segment_id: id("step"),
                part_id: id(owner),
                slot_id: slot.slot_id.clone(),
            });
        } else {
            let port = &cfg.ports[operation];
            let egress = port.egress.as_ref().unwrap();
            let mut resource = serde_json::to_value(egress).unwrap();
            let kind = match egress {
                EgressBinding::Ethernet { .. } => "ethernetEgress",
                EgressBinding::Raw { .. } => "rawEgress",
                EgressBinding::Pcie { .. } => "pcieEgress",
            };
            resource["kind"] = json!(kind);
            resource["id"] = json!("egress");
            resource["ownerNode"] = json!("a");
            resource["port"] = json!(port.port_id);
            source["resources"] = json!([resource]);
            let bus = matches!(egress, EgressBinding::Pcie { .. });
            let mut segment = json!({"kind":if bus{"bus"}else{"wire"},"id":"step","from":"a","to":"b","resourceId":"egress","boardConnectionId":"edge"});
            let mut edge = json!({"id":"edge","from":{"node":"part_a","port":port.port_id},"to":{"node":"part_b","port":port.port_id},"protocol":"tcp","dir":"one","tls":false});
            if !bus {
                segment["geometryId"] = json!("length");
                segment["medium"] = json!("vacuum");
                edge["medium"] = json!("vacuum");
                edge["lengthM"] = json!(0);
                source["geometries"] = json!([{"kind":"length","id":"length","lengthUm":0}]);
            }
            source["segments"] = json!([segment]);
            board.connections = serde_json::from_value(json!([edge])).unwrap();
            connections.push(ConnectionBinding {
                connection_id: id("edge"),
                segment_id: id("step"),
                length: LengthPolicy::Explicit,
            });
            if matches!(egress, EgressBinding::Ethernet { .. }) {
                source["workload"]["message"] = json!({"kind":"ethernetFrame","bytes":64});
            }
        }
        board = canonicalize(&board, map.parts()).unwrap();
        let policy = FixedBoardPolicy {
            schema: 1,
            kind: FixedPolicyKind::FixedTopology,
            baseline: board,
            delay_owners,
            connections,
            control_mirrors: vec![],
            free_props: vec![],
        };
        Self {
            map,
            source: serde_json::from_value(source).unwrap(),
            policy,
        }
    }
    fn context(&self) -> TrustedPathRunContext {
        self.try_context().unwrap()
    }
    fn try_context(&self) -> Result<TrustedPathRunContext, PathError> {
        let mut level: LevelSpec = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.json"
        ))
        .unwrap();
        level.id = "path-parts".into();
        level.slug = "path-parts".into();
        level.sim_version = SIM_VERSION.into();
        level.given = self.policy.baseline.clone();
        level.price_table = level.given.price_table.clone();
        TrustedPathRunContext::from_checked_content(
            &serde_json::to_vec(&level).unwrap(),
            &serde_json::to_vec(&self.source).unwrap(),
            None,
            &self.policy,
            self.map.clone(),
        )
    }
    fn run(&self) -> Value {
        let context = self.context();
        let prepared = prepare_level(
            &context,
            LevelRunRequest {
                board: &self.policy.baseline,
                seed: None,
                options: SimOptions::default(),
            },
            br#"{"controls":[]}"#,
            PreparationTarget::FullRun,
        )
        .unwrap();
        serde_json::from_slice(&PathHost::run(&prepared, Detail::Full).unwrap()).unwrap()
    }
}
fn latency(reply: &Value) -> u64 {
    reply["result"]["identity"]["messages"][0]["latencyPs"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}
fn fixed(physics: &PhysicsCatalog, profile: &ProfileId) -> u64 {
    match physics
        .profiles
        .iter()
        .find(|p| p.id() == profile.as_str())
        .unwrap()
    {
        HardwareProfile::DeviceDelay { fixed_ps, .. }
        | HardwareProfile::NicReceive { fixed_ps, .. } => fixed_ps.get(),
        _ => panic!("wrong delay kind"),
    }
}
fn expected_port(physics: &PhysicsCatalog, port: &PortBinding) -> u64 {
    let egress = port.egress.as_ref().unwrap();
    match physics
        .profiles
        .iter()
        .find(|p| p.id() == egress.profile_id().as_str())
        .unwrap()
    {
        HardwareProfile::EthernetPort {
            rate_bps, fixed_ps, ..
        } => {
            fixed_ps.get()
                + ((72_u128 * 8 * 1_000_000_000_000).div_ceil(u128::from(*rate_bps))) as u64
        }
        HardwareProfile::RawPort {
            rate_bps, fixed_ps, ..
        } => {
            fixed_ps.get()
                + ((4096_u128 * 8 * 1_000_000_000_000).div_ceil(u128::from(*rate_bps))) as u64
        }
        HardwareProfile::Pcie {
            lane_rate_bps,
            coding_data_bits,
            coding_wire_bits,
            fixed_ps,
            ..
        } => {
            let EgressBinding::Pcie { lanes, .. } = egress else {
                panic!("wrong bus")
            };
            fixed_ps.get()
                + (4096_u128 * 8 * 1_000_000_000_000 * u128::from(*coding_wire_bits)).div_ceil(
                    u128::from(*lane_rate_bps) * u128::from(*lanes) * u128::from(*coding_data_bits),
                ) as u64
        }
        _ => panic!("wrong egress kind"),
    }
}

#[test]
fn typed_map_checks_all_twenty_parts_and_rejects_an_unused_profile_change() {
    let (map, extension, physics) = map();
    checked(&map, &extension, &physics).unwrap();
    let encoded = canonical_bytes(&map).unwrap();
    let parsed = PathPartMap::parse_json(&encoded).unwrap();
    assert_eq!(parsed, map);
    // The committed map is a historical catalog binding. Its hardware and
    // physics records must still match this current-catalog test map exactly.
    let mut historical =
        PathPartMap::parse_json(&fs::read(directory().join("part-map.json")).unwrap()).unwrap();
    historical.part_catalog = map.part_catalog.clone();
    assert_eq!(canonical_bytes(&historical).unwrap(), encoded);
    if let Some(path) = std::env::var_os("PATH_PART_MAP_OUTPUT") {
        fs::write(path, &encoded).unwrap();
    }
    let mut changed = map.clone();
    let row = changed
        .parts
        .iter_mut()
        .find(|row| row.part_type.as_str() == "net.switch.spine")
        .unwrap();
    let ConfigurationSource::Property { cases, .. } = &mut row.configuration else {
        panic!("config")
    };
    cases
        .last_mut()
        .unwrap()
        .configuration
        .ports
        .last_mut()
        .unwrap()
        .egress = Some(EgressBinding::Raw {
        profile_id: ProfileId::new("missing.profile").unwrap(),
        queue: QueueLimit {
            capacity_bytes: 1,
            max_frames: 1,
        },
    });
    assert!(checked(&changed, &extension, &physics).is_err());
}

#[test]
fn all_finite_cases_use_the_mapped_delay_and_real_egress_laws() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let mut cases_run = 0;
    for row in &map.parts {
        let cases = match &row.configuration {
            ConfigurationSource::Fixed { .. } => vec![None],
            ConfigurationSource::Property { cases, .. } => {
                cases.iter().map(|case| Some(case.value.as_str())).collect()
            }
        };
        for case in cases {
            let config = configuration(row, case);
            let mut operations = Vec::new();
            if !config.ports.is_empty() {
                operations.push(0);
                if config.ports.len() > 1 {
                    operations.push(config.ports.len() - 1);
                }
            }
            operations.extend(config.ports.len()..config.ports.len() + config.delays.len());
            for operation in operations {
                let fixture = Fixture::new(row, case, operation, checked.clone());
                let reply = fixture.run();
                let expected = if operation < config.ports.len() {
                    expected_port(&physics, &config.ports[operation])
                } else {
                    let delay = &config.delays[operation - config.ports.len()].action;
                    let profile = match delay {
                        DelayAction::Device { profile_id }
                        | DelayAction::NicReceive { profile_id }
                        | DelayAction::Stack { profile_id, .. } => profile_id,
                    };
                    fixed(&physics, profile)
                };
                assert_eq!(
                    latency(&reply),
                    expected,
                    "{} {case:?} operation {operation}",
                    row.part_type.as_str()
                );
            }
            cases_run += 1;
        }
    }
    assert_eq!(cases_run, 169);
}

#[test]
fn memory_ladder_and_gpu_peer_direction_keep_literal_units() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    for (part, time) in [
        ("hw.core", 1000),
        ("hw.l1", 1000),
        ("hw.l2", 4000),
        ("hw.l3", 15000),
        ("hw.dram", 90000),
        ("hw.numa", 50000),
    ] {
        let row = map
            .parts
            .iter()
            .find(|row| row.part_type.as_str() == part)
            .unwrap();
        assert_eq!(
            latency(&Fixture::new(row, None, 0, checked.clone()).run()),
            time
        );
    }
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "hw.gpu.h100")
        .unwrap();
    // 4096 bytes / 450 billion bytes/s, rounded upward to one picosecond.
    assert_eq!(
        latency(&Fixture::new(row, None, 0, checked.clone()).run()),
        9103
    );
    let HardwareProfile::Gpu {
        hbm_capacity_bytes,
        hbm_bytes_per_second,
        peer_bytes_per_second,
        peer_total_bytes_per_second,
        ..
    } = physics
        .profiles
        .iter()
        .find(|profile| profile.id() == "hw.gpu.h100.sxm")
        .unwrap()
    else {
        panic!("gpu")
    };
    assert_eq!(
        (
            *hbm_capacity_bytes,
            *hbm_bytes_per_second,
            *peer_bytes_per_second,
            *peer_total_bytes_per_second
        ),
        (
            80_000_000_000,
            3_350_000_000_000,
            450_000_000_000,
            900_000_000_000
        )
    );
}

#[test]
fn nvme_profile_selection_requires_the_matching_board_case_and_changes_real_delay() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "hw.nvme")
        .unwrap();
    let mut fixture = Fixture::new(row, Some("75us"), 0, checked);
    fixture.source.controls=serde_json::from_value(json!([{"kind":"profile","id":"read","target":{"kind":"delay","segmentIds":["step"]},"allowedProfileIds":["hw.nvme.read-50us","hw.nvme.read-75us","hw.nvme.read-100us"]}])).unwrap();
    fixture
        .policy
        .control_mirrors
        .push(ControlMirror::Configuration {
            control_id: id("read"),
            part_ids: vec![id("part_a")],
        });
    let context = fixture.context();
    let baseline = fixture.policy.baseline.clone();
    for (name, time) in [
        ("50us", 50_000_000),
        ("75us", 75_000_000),
        ("100us", 100_000_000),
    ] {
        let selection=serde_json::to_vec(&json!({"controls":[{"kind":"profile","controlId":"read","profileId":format!("hw.nvme.read-{name}")}]})).unwrap();
        let mut board = baseline.clone();
        board.parts[0].props.insert(
            "configuration".into(),
            cogore_content::PropertyValue::Text(name.into()),
        );
        let prepared = prepare_level(
            &context,
            LevelRunRequest {
                board: &board,
                seed: None,
                options: SimOptions::default(),
            },
            &selection,
            PreparationTarget::FullRun,
        )
        .unwrap();
        let reply: Value =
            serde_json::from_slice(&PathHost::run(&prepared, Detail::Full).unwrap()).unwrap();
        assert_eq!(latency(&reply), time);
        if name != "75us" {
            assert!(
                prepare_level(
                    &context,
                    LevelRunRequest {
                        board: &baseline,
                        seed: None,
                        options: SimOptions::default()
                    },
                    &selection,
                    PreparationTarget::FullRun
                )
                .is_err()
            );
            assert!(
                prepare_level(
                    &context,
                    LevelRunRequest {
                        board: &board,
                        seed: None,
                        options: SimOptions::default()
                    },
                    br#"{"controls":[]}"#,
                    PreparationTarget::FullRun
                )
                .is_err()
            );
        }
        assert_eq!(baseline, fixture.policy.baseline);
    }
}

#[test]
fn h100_compute_uses_dense_rates_hbm_bandwidth_and_the_eighty_gb_bound() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "hw.gpu.h100")
        .unwrap();
    let mut fixture = Fixture::new(row, None, 0, checked);
    fixture.source.path_sets[0].bindings.clear();
    fixture.source.workload=serde_json::from_value(json!({"kind":"pipeline","microbatches":1,"firstReleasePs":"0","stages":[{"id":"decode","compute":{"kind":"gpuDecode","participants":["a"],"precision":"fp32","weightBytesPerParticipant":3350000,"operationsPerParticipant":"67000000"}}]})).unwrap();
    let reply = fixture.run();
    assert_eq!(reply["result"]["identity"]["model"], "alphaBeta");
    assert_eq!(latency(&reply), 1_000_000);
    assert_eq!(
        reply["result"]["identity"]["messages"][0]["criticalPath"]["computePs"],
        "1000000"
    );
    for (precision, operations) in [
        ("fp32", "67000000"),
        ("fp16", "989500000"),
        ("bf16", "989500000"),
        ("int8", "1979000000"),
    ] {
        fixture.source.workload = serde_json::from_value(json!({"kind":"pipeline","microbatches":1,"firstReleasePs":"0","stages":[{"id":"decode","compute":{"kind":"gpuDecode","participants":["a"],"precision":precision,"weightBytesPerParticipant":0,"operationsPerParticipant":operations}}]})).unwrap();
        assert_eq!(latency(&fixture.run()), 1_000_000, "{precision}");
    }
    fixture.source.horizon_ps = cogore_content::Ps::new(1_000_000_000_000);
    fixture.source.workload = serde_json::from_value(json!({"kind":"pipeline","microbatches":1,"firstReleasePs":"0","stages":[{"id":"decode","compute":{"kind":"gpuDecode","participants":["a"],"precision":"fp32","weightBytesPerParticipant":80_000_000_000_u64,"operationsPerParticipant":"0"}}]})).unwrap();
    assert_eq!(latency(&fixture.run()), 23_880_597_015);
    let PathWorkload::Pipeline { stages, .. } = &mut fixture.source.workload else {
        panic!("pipeline")
    };
    let StageCompute::GpuDecode {
        weight_bytes_per_participant,
        ..
    } = &mut stages[0].compute
    else {
        panic!("gpu")
    };
    *weight_bytes_per_participant = 80_000_000_001;
    let Err(error) = fixture.try_context() else {
        panic!("HBM overflow must reject before preparation");
    };
    assert_eq!(error.path, "workload.stages[0]");
    assert!(error.message.contains("HBM capacity"));
}

#[test]
fn satellite_altitude_changes_checked_chord_propagation_and_rejects_out_of_range_input() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "geo.sat")
        .unwrap();
    let mut fixture = Fixture::new(row, None, 0, checked);
    fixture.source.geometries =
        serde_json::from_value(json!([{"kind":"chord","id":"length","fromNode":"a","toNode":"b"}]))
            .unwrap();
    fixture.policy.connections[0].length = LengthPolicy::Geometry;
    fixture.policy.baseline.connections[0].length_m = None;
    assert_eq!(latency(&fixture.run()), 163_840);
    fixture.policy.baseline.parts[0].props.insert(
        "altitudeMm".into(),
        cogore_content::PropertyValue::Number(480_000_000.0),
    );
    assert_eq!(latency(&fixture.run()), 233_658_707);
    let context = fixture.context();
    let mut invalid = fixture.policy.baseline.clone();
    invalid.parts[0].props.insert(
        "altitudeMm".into(),
        cogore_content::PropertyValue::Number(479_999_999.0),
    );
    assert!(
        prepare_level(
            &context,
            LevelRunRequest {
                board: &invalid,
                seed: None,
                options: SimOptions::default()
            },
            br#"{"controls":[]}"#,
            PreparationTarget::FullRun
        )
        .is_err()
    );
}

#[test]
fn finite_switch_buffers_change_real_admission_and_uplink_ratio_changes_serialization() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "net.switch.tor")
        .unwrap();
    let mut drops = Vec::new();
    for case in ["100g-ct-4p-16k-1to1", "100g-ct-4p-1m-1to1"] {
        let mut fixture = Fixture::new(row, Some(case), 0, checked.clone());
        fixture.source.workload=serde_json::from_value(json!({"kind":"burst","sources":[{"id":"burst","count":100,"firstReleasePs":"0","intervalPs":"0","routeSlot":"send","message":{"kind":"ethernetFrame","bytes":1518}}]})).unwrap();
        let reply = fixture.run();
        let counters = &reply["result"]["identity"]["resources"]["rows"][0];
        let count = |key: &str| counters[key].as_str().unwrap().parse::<u64>().unwrap();
        assert_eq!(count("offeredFrames"), 100);
        assert_eq!(count("admittedFrames") + count("droppedFrames"), 100);
        drops.push(count("droppedFrames"));
    }
    assert!(drops[0] > 0);
    assert_eq!(drops[1], 0);
    let full = Fixture::new(row, Some("100g-ct-4p-1m-1to1"), 3, checked.clone()).run();
    let shared = Fixture::new(row, Some("100g-ct-4p-1m-4to1"), 3, checked).run();
    assert_eq!(latency(&full), 255_760);
    assert_eq!(latency(&shared), 273_040);
}

#[test]
fn cut_through_switch_uses_the_header_before_store_and_forward_can_start() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "net.switch.tor")
        .unwrap();
    let mut times = Vec::new();
    for case in ["100g-ct-4p-1m-1to1", "100g-sf-4p-1m-1to1"] {
        let mut fixture = Fixture::new(row, Some(case), 0, checked.clone());
        fixture.source.nodes.push(
            serde_json::from_value(
                json!({"id":"c","boardPartId":"part_c","device":{"kind":"nic"}}),
            )
            .unwrap(),
        );
        fixture.source.resources.push(serde_json::from_value(json!({"kind":"ethernetEgress","id":"incoming","ownerNode":"c","port":"wire","profileId":"hw.nic.100g","mtuPayloadBytes":1500,"queue":{"capacityBytes":1048576,"maxFrames":128}})).unwrap());
        fixture.source.segments.push(serde_json::from_value(json!({"kind":"wire","id":"incoming","from":"c","to":"a","resourceId":"incoming","geometryId":"length","medium":"vacuum","boardConnectionId":"incoming"})).unwrap());
        fixture.source.routes[0].segments.insert(0, id("incoming"));
        fixture.policy.baseline.parts.push(serde_json::from_value(json!({"id":"part_c","type":"hw.nic","props":{"configuration":"100g","lat":0,"lon":0}})).unwrap());
        fixture.policy.baseline.connections.push(serde_json::from_value(json!({"id":"incoming","from":{"node":"part_c","port":"wire"},"to":{"node":"part_a","port":"p1"},"protocol":"tcp","dir":"one","tls":false,"medium":"vacuum","lengthM":0})).unwrap());
        fixture.policy.connections.push(ConnectionBinding {
            connection_id: id("incoming"),
            segment_id: id("incoming"),
            length: LengthPolicy::Explicit,
        });
        fixture.policy.baseline =
            canonicalize(&fixture.policy.baseline, fixture.map.parts()).unwrap();
        times.push(latency(&fixture.run()));
    }
    assert_eq!(times, [1_257_520, 1_261_520]);
}

#[test]
fn mapped_queue_accepts_128_waiting_frames_and_drops_the_129th() {
    let (map, extension, physics) = map();
    let checked = checked(&map, &extension, &physics).unwrap();
    let row = map
        .parts
        .iter()
        .find(|row| row.part_type.as_str() == "net.switch.tor")
        .unwrap();
    for frames in [128_u64, 129, 130] {
        let mut fixture = Fixture::new(row, Some("100g-ct-4p-1m-1to1"), 0, checked.clone());
        fixture.source.workload = serde_json::from_value(json!({"kind":"burst","sources":[{"id":"burst","routeSlot":"send","count":frames,"message":{"kind":"ethernetFrame","bytes":1518},"firstReleasePs":"0","intervalPs":"0"}]})).unwrap();
        let reply = fixture.run();
        let counts = &reply["result"]["identity"]["resources"]["rows"][0];
        let read = |key: &str| counts[key].as_str().unwrap().parse::<u64>().unwrap();
        assert_eq!(read("offeredFrames"), frames);
        assert_eq!(read("admittedFrames"), frames.min(129));
        assert_eq!(read("serviceCompletedFrames"), frames.min(129));
        assert_eq!(read("droppedFrames"), frames.saturating_sub(129));
        // The ToR profile takes 250 ns before any frame can enter the egress.
        fixture.source.horizon_ps = cogore_content::Ps::new(1);
        let before_egress = fixture.run();
        let counts = &before_egress["result"]["identity"]["resources"]["rows"][0];
        for key in [
            "offeredFrames",
            "inServiceFrames",
            "queuedFrames",
            "droppedFrames",
        ] {
            assert_eq!(counts[key], "0", "{frames} frames: {key}");
        }
        // The queue limit counts waiting frames separately from the active frame.
        fixture.source.horizon_ps = cogore_content::Ps::new(250_001);
        let pending = fixture.run();
        let counts = &pending["result"]["identity"]["resources"]["rows"][0];
        let read = |key: &str| counts[key].as_str().unwrap().parse::<u64>().unwrap();
        assert_eq!(read("offeredFrames"), frames);
        assert_eq!(read("inServiceFrames"), 1);
        assert_eq!(read("queuedFrames"), (frames - 1).min(128));
        assert_eq!(read("droppedFrames"), frames.saturating_sub(129));
    }
}
