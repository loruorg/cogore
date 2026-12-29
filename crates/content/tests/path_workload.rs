#![cfg(feature = "lab-codec")]
//! Private compiler-stage tests. These do not prove a supported Path run.
use cogore_content::path::*;
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, Ps};
use serde_json::{Value, json};

#[path = "../src/path/validate_graph.rs"]
mod graph;
#[path = "../src/path/validate_workload.rs"]
mod workload;

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth.source","rateBps":100_000_000_000_u64,"fixedPs":"0","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.switch","rateBps":100_000_000_000_u64,"fixedPs":"0","forward":{"kind":"storeAndForward"}},
        {"kind":"ethernetPort","id":"eth.cut","rateBps":100_000_000_000_u64,"fixedPs":"0","forward":{"kind":"cutThrough","headerReadBytes":64}},
        {"kind":"rawPort","id":"raw.peer","rateBps":800_000_000_000_u64,"fixedPs":"0"},
        {"kind":"pcie","id":"pcie.gen5","generation":"gen5","laneRateBps":32_000_000_000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"device.delay","fixedPs":"0"},
        {"kind":"gpu","id":"gpu.test","hbmCapacityBytes":80_000_000_000_u64,"hbmBytesPerSecond":3_350_000_000_000_u64,"peerBytesPerSecond":100_000_000_000_u64,"peerTotalBytesPerSecond":200_000_000_000_u64,"transferFixedPs":"0","precisions":[{"precision":"bf16","operationsPerSecond":1_000_000_000_000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn empty(catalog: &PhysicsCatalog, nodes: usize) -> Value {
    json!({
        "kind":"path","schema":1,
        "physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000",
        "nodes":(0..nodes).map(|i| json!({"id":format!("g{i}"),"device":{"kind":"gpu","profileId":"gpu.test"}})).collect::<Vec<_>>(),
        "distances":[],"geometries":[{"kind":"length","id":"geometry","lengthUm":0}],
        "resources":[],"segments":[],"routes":[],"pathSets":[{"id":"set","bindings":[]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":{"kind":"payload","bytes":1500},"releasePs":"0"},"controls":[]
    })
}

fn route(value: &mut Value, slot: &str, from: &str, to: &str, kind: &str) {
    let id = format!("r-{slot}");
    let segment = format!("s-{slot}");
    let route = format!("route-{slot}");
    let mut resource = json!({"kind":kind,"id":id,"ownerNode":from,"port":slot,
        "profileId":if kind == "ethernetEgress" {"eth.source"} else if kind == "pcieEgress" {"pcie.gen5"} else {"raw.peer"},
        "queue":{"capacityBytes":4096,"maxFrames":1}});
    if kind == "ethernetEgress" {
        resource["mtuPayloadBytes"] = json!(1500);
    }
    if kind == "pcieEgress" {
        resource["lanes"] = json!(16);
    }
    value["resources"].as_array_mut().unwrap().push(resource);
    let action = if kind == "pcieEgress" {
        json!({"kind":"bus","id":segment,"from":from,"to":to,"resourceId":id})
    } else {
        json!({"kind":"wire","id":segment,"from":from,"to":to,"resourceId":id,"geometryId":"geometry","medium":"smf"})
    };
    value["segments"].as_array_mut().unwrap().push(action);
    value["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":route,"segments":[segment]}));
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":slot,"routeId":route}));
}

fn simple(catalog: &PhysicsCatalog, kind: &str) -> Value {
    let mut value = empty(catalog, 3);
    route(&mut value, "forward", "g0", "g1", kind);
    if kind != "ethernetEgress" {
        value["workload"]["message"] = json!({"kind":"raw","bytes":1500});
    }
    value
}

fn ring(value: &mut Value, order: &[&str], prefix: &str) -> Value {
    let mut edges = Vec::new();
    for (at, from) in order.iter().enumerate() {
        let to = order[(at + 1) % order.len()];
        let slot = format!("{prefix}-{at}");
        route(value, &slot, from, to, "rawEgress");
        edges.push(json!({"fromNode":from,"toNode":to,"routeSlot":slot}));
    }
    json!({"kind":"ring","order":order,"edges":edges,"alphaPs":"0"})
}

fn tree(value: &mut Value, order: &[&str], prefix: &str) -> Value {
    let mut reduce = Vec::new();
    let mut broadcast = Vec::new();
    let mut stride = 1;
    while stride < order.len() {
        for at in (0..order.len()).step_by(2 * stride) {
            let from = order[at + stride];
            let to = order[at];
            let slot = format!("{prefix}-r-{}", reduce.len());
            route(value, &slot, from, to, "rawEgress");
            reduce.push(json!({"fromNode":from,"toNode":to,"routeSlot":slot}));
            let slot = format!("{prefix}-b-{}", broadcast.len());
            route(value, &slot, to, from, "rawEgress");
            broadcast.push(json!({"fromNode":to,"toNode":from,"routeSlot":slot}));
        }
        stride *= 2;
    }
    json!({"kind":"tree","order":order,"reduceEdges":reduce,"broadcastEdges":broadcast,"alphaPs":"0"})
}

fn collective(catalog: &PhysicsCatalog, kind: &str) -> Value {
    let mut value = empty(catalog, 4);
    let participants = ["g0", "g1", "g2", "g3"];
    let links = match kind {
        "ring" => ring(&mut value, &participants, "ring"),
        "tree" => tree(&mut value, &participants, "tree"),
        "hierarchical" => {
            let a = tree(&mut value, &["g0", "g1"], "local-a");
            let b = tree(&mut value, &["g2", "g3"], "local-b");
            let inter = ring(&mut value, &["g0", "g2"], "inter");
            json!({"kind":"hierarchical","groups":[{"id":"a","links":a},{"id":"b","links":b}],"inter":inter})
        }
        _ => unreachable!(),
    };
    value["workload"] = json!({"kind":"allReduce","collective":{"participants":participants,"tensorBytes":1024,"links":links},"releasePs":"0"});
    value
}

fn validate(value: Value, catalog: &PhysicsCatalog) -> Result<(), PathError> {
    let spec: PathSpec =
        serde_json::from_value(value).map_err(|error| PathError::at("shape", error.to_string()))?;
    graph::validate_graph(&spec, catalog)?;
    workload::validate_workload(&spec, catalog)
}

fn rejects(value: Value, catalog: &PhysicsCatalog, text: &str) {
    let error = validate(value, catalog).unwrap_err();
    assert!(
        error.to_string().contains(text),
        "Expected {text:?}, got {error}"
    );
}

fn burst(value: &mut Value, bytes: u64, count: u64) {
    value["workload"] = json!({"kind":"burst","sources":[{"id":"source","routeSlot":"forward","count":count,
        "message":{"kind":"payload","bytes":bytes},"firstReleasePs":"0","intervalPs":"0"}]});
}

fn pipeline(catalog: &PhysicsCatalog) -> Value {
    let mut value = simple(catalog, "rawEgress");
    value["workload"] = json!({"kind":"pipeline","stages":[
        {"id":"first","compute":{"kind":"fixed","durationPs":"1"},"output":{"routeSlot":"forward","bytes":1}},
        {"id":"last","compute":{"kind":"gpuDecode","participants":["g2"],"precision":"bf16","weightBytesPerParticipant":1,"operationsPerParticipant":"1"}}
    ],"microbatches":2,"firstReleasePs":"0"});
    value
}

fn device_catalog() -> PhysicsCatalog {
    let mut catalog = catalog();
    catalog.profiles.extend([
        HardwareProfile::DeviceDelay {
            id: "device.fast".into(),
            fixed_ps: Ps::new(100_000),
        },
        HardwareProfile::DeviceDelay {
            id: "device.slow".into(),
            fixed_ps: Ps::new(100_000_000),
        },
    ]);
    catalog.validate().unwrap();
    catalog
}

fn metal_delays(catalog: &PhysicsCatalog) -> Value {
    let mut value = empty(catalog, 1);
    value["nodes"][0]["device"] = json!({"kind":"endpoint"});
    let mut actions = Vec::new();
    for (profile, count, prefix) in [("device.fast", 40, "fast"), ("device.slow", 10, "slow")] {
        for at in 0..count {
            let id = format!("{prefix}-{at}");
            actions.push(id.clone());
            value["segments"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":"delay","id":id,"from":"g0","to":"g0",
                "delay":{"kind":"device","profileId":profile}}));
        }
    }
    value["routes"] = json!([{"id":"metal","segments":actions}]);
    value["pathSets"][0]["bindings"] = json!([{"slot":"forward","routeId":"metal"}]);
    value["workload"]["message"] = json!({"kind":"raw","bytes":1});
    value
}

#[test]
fn raw_delay_only_workloads_accept_metal01_and_keep_route_and_rtt_bounds() {
    let catalog = device_catalog();
    let value = metal_delays(&catalog);
    let spec: PathSpec = serde_json::from_value(value.clone()).unwrap();
    let mut times = Vec::new();
    for segment in &spec.segments {
        let PathSegment::Delay {
            delay: DelayAction::Device { profile_id },
            ..
        } = segment
        else {
            panic!("The fixture must contain only device delays")
        };
        let Some(HardwareProfile::DeviceDelay { fixed_ps, .. }) = catalog
            .profiles
            .iter()
            .find(|profile| profile.id() == profile_id.as_str())
        else {
            panic!("The fixture must use a device-delay profile")
        };
        times.push(fixed_ps.get());
    }
    assert_eq!(times.iter().filter(|time| **time == 100_000).count(), 40);
    assert_eq!(
        times.iter().filter(|time| **time == 100_000_000).count(),
        10
    );
    assert_eq!(times.iter().sum::<u64>(), 1_004_000_000);
    assert!(spec.resources.is_empty());
    // This proves the authored fixture and workload acceptance, not a measured
    // runtime. The later scheduler must prove the 1.004 ms result and zero service.
    validate(value.clone(), &catalog).unwrap();
    let mut burst = value.clone();
    burst["workload"] = json!({"kind":"burst","sources":[{"id":"source","routeSlot":"forward","count":2,
        "message":{"kind":"raw","bytes":1},"firstReleasePs":"0","intervalPs":"0"}]});
    validate(burst, &catalog).unwrap();
    let mut rtt = value;
    rtt["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"forward",
        "request":{"kind":"raw","bytes":1},"response":{"kind":"raw","bytes":1},"replyDelayPs":"0","releasePs":"0"});
    validate(rtt, &catalog).unwrap();

    let mut maximum = metal_delays(&catalog);
    for at in 50..128 {
        let name = format!("delay-{at}");
        maximum["segments"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"delay","id":name,"from":"g0","to":"g0",
            "delay":{"kind":"device","profileId":"device.fast"}}));
        maximum["routes"][0]["segments"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
    }
    maximum["workload"] = json!({"kind":"burst","sources":[{"id":"source","routeSlot":"forward","count":1024,
        "message":{"kind":"raw","bytes":1},"firstReleasePs":"0","intervalPs":"0"}]});
    // Each raw message visits every delay: 128 * 1024 = 131072.
    validate(maximum.clone(), &catalog).unwrap();
    let mut too_many: PathSpec = serde_json::from_value(maximum).unwrap();
    let extra = PathId::new("too-many").unwrap();
    let mut segment = too_many.segments[0].clone();
    if let PathSegment::Delay { id, .. } = &mut segment {
        *id = extra.clone();
    }
    too_many.segments.push(segment);
    too_many.routes[0].segments.push(extra);
    // The 129-action case fails the shared route shape before visit expansion.
    assert_eq!(
        workload::validate_workload(&too_many, &catalog)
            .unwrap_err()
            .path,
        "path"
    );

    let mut rtt = metal_delays(&catalog);
    rtt["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"g1","device":{"kind":"endpoint"}}));
    rtt["segments"][49]["to"] = json!("g1");
    rtt["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"delay","id":"return","from":"g1","to":"g0",
        "delay":{"kind":"device","profileId":"device.fast"}}));
    rtt["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"return","segments":["return"]}));
    rtt["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"reverse","routeId":"return"}));
    rtt["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"reverse",
        "request":{"kind":"raw","bytes":1},"response":{"kind":"raw","bytes":1},"replyDelayPs":"0","releasePs":"0"});
    validate(rtt.clone(), &catalog).unwrap();
    for (field, wrong) in [("from", "g0"), ("to", "g1")] {
        let mut bad = rtt.clone();
        bad["segments"][50][field] = json!(wrong);
        rejects(bad, &catalog, "reverse the request endpoints");
    }
}

#[test]
fn a_delay_only_route_cannot_carry_ethernet_payload_or_frames() {
    let catalog = device_catalog();
    for message in [
        json!({"kind":"payload","bytes":1}),
        json!({"kind":"ethernetFrame","bytes":64}),
    ] {
        let mut value = metal_delays(&catalog);
        value["workload"]["message"] = message;
        rejects(value, &catalog, "Ethernet service resource");
    }
    let mut value = metal_delays(&catalog);
    value["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"forward",
        "request":{"kind":"raw","bytes":1},"response":{"kind":"payload","bytes":0},"replyDelayPs":"0","releasePs":"0"});
    rejects(value, &catalog, "Ethernet service resource");
}

#[test]
fn collective_and_pipeline_transfers_still_require_byte_service() {
    let catalog = device_catalog();
    for kind in ["allReduce", "allGather", "reduceScatter"] {
        let mut value = collective(&catalog, "ring");
        value["workload"]["kind"] = json!(kind);
        value["resources"].as_array_mut().unwrap().remove(0);
        value["segments"][0] = json!({"kind":"delay","id":"s-ring-0","from":"g0","to":"g1",
            "delay":{"kind":"device","profileId":"device.fast"}});
        rejects(value, &catalog, "requires a byte-service resource");
    }
    let mut value = pipeline(&catalog);
    value["resources"] = json!([]);
    value["segments"][0] = json!({"kind":"delay","id":"s-forward","from":"g0","to":"g1",
        "delay":{"kind":"device","profileId":"device.fast"}});
    rejects(value, &catalog, "requires a byte-service resource");
}

#[test]
fn explicit_ethernet_raw_and_pcie_messages_preserve_the_input() {
    let catalog = catalog();
    for kind in ["ethernetEgress", "rawEgress", "pcieEgress"] {
        let value = simple(&catalog, kind);
        let spec: PathSpec = serde_json::from_value(value).unwrap();
        let before = serde_json::to_vec(&spec).unwrap();
        graph::validate_graph(&spec, &catalog).unwrap();
        workload::validate_workload(&spec, &catalog).unwrap();
        assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    }
    for bytes in [1, 46, 47, 1500, 1501, 1_048_576] {
        let mut value = simple(&catalog, "ethernetEgress");
        value["workload"]["message"]["bytes"] = json!(bytes);
        validate(value, &catalog).unwrap();
    }
}

#[test]
fn rtt_requires_reverse_endpoints_and_allows_zero_payload_only_in_response() {
    let catalog = catalog();
    let mut value = simple(&catalog, "ethernetEgress");
    route(&mut value, "reverse", "g1", "g0", "ethernetEgress");
    value["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"reverse",
        "request":{"kind":"payload","bytes":47},"response":{"kind":"payload","bytes":0},"replyDelayPs":"0","releasePs":"0"});
    validate(value.clone(), &catalog).unwrap();
    let mut bad = value.clone();
    bad["workload"]["request"]["bytes"] = json!(0);
    rejects(bad, &catalog, "Only an RTT response");
    value["segments"][1]["to"] = json!("g2");
    rejects(value, &catalog, "reverse the request endpoints");
    let mut value = simple(&catalog, "ethernetEgress");
    value["workload"]["message"]["bytes"] = json!(0);
    rejects(value, &catalog, "Only an RTT response");
}

#[test]
fn every_path_set_must_bind_exactly_the_required_slots() {
    let catalog = catalog();
    let original = simple(&catalog, "ethernetEgress");
    let mut value = original.clone();
    value["pathSets"][0]["bindings"] = json!([]);
    rejects(value, &catalog, "does not bind");
    let mut value = original.clone();
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"extra","routeId":"route-forward"}));
    rejects(value, &catalog, "exact workload slot set");
    let mut value = original;
    let mut second = value["pathSets"][0].clone();
    second["id"] = json!("second");
    second["bindings"][0]["slot"] = json!("wrong");
    value["pathSets"].as_array_mut().unwrap().push(second);
    rejects(value, &catalog, "does not bind");
}

#[test]
fn messages_reject_wrong_or_mixed_framing_and_mtu_overflow() {
    let catalog = catalog();
    for (resource, message) in [
        ("ethernetEgress", json!({"kind":"raw","bytes":1})),
        ("rawEgress", json!({"kind":"payload","bytes":1})),
        ("pcieEgress", json!({"kind":"ethernetFrame","bytes":64})),
    ] {
        let mut value = simple(&catalog, resource);
        value["workload"]["message"] = message;
        rejects(value, &catalog, "require");
    }
    let mut value = simple(&catalog, "ethernetEgress");
    value["workload"]["message"] = json!({"kind":"ethernetFrame","bytes":1518});
    validate(value.clone(), &catalog).unwrap();
    value["workload"]["message"]["bytes"] = json!(1519);
    rejects(value, &catalog, "exceeds a route MTU");
    let mut value = simple(&catalog, "ethernetEgress");
    route(&mut value, "hop", "g1", "g2", "rawEgress");
    value["routes"][0]["segments"] = json!(["s-forward", "s-hop"]);
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .pop();
    rejects(value, &catalog, "uniform Ethernet framing");
}

#[test]
fn raw_framing_accepts_mixed_raw_and_pcie_routes_and_pcie_collectives() {
    let catalog = catalog();
    let mut value = simple(&catalog, "rawEgress");
    route(&mut value, "hop", "g1", "g2", "pcieEgress");
    value["routes"][0]["segments"] = json!(["s-forward", "s-hop"]);
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .pop();
    validate(value, &catalog).unwrap();
    for kind in ["allGather", "reduceScatter"] {
        let mut value = collective(&catalog, "ring");
        value["workload"]["kind"] = json!(kind);
        value["resources"][0]["kind"] = json!("pcieEgress");
        value["resources"][0]["profileId"] = json!("pcie.gen5");
        value["resources"][0]["lanes"] = json!(16);
        value["segments"][0]["kind"] = json!("bus");
        value["segments"][0]
            .as_object_mut()
            .unwrap()
            .remove("geometryId");
        value["segments"][0]
            .as_object_mut()
            .unwrap()
            .remove("medium");
        validate(value, &catalog).unwrap();
    }
}

#[test]
fn payload_segmentation_uses_source_mtu_and_cut_through_accepts_minimum_frames() {
    let catalog = catalog();
    let mut value = simple(&catalog, "ethernetEgress");
    route(&mut value, "hop", "g1", "g2", "ethernetEgress");
    value["resources"][1]["profileId"] = json!("eth.cut");
    value["routes"][0]["segments"] = json!(["s-forward", "s-hop"]);
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .pop();
    value["workload"]["message"]["bytes"] = json!(1501);
    validate(value.clone(), &catalog).unwrap();
    value["resources"][1]["mtuPayloadBytes"] = json!(1499);
    rejects(value, &catalog, "smaller than the source MTU");
}

#[test]
fn raw_bursts_check_total_count_and_last_explicit_release() {
    let catalog = catalog();
    let mut value = simple(&catalog, "rawEgress");
    value["workload"] = json!({"kind":"burst","sources":[{"id":"a","routeSlot":"forward","count":1024,
        "message":{"kind":"raw","bytes":1},"firstReleasePs":"0","intervalPs":"1"}]});
    value["horizonPs"] = json!("1023");
    validate(value.clone(), &catalog).unwrap();
    let mut bad = value.clone();
    bad["horizonPs"] = json!("1022");
    rejects(bad, &catalog, "exceeds the horizon");
    let mut bad = value.clone();
    let mut second = bad["workload"]["sources"][0].clone();
    second["id"] = json!("b");
    second["count"] = json!(1);
    bad["workload"]["sources"]
        .as_array_mut()
        .unwrap()
        .push(second);
    rejects(bad, &catalog, "exceeds 1024");
    value["workload"]["sources"][0]["intervalPs"] = json!("3600000000000000");
    rejects(value, &catalog, "exceeds the horizon");
}

#[test]
fn incast_has_one_hundred_independent_ingress_routes_and_one_shared_egress() {
    let catalog = catalog();
    let mut value = empty(&catalog, 102);
    route(&mut value, "shared", "g100", "g101", "rawEgress");
    let mut sources = Vec::new();
    for at in 0..100 {
        let slot = format!("source-{at}");
        route(&mut value, &slot, &format!("g{at}"), "g100", "rawEgress");
        value["routes"][at + 1]["segments"] = json!([format!("s-{slot}"), "s-shared"]);
        sources.push(
            json!({"id":slot,"routeSlot":slot,"count":1,"message":{"kind":"raw","bytes":64},
            "firstReleasePs":"0","intervalPs":"0"}),
        );
    }
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    value["workload"] = json!({"kind":"burst","sources":sources});
    assert_eq!(value["resources"].as_array().unwrap().len(), 101);
    assert_eq!(
        value["pathSets"][0]["bindings"].as_array().unwrap().len(),
        100
    );
    validate(value, &catalog).unwrap();
}

#[test]
fn frame_expansion_caps_apply_to_each_independent_path_set() {
    let catalog = catalog();
    let mut value = simple(&catalog, "ethernetEgress");
    burst(&mut value, 12000, 1024);
    let mut second = value["pathSets"][0].clone();
    second["id"] = json!("second");
    value["pathSets"].as_array_mut().unwrap().push(second);
    validate(value.clone(), &catalog).unwrap();
    value["workload"]["sources"][0]["message"]["bytes"] = json!(12001);
    rejects(value, &catalog, "8192 expanded frames");
}

fn delay_actions(value: &mut Value, actions: usize) {
    let mut ids = Vec::new();
    for at in 1..actions {
        let id = format!("delay-{at}");
        ids.push(id.clone());
        value["segments"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"delay","id":id,"from":"g0","to":"g0",
            "delay":{"kind":"device","profileId":"device.delay"}}));
    }
    ids.push("s-forward".into());
    value["routes"][0]["segments"] = json!(ids);
}

#[test]
fn action_visit_expansion_counts_every_delay_and_transfer() {
    let catalog = catalog();
    let mut value = simple(&catalog, "ethernetEgress");
    burst(&mut value, 1501, 1024);
    delay_actions(&mut value, 64);
    validate(value, &catalog).unwrap();
    let mut value = simple(&catalog, "ethernetEgress");
    burst(&mut value, 1501, 1024);
    delay_actions(&mut value, 65);
    rejects(value, &catalog, "131072 frame/action visits");
}

#[test]
fn all_collective_variants_accept_exact_topology_in_any_edge_array_order() {
    let catalog = catalog();
    for kind in ["ring", "tree", "hierarchical"] {
        validate(collective(&catalog, kind), &catalog).unwrap();
    }
    for kind in ["allGather", "reduceScatter", "allReduce"] {
        let mut value = collective(&catalog, "ring");
        value["workload"]["kind"] = json!(kind);
        value["workload"]["collective"]["links"]["edges"]
            .as_array_mut()
            .unwrap()
            .reverse();
        validate(value, &catalog).unwrap();
    }
}

fn share_middle(value: &mut Value, slots: &[&str]) {
    for id in ["hub", "hub2"] {
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":id,"device":{"kind":"endpoint"}}));
    }
    let binding_count = value["pathSets"][0]["bindings"].as_array().unwrap().len();
    route(value, "common", "hub", "hub2", "rawEgress");
    for (at, slot) in slots.iter().enumerate() {
        let segment_id = format!("s-{slot}");
        let segment_at = value["segments"]
            .as_array()
            .unwrap()
            .iter()
            .position(|segment| segment["id"] == segment_id)
            .unwrap();
        let to = value["segments"][segment_at]["to"]
            .as_str()
            .unwrap()
            .to_owned();
        value["segments"][segment_at]["to"] = json!("hub");
        let tail = format!("tail-{at}");
        route(value, &tail, "hub2", &to, "rawEgress");
        let route_id = format!("route-{slot}");
        let route_at = value["routes"]
            .as_array()
            .unwrap()
            .iter()
            .position(|route| route["id"] == route_id)
            .unwrap();
        value["routes"][route_at]["segments"] =
            json!([segment_id, "s-common", format!("s-{tail}")]);
    }
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .truncate(binding_count);
}

#[test]
fn simultaneous_ring_tree_and_local_group_phases_reject_shared_resources() {
    let catalog = catalog();
    for (kind, slots) in [
        ("ring", ["ring-0", "ring-1"]),
        ("tree", ["tree-r-0", "tree-r-1"]),
        ("tree", ["tree-b-0", "tree-b-1"]),
        ("hierarchical", ["local-a-r-0", "local-b-r-0"]),
        ("hierarchical", ["local-a-b-0", "local-b-b-0"]),
        ("hierarchical", ["inter-0", "inter-1"]),
    ] {
        let mut value = collective(&catalog, kind);
        share_middle(&mut value, &slots);
        rejects(value, &catalog, "Simultaneous collective transfers share");
    }
    // Distinct tree phases can reuse the same service resource.
    let mut value = collective(&catalog, "tree");
    share_middle(&mut value, &["tree-r-0", "tree-r-2"]);
    validate(value, &catalog).unwrap();
    for local in ["local-a-r-0", "local-a-b-0"] {
        let mut value = collective(&catalog, "hierarchical");
        share_middle(&mut value, &[local, "inter-0"]);
        validate(value, &catalog).unwrap();
    }
}

#[test]
fn rings_require_exact_gpu_participants_edges_routes_and_chunk_divisibility() {
    let catalog = catalog();
    for (pointer, replacement, expected) in [
        (
            "/workload/collective/participants/0",
            json!("missing"),
            "does not exist",
        ),
        (
            "/workload/collective/links/order/0",
            json!("missing"),
            "exact participant set",
        ),
        (
            "/workload/collective/tensorBytes",
            json!(1025),
            "divide exactly",
        ),
        (
            "/workload/collective/links/edges/0/toNode",
            json!("g2"),
            "directed edge is missing",
        ),
        (
            "/workload/collective/links/edges/0/routeSlot",
            json!("ring-1"),
            "endpoints",
        ),
        (
            "/nodes/0/device",
            json!({"kind":"endpoint"}),
            "must be a GPU",
        ),
    ] {
        let mut value = collective(&catalog, "ring");
        *value.pointer_mut(pointer).unwrap() = replacement;
        rejects(value, &catalog, expected);
    }
    let mut value = collective(&catalog, "ring");
    value["workload"]["collective"]["links"]["edges"][1] =
        value["workload"]["collective"]["links"]["edges"][0].clone();
    rejects(value, &catalog, "directed edge is repeated");
    let mut value = collective(&catalog, "ring");
    value["resources"][0]["kind"] = json!("ethernetEgress");
    value["resources"][0]["profileId"] = json!("eth.source");
    value["resources"][0]["mtuPayloadBytes"] = json!(1500);
    rejects(value, &catalog, "requires a raw or PCIe route");
}

#[test]
fn trees_require_power_of_two_and_exact_reduce_and_reverse_broadcast_edges() {
    let catalog = catalog();
    for field in ["reduceEdges", "broadcastEdges"] {
        let mut value = collective(&catalog, "tree");
        value["workload"]["collective"]["links"][field]
            .as_array_mut()
            .unwrap()
            .pop();
        rejects(value, &catalog, "edge count");
        let mut value = collective(&catalog, "tree");
        value["workload"]["collective"]["links"][field][0]["toNode"] = json!("g3");
        rejects(value, &catalog, "directed edge is missing");
    }
    let mut value = collective(&catalog, "tree");
    value["workload"]["collective"]["participants"] = json!(["g0", "g1", "g2"]);
    value["workload"]["collective"]["links"]["order"] = json!(["g0", "g1", "g2"]);
    rejects(value, &catalog, "power of two");
}

#[test]
fn literal_four_participant_tree_accepts_the_declared_binomial_edges() {
    let catalog = catalog();
    let mut value = empty(&catalog, 4);
    // This literal edge set is independent of the loop in the tree fixture builder.
    let reduce = [("g1", "g0", "r0"), ("g3", "g2", "r1"), ("g2", "g0", "r2")];
    let broadcast = [("g0", "g2", "b0"), ("g0", "g1", "b1"), ("g2", "g3", "b2")];
    for (from, to, slot) in reduce.iter().chain(&broadcast) {
        route(&mut value, slot, from, to, "rawEgress");
    }
    let edges = |pairs: &[(&str, &str, &str)]| {
        pairs
            .iter()
            .map(|(from, to, slot)| json!({"fromNode":from,"toNode":to,"routeSlot":slot}))
            .collect::<Vec<_>>()
    };
    value["workload"] = json!({"kind":"allReduce","releasePs":"0","collective":{"participants":["g0","g1","g2","g3"],"tensorBytes":1,
        "links":{"kind":"tree","order":["g0","g1","g2","g3"],"reduceEdges":edges(&reduce),"broadcastEdges":edges(&broadcast),"alphaPs":"0"}}});
    validate(value.clone(), &catalog).unwrap();
    value["workload"]["collective"]["links"]["reduceEdges"][2]["fromNode"] = json!("g3");
    rejects(value, &catalog, "directed edge is missing");
}

#[test]
fn hierarchical_groups_require_equal_disjoint_cover_and_first_member_representatives() {
    let catalog = catalog();
    for (pointer, replacement, expected) in [
        (
            "/workload/collective/links/groups/1/links/order/0",
            json!("g0"),
            "must be disjoint",
        ),
        (
            "/workload/collective/links/inter/order/0",
            json!("g1"),
            "exact participant set",
        ),
        (
            "/workload/collective/links/groups/1/links/order",
            json!(["g2"]),
            "equal size",
        ),
        (
            "/workload/collective/tensorBytes",
            json!(1025),
            "divide exactly",
        ),
    ] {
        let mut value = collective(&catalog, "hierarchical");
        *value.pointer_mut(pointer).unwrap() = replacement;
        rejects(value, &catalog, expected);
    }
    let mut value = empty(&catalog, 2);
    let inter = ring(&mut value, &["g0", "g1"], "inter");
    value["workload"] = json!({"kind":"allReduce","releasePs":"0","collective":{"participants":["g0","g1"],"tensorBytes":2,
        "links":{"kind":"hierarchical","groups":[
            {"id":"a","links":{"kind":"tree","order":["g0"],"reduceEdges":[],"broadcastEdges":[],"alphaPs":"0"}},
            {"id":"b","links":{"kind":"tree","order":["g1"],"reduceEdges":[],"broadcastEdges":[],"alphaPs":"0"}}
        ],"inter":inter}}});
    validate(value, &catalog).unwrap();
}

#[test]
fn pipeline_fixed_gpu_zero_work_and_empty_slots_are_valid() {
    let catalog = catalog();
    let mut value = pipeline(&catalog);
    validate(value.clone(), &catalog).unwrap();
    value["workload"]["stages"][1]["compute"]["weightBytesPerParticipant"] = json!(0);
    value["workload"]["stages"][1]["compute"]["operationsPerParticipant"] = json!("0");
    validate(value, &catalog).unwrap();
    let mut value = simple(&catalog, "rawEgress");
    value["pathSets"][0]["bindings"] = json!([]);
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"only","compute":{"kind":"fixed","durationPs":"1"}}],"microbatches":1024,"firstReleasePs":"0"});
    validate(value, &catalog).unwrap();
}

#[test]
fn pipeline_collectives_share_resources_within_a_stage_but_reserve_them_across_stages() {
    let catalog = catalog();
    let mut value = collective(&catalog, "ring");
    let collective = value["workload"]["collective"].clone();
    value["workload"] = json!({"kind":"pipeline","stages":[
        {"id":"first","compute":{"kind":"fixed","durationPs":"1"},"collective":collective,
            "output":{"routeSlot":"ring-0","bytes":1}},
        {"id":"last","compute":{"kind":"fixed","durationPs":"1"}}
    ],"microbatches":2,"firstReleasePs":"0"});
    validate(value.clone(), &catalog).unwrap();
    value["workload"]["stages"][1]["collective"] = collective;
    rejects(value.clone(), &catalog, "share GPU participants");
    value["workload"]["microbatches"] = json!(1);
    validate(value, &catalog).unwrap();
}

#[test]
fn distinct_stage_collective_participants_still_require_separate_egress_resources() {
    let catalog = catalog();
    let mut value = empty(&catalog, 4);
    let a = ring(&mut value, &["g0", "g1"], "a");
    let b = ring(&mut value, &["g2", "g3"], "b");
    share_middle(&mut value, &["a-0", "b-0"]);
    value["workload"] = json!({"kind":"pipeline","stages":[
        {"id":"a","compute":{"kind":"fixed","durationPs":"1"},
            "collective":{"participants":["g0","g1"],"tensorBytes":2,"links":a},"output":{"routeSlot":"a-0","bytes":1}},
        {"id":"b","compute":{"kind":"fixed","durationPs":"1"},
            "collective":{"participants":["g2","g3"],"tensorBytes":2,"links":b}}
    ],"microbatches":2,"firstReleasePs":"0"});
    rejects(value.clone(), &catalog, "share egress resources");
    value["workload"]["microbatches"] = json!(1);
    validate(value, &catalog).unwrap();
}

#[test]
fn pipeline_checks_output_positions_gpu_precision_capacity_and_duration_bounds() {
    let catalog = catalog();
    let mut value = pipeline(&catalog);
    value["workload"]["stages"][0]
        .as_object_mut()
        .unwrap()
        .remove("output");
    rejects(value, &catalog, "non-final stage requires output");
    let mut value = pipeline(&catalog);
    value["workload"]["stages"][1]["output"] = json!({"routeSlot":"forward","bytes":1});
    rejects(value, &catalog, "final stage cannot have output");
    for (pointer, replacement, expected) in [
        (
            "/workload/stages/1/compute/precision",
            json!("fp32"),
            "does not support this precision",
        ),
        (
            "/workload/stages/1/compute/weightBytesPerParticipant",
            json!(80_000_000_001_u64),
            "exceed HBM capacity",
        ),
        (
            "/workload/stages/1/compute/participants/0",
            json!("missing"),
            "does not exist",
        ),
        (
            "/workload/firstReleasePs",
            json!("1000000001"),
            "exceeds the horizon",
        ),
    ] {
        let mut value = pipeline(&catalog);
        *value.pointer_mut(pointer).unwrap() = replacement;
        rejects(value, &catalog, expected);
    }
    let mut value = pipeline(&catalog);
    value["workload"]["stages"][0]["compute"]["durationPs"] = json!("0");
    assert!(validate(value, &catalog).is_err());
}

#[test]
fn gpu_time_products_reject_a_result_above_the_ps_integer_bound() {
    let mut catalog = catalog();
    for profile in &mut catalog.profiles {
        if let HardwareProfile::Gpu { precisions, .. } = profile {
            precisions[0].operations_per_second = 1;
        }
    }
    let mut value = pipeline(&catalog);
    value["workload"]["stages"][1]["compute"]["operationsPerParticipant"] =
        json!(u64::MAX.to_string());
    rejects(value, &catalog, "duration exceeds the Ps integer bound");
}

#[test]
fn pipeline_stage_product_is_checked_at_the_exact_limit() {
    let catalog = catalog();
    for (count, valid) in [(8, true), (9, false)] {
        let mut value = simple(&catalog, "rawEgress");
        let stages: Vec<_> = (0..count)
            .map(|at| {
                let mut stage =
                    json!({"id":format!("stage-{at}"),"compute":{"kind":"fixed","durationPs":"1"}});
                if at + 1 < count {
                    stage["output"] = json!({"routeSlot":"forward","bytes":1});
                }
                stage
            })
            .collect();
        value["workload"] =
            json!({"kind":"pipeline","stages":stages,"microbatches":1024,"firstReleasePs":"0"});
        // Give concurrent stages separate output resources at the product boundary.
        for at in 1..count - 1 {
            let slot = format!("output-{at}");
            route(&mut value, &slot, "g0", "g1", "rawEgress");
            value["workload"]["stages"][at]["output"]["routeSlot"] = json!(slot);
        }
        if valid {
            validate(value, &catalog).unwrap();
        } else {
            rejects(value, &catalog, "Stages times microbatches");
        }
    }
}

#[test]
fn pipeline_stage_participants_and_resources_are_reserved_only_for_multiple_batches() {
    let catalog = catalog();
    let mut value = pipeline(&catalog);
    value["workload"]["stages"][0]["compute"] = value["workload"]["stages"][1]["compute"].clone();
    rejects(value.clone(), &catalog, "share GPU participants");
    value["workload"]["microbatches"] = json!(1);
    validate(value, &catalog).unwrap();
    let mut value = pipeline(&catalog);
    let mut stage = value["workload"]["stages"][0].clone();
    stage["id"] = json!("middle");
    value["workload"]["stages"]
        .as_array_mut()
        .unwrap()
        .insert(1, stage);
    rejects(value.clone(), &catalog, "share egress resources");
    value["workload"]["microbatches"] = json!(1);
    validate(value, &catalog).unwrap();
}

#[test]
fn programmatic_values_are_rechecked_before_workload_arithmetic() {
    let catalog = catalog();
    let mut spec: PathSpec = serde_json::from_value(pipeline(&catalog)).unwrap();
    if let PathWorkload::Pipeline {
        microbatches,
        stages,
        ..
    } = &mut spec.workload
    {
        *microbatches = u64::MAX;
        stages[0].compute = StageCompute::Fixed {
            duration_ps: Ps::new(0),
        };
    }
    assert!(workload::validate_workload(&spec, &catalog).is_err());
    let mut spec: PathSpec = serde_json::from_value(collective(&catalog, "ring")).unwrap();
    if let PathWorkload::AllReduce { collective, .. } = &mut spec.workload {
        collective
            .participants
            .push(collective.participants[0].clone());
    }
    assert!(workload::validate_workload(&spec, &catalog).is_err());
}

#[test]
fn nested_workload_records_reject_unknown_fields_and_explicit_null() {
    let catalog = catalog();
    for (kind, pointer) in [
        ("ring", "/workload"),
        ("ring", "/workload/collective"),
        ("ring", "/workload/collective/links"),
        ("ring", "/workload/collective/links/edges/0"),
        ("tree", "/workload/collective/links"),
        ("tree", "/workload/collective/links/reduceEdges/0"),
        ("tree", "/workload/collective/links/broadcastEdges/0"),
        ("hierarchical", "/workload/collective/links"),
        ("hierarchical", "/workload/collective/links/groups/0"),
        ("hierarchical", "/workload/collective/links/groups/0/links"),
        ("hierarchical", "/workload/collective/links/inter"),
    ] {
        let mut value = collective(&catalog, kind);
        value.pointer_mut(pointer).unwrap()["unexpected"] = json!(true);
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{kind} {pointer}"
        );
    }
    for pointer in [
        "/workload",
        "/workload/stages/0",
        "/workload/stages/0/compute",
        "/workload/stages/0/output",
        "/workload/stages/1/compute",
    ] {
        let mut value = pipeline(&catalog);
        value.pointer_mut(pointer).unwrap()["unexpected"] = json!(true);
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{pointer}"
        );
    }
    for field in ["collective", "output"] {
        let mut value = pipeline(&catalog);
        value["workload"]["stages"][1][field] = Value::Null;
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{field}"
        );
    }
    let mut value = simple(&catalog, "ethernetEgress");
    burst(&mut value, 1, 1);
    value["workload"]["sources"][0]["unexpected"] = json!(true);
    assert!(serde_json::from_value::<PathSpec>(value).is_err());
}

#[test]
fn nested_collective_and_pipeline_wire_bounds_reject_before_semantic_checks() {
    let catalog = catalog();
    for (kind, pointer, replacement) in [
        ("ring", "/workload/collective/participants", json!(["g0"])),
        (
            "ring",
            "/workload/collective/participants",
            json!(["g0", "g0"]),
        ),
        ("ring", "/workload/collective/tensorBytes", json!(0)),
        (
            "ring",
            "/workload/collective/tensorBytes",
            json!(1_099_511_627_777_u64),
        ),
        ("ring", "/workload/collective/links/order", json!(["g0"])),
        (
            "ring",
            "/workload/collective/links/order",
            json!(["g0", "g0"]),
        ),
        ("ring", "/workload/collective/links/edges", json!([])),
        (
            "ring",
            "/workload/collective/links/alphaPs",
            json!("3600000000000001"),
        ),
        ("tree", "/workload/collective/links/order", json!([])),
        (
            "tree",
            "/workload/collective/links/alphaPs",
            json!("3600000000000001"),
        ),
        (
            "hierarchical",
            "/workload/collective/links/groups",
            json!([]),
        ),
    ] {
        let mut value = collective(&catalog, kind);
        *value.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{kind} {pointer}"
        );
    }
    for (pointer, replacement) in [
        ("/workload/microbatches", json!(0)),
        ("/workload/microbatches", json!(1025)),
        ("/workload/stages", json!([])),
        ("/workload/stages/0/compute/durationPs", json!("0")),
        (
            "/workload/stages/0/compute/durationPs",
            json!("3600000000000001"),
        ),
        ("/workload/stages/0/output/bytes", json!(0)),
        (
            "/workload/stages/0/output/bytes",
            json!(1_099_511_627_777_u64),
        ),
        ("/workload/stages/1/compute/participants", json!([])),
        (
            "/workload/stages/1/compute/participants",
            json!(["g0", "g0"]),
        ),
        (
            "/workload/stages/1/compute/weightBytesPerParticipant",
            json!(1_099_511_627_777_u64),
        ),
        (
            "/workload/stages/1/compute/operationsPerParticipant",
            json!("18446744073709551616"),
        ),
        ("/workload/firstReleasePs", json!("3600000000000001")),
    ] {
        let mut value = pipeline(&catalog);
        *value.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{pointer}"
        );
    }
    for (kind, pointer, count) in [
        ("ring", "/workload/collective/links/edges", 65),
        ("tree", "/workload/collective/links/reduceEdges", 64),
        ("tree", "/workload/collective/links/broadcastEdges", 64),
        ("hierarchical", "/workload/collective/links/groups", 65),
    ] {
        let mut value = collective(&catalog, kind);
        let first = value.pointer(pointer).unwrap()[0].clone();
        let mut entries = vec![first; count];
        if kind == "hierarchical" {
            for (at, entry) in entries.iter_mut().enumerate() {
                entry["id"] = json!(format!("group-{at}"));
            }
        }
        *value.pointer_mut(pointer).unwrap() = json!(entries);
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{kind} {pointer}"
        );
    }
    let mut value = pipeline(&catalog);
    value["workload"]["stages"] = json!(
        (0..65)
            .map(
                |at| json!({"id":format!("stage-{at}"),"compute":{"kind":"fixed","durationPs":"1"}})
            )
            .collect::<Vec<_>>()
    );
    assert!(serde_json::from_value::<PathSpec>(value).is_err());
}
