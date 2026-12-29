#![cfg(feature = "labs")]
//! Joined static compilation. These tests do not execute a Path runtime.
use cogore_content::{
    BoardSnapshot, EthernetForward, HardwareProfile, Medium, PartCatalog, PartSpec, PhysicsCatalog,
    PropertyValue, Ps, canonicalize, path::*,
};
use cogore_sim::resources;
use cogore_sim::{geo, physical_timing};
use physical_timing::RatioPs;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[allow(dead_code)]
#[path = "../src/labs/path/bind_board.rs"]
mod bind_board;
#[path = "../src/labs/path/compile_bulk.rs"]
mod compile_bulk;
#[path = "../src/labs/path/compile_design.rs"]
mod compile_design;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_frames.rs"]
mod compile_frames;
#[path = "../src/labs/path/compile_geometry.rs"]
mod compile_geometry;
#[path = "../src/labs/path/compile_resources.rs"]
mod compile_resources;
#[path = "../../content/src/path/validate_controls.rs"]
mod controls;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "../src/labs/path/part_map.rs"]
mod part_map;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;
use compile_design::*;
use compile_frames::{CompiledAction, FrameLeg, FrameRelease};
use compile_geometry as geometry;
use part_map::*;

fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}
fn spec(value: Value) -> PathSpec {
    serde_json::from_value(value).unwrap()
}
fn selection(value: Value) -> PathSelection {
    serde_json::from_value(json!({"controls":value})).unwrap()
}
fn physics() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth.fast","rateBps":400000000000_u64,"fixedPs":"17000","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.slow","rateBps":100000000000_u64,"fixedPs":"19000","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.store","rateBps":400000000000_u64,"fixedPs":"23000","forward":{"kind":"storeAndForward"}},
        {"kind":"rawPort","id":"raw","rateBps":8000000000000_u64,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"fast","fixedPs":"100000"},
        {"kind":"deviceDelay","id":"slow","fixedPs":"100000000"},
        {"kind":"gpu","id":"gpu.large","hbmCapacityBytes":128,"hbmBytesPerSecond":1000000000000_u64,"peerBytesPerSecond":1000000000000_u64,"peerTotalBytesPerSecond":2000000000000_u64,"transferFixedPs":"0","precisions":[{"precision":"fp16","operationsPerSecond":1000000000000_u64}]},
        {"kind":"gpu","id":"gpu.small","hbmCapacityBytes":32,"hbmBytesPerSecond":1000000000000_u64,"peerBytesPerSecond":1000000000000_u64,"peerTotalBytesPerSecond":2000000000000_u64,"transferFixedPs":"0","precisions":[{"precision":"fp16","operationsPerSecond":1000000000000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn ethernet(catalog: &PhysicsCatalog) -> Value {
    json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000","nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[{"kind":"literal","id":"distance","distanceUm":1000000}],
        "geometries":[{"kind":"surface","id":"line","distanceId":"distance","routeFactorPpm":1000000}],
        "resources":[{"kind":"ethernetEgress","id":"egress","ownerNode":"a","port":"out","profileId":"eth.fast","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}],
        "segments":[{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"egress","geometryId":"line","medium":"vacuum"}],
        "routes":[{"id":"route","segments":["wire"]}],"pathSets":[{"id":"z_first","bindings":[{"slot":"send","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"ethernetFrame","bytes":64},"releasePs":"0"},
        "controls":[{"kind":"profile","id":"rate","target":{"kind":"resource","resourceId":"egress"},"allowedProfileIds":["eth.fast","eth.slow"]},
            {"kind":"distance","id":"length","distanceId":"distance","minUm":1000000,"maxUm":3000000,"stepUm":1000000}]})
}

fn ring(catalog: &PhysicsCatalog) -> Value {
    let mut value = ethernet(catalog);
    value["nodes"] = json!([{"id":"a","device":{"kind":"gpu","profileId":"gpu.large"}},{"id":"b","device":{"kind":"gpu","profileId":"gpu.large"}}]);
    value["distances"][0]["distanceUm"] = json!(0);
    value["resources"] = json!([
        {"kind":"rawEgress","id":"ab","ownerNode":"a","port":"out","profileId":"raw","queue":{"capacityBytes":0,"maxFrames":0}},
        {"kind":"rawEgress","id":"ba","ownerNode":"b","port":"out","profileId":"raw","queue":{"capacityBytes":0,"maxFrames":0}}]);
    value["segments"] = json!([
        {"kind":"wire","id":"ab","from":"a","to":"b","resourceId":"ab","geometryId":"line","medium":"vacuum"},
        {"kind":"wire","id":"ba","from":"b","to":"a","resourceId":"ba","geometryId":"line","medium":"vacuum"}]);
    value["routes"] = json!([{"id":"ab","segments":["ab"]},{"id":"ba","segments":["ba"]}]);
    value["pathSets"] = json!([{"id":"z_first","bindings":[{"slot":"ab","routeId":"ab"},{"slot":"ba","routeId":"ba"}]}]);
    value["workload"] = json!({"kind":"allReduce","collective":{"participants":["a","b"],"tensorBytes":8,"links":{"kind":"ring","order":["a","b"],"edges":[{"fromNode":"a","toNode":"b","routeSlot":"ab"},{"fromNode":"b","toNode":"a","routeSlot":"ba"}],"alphaPs":"3"}},"releasePs":"0"});
    value["controls"] = json!([{"kind":"distance","id":"length","distanceId":"distance","minUm":0,"maxUm":1000,"stepUm":1000}]);
    value
}

fn gpu_pipeline(catalog: &PhysicsCatalog) -> Value {
    let mut value = ring(catalog);
    value["nodes"].as_array_mut().unwrap().truncate(1);
    for field in ["distances", "geometries", "resources"] {
        value[field] = json!([]);
    }
    value["segments"] = json!([{"kind":"delay","id":"unused","from":"a","to":"a","delay":{"kind":"device","profileId":"fast"}}]);
    value["routes"] = json!([{"id":"unused","segments":["unused"]}]);
    value["pathSets"] = json!([{"id":"z_first","bindings":[]}]);
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"decode","compute":{"kind":"gpuDecode","participants":["a"],"precision":"fp16","weightBytesPerParticipant":64,"operationsPerParticipant":"0"}}],"microbatches":2,"firstReleasePs":"0"});
    value["controls"] = json!([{"kind":"profile","id":"gpu","target":{"kind":"gpu","nodeId":"a"},"allowedProfileIds":["gpu.large","gpu.small"]}]);
    value
}

fn frames(design: &CompiledDesign) -> &compile_frames::CompiledFrameSets {
    let WorkPlan::Frames(value) = design.work_plan() else {
        panic!("Expected frames")
    };
    value
}
fn bulk(design: &CompiledDesign) -> &compile_bulk::CompiledBulkSets {
    let WorkPlan::Bulk(value) = design.work_plan() else {
        panic!("Expected bulk")
    };
    value
}
fn first_service(design: &CompiledDesign) -> &compile_resources::CompiledTransfer {
    let CompiledAction::Transfer { service, .. } = &frames(design).plans[0].templates[0].actions[0]
    else {
        panic!("Expected transfer")
    };
    service
}
// Independent dependency evaluation for a static plan, not a runtime scheduler.
fn static_end(plan: &compile_bulk::BulkPlan) -> RatioPs {
    let mut ends = Vec::new();
    for task in &plan.tasks {
        let mut start = RatioPs::integer(plan.release_ps);
        for dependency in
            &plan.dependencies[task.dependencies.start as usize..task.dependencies.end as usize]
        {
            start = start.checked_max(ends[*dependency as usize]).unwrap();
        }
        ends.push(
            start
                .checked_add(plan.operations[task.operation_index as usize].duration())
                .unwrap(),
        );
    }
    plan.message_last_tasks
        .iter()
        .map(|index| ends[*index as usize])
        .reduce(|a, b| a.checked_max(b).unwrap())
        .unwrap()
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
        let map:PathPartMap=serde_json::from_value(json!({"schema":1,"version":"map.1","partCatalog":{"version":"parts.1","sha256":digest(b"cogore/path/parts/v1\0",&parts).unwrap()},"physics":source["physics"],"parts":[{"partType":"part.endpoint","availability":"shared","deviceKind":"endpoint","configuration":{"kind":"property","key":"mode","cases":[case("fast","eth.fast"),case("slow","eth.slow")]},"altitude":{"kind":"property","key":"altitudeMm"}}]})).unwrap();
        let board:BoardSnapshot=serde_json::from_value(json!({"schema":1,"catalogVersion":"parts.1","parts":[{"id":"part_a","type":"part.endpoint","props":{"lat":0,"lon":0}},{"id":"part_b","type":"part.endpoint","props":{"lat":0,"lon":1}}],"connections":[{"id":"edge","from":{"node":"part_a","port":"out"},"to":{"node":"part_b","port":"in"},"protocol":"tcp","dir":"one","tls":false,"medium":"vacuum","lengthM":1}]})).unwrap();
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
            source: spec(source),
            policy,
        }
    }
    fn trusted(&self) -> bind_board::TrustedPathLevel {
        let extension = PartCatalog {
            version: "empty.1".into(),
            parts: BTreeMap::new(),
        };
        let map = validate_path_part_map(
            &self.map,
            &self.parts,
            &extension,
            &PhysicsVersion::new("parts.1").unwrap(),
            &self.physics,
        )
        .unwrap();
        bind_board::TrustedPathLevel::new(&self.source, &self.policy, map).unwrap()
    }
}

#[test]
fn selected_profile_drives_exact_frame_service_and_keeps_source() {
    let physics = physics();
    let source = spec(ethernet(&physics));
    let before = serde_json::to_vec(&source).unwrap();
    for (choice, tail, occupancy, fixed) in [
        ("eth.fast", 1440, 1680, 17000),
        ("eth.slow", 5760, 6720, 19000),
    ] {
        let selection =
            selection(json!([{"kind":"profile","controlId":"rate","profileId":choice}]));
        let design = compile_abstract_design(&source, &selection, &physics).unwrap();
        let transfer = first_service(&design);
        assert_eq!(transfer.tail_ps, RatioPs::integer(Ps::new(tail)));
        assert_eq!(transfer.occupancy_ps, RatioPs::integer(Ps::new(occupancy)));
        assert_eq!(transfer.fixed_ps.get(), fixed);
        assert_eq!(
            design.geometry().wires[&id("wire")].propagation_ps.get(),
            3336
        );
        assert_eq!(
            design.resources().resources[&id("egress")]
                .profile_id
                .as_str(),
            choice
        );
        assert_eq!(serde_json::to_vec(design.source()).unwrap(), before);
        assert_eq!(design.selection(), &selection);
        assert!(design.board().is_none());
        assert!(design.board_binding().is_none());
        assert_eq!(
            frames(&design).plans[0].logical_bytes.logical_payload_bytes,
            0
        );
        assert_eq!(
            frames(&design).plans[0]
                .logical_bytes
                .logical_complete_frame_bytes,
            64
        );
    }
    assert_eq!(serde_json::to_vec(&source).unwrap(), before);
}

#[test]
fn payload_segments_once_and_burst_order_stays_authored() {
    let physics = physics();
    let mut value = ethernet(&physics);
    value["workload"] = json!({"kind":"burst","sources":[
        {"id":"z","routeSlot":"send","count":2,"message":{"kind":"payload","bytes":1501},"firstReleasePs":"9","intervalPs":"2"},
        {"id":"a","routeSlot":"send","count":1,"message":{"kind":"payload","bytes":1},"firstReleasePs":"0","intervalPs":"0"}]});
    let design =
        compile_abstract_design(&spec(value), &PathSelection::default(), &physics).unwrap();
    let plan = &frames(&design).plans[0];
    assert_eq!(plan.frames.len(), 5);
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 3003);
    assert_eq!(plan.logical_bytes.logical_complete_frame_bytes, 0);
    assert_eq!(
        plan.messages
            .iter()
            .map(|message| message.release_ps.get())
            .collect::<Vec<_>>(),
        [9, 11, 0]
    );
    assert_eq!(
        plan.messages
            .iter()
            .map(|message| message.source_id.as_ref().unwrap().as_str())
            .collect::<Vec<_>>(),
        ["z", "z", "a"]
    );
    assert_eq!(
        plan.templates
            .iter()
            .map(|template| template.key.bytes)
            .collect::<Vec<_>>(),
        [1518, 64]
    );
}

#[test]
fn reserved_zero_rtt_response_keeps_conditional_identity() {
    let physics = physics();
    let mut value = ethernet(&physics);
    let mut resource = value["resources"][0].clone();
    resource["id"] = json!("return");
    resource["ownerNode"] = json!("b");
    value["resources"].as_array_mut().unwrap().push(resource);
    let mut wire = value["segments"][0].clone();
    wire["id"] = json!("back");
    wire["from"] = json!("b");
    wire["to"] = json!("a");
    wire["resourceId"] = json!("return");
    value["segments"].as_array_mut().unwrap().push(wire);
    value["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"response","segments":["back"]}));
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"response","routeId":"response"}));
    value["workload"] = json!({"kind":"rtt","requestSlot":"send","responseSlot":"response","request":{"kind":"payload","bytes":1},"response":{"kind":"payload","bytes":0},"replyDelayPs":"7","releasePs":"3"});
    let design =
        compile_abstract_design(&spec(value), &PathSelection::default(), &physics).unwrap();
    let plan = &frames(&design).plans[0];
    assert_eq!(plan.frames.len(), 2);
    assert_eq!(plan.frames[1].leg, FrameLeg::Response);
    assert_eq!(plan.frames[1].release, FrameRelease::AfterSuccessfulRequest);
    assert_eq!(plan.frames[1].key.frame_index, 1);
    assert_eq!(plan.frames[1].payload_chunk_bytes, Some(0));
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 1);
}

#[test]
fn delay_only_metal_plan_keeps_the_literal_fixed_sum() {
    let physics = physics();
    let mut value = ethernet(&physics);
    value["nodes"].as_array_mut().unwrap().truncate(1);
    for field in ["resources", "distances", "geometries", "controls"] {
        value[field] = json!([]);
    }
    value["segments"]=json!((0..50).map(|index|json!({"kind":"delay","id":format!("d{index}"),"from":"a","to":"a","delay":{"kind":"device","profileId":if index<40{"fast"}else{"slow"}}})).collect::<Vec<_>>());
    value["routes"][0]["segments"] =
        json!((0..50).map(|index| format!("d{index}")).collect::<Vec<_>>());
    value["workload"]["message"] = json!({"kind":"raw","bytes":1});
    let design =
        compile_abstract_design(&spec(value), &PathSelection::default(), &physics).unwrap();
    assert!(design.resources().resources.is_empty());
    assert_eq!(frames(&design).plans[0].counts.action_visits, 50);
    let sum: u64 = frames(&design).plans[0].templates[0]
        .actions
        .iter()
        .map(|action| match action {
            CompiledAction::Delay { delay, .. } => delay.fixed_ps.get(),
            _ => panic!("No transfer expected"),
        })
        .sum();
    assert_eq!(sum, 1_004_000_000);
}

#[test]
fn joined_collective_plans_keep_independent_alpha_beta_boundaries() {
    let physics = physics();
    for (kind, expected) in [("allReduce", 14), ("allGather", 7), ("reduceScatter", 7)] {
        let mut value = ring(&physics);
        value["workload"]["kind"] = json!(kind);
        let source = spec(value);
        let design = compile_abstract_design(&source, &PathSelection::default(), &physics).unwrap();
        let plan = &bulk(&design).plans[0];
        assert_eq!(static_end(plan), RatioPs::integer(Ps::new(expected)));
        assert_eq!(plan.routes.len(), 2);
        assert_eq!(plan.messages, 1);
        for operation in &plan.operations {
            if let compile_bulk::BulkOperation::Transfer {
                bytes,
                alpha_ps,
                duration,
                ..
            } = operation
            {
                assert_eq!(*bytes, 4);
                assert_eq!(*alpha_ps, Some(Ps::new(3)));
                assert_eq!(*duration, RatioPs::integer(Ps::new(7)));
            }
        }
    }
}

#[test]
fn pipeline_plan_uses_checked_gpu_compute_and_serial_batches() {
    let physics = physics();
    let source = spec(gpu_pipeline(&physics));
    let design = compile_abstract_design(&source, &PathSelection::default(), &physics).unwrap();
    assert_eq!(
        static_end(&bulk(&design).plans[0]),
        RatioPs::integer(Ps::new(128))
    );
    let mut fixed = gpu_pipeline(&physics);
    fixed["controls"] = json!([]);
    fixed["nodes"] = json!([{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}},{"id":"c","device":{"kind":"endpoint"}}]);
    fixed["geometries"] = json!([{"kind":"length","id":"zero","lengthUm":0}]);
    fixed["resources"] = json!([
        {"kind":"rawEgress","id":"ab","ownerNode":"a","port":"out","profileId":"raw","queue":{"capacityBytes":0,"maxFrames":0}},
        {"kind":"rawEgress","id":"bc","ownerNode":"b","port":"out","profileId":"raw","queue":{"capacityBytes":0,"maxFrames":0}}]);
    fixed["segments"] = json!([
        {"kind":"wire","id":"ab","from":"a","to":"b","resourceId":"ab","geometryId":"zero","medium":"vacuum"},
        {"kind":"wire","id":"bc","from":"b","to":"c","resourceId":"bc","geometryId":"zero","medium":"vacuum"}]);
    fixed["routes"] = json!([{"id":"ab","segments":["ab"]},{"id":"bc","segments":["bc"]}]);
    fixed["pathSets"] = json!([{"id":"z_first","bindings":[{"slot":"ab","routeId":"ab"},{"slot":"bc","routeId":"bc"}]}]);
    fixed["workload"]["stages"] = json!([
        {"id":"first","compute":{"kind":"fixed","durationPs":"2"},"output":{"routeSlot":"ab","bytes":1}},
        {"id":"second","compute":{"kind":"fixed","durationPs":"3"},"output":{"routeSlot":"bc","bytes":1}},
        {"id":"third","compute":{"kind":"fixed","durationPs":"5"}}]);
    let design =
        compile_abstract_design(&spec(fixed), &PathSelection::default(), &physics).unwrap();
    assert_eq!(
        static_end(&bulk(&design).plans[0]),
        RatioPs::integer(Ps::new(17))
    );
}

#[test]
fn a_selected_profile_can_fail_workload_capacity_after_source_passes() {
    let physics = physics();
    let source = spec(gpu_pipeline(&physics));
    let edit = selection(json!([{"kind":"profile","controlId":"gpu","profileId":"gpu.small"}]));
    let before = (
        serde_json::to_vec(&source).unwrap(),
        serde_json::to_vec(&edit).unwrap(),
    );
    let error = compile_abstract_design(&source, &edit, &physics).unwrap_err();
    assert!(error.message.contains("HBM capacity"));
    assert_eq!(
        before,
        (
            serde_json::to_vec(&source).unwrap(),
            serde_json::to_vec(&edit).unwrap()
        )
    );
    assert!(compile_abstract_design(&source, &PathSelection::default(), &physics).is_ok());
}

#[test]
fn a_selected_distance_can_fail_alpha_only_after_physical_compilation() {
    let physics = physics();
    let source = spec(ring(&physics));
    let edit = selection(json!([{"kind":"distance","controlId":"length","valueUm":1000}]));
    let error = compile_abstract_design(&source, &edit, &physics).unwrap_err();
    assert_eq!(error.path, "workload.alphaPs");
    assert_eq!(
        static_end(
            &bulk(&compile_abstract_design(&source, &PathSelection::default(), &physics).unwrap())
                .plans[0]
        ),
        RatioPs::integer(Ps::new(14))
    );
}

#[test]
fn invalid_authored_graph_workload_or_policy_cannot_be_repaired_by_selection() {
    let physics = physics();
    let mut invalid_graph = ethernet(&physics);
    invalid_graph["resources"][0]["ownerNode"] = json!("b");
    let edit = selection(json!([{"kind":"profile","controlId":"rate","profileId":"eth.slow"}]));
    assert!(
        compile_abstract_design(&spec(invalid_graph), &edit, &physics)
            .unwrap_err()
            .path
            .starts_with("segments")
    );
    let mut source = gpu_pipeline(&physics);
    source["nodes"][0]["device"]["profileId"] = json!("gpu.small");
    let edit = selection(json!([{"kind":"profile","controlId":"gpu","profileId":"gpu.large"}]));
    assert!(
        compile_abstract_design(&spec(source), &edit, &physics)
            .unwrap_err()
            .message
            .contains("HBM capacity")
    );
    let mut source = ethernet(&physics);
    source["controls"][0]["allowedProfileIds"] = json!(["eth.slow"]);
    let edit = selection(json!([{"kind":"profile","controlId":"rate","profileId":"eth.slow"}]));
    assert!(compile_abstract_design(&spec(source), &edit, &physics).is_err());
}

#[test]
fn abstract_factory_rejects_all_board_binding_fields_including_unused() {
    let physics = physics();
    let mut value = ethernet(&physics);
    value["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"unused","device":{"kind":"endpoint"},"boardPartId":"hidden"}));
    assert_eq!(
        compile_abstract_design(&spec(value), &PathSelection::default(), &physics)
            .unwrap_err()
            .path,
        "nodes[2].boardPartId"
    );
    let mut value = ethernet(&physics);
    let mut resource = value["resources"][0].clone();
    resource["id"] = json!("unused");
    resource["port"] = json!("other");
    value["resources"].as_array_mut().unwrap().push(resource);
    let mut wire = value["segments"][0].clone();
    wire["id"] = json!("unused");
    wire["resourceId"] = json!("unused");
    wire["boardConnectionId"] = json!("hidden");
    value["segments"].as_array_mut().unwrap().push(wire);
    assert_eq!(
        compile_abstract_design(&spec(value), &PathSelection::default(), &physics)
            .unwrap_err()
            .path,
        "segments[1].boardConnectionId"
    );
}

#[test]
fn unused_obstructed_geometry_rejects_the_whole_design() {
    let physics = physics();
    let mut value = ethernet(&physics);
    value["nodes"][0]["position"] = json!({"latMicrodegrees":0,"lonMicrodegrees":0,"altitudeMm":0});
    value["nodes"][1]["position"] =
        json!({"latMicrodegrees":0,"lonMicrodegrees":1000000,"altitudeMm":0});
    value["geometries"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"chord","id":"unused","fromNode":"a","toNode":"b"}));
    assert!(compile_abstract_design(&spec(value), &PathSelection::default(), &physics).is_err());
}

#[test]
fn path_set_order_stays_authored_for_frames_and_bulk() {
    let physics = physics();
    for value in [ethernet(&physics), ring(&physics)] {
        let mut value = value;
        let mut second = value["pathSets"][0].clone();
        second["id"] = json!("a_second");
        value["pathSets"].as_array_mut().unwrap().push(second);
        value["comparison"] =
            json!({"leftPathSetId":"z_first","rightPathSetId":"a_second","metric":"completion"});
        let source = spec(value);
        let design = compile_abstract_design(&source, &PathSelection::default(), &physics).unwrap();
        let ids = match design.work_plan() {
            WorkPlan::Frames(sets) => sets
                .plans
                .iter()
                .map(|plan| (plan.path_set_index, plan.path_set_id.as_str()))
                .collect::<Vec<_>>(),
            WorkPlan::Bulk(sets) => sets
                .plans
                .iter()
                .map(|plan| (plan.path_set_index, plan.path_set_id.as_str()))
                .collect::<Vec<_>>(),
        };
        assert_eq!(ids, [(0, "z_first"), (1, "a_second")]);
        assert_eq!(design.source(), &source);
    }
}

#[test]
fn an_invalid_second_set_cannot_return_the_first_plan() {
    let physics = physics();
    let mut value = ethernet(&physics);
    let mut second = value["pathSets"][0].clone();
    second["id"] = json!("second");
    second["bindings"][0]["slot"] = json!("wrong");
    value["pathSets"].as_array_mut().unwrap().push(second);
    value["comparison"] =
        json!({"leftPathSetId":"z_first","rightPathSetId":"second","metric":"oneWay"});
    assert!(compile_abstract_design(&spec(value), &PathSelection::default(), &physics).is_err());
    let mut value = ring(&physics);
    value["geometries"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"length","id":"long","lengthUm":1000}));
    for index in 0..2 {
        let name = if index == 0 { "ab_long" } else { "ba_long" };
        let mut resource = value["resources"][index].clone();
        resource["id"] = json!(name);
        resource["port"] = json!("long");
        value["resources"].as_array_mut().unwrap().push(resource);
        let mut segment = value["segments"][index].clone();
        segment["id"] = json!(name);
        segment["resourceId"] = json!(name);
        segment["geometryId"] = json!("long");
        value["segments"].as_array_mut().unwrap().push(segment);
        value["routes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":name,"segments":[name]}));
    }
    value["pathSets"].as_array_mut().unwrap().push(json!({"id":"second","bindings":[{"slot":"ab","routeId":"ab_long"},{"slot":"ba","routeId":"ba_long"}]}));
    value["comparison"] =
        json!({"leftPathSetId":"z_first","rightPathSetId":"second","metric":"completion"});
    assert_eq!(
        compile_abstract_design(&spec(value), &PathSelection::default(), &physics)
            .unwrap_err()
            .path,
        "workload.alphaPs"
    );
}

#[test]
fn fixed_board_uses_one_selected_spec_for_mirrors_geometry_and_service() {
    let fixture = FixedFixture::new();
    let level = fixture.trusted();
    let mut board = fixture.policy.baseline.clone();
    board.parts[0]
        .props
        .insert("mode".into(), PropertyValue::Text("slow".into()));
    board.parts[0].x = 123.0;
    board.connections[0].length_m = Some(2.0);
    let edit = selection(
        json!([{"kind":"distance","controlId":"length","valueUm":2000000},{"kind":"profile","controlId":"rate","profileId":"eth.slow"}]),
    );
    let before = (
        serde_json::to_vec(&fixture.source).unwrap(),
        serde_json::to_vec(&board).unwrap(),
        serde_json::to_vec(&edit).unwrap(),
    );
    let design = compile_fixed_board_design(&level, &board, &edit).unwrap();
    assert_eq!(
        first_service(&design).occupancy_ps,
        RatioPs::integer(Ps::new(6720))
    );
    assert_eq!(
        design.geometry().geometries[&id("line")].legs[0].get(),
        2000000
    );
    assert_eq!(
        design.geometry().wires[&id("wire")].propagation_ps.get(),
        6672
    );
    assert_eq!(design.source(), &fixture.source);
    assert_eq!(design.board(), Some(&board));
    assert_eq!(design.selection(), &edit);
    assert_eq!(design.board_binding().unwrap().0.as_str(), "map.1");
    assert_eq!(
        design.resolved().nodes[1]
            .position
            .as_ref()
            .unwrap()
            .lon_microdegrees,
        1000000
    );
    assert_eq!(
        before,
        (
            serde_json::to_vec(&fixture.source).unwrap(),
            serde_json::to_vec(&board).unwrap(),
            serde_json::to_vec(&edit).unwrap()
        )
    );
}

#[test]
fn fixed_board_has_no_abstract_fallback_or_silent_mirror_repair() {
    let fixture = FixedFixture::new();
    let level = fixture.trusted();
    let edit = selection(json!([{"kind":"profile","controlId":"rate","profileId":"eth.slow"}]));
    assert!(compile_fixed_board_design(&level, &fixture.policy.baseline, &edit).is_err());
    let mut board = fixture.policy.baseline.clone();
    board.connections.clear();
    assert!(compile_fixed_board_design(&level, &board, &PathSelection::default()).is_err());
    assert!(
        compile_abstract_design(&fixture.source, &PathSelection::default(), &fixture.physics)
            .is_err()
    );
    board = fixture.policy.baseline.clone();
    board.connections[0].length_m = Some(1.000001);
    assert!(compile_fixed_board_design(&level, &board, &PathSelection::default()).is_err());
    assert!(
        compile_fixed_board_design(&level, &fixture.policy.baseline, &PathSelection::default())
            .is_ok()
    );
}

#[test]
fn fixed_pipeline_uses_bulk_and_keeps_unused_board_bindings() {
    let mut fixture = FixedFixture::new();
    let mut value = serde_json::to_value(&fixture.source).unwrap();
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"stage","compute":{"kind":"fixed","durationPs":"10"}}],"microbatches":2,"firstReleasePs":"0"});
    value["pathSets"][0]["bindings"] = json!([]);
    fixture.source = spec(value);
    let level = fixture.trusted();
    let design =
        compile_fixed_board_design(&level, &fixture.policy.baseline, &PathSelection::default())
            .unwrap();
    assert_eq!(
        static_end(&bulk(&design).plans[0]),
        RatioPs::integer(Ps::new(20))
    );
    assert_eq!(design.resources().resources.len(), 1);
    assert_eq!(design.board().unwrap().connections.len(), 1);
    let mut board = fixture.policy.baseline.clone();
    board.connections.clear();
    assert!(compile_fixed_board_design(&level, &board, &PathSelection::default()).is_err());
}

#[test]
fn stale_physics_and_programmatic_invalid_shapes_reject() {
    let mut catalog = physics();
    let source = spec(ethernet(&catalog));
    if let HardwareProfile::EthernetPort { fixed_ps, .. } = &mut catalog.profiles[0] {
        *fixed_ps = Ps::new(18000);
    }
    assert!(
        compile_abstract_design(&source, &PathSelection::default(), &catalog)
            .unwrap_err()
            .path
            .contains("physics")
    );
    let physics = physics();
    let mut source = spec(ethernet(&physics));
    source.horizon_ps = Ps::new(0);
    assert!(compile_abstract_design(&source, &PathSelection::default(), &physics).is_err());
}

#[test]
fn selection_and_all_inputs_remain_exact_after_a_late_error() {
    let fixture = FixedFixture::new();
    let level = fixture.trusted();
    let mut board = fixture.policy.baseline.clone();
    board.parts[0]
        .props
        .insert("mode".into(), PropertyValue::Text("slow".into()));
    board.connections[0].length_m = Some(2.000001);
    let edit = selection(
        json!([{"kind":"profile","controlId":"rate","profileId":"eth.slow"},{"kind":"distance","controlId":"length","valueUm":2000000}]),
    );
    let before = (
        serde_json::to_vec(&fixture.source).unwrap(),
        serde_json::to_vec(&fixture.policy).unwrap(),
        serde_json::to_vec(&fixture.map).unwrap(),
        serde_json::to_vec(&board).unwrap(),
        serde_json::to_vec(&edit).unwrap(),
    );
    assert!(compile_fixed_board_design(&level, &board, &edit).is_err());
    assert_eq!(
        before,
        (
            serde_json::to_vec(&fixture.source).unwrap(),
            serde_json::to_vec(&fixture.policy).unwrap(),
            serde_json::to_vec(&fixture.map).unwrap(),
            serde_json::to_vec(&board).unwrap(),
            serde_json::to_vec(&edit).unwrap()
        )
    );
    assert!(
        compile_fixed_board_design(&level, &fixture.policy.baseline, &PathSelection::default())
            .is_ok()
    );
}

#[test]
fn only_the_selected_physical_design_must_fit_alpha() {
    let physics = physics();
    let mut value = ring(&physics);
    value["distances"][0]["distanceUm"] = json!(1000);
    let source = spec(value);
    assert_eq!(
        compile_abstract_design(&source, &PathSelection::default(), &physics)
            .unwrap_err()
            .path,
        "workload.alphaPs"
    );
    let selected = selection(json!([{"kind":"distance","controlId":"length","valueUm":0}]));
    let design = compile_abstract_design(&source, &selected, &physics).unwrap();
    assert_eq!(
        static_end(&bulk(&design).plans[0]),
        RatioPs::integer(Ps::new(14))
    );
    assert_eq!(design.source(), &source);
}

#[test]
fn selected_gpu_and_peer_resources_must_still_match() {
    let mut catalog = physics();
    let mut profile = catalog
        .profiles
        .iter()
        .find(|profile| matches!(profile, HardwareProfile::Gpu { .. }))
        .unwrap()
        .clone();
    if let HardwareProfile::Gpu {
        id,
        peer_bytes_per_second,
        peer_total_bytes_per_second,
        ..
    } = &mut profile
    {
        *id = "gpu.faster".into();
        *peer_bytes_per_second = 2000000000000;
        *peer_total_bytes_per_second = 4000000000000;
    }
    catalog.profiles.push(profile);
    let mut value = ring(&catalog);
    value["controls"].as_array_mut().unwrap().push(json!({"kind":"profile","id":"gpu","target":{"kind":"gpu","nodeId":"a"},"allowedProfileIds":["gpu.large","gpu.faster"]}));
    let source = spec(value);
    assert!(compile_abstract_design(&source, &PathSelection::default(), &catalog).is_ok());
    let selected =
        selection(json!([{"kind":"profile","controlId":"gpu","profileId":"gpu.faster"}]));
    assert!(
        compile_abstract_design(&source, &selected, &catalog)
            .unwrap_err()
            .message
            .contains("GPU")
    );
}
