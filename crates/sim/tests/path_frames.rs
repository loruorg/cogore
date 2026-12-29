#![cfg(feature = "labs")]
//! Static frame plans only. Runtime activation, queues and event order need later proof.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, Ps, path::*};
use cogore_sim::{geo, physical_timing};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[path = "../src/labs/path/compile_frames.rs"]
mod compile_frames;
#[path = "../src/labs/path/compile_geometry.rs"]
mod compile_geometry;
#[path = "../src/labs/path/compile_resources.rs"]
mod compile_resources;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;

use compile_frames::{CompiledAction, CompiledFrameSets, FrameLeg, FrameRelease, PhysicalFraming};
use compile_resources::FixedTerm;

fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth.source","rateBps":400_000_000_000_u64,"fixedPs":"17000","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.store","rateBps":400_000_000_000_u64,"fixedPs":"19000","forward":{"kind":"storeAndForward"}},
        {"kind":"ethernetPort","id":"eth.cut14","rateBps":400_000_000_000_u64,"fixedPs":"23000","forward":{"kind":"cutThrough","headerReadBytes":14}},
        {"kind":"ethernetPort","id":"eth.cut64","rateBps":200_000_000_000_u64,"fixedPs":"29000","forward":{"kind":"cutThrough","headerReadBytes":64}},
        {"kind":"rawPort","id":"raw.test","rateBps":400_000_000_000_u64,"fixedPs":"17000"},
        {"kind":"pcie","id":"pcie.test","generation":"gen5","laneRateBps":32_000_000_000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"31000"},
        {"kind":"deviceDelay","id":"device.fast","fixedPs":"100000"},
        {"kind":"deviceDelay","id":"device.slow","fixedPs":"100000000"},
        {"kind":"stack","id":"stack.test","mode":"kernel","sendPs":"7","receivePs":"11"}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn route(value: &mut Value, name: &str, prefix: &str, actions: usize, kind: &str, mtu: u64) {
    let mut ids = Vec::new();
    for at in 0..actions {
        let resource = format!("{prefix}-r{at}");
        let segment = format!("{prefix}-s{at}");
        let (from, to) = if at % 2 == 0 { ("a", "b") } else { ("b", "a") };
        let mut row = json!({"kind":kind,"id":resource,"ownerNode":from,"port":format!("{prefix}-p{at}"),
            "profileId":if kind == "rawEgress" { "raw.test" } else if kind == "pcieEgress" { "pcie.test" }
                else if at == 0 { "eth.source" } else { "eth.store" },"queue":{"capacityBytes":4096,"maxFrames":1}});
        if kind == "ethernetEgress" {
            row["mtuPayloadBytes"] = json!(mtu);
        }
        if kind == "pcieEgress" {
            row["lanes"] = json!(16);
        }
        value["resources"].as_array_mut().unwrap().push(row);
        let mut row = json!({"kind":if kind == "pcieEgress" { "bus" } else { "wire" },"id":segment,"from":from,"to":to,"resourceId":resource});
        if kind != "pcieEgress" {
            row["geometryId"] = json!("g");
            row["medium"] = json!("vacuum");
        }
        value["segments"].as_array_mut().unwrap().push(row);
        ids.push(segment);
    }
    value["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":name,"segments":ids}));
}

fn fixture(catalog: &PhysicsCatalog, actions: usize, kind: &str, mtu: u64) -> Value {
    let mut value = json!({
        "kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000","nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[{"kind":"length","id":"g","lengthUm":100_000_000}],
        "resources":[],"segments":[],"routes":[],
        "pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":{"kind":if kind == "ethernetEgress" { "payload" } else { "raw" },"bytes":1501},"releasePs":"0"},"controls":[]
    });
    route(&mut value, "route", "x", actions, kind, mtu);
    value
}

fn parse(value: Value) -> PathSpec {
    serde_json::from_value(value).unwrap()
}

fn physical(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
) -> (
    compile_resources::CompiledResources,
    compile_geometry::CompiledGeometrySet,
) {
    (
        compile_resources::compile_resources(spec, catalog).unwrap(),
        compile_geometry::compile_geometry(spec, catalog, &BTreeMap::new()).unwrap(),
    )
}

fn compile(value: Value, catalog: &PhysicsCatalog) -> CompiledFrameSets {
    let spec = parse(value);
    graph::validate_graph(&spec, catalog).unwrap();
    workload::validate_workload(&spec, catalog).unwrap();
    let (resources, geometry) = physical(&spec, catalog);
    compile_frames::compile_frames(&spec, &resources, &geometry).unwrap()
}

fn reject(value: Value, catalog: &PhysicsCatalog, expected: &str) {
    let spec = parse(value);
    let (resources, geometry) = physical(&spec, catalog);
    let error = compile_frames::compile_frames(&spec, &resources, &geometry)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(expected),
        "Expected {expected:?}, got {error}"
    );
}

fn ratio(value: physical_timing::RatioPs, numerator: u128, denominator: u128) {
    assert_eq!(
        (value.numerator(), value.denominator()),
        (numerator, denominator)
    );
}

fn burst(value: &mut Value, count: u64, bytes: u64) {
    let kind = value["workload"]["message"]["kind"].clone();
    value["workload"] = json!({"kind":"burst","sources":[{"id":"source","routeSlot":"forward","count":count,
        "message":{"kind":kind,"bytes":bytes},"firstReleasePs":"0","intervalPs":"0"}]});
}

fn two_sets(value: &mut Value) {
    let mut right = value["pathSets"][0].clone();
    right["id"] = json!("right");
    value["pathSets"][0]["id"] = json!("left");
    value["pathSets"].as_array_mut().unwrap().push(right);
    value["comparison"] =
        json!({"metric":"completion","leftPathSetId":"left","rightPathSetId":"right"});
}

fn delay_route(value: &mut Value, count: usize) {
    value["resources"] = json!([]);
    value["segments"] = json!(
        (0..count)
            .map(
                |at| json!({"kind":"delay","id":format!("d-{at}"),"from":"a","to":"a",
        "delay":{"kind":"device","profileId":if at < 40 { "device.fast" } else { "device.slow" }}})
            )
            .collect::<Vec<_>>()
    );
    value["routes"][0]["segments"] =
        json!((0..count).map(|at| format!("d-{at}")).collect::<Vec<_>>());
    value["workload"]["message"] = json!({"kind":"raw","bytes":1});
}

#[test]
fn payload_segments_once_and_each_hop_preserves_the_source_mac_frame() {
    let catalog = catalog();
    let result = compile(fixture(&catalog, 2, "ethernetEgress", 1500), &catalog);
    let plan = &result.plans[0];
    assert_eq!(
        (
            plan.counts.messages,
            plan.counts.frames,
            plan.counts.action_visits
        ),
        (1, 2, 4)
    );
    assert_eq!(
        (plan.counts.templates, plan.counts.template_actions),
        (2, 4)
    );
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 1501);
    assert_eq!(plan.logical_bytes.logical_complete_frame_bytes, 0);
    assert_eq!(
        plan.frames
            .iter()
            .map(|row| row.payload_chunk_bytes)
            .collect::<Vec<_>>(),
        [Some(1500), Some(1)]
    );
    for (at, bytes, tail, occupancy) in [(0, 1518, 30520, 30760), (1, 64, 1440, 1680)] {
        let template = &plan.templates[usize::from(plan.frames[at].template_index)];
        assert_eq!(
            (template.key.framing, template.key.bytes),
            (PhysicalFraming::EthernetMac, bytes)
        );
        for (index, action) in template.actions.iter().enumerate() {
            let CompiledAction::Transfer {
                previous_transfer_action_index,
                service,
                geometry,
                ..
            } = action
            else {
                panic!()
            };
            assert_eq!(service.reservation_bytes, bytes);
            ratio(service.tail_ps, tail, 1);
            ratio(service.occupancy_ps, occupancy, 1);
            assert_eq!(
                service.fixed_ps.get(),
                if index == 0 { 17000 } else { 19000 }
            );
            assert_eq!(service.fixed_term, FixedTerm::Device);
            assert_eq!(geometry.propagation_ps.get(), 333565);
            assert_eq!(geometry.switching_ps.get(), 0);
            assert_eq!(
                *previous_transfer_action_index,
                if index == 0 { None } else { Some(0) }
            );
            let key = plan.action_key(&plan.frames[at], index as u16).unwrap();
            assert_eq!(
                (
                    key.frame.path_set_index,
                    key.frame.message_index,
                    key.frame.frame_index,
                    key.route_action_index
                ),
                (0, 0, at as u16, index as u16)
            );
        }
    }
    assert!(plan.action_key(&plan.frames[0], 2).is_err());
}

#[test]
fn complete_mac_input_never_becomes_payload_or_inflates_logical_payload() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "ethernetEgress", 1500);
    value["workload"]["message"] = json!({"kind":"ethernetFrame","bytes":1500});
    let result = compile(value, &catalog);
    let plan = &result.plans[0];
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 0);
    assert_eq!(plan.logical_bytes.logical_complete_frame_bytes, 1500);
    assert_eq!(plan.frames.len(), 1);
    assert_eq!(plan.frames[0].payload_chunk_bytes, None);
    for action in &plan.templates[0].actions {
        let CompiledAction::Transfer { service, .. } = action else {
            panic!()
        };
        assert_eq!(service.reservation_bytes, 1500);
        ratio(service.occupancy_ps, 30400, 1);
    }
}

#[test]
fn source_mtu_controls_segmentation_and_a_later_smaller_mtu_rejects() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "ethernetEgress", 1500);
    value["resources"][1]["mtuPayloadBytes"] = json!(9000);
    let result = compile(value, &catalog);
    assert_eq!(result.plans[0].frames.len(), 2);
    let mut value = fixture(&catalog, 2, "ethernetEgress", 9000);
    value["resources"][1]["mtuPayloadBytes"] = json!(1500);
    value["workload"]["message"]["bytes"] = json!(1);
    reject(value, &catalog, "later MTU");
    let mut value = fixture(&catalog, 2, "ethernetEgress", 1500);
    value["resources"][1]["mtuPayloadBytes"] = json!(46);
    value["workload"]["message"] = json!({"kind":"ethernetFrame","bytes":1500});
    reject(value, &catalog, "complete frame exceeds");
}

#[test]
fn padded_request_and_zero_response_share_service_but_keep_identity_and_activation() {
    let catalog = catalog();
    // This closed route starts and ends at a, so the same route is a valid reverse leg.
    let mut value = fixture(&catalog, 2, "ethernetEgress", 46);
    value["pathSets"][0]["bindings"] =
        json!([{"slot":"request","routeId":"route"},{"slot":"reply","routeId":"route"}]);
    value["workload"] = json!({"kind":"rtt","requestSlot":"request","responseSlot":"reply",
        "request":{"kind":"payload","bytes":47},"response":{"kind":"payload","bytes":0},"replyDelayPs":"123","releasePs":"99"});
    let result = compile(value, &catalog);
    let plan = &result.plans[0];
    assert_eq!(
        (
            plan.counts.messages,
            plan.counts.frames,
            plan.counts.action_visits
        ),
        (1, 3, 6)
    );
    assert_eq!(
        (plan.counts.templates, plan.counts.template_actions),
        (1, 2)
    );
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 47);
    assert_eq!(plan.messages[0].reply_delay_ps, Some(Ps::new(123)));
    assert_eq!(plan.messages[0].release_ps, Ps::new(99));
    assert_eq!(
        (
            plan.messages[0].request_frame_count,
            plan.messages[0].response_frame_count
        ),
        (2, 1)
    );
    for (at, chunk) in [46, 1, 0].into_iter().enumerate() {
        let frame = &plan.frames[at];
        assert_eq!(frame.key.frame_index, at as u16);
        assert_eq!(frame.key.message_index, 0);
        assert_eq!(frame.payload_chunk_bytes, Some(chunk));
        assert_eq!(frame.template_index, 0);
        assert_eq!(
            frame.leg,
            if at < 2 {
                FrameLeg::Request
            } else {
                FrameLeg::Response
            }
        );
        assert_eq!(
            frame.release,
            if at < 2 {
                FrameRelease::MessageRelease
            } else {
                FrameRelease::AfterSuccessfulRequest
            }
        );
    }
    assert_eq!(plan.templates[0].key.bytes, 64);
}

#[test]
fn rtt_keeps_asymmetric_routes_and_planned_response_frame_bytes_separate() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    route(&mut value, "reverse", "y", 1, "ethernetEgress", 1500);
    value["resources"][1]["ownerNode"] = json!("b");
    value["resources"][1]["profileId"] = json!("eth.cut64");
    value["segments"][1]["from"] = json!("b");
    value["segments"][1]["to"] = json!("a");
    value["pathSets"][0]["bindings"] =
        json!([{"slot":"request","routeId":"route"},{"slot":"reply","routeId":"reverse"}]);
    value["workload"] = json!({"kind":"rtt","requestSlot":"request","responseSlot":"reply",
        "request":{"kind":"payload","bytes":1501},"response":{"kind":"ethernetFrame","bytes":64},"replyDelayPs":"17","releasePs":"0"});
    let result = compile(value.clone(), &catalog);
    let plan = &result.plans[0];
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 1501);
    assert_eq!(plan.logical_bytes.logical_complete_frame_bytes, 64);
    assert_eq!(plan.messages.len(), 1);
    assert_eq!(plan.frames[2].key.frame_index, 2);
    assert_eq!(plan.frames[2].release, FrameRelease::AfterSuccessfulRequest);
    let response = &plan.templates[usize::from(plan.frames[2].template_index)];
    assert_eq!(response.key.route_id, id("reverse"));
    let CompiledAction::Transfer { service, .. } = &response.actions[0] else {
        panic!()
    };
    ratio(service.occupancy_ps, 3360, 1);
    value["segments"][1]["from"] = json!("a");
    value["segments"][1]["to"] = json!("b");
    value["resources"][1]["ownerNode"] = json!("a");
    reject(value, &catalog, "reverse the request endpoints");
}

#[test]
fn burst_identity_uses_authored_source_order_and_counts_logical_bytes_once() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["workload"] = json!({"kind":"burst","sources":[
        {"id":"z-first","routeSlot":"forward","count":2,"message":{"kind":"payload","bytes":46},"firstReleasePs":"100","intervalPs":"5"},
        {"id":"a-second","routeSlot":"forward","count":2,"message":{"kind":"payload","bytes":1},"firstReleasePs":"0","intervalPs":"0"}
    ]});
    let result = compile(value, &catalog);
    let plan = &result.plans[0];
    assert_eq!(
        plan.messages
            .iter()
            .map(|row| row.release_ps.get())
            .collect::<Vec<_>>(),
        [100, 105, 0, 0]
    );
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 94);
    assert_eq!(
        (
            plan.counts.frames,
            plan.counts.action_visits,
            plan.counts.templates
        ),
        (4, 4, 1)
    );
    for (at, message) in plan.messages.iter().enumerate() {
        assert_eq!(message.message_index, at as u16);
        assert_eq!(message.source_index, (at / 2) as u16);
        assert_eq!(message.local_message_index, (at % 2) as u16);
        assert_eq!(
            message.source_id.as_ref().unwrap().as_str(),
            if at < 2 { "z-first" } else { "a-second" }
        );
        assert_eq!(plan.frames[at].key.frame_index, 0);
        assert_eq!(plan.frames[at].leg, FrameLeg::OneWay);
    }
}

#[test]
fn owners_use_all_declared_tagged_ids_and_stay_fixed_across_route_selection() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    route(&mut value, "other", "a", 1, "rawEgress", 1500);
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":"idle-delay","from":"b","to":"b","delay":{"kind":"device","profileId":"device.fast"}}));
    let first = compile(value.clone(), &catalog);
    value["pathSets"][0]["bindings"][0]["routeId"] = json!("other");
    let second = compile(value, &catalog);
    let expected = [
        "resource:a-r0",
        "resource:x-r0",
        "segment:a-s0",
        "segment:idle-delay",
        "segment:x-s0",
        "workload",
    ];
    assert_eq!(
        first.plans[0]
            .owners
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(first.plans[0].owners, second.plans[0].owners);
    assert_eq!(first.plans[0].workload_owner_index, 5);
    for result in [&first, &second] {
        let plan = &result.plans[0];
        let CompiledAction::Transfer {
            owner_index,
            service,
            ..
        } = &plan.templates[0].actions[0]
        else {
            panic!()
        };
        assert_eq!(
            *owner_index,
            plan.owners[&format!("resource:{}", service.resource_id.as_str())]
        );
    }
}

#[test]
fn exact_frame_and_visit_limits_count_physical_work_even_with_one_template() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 16, "ethernetEgress", 46);
    burst(&mut value, 1024, 368);
    let result = compile(value, &catalog);
    let plan = &result.plans[0];
    assert_eq!(
        (
            plan.counts.messages,
            plan.counts.frames,
            plan.counts.action_visits
        ),
        (1024, 8192, 131072)
    );
    assert_eq!(
        (plan.counts.templates, plan.counts.template_actions),
        (1, 16)
    );
    assert_eq!(plan.frames.last().unwrap().key.message_index, 1023);
    assert_eq!(plan.frames.last().unwrap().key.frame_index, 7);
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 376832);
    let mut value = fixture(&catalog, 17, "ethernetEgress", 46);
    burst(&mut value, 1024, 368);
    reject(value, &catalog, "131072 action visits");
    let mut value = fixture(&catalog, 1, "ethernetEgress", 46);
    burst(&mut value, 1023, 368);
    let mut last = value["workload"]["sources"][0].clone();
    last["id"] = json!("last");
    last["count"] = json!(1);
    last["message"]["bytes"] = json!(414);
    value["workload"]["sources"]
        .as_array_mut()
        .unwrap()
        .push(last);
    reject(value, &catalog, "8192 frames");
}

#[test]
fn two_sets_keep_independent_limits_and_checked_aggregate_work() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 16, "ethernetEgress", 46);
    burst(&mut value, 1024, 368);
    two_sets(&mut value);
    let result = compile(value, &catalog);
    assert_eq!(
        (
            result.counts.messages,
            result.counts.frames,
            result.counts.action_visits
        ),
        (2048, 16384, 262144)
    );
    assert_eq!(
        (result.counts.templates, result.counts.template_actions),
        (2, 32)
    );
    for (at, plan) in result.plans.iter().enumerate() {
        assert_eq!(plan.path_set_index, at as u8);
        assert!(
            plan.frames
                .iter()
                .all(|frame| frame.key.path_set_index == at as u8)
        );
        assert_eq!(plan.messages[0].message_index, 0);
        assert_eq!(plan.counts.frames, 8192);
    }
}

#[test]
fn reserved_response_frames_and_actions_are_included_in_preflight_caps() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 16, "ethernetEgress", 46);
    value["pathSets"][0]["bindings"] =
        json!([{"slot":"request","routeId":"route"},{"slot":"reply","routeId":"route"}]);
    value["workload"] = json!({"kind":"rtt","requestSlot":"request","responseSlot":"reply",
        "request":{"kind":"payload","bytes":188416},"response":{"kind":"payload","bytes":188416},"replyDelayPs":"0","releasePs":"0"});
    let result = compile(value.clone(), &catalog);
    assert_eq!(
        (
            result.counts.messages,
            result.counts.frames,
            result.counts.action_visits
        ),
        (1, 8192, 131072)
    );
    assert_eq!(result.plans[0].frames[4096].key.frame_index, 4096);
    assert_eq!(
        result.plans[0].frames[4096].release,
        FrameRelease::AfterSuccessfulRequest
    );
    value["workload"]["response"]["bytes"] = json!(188417);
    reject(value.clone(), &catalog, "8192 frames");
    value["workload"]["response"]["bytes"] = json!(188416);
    // Add a delay action without changing the closed route endpoints or service graph.
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":"delay","from":"a","to":"a","delay":{"kind":"device","profileId":"device.fast"}}));
    value["routes"][0]["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!("delay"));
    reject(value, &catalog, "131072 action visits");
}

#[test]
fn all_template_storage_bounds_are_separate_from_frame_and_visit_counts() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 128, "ethernetEgress", 9000);
    // 128 different payload remainders share one full-size template.
    value["workload"] = json!({"kind":"burst","sources":(0..128).map(|at| json!({
        "id":format!("source-{at}"),"routeSlot":"forward","count":1,
        "message":{"kind":"payload","bytes":9000 + 47 + at},"firstReleasePs":"0","intervalPs":"0"
    })).collect::<Vec<_>>()});
    let result = compile(value, &catalog);
    assert_eq!(
        (result.counts.frames, result.counts.action_visits),
        (256, 32768)
    );
    assert_eq!(
        (result.counts.templates, result.counts.template_actions),
        (129, 16512)
    );
    assert!(result.counts.templates <= 256);
    assert!(result.counts.template_actions <= 32768);
}

#[test]
fn distinct_routes_reach_the_exact_template_and_stored_action_bounds() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 128, "ethernetEgress", 1500);
    let segments = value["routes"][0]["segments"].clone();
    value["routes"] = json!(
        (0..128)
            .map(|at| json!({"id":format!("route-{at}"),"segments":segments}))
            .collect::<Vec<_>>()
    );
    value["pathSets"][0]["bindings"] = json!(
        (0..128)
            .map(|at| json!({"slot":format!("slot-{at}"),"routeId":format!("route-{at}")}))
            .collect::<Vec<_>>()
    );
    value["workload"] = json!({"kind":"burst","sources":(0..128).map(|at| json!({
        "id":format!("source-{at}"),"routeSlot":format!("slot-{at}"),"count":4,
        "message":{"kind":"payload","bytes":1501},"firstReleasePs":"0","intervalPs":"0"
    })).collect::<Vec<_>>()});
    two_sets(&mut value);
    let result = compile(value, &catalog);
    assert_eq!(
        (result.counts.frames, result.counts.action_visits),
        (2048, 262144)
    );
    assert_eq!(
        (result.counts.templates, result.counts.template_actions),
        (512, 65536)
    );
    for plan in &result.plans {
        assert_eq!(
            (plan.counts.templates, plan.counts.template_actions),
            (256, 32768)
        );
        assert_eq!(plan.frames.last().unwrap().template_index, 255);
    }
    let frame_size = std::mem::size_of::<compile_frames::CompiledFrame>();
    let message_size = std::mem::size_of::<compile_frames::CompiledMessage>();
    let template_size = std::mem::size_of::<compile_frames::ActionTemplate>();
    let action_size = std::mem::size_of::<CompiledAction>();
    let vector_record_bytes: usize = result
        .plans
        .iter()
        .map(|plan| {
            plan.frames.capacity() * frame_size
                + plan.messages.capacity() * message_size
                + plan.templates.capacity() * template_size
                + plan
                    .templates
                    .iter()
                    .map(|row| row.actions.capacity() * action_size)
                    .sum::<usize>()
        })
        .sum();
    eprintln!(
        "frame plan vector record sizes: frame={frame_size}, message={message_size}, template={template_size}, action={action_size}; retained vector capacity bytes={vector_record_bytes}; excludes strings, maps, physical stages and runtime state"
    );
}

#[test]
fn one_hundred_source_incast_preserves_independent_ingress_and_shared_egress() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["nodes"] = json!(
        (0..100)
            .map(|at| json!({"id":format!("source-{at}"),"device":{"kind":"endpoint"}}))
            .collect::<Vec<_>>()
    );
    value["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"aggregator","device":{"kind":"switch"}}),
        json!({"id":"sink","device":{"kind":"endpoint"}}),
    ]);
    value["resources"] = json!([{"kind":"ethernetEgress","id":"aggregate-r","ownerNode":"aggregator","port":"out",
        "profileId":"eth.store","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":100}}]);
    value["segments"] = json!([{"kind":"wire","id":"aggregate-s","from":"aggregator","to":"sink",
        "resourceId":"aggregate-r","geometryId":"g","medium":"vacuum"}]);
    value["routes"] = json!([]);
    value["pathSets"][0]["bindings"] = json!([]);
    let mut sources = Vec::new();
    for at in 0..100 {
        value["resources"].as_array_mut().unwrap().push(json!({"kind":"ethernetEgress","id":format!("ingress-r-{at}"),
            "ownerNode":format!("source-{at}"),"port":"out","profileId":"eth.source","mtuPayloadBytes":1500,
            "queue":{"capacityBytes":0,"maxFrames":0}}));
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":format!("ingress-s-{at}"),
            "from":format!("source-{at}"),"to":"aggregator","resourceId":format!("ingress-r-{at}"),"geometryId":"g","medium":"vacuum"}));
        value["routes"].as_array_mut().unwrap().push(json!({"id":format!("route-{at}"),"segments":[format!("ingress-s-{at}"),"aggregate-s"]}));
        value["pathSets"][0]["bindings"]
            .as_array_mut()
            .unwrap()
            .push(json!({"slot":format!("slot-{at}"),"routeId":format!("route-{at}")}));
        sources.push(
            json!({"id":format!("worker-{at}"),"routeSlot":format!("slot-{at}"),"count":1,
            "message":{"kind":"payload","bytes":64},"firstReleasePs":"0","intervalPs":"0"}),
        );
    }
    value["workload"] = json!({"kind":"burst","sources":sources});
    let result = compile(value, &catalog);
    let plan = &result.plans[0];
    assert_eq!(
        (
            plan.counts.messages,
            plan.counts.frames,
            plan.counts.action_visits
        ),
        (100, 100, 200)
    );
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 6400);
    let mut ingress = std::collections::BTreeSet::new();
    for frame in &plan.frames {
        let actions = &plan.templates[usize::from(frame.template_index)].actions;
        let CompiledAction::Transfer { service, .. } = &actions[0] else {
            panic!()
        };
        ingress.insert(service.resource_id.clone());
        assert_eq!(service.reservation_bytes, 82);
        let CompiledAction::Transfer { service, .. } = &actions[1] else {
            panic!()
        };
        assert_eq!(service.resource_id, id("aggregate-r"));
        assert_eq!(service.fixed_term, FixedTerm::Switching);
    }
    assert_eq!(ingress.len(), 100);
}

#[test]
fn release_arithmetic_preserves_canonical_times_and_rejects_late_work() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    burst(&mut value, 3, 1);
    value["horizonPs"] = json!("20");
    value["workload"]["sources"][0]["firstReleasePs"] = json!("10");
    value["workload"]["sources"][0]["intervalPs"] = json!("5");
    let result = compile(value.clone(), &catalog);
    assert_eq!(
        result.plans[0]
            .messages
            .iter()
            .map(|row| row.release_ps.get())
            .collect::<Vec<_>>(),
        [10, 15, 20]
    );
    value["workload"]["sources"][0]["intervalPs"] = json!("6");
    reject(value, &catalog, "release exceeds the horizon");
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    burst(&mut value, 1024, 1);
    value["workload"]["sources"][0]["intervalPs"] = json!("3600000000000000");
    reject(value, &catalog, "release exceeds the horizon");
}

#[test]
fn zero_payload_is_only_an_rtt_response_and_zero_raw_rejects_shape() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["workload"]["message"]["bytes"] = json!(0);
    reject(value.clone(), &catalog, "Only an RTT response");
    burst(&mut value, 1, 0);
    reject(value, &catalog, "Only an RTT response");
    let mut value = fixture(&catalog, 2, "ethernetEgress", 1500);
    value["pathSets"][0]["bindings"] =
        json!([{"slot":"request","routeId":"route"},{"slot":"reply","routeId":"route"}]);
    value["workload"] = json!({"kind":"rtt","requestSlot":"request","responseSlot":"reply",
        "request":{"kind":"payload","bytes":0},"response":{"kind":"payload","bytes":1},"replyDelayPs":"0","releasePs":"0"});
    reject(value, &catalog, "Only an RTT response");
    let mut spec = parse(fixture(&catalog, 1, "rawEgress", 1500));
    let (resources, geometry) = physical(&spec, &catalog);
    let PathWorkload::OneWay { message, .. } = &mut spec.workload else {
        panic!()
    };
    *message = MessageSize::Raw { bytes: 0 };
    assert!(compile_frames::compile_frames(&spec, &resources, &geometry).is_err());
}

#[test]
fn the_total_burst_message_limit_is_checked_across_sources() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    burst(&mut value, 1024, 1);
    let mut extra = value["workload"]["sources"][0].clone();
    extra["id"] = json!("extra");
    extra["count"] = json!(1);
    value["workload"]["sources"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    reject(value, &catalog, "1024 messages");
}

#[test]
fn metal01_keeps_fifty_delay_visits_and_no_byte_service() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    delay_route(&mut value, 50);
    let result = compile(value, &catalog);
    let plan = &result.plans[0];
    assert_eq!(
        (
            plan.counts.frames,
            plan.counts.action_visits,
            plan.counts.templates
        ),
        (1, 50, 1)
    );
    assert_eq!(plan.logical_bytes.logical_payload_bytes, 1);
    assert_eq!(plan.templates[0].key.framing, PhysicalFraming::Raw);
    let mut total = 0;
    for (at, action) in plan.templates[0].actions.iter().enumerate() {
        let CompiledAction::Delay { delay, owner_index } = action else {
            panic!()
        };
        assert_eq!(
            delay.fixed_ps.get(),
            if at < 40 { 100000 } else { 100000000 }
        );
        assert_eq!(*owner_index, plan.owners[&format!("segment:d-{at}")]);
        total += delay.fixed_ps.get();
    }
    assert_eq!(total, 1_004_000_000);
    assert!(plan.owners.keys().all(|key| !key.starts_with("resource:")));
}

#[test]
fn delay_only_burst_reaches_the_visit_limit_with_one_shared_template() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    delay_route(&mut value, 128);
    burst(&mut value, 1024, 1);
    let result = compile(value, &catalog);
    assert_eq!(
        (result.counts.frames, result.counts.action_visits),
        (1024, 131072)
    );
    assert_eq!(
        (result.counts.templates, result.counts.template_actions),
        (1, 128)
    );
}

#[test]
fn header_lookahead_uses_downstream_mode_across_explicit_delays() {
    let catalog = catalog();
    for (profile, expected) in [("eth.cut14", 440), ("eth.cut64", 1440)] {
        let mut value = fixture(&catalog, 2, "ethernetEgress", 1500);
        value["workload"]["message"] = json!({"kind":"ethernetFrame","bytes":1500});
        value["resources"][1]["profileId"] = json!(profile);
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":"d","from":"b","to":"b","delay":{"kind":"device","profileId":"device.fast"}}));
        value["routes"][0]["segments"] = json!(["x-s0", "d", "x-s1"]);
        let result = compile(value, &catalog);
        let actions = &result.plans[0].templates[0].actions;
        let CompiledAction::Transfer { service, .. } = &actions[0] else {
            panic!()
        };
        ratio(service.header_ps.unwrap(), expected, 1);
        ratio(service.tail_ps, 30160, 1);
        let CompiledAction::Delay { delay, .. } = &actions[1] else {
            panic!()
        };
        assert_eq!(delay.fixed_ps.get(), 100000);
        let CompiledAction::Transfer {
            previous_transfer_action_index,
            service,
            ..
        } = &actions[2]
        else {
            panic!()
        };
        assert_eq!(*previous_transfer_action_index, Some(0));
        assert_eq!(service.header_ps, None);
    }
}

#[test]
fn mixed_raw_and_pcie_actions_keep_exact_independent_service_terms() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    route(&mut value, "bus-unused", "bus", 1, "pcieEgress", 1500);
    value["resources"][1]["ownerNode"] = json!("b");
    value["segments"][1]["from"] = json!("b");
    value["segments"][1]["to"] = json!("a");
    value["routes"][0]["segments"] = json!(["x-s0", "bus-s0"]);
    value["workload"]["message"]["bytes"] = json!(1500);
    let result = compile(value, &catalog);
    let actions = &result.plans[0].templates[0].actions;
    let CompiledAction::Transfer {
        service, geometry, ..
    } = &actions[0]
    else {
        panic!()
    };
    ratio(service.occupancy_ps, 30000, 1);
    assert_eq!(geometry.propagation_ps.get(), 333565);
    let CompiledAction::Transfer {
        service, geometry, ..
    } = &actions[1]
    else {
        panic!()
    };
    ratio(service.occupancy_ps, 3046875, 128);
    assert_eq!(*geometry, physical_timing::TimingTerms::ZERO);
    assert_eq!(service.fixed_ps.get(), 31000);
}

#[test]
fn future_service_is_retained_without_a_horizon_clamp() {
    let mut catalog = catalog();
    let HardwareProfile::RawPort { rate_bps, .. } = catalog
        .profiles
        .iter_mut()
        .find(|row| row.id() == "raw.test")
        .unwrap()
    else {
        panic!()
    };
    *rate_bps = 1;
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    value["workload"]["message"]["bytes"] = json!(1048576);
    let result = compile(value, &catalog);
    let CompiledAction::Transfer { service, .. } = &result.plans[0].templates[0].actions[0] else {
        panic!()
    };
    ratio(service.tail_ps, 8_388_608_000_000_000_000, 1);
    assert_eq!(result.plans[0].horizon_ps.get(), 1_000_000_000);
}

#[test]
fn required_bindings_routes_framing_and_compiled_references_reject_locally() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["pathSets"][0]["bindings"] = json!([]);
    reject(value, &catalog, "exactly the required");
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["pathSets"][0]["bindings"][0]["routeId"] = json!("missing");
    reject(value, &catalog, "bound route does not exist");
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["routes"][0]["segments"] = json!(["missing"]);
    reject(value, &catalog, "route action does not exist");
    let mut value = fixture(&catalog, 1, "ethernetEgress", 1500);
    value["workload"]["message"] = json!({"kind":"raw","bytes":1});
    reject(value, &catalog, "framing");
    let spec = parse(fixture(&catalog, 1, "ethernetEgress", 1500));
    let (resources, geometry) = physical(&spec, &catalog);
    let mut wrong = resources.clone();
    wrong.resources.get_mut(&id("x-r0")).unwrap().profile_id = ProfileId::new("eth.store").unwrap();
    let error = compile_frames::compile_frames(&spec, &wrong, &geometry).unwrap_err();
    assert!(error.message.contains("compiled resource identity"));
    let mut missing = resources.clone();
    missing.resources.clear();
    assert!(
        compile_frames::compile_frames(&spec, &missing, &geometry)
            .unwrap_err()
            .message
            .contains("compiled transfer resource")
    );
    let mut missing = geometry.clone();
    missing.wires.clear();
    assert!(
        compile_frames::compile_frames(&spec, &resources, &missing)
            .unwrap_err()
            .message
            .contains("compiled wire geometry")
    );
}

#[test]
fn compiled_delay_kind_and_stack_direction_must_match_the_authored_action() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    delay_route(&mut value, 1);
    let spec = parse(value.clone());
    let (resources, geometry) = physical(&spec, &catalog);
    let mut wrong = resources.clone();
    wrong.delays.get_mut(&id("d-0")).unwrap().kind = compile_resources::DelayKind::NicReceive;
    assert!(
        compile_frames::compile_frames(&spec, &wrong, &geometry)
            .unwrap_err()
            .message
            .contains("delay kind or direction")
    );
    wrong.delays.clear();
    assert!(
        compile_frames::compile_frames(&spec, &wrong, &geometry)
            .unwrap_err()
            .message
            .contains("compiled delay does not exist")
    );
    value["segments"][0]["delay"] =
        json!({"kind":"stack","profileId":"stack.test","direction":"send"});
    let spec = parse(value);
    let (mut resources, geometry) = physical(&spec, &catalog);
    let plan = compile_frames::compile_frames(&spec, &resources, &geometry).unwrap();
    let CompiledAction::Delay { delay, .. } = &plan.plans[0].templates[0].actions[0] else {
        panic!()
    };
    assert_eq!(delay.fixed_ps.get(), 7);
    resources.delays.get_mut(&id("d-0")).unwrap().kind = compile_resources::DelayKind::Stack {
        mode: cogore_content::StackMode::Kernel,
        direction: StackDirection::Receive,
    };
    assert!(
        compile_frames::compile_frames(&spec, &resources, &geometry)
            .unwrap_err()
            .message
            .contains("delay kind or direction")
    );
}

#[test]
fn unsupported_pipeline_and_programmatic_invalid_release_fail_before_expansion() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "rawEgress", 1500);
    value["pathSets"][0]["bindings"] = json!([]);
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"stage","compute":{"kind":"fixed","durationPs":"1"}}],"microbatches":1,"firstReleasePs":"0"});
    reject(value, &catalog, "only oneWay, rtt and burst");
    let mut spec = parse(fixture(&catalog, 1, "rawEgress", 1500));
    let (resources, geometry) = physical(&spec, &catalog);
    let PathWorkload::OneWay { release_ps, .. } = &mut spec.workload else {
        panic!()
    };
    *release_ps = Ps::new(u64::MAX);
    assert!(
        compile_frames::compile_frames(&spec, &resources, &geometry)
            .unwrap_err()
            .path
            == "path"
    );
}

#[test]
fn source_and_physical_records_are_unchanged_after_success_and_failure() {
    let catalog = catalog();
    let spec = parse(fixture(&catalog, 2, "ethernetEgress", 1500));
    let before = serde_json::to_vec(&spec).unwrap();
    let (resources, geometry) = physical(&spec, &catalog);
    let resources_before = resources.clone();
    let geometry_before = geometry.clone();
    let first = compile_frames::compile_frames(&spec, &resources, &geometry).unwrap();
    let second = compile_frames::compile_frames(&spec, &resources, &geometry).unwrap();
    assert_eq!(first, second);
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    assert_eq!(resources, resources_before);
    assert_eq!(geometry, geometry_before);
    let mut invalid = spec.clone();
    let PathWorkload::OneWay { message, .. } = &mut invalid.workload else {
        panic!()
    };
    *message = MessageSize::Payload { bytes: 0 };
    let before = serde_json::to_vec(&invalid).unwrap();
    assert!(compile_frames::compile_frames(&invalid, &resources, &geometry).is_err());
    assert_eq!(serde_json::to_vec(&invalid).unwrap(), before);
    assert_eq!(resources, resources_before);
    assert_eq!(geometry, geometry_before);
}
