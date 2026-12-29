#![cfg(feature = "lab-codec")]
//! Private graph-stage tests. They do not advertise a supported Path run.
use cogore_content::path::*;
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog};
use serde_json::{Value, json};

#[path = "../src/path/validate_graph.rs"]
mod graph;

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort", "id":"eth.source", "rateBps":100_000_000_000_u64, "fixedPs":"1000", "forward":{"kind":"source"}},
        {"kind":"ethernetPort", "id":"eth.switch", "rateBps":100_000_000_000_u64, "fixedPs":"1000", "forward":{"kind":"storeAndForward"}},
        {"kind":"rawPort", "id":"raw.peer", "rateBps":800_000_000_000_u64, "fixedPs":"0"},
        {"kind":"rawPort", "id":"raw.total", "rateBps":1_600_000_000_000_u64, "fixedPs":"0"},
        {"kind":"stack", "id":"stack.kernel", "mode":"kernel", "sendPs":"4000000", "receivePs":"4000000"},
        {"kind":"nicReceive", "id":"nic.receive", "fixedPs":"1000"},
        {"kind":"deviceDelay", "id":"device.delay", "fixedPs":"1000"},
        {"kind":"pcie", "id":"pcie.gen5", "generation":"gen5", "laneRateBps":32_000_000_000_u64, "codingDataBits":128, "codingWireBits":130, "fixedPs":"0"},
        {"kind":"gpu", "id":"gpu.test", "hbmCapacityBytes":80_000_000_000_u64, "hbmBytesPerSecond":3_350_000_000_000_u64, "peerBytesPerSecond":100_000_000_000_u64, "peerTotalBytesPerSecond":200_000_000_000_u64, "transferFixedPs":"1000", "precisions":[{"precision":"bf16", "operationsPerSecond":1_000_000_000_000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn value(catalog: &PhysicsCatalog) -> Value {
    json!({
        "kind":"path", "schema":1,
        "physics":{"version":catalog.version, "sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000",
        "nodes":[{"id":"a", "device":{"kind":"endpoint"}}, {"id":"b", "device":{"kind":"endpoint"}}],
        "distances":[{"kind":"literal", "id":"distance", "distanceUm":100_000_000}],
        "geometries":[{"kind":"length", "id":"g", "lengthUm":100_000_000}],
        "resources":[{"kind":"ethernetEgress", "id":"r", "ownerNode":"a", "port":"out", "profileId":"eth.source", "mtuPayloadBytes":1500, "queue":{"capacityBytes":4096, "maxFrames":16}}],
        "segments":[
            {"kind":"delay", "id":"send", "from":"a", "to":"a", "delay":{"kind":"stack", "profileId":"stack.kernel", "direction":"send"}},
            {"kind":"wire", "id":"wire", "from":"a", "to":"b", "resourceId":"r", "geometryId":"g", "medium":"smf"},
            {"kind":"delay", "id":"receive", "from":"b", "to":"b", "delay":{"kind":"nicReceive", "profileId":"nic.receive"}}
        ],
        "routes":[{"id":"route", "segments":["send", "wire", "receive"]}],
        "pathSets":[{"id":"set", "bindings":[{"slot":"forward", "routeId":"route"}]}],
        "workload":{"kind":"oneWay", "routeSlot":"forward", "message":{"kind":"payload", "bytes":1500}, "releasePs":"0"},
        "controls":[]
    })
}

fn validate(value: Value, catalog: &PhysicsCatalog) -> Result<(), PathError> {
    let spec: PathSpec = serde_json::from_value(value).unwrap();
    graph::validate_graph(&spec, catalog)
}

fn rejects(value: Value, catalog: &PhysicsCatalog, path: &str) {
    let error = validate(value, catalog).unwrap_err();
    assert_eq!(error.path, path, "{error}");
}

fn second_hop(value: &mut Value) {
    value["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"c", "device":{"kind":"endpoint"}}));
    let mut resource = value["resources"][0].clone();
    resource["id"] = json!("r2");
    resource["ownerNode"] = json!("b");
    resource["profileId"] = json!("eth.switch");
    value["resources"].as_array_mut().unwrap().push(resource);
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire", "id":"wire2", "from":"b", "to":"c", "resourceId":"r2", "geometryId":"g", "medium":"smf"}));
    value["segments"][2]["from"] = json!("c");
    value["segments"][2]["to"] = json!("c");
    value["routes"][0]["segments"] = json!(["send", "wire", "wire2", "receive"]);
}

#[test]
fn valid_ethernet_route_keeps_authored_input_and_shared_routes() {
    let catalog = catalog();
    let mut input = value(&catalog);
    input["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"shared", "segments":["wire"]}));
    let spec: PathSpec = serde_json::from_value(input).unwrap();
    let before = serde_json::to_vec(&spec).unwrap();
    graph::validate_graph(&spec, &catalog).unwrap();
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
}

#[test]
fn each_typed_namespace_rejects_duplicate_ids() {
    let catalog = catalog();
    for field in [
        "nodes",
        "distances",
        "geometries",
        "resources",
        "segments",
        "routes",
        "pathSets",
    ] {
        let mut input = value(&catalog);
        let first = input[field][0].clone();
        let items = input[field].as_array_mut().unwrap();
        items.push(first);
        assert!(
            serde_json::from_value::<PathSpec>(input).is_err(),
            "{field}"
        );
    }
    let mut spec: PathSpec = serde_json::from_value(value(&catalog)).unwrap();
    spec.nodes.push(spec.nodes[0].clone());
    assert!(graph::validate_graph(&spec, &catalog).is_err());
    // Equal text in different typed namespaces remains legal.
    let mut input = value(&catalog);
    for pointer in [
        "/resources/0/id",
        "/segments/1/resourceId",
        "/geometries/0/id",
        "/segments/1/geometryId",
        "/routes/0/id",
        "/pathSets/0/bindings/0/routeId",
        "/pathSets/0/id",
        "/distances/0/id",
    ] {
        *input.pointer_mut(pointer).unwrap() = json!("a");
    }
    validate(input, &catalog).unwrap();
}

#[test]
fn every_graph_reference_must_exist() {
    let catalog = catalog();
    for (pointer, path) in [
        ("/resources/0/ownerNode", "resources[0].ownerNode"),
        ("/resources/0/profileId", "resources[0].profileId"),
        ("/segments/0/from", "segments[0].from"),
        ("/segments/0/to", "segments[0].to"),
        ("/segments/0/delay/profileId", "segments[0].delay.profileId"),
        ("/segments/1/resourceId", "segments[1].resourceId"),
        ("/segments/1/geometryId", "segments[1].geometryId"),
        ("/routes/0/segments/0", "routes[0].segments[0]"),
        (
            "/pathSets/0/bindings/0/routeId",
            "pathSets[0].bindings[0].routeId",
        ),
    ] {
        let mut input = value(&catalog);
        *input.pointer_mut(pointer).unwrap() = json!("missing");
        rejects(input, &catalog, path);
    }
}

#[test]
fn resource_ownership_is_unique_and_directed() {
    let catalog = catalog();
    let mut input = value(&catalog);
    let mut extra = input["resources"][0].clone();
    extra["id"] = json!("extra");
    input["resources"].as_array_mut().unwrap().push(extra);
    rejects(input, &catalog, "resources[1].port");
    let mut input = value(&catalog);
    let mut extra = input["segments"][1].clone();
    extra["id"] = json!("extra");
    input["segments"].as_array_mut().unwrap().push(extra);
    rejects(input, &catalog, "segments[3].resourceId");
    let mut input = value(&catalog);
    input["segments"].as_array_mut().unwrap().remove(1);
    rejects(input, &catalog, "resources[0].id");
    let mut input = value(&catalog);
    input["segments"][1]["to"] = json!("a");
    rejects(input, &catalog, "segments[1].to");
    let mut input = value(&catalog);
    input["resources"][0]["ownerNode"] = json!("b");
    rejects(input, &catalog, "segments[1].from");
    let mut input = value(&catalog);
    second_hop(&mut input);
    validate(input, &catalog).unwrap();
}

#[test]
fn profile_kinds_match_nodes_resources_and_delay_actions() {
    let catalog = catalog();
    for wrong in [
        "raw.peer",
        "pcie.gen5",
        "gpu.test",
        "stack.kernel",
        "nic.receive",
        "device.delay",
    ] {
        let mut input = value(&catalog);
        input["resources"][0]["profileId"] = json!(wrong);
        rejects(input, &catalog, "resources[0].profileId");
    }
    for (at, kind, right, wrong) in [
        (0, "stack", "stack.kernel", "device.delay"),
        (2, "nicReceive", "nic.receive", "stack.kernel"),
        (2, "device", "device.delay", "nic.receive"),
    ] {
        let mut input = value(&catalog);
        input["segments"][at]["delay"] = json!({"kind":kind, "profileId":right});
        if kind == "stack" {
            input["segments"][at]["delay"]["direction"] = json!("send");
        }
        validate(input.clone(), &catalog).unwrap();
        input["segments"][at]["delay"]["profileId"] = json!(wrong);
        rejects(input, &catalog, &format!("segments[{at}].delay.profileId"));
    }
    for profile in ["missing", "raw.peer"] {
        let mut input = value(&catalog);
        input["nodes"][0]["device"] = json!({"kind":"gpu", "profileId":profile});
        rejects(input, &catalog, "nodes[0].device.profileId");
    }
}

#[test]
fn raw_gpu_ports_use_directional_peer_bandwidth() {
    let catalog = catalog();
    let mut input = value(&catalog);
    input["nodes"][0]["device"] = json!({"kind":"gpu", "profileId":"gpu.test"});
    input["resources"][0]["kind"] = json!("rawEgress");
    input["resources"][0]["profileId"] = json!("raw.peer");
    input["resources"][0]
        .as_object_mut()
        .unwrap()
        .remove("mtuPayloadBytes");
    validate(input.clone(), &catalog).unwrap();
    input["resources"][0]["profileId"] = json!("raw.total");
    rejects(input, &catalog, "resources[0].profileId");
}

#[test]
fn wire_and_bus_require_their_resource_kinds() {
    let catalog = catalog();
    let mut input = value(&catalog);
    input["resources"][0]["kind"] = json!("pcieEgress");
    input["resources"][0]["profileId"] = json!("pcie.gen5");
    input["resources"][0]["lanes"] = json!(16);
    input["resources"][0]
        .as_object_mut()
        .unwrap()
        .remove("mtuPayloadBytes");
    rejects(input.clone(), &catalog, "segments[1].resourceId");
    input["segments"][1] =
        json!({"kind":"bus", "id":"wire", "from":"a", "to":"b", "resourceId":"r"});
    validate(input, &catalog).unwrap();
    let mut input = value(&catalog);
    input["segments"][1] =
        json!({"kind":"bus", "id":"wire", "from":"a", "to":"b", "resourceId":"r"});
    rejects(input, &catalog, "segments[1].resourceId");
}

#[test]
fn routes_reject_gaps_repeats_and_late_source_profiles() {
    let catalog = catalog();
    let mut input = value(&catalog);
    input["routes"][0]["segments"] = json!(["send", "receive"]);
    rejects(input, &catalog, "routes[0].segments[1]");
    let mut repeated: PathSpec = serde_json::from_value(value(&catalog)).unwrap();
    repeated.routes[0]
        .segments
        .insert(0, PathId::new("send").unwrap());
    assert!(graph::validate_graph(&repeated, &catalog).is_err());
    let mut input = value(&catalog);
    second_hop(&mut input);
    input["resources"][1]["profileId"] = json!("eth.source");
    rejects(input, &catalog, "routes[0].segments[2]");
}

#[test]
fn path_sets_have_unique_slots_and_queue_totals_include_every_resource() {
    let catalog = catalog();
    let mut input = value(&catalog);
    input["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"forward", "routeId":"route"}));
    assert!(serde_json::from_value::<PathSpec>(input).is_err());
    let mut repeated: PathSpec = serde_json::from_value(value(&catalog)).unwrap();
    let binding = repeated.path_sets[0].bindings[0].clone();
    repeated.path_sets[0].bindings.push(binding);
    assert!(graph::validate_graph(&repeated, &catalog).is_err());
    let mut input = value(&catalog);
    second_hop(&mut input);
    for resource in input["resources"].as_array_mut().unwrap() {
        resource["queue"] = json!({"capacityBytes":0, "maxFrames":4096});
    }
    validate(input.clone(), &catalog).unwrap();
    input["resources"][1]["queue"]["maxFrames"] = json!(4097);
    rejects(input, &catalog, "resources");
}

#[test]
fn physics_binding_rejects_stale_versions_hashes_and_invalid_catalogs() {
    let mut catalog = catalog();
    let mut input = value(&catalog);
    input["physics"]["version"] = json!("other");
    rejects(input, &catalog, "physics.version");
    let mut input = value(&catalog);
    input["physics"]["sha256"] = json!("0".repeat(64));
    rejects(input, &catalog, "physics.sha256");
    let input = value(&catalog);
    catalog.profiles.push(catalog.profiles[0].clone());
    assert!(validate(input, &catalog).is_err());
}

#[test]
fn geometry_references_require_position_sources_without_resolving_board_bindings() {
    let catalog = catalog();
    let position = json!({"latMicrodegrees":0, "lonMicrodegrees":0, "altitudeMm":0});
    for (geometry, field, missing) in [
        (
            json!({"kind":"surface", "id":"g", "distanceId":"distance", "routeFactorPpm":1_300_000}),
            "distanceId",
            "geometries[0].distanceId",
        ),
        (
            json!({"kind":"slant", "id":"g", "groundNode":"a", "altitudeMm":550_000_000, "elevationMicrodegrees":45_000_000}),
            "groundNode",
            "geometries[0].groundNode",
        ),
        (
            json!({"kind":"chord", "id":"g", "fromNode":"a", "toNode":"b"}),
            "fromNode",
            "geometries[0].fromNode",
        ),
        (
            json!({"kind":"chord", "id":"g", "fromNode":"a", "toNode":"b"}),
            "toNode",
            "geometries[0].toNode",
        ),
    ] {
        let mut input = value(&catalog);
        input["nodes"][0]["position"] = position.clone();
        input["nodes"][1]["position"] = position.clone();
        input["geometries"][0] = geometry;
        validate(input.clone(), &catalog).unwrap();
        input["geometries"][0][field] = json!("missing");
        rejects(input, &catalog, missing);
    }
    for field in ["fromNode", "toNode"] {
        let mut input = value(&catalog);
        input["distances"][0] =
            json!({"kind":"greatCircle", "id":"distance", "fromNode":"a", "toNode":"b"});
        input["nodes"][0]["position"] = position.clone();
        input["nodes"][1]["position"] = position.clone();
        validate(input.clone(), &catalog).unwrap();
        input["distances"][0][field] = json!("missing");
        rejects(input, &catalog, &format!("distances[0].{field}"));
    }
    let mut input = value(&catalog);
    input["geometries"][0] = json!({"kind":"chord", "id":"g", "fromNode":"a", "toNode":"b"});
    rejects(input.clone(), &catalog, "geometries[0].fromNode");
    input["nodes"][0]["boardPartId"] = json!("boardA");
    rejects(input.clone(), &catalog, "geometries[0].toNode");
    input["nodes"][1]["boardPartId"] = json!("boardB");
    validate(input, &catalog).unwrap();
    let mut input = value(&catalog);
    input["geometries"][0] = json!({"kind":"slant", "id":"g", "groundNode":"a", "altitudeMm":550_000_000, "elevationMicrodegrees":45_000_000});
    rejects(input.clone(), &catalog, "geometries[0].groundNode");
    input["nodes"][0]["position"] = position;
    input["nodes"][0]["position"]["altitudeMm"] = json!(1);
    rejects(input, &catalog, "geometries[0].groundNode");
}

#[test]
fn chain_media_and_tower_nodes_cannot_silently_change() {
    let catalog = catalog();
    let mut input = value(&catalog);
    input["geometries"][0] = json!({"kind":"satelliteChain", "id":"g", "distanceId":"distance", "altitudeMm":550_000_000, "links":4, "zigzagPpm":1_000_000, "forwardPsPerSatellite":"1000"});
    rejects(input.clone(), &catalog, "segments[1].medium");
    input["segments"][1]["medium"] = json!("vacuum");
    validate(input.clone(), &catalog).unwrap();
    input["geometries"][0]["distanceId"] = json!("missing");
    rejects(input, &catalog, "geometries[0].distanceId");

    let mut input = value(&catalog);
    input["geometries"][0] =
        json!({"kind":"towerChain", "id":"g", "nodes":["a", "b"], "forwardPsPerTower":"1000"});
    for node in input["nodes"].as_array_mut().unwrap() {
        node["device"] = json!({"kind":"tower"});
        node["position"] = json!({"latMicrodegrees":0, "lonMicrodegrees":0, "altitudeMm":1000});
    }
    rejects(input.clone(), &catalog, "segments[1].medium");
    input["segments"][1]["medium"] = json!("air");
    validate(input.clone(), &catalog).unwrap();
    let mut invalid = input.clone();
    invalid["geometries"][0]["nodes"] = json!(["a", "a"]);
    assert!(serde_json::from_value::<PathSpec>(invalid).is_err());
    let mut invalid = input.clone();
    invalid["geometries"][0]["nodes"] = json!(["a", "missing"]);
    rejects(invalid, &catalog, "geometries[0].nodes[1]");
    let mut invalid = input.clone();
    invalid["nodes"][1]["device"] = json!({"kind":"endpoint"});
    rejects(invalid, &catalog, "geometries[0].nodes[1]");
    input["nodes"][1]
        .as_object_mut()
        .unwrap()
        .remove("position");
    rejects(input, &catalog, "geometries[0].nodes[1]");
}

#[test]
fn programmatic_values_cannot_bypass_wire_shape_bounds() {
    let catalog = catalog();
    let base: PathSpec = serde_json::from_value(value(&catalog)).unwrap();
    let mut invalid = Vec::new();
    let mut spec = base.clone();
    spec.schema = 2;
    invalid.push(spec);
    let mut spec = base.clone();
    spec.horizon_ps = cogore_content::Ps::new(0);
    invalid.push(spec);
    let mut spec = base.clone();
    spec.nodes.clear();
    invalid.push(spec);
    let mut spec = base.clone();
    spec.routes[0].segments.clear();
    invalid.push(spec);
    let mut spec = base.clone();
    if let PathResource::EthernetEgress {
        mtu_payload_bytes, ..
    } = &mut spec.resources[0]
    {
        *mtu_payload_bytes = 45;
    }
    invalid.push(spec);
    let mut spec = base.clone();
    if let PathResource::EthernetEgress { queue, .. } = &mut spec.resources[0] {
        queue.max_frames = 8193;
    }
    invalid.push(spec);
    let mut spec = base.clone();
    if let PathGeometry::Length { length_um, .. } = &mut spec.geometries[0] {
        *length_um = u64::MAX;
    }
    invalid.push(spec);
    for spec in invalid {
        assert_eq!(
            graph::validate_graph(&spec, &catalog).unwrap_err().path,
            "path"
        );
    }
}
