#![cfg(feature = "labs")]
//! Fixed board preparation only. Runtime, WASM and browser proof remain open.
use cogore_content::{
    BoardSnapshot, EthernetForward, HardwareProfile, Medium, PartCatalog, PartSpec, PhysicsCatalog,
    PropertyValue, canonicalize, path::*,
};
use cogore_sim::resources;
use cogore_sim::{geo, physical_timing};
use serde_json::{Value, json};
use std::collections::BTreeMap;

// This test includes the shared module but uses only its focused entry points.
#[allow(dead_code)]
#[path = "../src/labs/path/bind_board.rs"]
mod binding;
#[path = "../../content/src/path/validate_controls.rs"]
mod controls;
#[path = "../src/labs/path/compile_geometry.rs"]
mod geometry;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "../src/labs/path/part_map.rs"]
mod part_map;
use binding::*;
use part_map::*;

struct Fixture {
    parts: PartCatalog,
    physics: PhysicsCatalog,
    map: PathPartMap,
    spec: PathSpec,
    policy: FixedBoardPolicy,
}
impl Fixture {
    fn new() -> Self {
        let mut part: Value = serde_json::from_str(include_str!(
            "../../../packages/content/catalog/parts/host.gpu.h100.json"
        ))
        .unwrap();
        part["id"] = json!("part.endpoint");
        part["ports"] = json!([
            {"id":"out","dir":"out","protocols":["tcp"],"maxLinks":256,"defaultSide":"right"},
            {"id":"in","dir":"in","protocols":["tcp"],"maxLinks":256,"defaultSide":"left"}]);
        part["props"] = json!({"mode":{"type":"string","default":"fast","values":["fast","slow"],"editable":true},"altitudeMm":{"type":"number","default":0,"min":0,"max":1000000000000_u64,"integer":true,"editable":false}});
        let part: PartSpec = serde_json::from_value(part).unwrap();
        let parts = PartCatalog {
            version: "parts.1".into(),
            parts: BTreeMap::from([(part.id.clone(), part)]),
        };
        let mut physics: Value = serde_json::from_str(include_str!(
            "../../../packages/content/catalog/physics.json"
        ))
        .unwrap();
        physics["profiles"] = json!([
            {"kind":"ethernetPort","id":"eth.fast","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"source"}},
            {"kind":"ethernetPort","id":"eth.slow","rateBps":100000000000_u64,"fixedPs":"10","forward":{"kind":"source"}},
            {"kind":"stack","id":"stack.kernel","mode":"kernel","sendPs":"6250000","receivePs":"6250000"},
            {"kind":"stack","id":"stack.bypass","mode":"bypass","sendPs":"2500000","receivePs":"2500000"},
            {"kind":"deviceDelay","id":"device","fixedPs":"100000"}]);
        let physics: PhysicsCatalog = serde_json::from_value(physics).unwrap();
        let case = |value: &str, profile: &str| {
            json!({"value":value,"configuration":{"ports":[
            {"portId":"out","egress":{"kind":"ethernet","profileId":profile,"mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}},
            {"portId":"in","receive":"ethernet"}],"delays":[
                {"slotId":"send","action":{"kind":"stack","profileId":"stack.kernel","direction":"send"}},
                {"slotId":"receive","action":{"kind":"stack","profileId":"stack.kernel","direction":"receive"}},
                {"slotId":"read","action":{"kind":"device","profileId":"device"}}]}})
        };
        let map:PathPartMap=serde_json::from_value(json!({"schema":1,"version":"map.1",
            "partCatalog":{"version":"parts.1","sha256":digest(b"cogore/path/parts/v1\0",&parts).unwrap()},
            "physics":{"version":physics.version,"sha256":physics_catalog_hash(&physics).unwrap()},"parts":[
            {"partType":"part.endpoint","availability":"shared","deviceKind":"endpoint",
                "configuration":{"kind":"property","key":"mode","cases":[case("fast","eth.fast"),case("slow","eth.slow")]},
                "altitude":{"kind":"property","key":"altitudeMm"}}]})).unwrap();
        let spec:PathSpec=serde_json::from_value(json!({"kind":"path","schema":1,"physics":map.physics,
            "horizonPs":"1000000000","nodes":[{"id":"a","boardPartId":"part_a","device":{"kind":"endpoint"}},
                {"id":"b","boardPartId":"part_b","device":{"kind":"endpoint"}}],
            "distances":[{"kind":"literal","id":"distance","distanceUm":1000000}],
            "geometries":[{"kind":"surface","id":"line","distanceId":"distance","routeFactorPpm":1000000}],
            "resources":[{"kind":"ethernetEgress","id":"egress","ownerNode":"a","port":"out","profileId":"eth.fast","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}],
            "segments":[{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"egress","geometryId":"line","medium":"vacuum","boardConnectionId":"edge"}],
            "routes":[{"id":"route","segments":["wire"]}],"pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"route"}]}],
            "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"payload","bytes":1500},"releasePs":"0"},
            "controls":[{"kind":"profile","id":"rate","target":{"kind":"resource","resourceId":"egress"},"allowedProfileIds":["eth.fast","eth.slow"]},
                {"kind":"distance","id":"length","distanceId":"distance","minUm":1000000,"maxUm":3000000,"stepUm":1000000}]})).unwrap();
        let board:BoardSnapshot=serde_json::from_value(json!({"schema":1,"catalogVersion":"parts.1","priceTable":"2026-10",
            "parts":[{"id":"part_a","type":"part.endpoint","props":{"lat":0,"lon":0}},{"id":"part_b","type":"part.endpoint","props":{"lat":0,"lon":1}}],
            "connections":[{"id":"edge","from":{"node":"part_a","port":"out"},"to":{"node":"part_b","port":"in"},"protocol":"tcp","medium":"vacuum","lengthM":1,"dir":"one","tls":false}],"zones":[]})).unwrap();
        let policy = FixedBoardPolicy {
            schema: 1,
            kind: FixedPolicyKind::FixedTopology,
            baseline: canonicalize(&board, &parts).unwrap(),
            delay_owners: vec![],
            connections: vec![ConnectionBinding {
                connection_id: PathId::new("edge").unwrap(),
                segment_id: PathId::new("wire").unwrap(),
                length: LengthPolicy::Explicit,
            }],
            control_mirrors: vec![
                ControlMirror::Configuration {
                    control_id: PathId::new("rate").unwrap(),
                    part_ids: vec![PathId::new("part_a").unwrap()],
                },
                ControlMirror::Length {
                    control_id: PathId::new("length").unwrap(),
                    connection_ids: vec![PathId::new("edge").unwrap()],
                },
            ],
            free_props: vec![],
        };
        Self {
            parts,
            physics,
            map,
            spec,
            policy,
        }
    }
    fn rebind(&mut self) {
        self.map.part_catalog.sha256 =
            PhysicsHash::new(digest(b"cogore/path/parts/v1\0", &self.parts).unwrap()).unwrap();
    }
    fn trusted(&self) -> Result<TrustedPathLevel, PathError> {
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
        )?;
        TrustedPathLevel::new(&self.spec, &self.policy, map)
    }
    fn run(
        &self,
        board: &BoardSnapshot,
        selection: &PathSelection,
    ) -> Result<CheckedPathDesign, PathError> {
        let trusted = self.trusted()?;
        let prepared = prepare_fixed_board(&trusted, board, selection)?;
        graph::validate_graph(prepared.resolved(), trusted.physics())?;
        let geometry =
            geometry::compile_geometry(prepared.resolved(), trusted.physics(), &BTreeMap::new())?;
        check_compiled_bindings(prepared, &geometry)
    }
    fn spec_edit(&mut self, edit: impl FnOnce(&mut Value)) {
        let mut value = serde_json::to_value(&self.spec).unwrap();
        edit(&mut value);
        self.spec = serde_json::from_value(value).unwrap();
    }
}
fn selection(value: Value) -> PathSelection {
    serde_json::from_value(json!({"controls":value})).unwrap()
}
fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}

#[test]
fn independent_fixed_board_record_and_source_bytes_match() {
    let f = Fixture::new();
    let before = serde_json::to_vec(&f.spec).unwrap();
    let checked = f
        .run(&f.policy.baseline, &PathSelection::default())
        .unwrap();
    let prepared = checked.prepared();
    assert_eq!(serde_json::to_vec(prepared.source()).unwrap(), before);
    assert_eq!(
        prepared.resolved().nodes[1].position,
        Some(Position {
            lat_microdegrees: 0,
            lon_microdegrees: 1000000,
            altitude_mm: 0
        })
    );
    assert_eq!(prepared.board(), &f.policy.baseline);
    assert_eq!(prepared.binding_identity().0.as_str(), "map.1");
    let physical =
        geometry::compile_geometry(prepared.resolved(), &f.physics, &BTreeMap::new()).unwrap();
    assert_eq!(physical.geometries[&id("line")].legs[0].get(), 1_000_000);
    assert_eq!(physical.wires[&id("wire")].propagation_ps.get(), 3336);
}

#[test]
fn layout_changes_survive_without_changing_physical_positions() {
    let f = Fixture::new();
    let old = f
        .run(&f.policy.baseline, &PathSelection::default())
        .unwrap();
    let mut board = f.policy.baseline.clone();
    board.parts[0].x = 123.456789;
    board.parts[1].y = -40.0;
    let changed = f.run(&board, &PathSelection::default()).unwrap();
    assert_eq!(changed.prepared().resolved(), old.prepared().resolved());
    assert_ne!(
        canonical_bytes(changed.prepared().board()).unwrap(),
        canonical_bytes(old.prepared().board()).unwrap()
    );
}

#[test]
fn removed_added_reused_and_reversed_connections_reject() {
    let f = Fixture::new();
    for mutation in 0..11 {
        let mut board = f.policy.baseline.clone();
        match mutation {
            0 => board.connections.clear(),
            1 => {
                let mut extra = board.connections[0].clone();
                extra.id = "extra".into();
                board.connections.push(extra);
            }
            2 => board.connections[0].id = "other".into(),
            3 => {
                let connection = &mut board.connections[0];
                std::mem::swap(&mut connection.from, &mut connection.to);
            }
            4 => board.connections[0].from.port = "in".into(),
            5 => board.connections[0].to.port = "out".into(),
            6 => board.connections[0].cut = true,
            7 => board.connections[0].dir = cogore_content::Direction::Both,
            8 => board.connections[0].tls = true,
            9 => board.connections[0].loss = 0.1,
            _ => board.connections[0].retries = 1,
        };
        assert!(
            f.run(&board, &PathSelection::default()).is_err(),
            "{mutation}"
        );
    }
}

#[test]
fn invalid_trusted_edge_settings_fail_too() {
    for mutation in 0..5 {
        let mut f = Fixture::new();
        match mutation {
            0 => {
                f.policy.baseline.connections[0].bandwidth =
                    cogore_content::AutoOrNumber::Number(400.0)
            }
            1 => {
                f.policy.baseline.connections[0].latency = cogore_content::AutoOrNumber::Number(0.0)
            }
            2 => f.policy.baseline.connections[0].dir = cogore_content::Direction::Both,
            3 => f.policy.baseline.connections[0].cut = true,
            _ => f.policy.baseline.connections[0].tls = true,
        };
        assert!(f.trusted().is_err(), "{mutation}");
    }
}

#[test]
fn fixed_parts_zones_and_properties_cannot_change() {
    let f = Fixture::new();
    for mutation in 0..7 {
        let mut board = f.policy.baseline.clone();
        match mutation {
            0 => {
                board.parts.remove(1);
            }
            1 => board.parts[0].id = "new".into(),
            2 => board.parts[0].part_type = "host.gpu.h100".into(),
            3 => {
                board.parts[1]
                    .props
                    .insert("mode".into(), PropertyValue::Text("slow".into()));
            }
            4 => {
                board.parts[0]
                    .props
                    .insert("lat".into(), PropertyValue::Number(2.0));
            }
            5 => board.price_table = "other".into(),
            _ => board.catalog_version = "stale".into(),
        };
        assert!(
            f.run(&board, &PathSelection::default()).is_err(),
            "{mutation}"
        );
    }
}

#[test]
fn profile_control_needs_exact_board_mirror_in_both_directions() {
    let f = Fixture::new();
    let edit = selection(json!([{"kind":"profile","controlId":"rate","profileId":"eth.slow"}]));
    let mut board = f.policy.baseline.clone();
    board.parts[0]
        .props
        .insert("mode".into(), PropertyValue::Text("slow".into()));
    assert!(f.run(&board, &edit).is_ok());
    assert!(f.run(&board, &PathSelection::default()).is_err());
    assert!(f.run(&f.policy.baseline, &edit).is_err());
    board.parts[1]
        .props
        .insert("mode".into(), PropertyValue::Text("slow".into()));
    assert!(f.run(&board, &edit).is_err());
}

#[test]
fn distance_controls_need_exact_micrometer_lengths() {
    let f = Fixture::new();
    let edit = selection(json!([{"kind":"distance","controlId":"length","valueUm":2000000}]));
    let mut board = f.policy.baseline.clone();
    board.connections[0].length_m = Some(2.0);
    assert!(f.run(&board, &edit).is_ok());
    assert!(f.run(&board, &PathSelection::default()).is_err());
    for length in [1.999999, 2.000001, 2.0000001] {
        board.connections[0].length_m = Some(length);
        assert!(f.run(&board, &edit).is_err(), "{length}");
    }
    board.connections[0].length_m = Some(2.0);
    board.connections[0].medium = Some(cogore_content::Medium::Smf);
    assert!(f.run(&board, &edit).is_err());
}

#[test]
fn geometry_owned_length_has_no_second_source() {
    let mut f = Fixture::new();
    f.policy.connections[0].length = LengthPolicy::Geometry;
    f.policy.baseline.connections[0].length_m = None;
    f.policy
        .control_mirrors
        .retain(|mirror| !matches!(mirror, ControlMirror::Length { .. }));
    assert!(
        f.run(
            &f.policy.baseline,
            &selection(json!([{"kind":"distance","controlId":"length","valueUm":2000000}]))
        )
        .is_ok()
    );
    for length in [1.0, 2.0] {
        let mut board = f.policy.baseline.clone();
        board.connections[0].length_m = Some(length);
        assert!(f.run(&board, &PathSelection::default()).is_err());
    }
}

#[test]
fn aliases_unbound_resources_wrong_devices_and_owner_ports_reject() {
    for mutation in 0..6 {
        let mut f = Fixture::new();
        f.spec_edit(|spec| match mutation {
            0 => spec["nodes"][1]["boardPartId"] = json!("part_a"),
            1 => {
                spec["nodes"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("boardPartId");
            }
            2 => spec["nodes"][0]["device"] = json!({"kind":"switch"}),
            3 => spec["resources"][0]["port"] = json!("in"),
            4 => {
                let mut resource = spec["resources"][0].clone();
                resource["id"] = json!("duplicate");
                spec["resources"].as_array_mut().unwrap().push(resource);
            }
            _ => spec["resources"][0]["queue"]["maxFrames"] = json!(5),
        });
        assert!(f.trusted().is_err(), "{mutation}");
    }
}

#[test]
fn unused_alternate_edges_and_separate_reverse_direction_stay_bound() {
    let mut f = Fixture::new();
    let mut edge = f.policy.baseline.connections[0].clone();
    edge.id = "reverse".into();
    edge.from.node = "part_b".into();
    edge.to.node = "part_a".into();
    f.policy.baseline.connections.push(edge);
    f.policy.connections.push(ConnectionBinding {
        connection_id: id("reverse"),
        segment_id: id("back"),
        length: LengthPolicy::Explicit,
    });
    f.spec_edit(|spec| {
        let mut resource = spec["resources"][0].clone();
        resource["id"] = json!("return");
        resource["ownerNode"] = json!("b");
        spec["resources"].as_array_mut().unwrap().push(resource);
        let mut segment = spec["segments"][0].clone();
        segment["id"] = json!("back");
        segment["from"] = json!("b");
        segment["to"] = json!("a");
        segment["resourceId"] = json!("return");
        segment["boardConnectionId"] = json!("reverse");
        spec["segments"].as_array_mut().unwrap().push(segment);
    });
    f.policy.baseline = canonicalize(&f.policy.baseline, &f.parts).unwrap();
    if let ControlMirror::Length { connection_ids, .. } = &mut f.policy.control_mirrors[1] {
        connection_ids.push(id("reverse"));
    }
    assert!(f.trusted().is_ok());
    let mut board = f.policy.baseline.clone();
    board.connections.pop();
    assert!(f.run(&board, &PathSelection::default()).is_err());
    f.policy.baseline.connections[1].medium = Some(cogore_content::Medium::Smf);
    assert!(f.trusted().is_err());
}

#[test]
fn canonical_positions_preserve_negative_half_rule_and_seam() {
    for (lat, lon, expected_lat, expected_lon) in [
        (-0.0000005, -0.0000015, 0, -1),
        (-90.0, 180.0, -90000000, -180000000),
        (90.0, -180.0, 90000000, -180000000),
    ] {
        let mut f = Fixture::new();
        f.policy.baseline.parts[0]
            .props
            .insert("lat".into(), PropertyValue::Number(lat));
        f.policy.baseline.parts[0]
            .props
            .insert("lon".into(), PropertyValue::Number(lon));
        let raw = f.policy.baseline.clone();
        f.policy.baseline = canonicalize(&raw, &f.parts).unwrap();
        let checked = f.run(&raw, &PathSelection::default()).unwrap();
        let position = checked.prepared().resolved().nodes[0]
            .position
            .as_ref()
            .unwrap();
        assert_eq!(
            (position.lat_microdegrees, position.lon_microdegrees),
            (expected_lat, expected_lon)
        );
    }
}

#[test]
fn raw_altitude_rejects_invalid_values_before_rounding() {
    let f = Fixture::new();
    for altitude in [
        -0.0,
        0.0000001,
        -1.0,
        1_000_000_000_001.0,
        f64::NAN,
        f64::INFINITY,
    ] {
        let mut board = f.policy.baseline.clone();
        board.parts[0]
            .props
            .insert("altitudeMm".into(), PropertyValue::Number(altitude));
        assert!(
            f.run(&board, &PathSelection::default()).is_err(),
            "{altitude}"
        );
    }
    for altitude in [0.0, 35_786_000_000.0, 1_000_000_000_000.0] {
        let mut f = Fixture::new();
        f.policy.baseline.parts[0]
            .props
            .insert("altitudeMm".into(), PropertyValue::Number(altitude));
        let checked = f
            .run(&f.policy.baseline, &PathSelection::default())
            .unwrap();
        assert_eq!(
            checked.prepared().resolved().nodes[0]
                .position
                .as_ref()
                .unwrap()
                .altitude_mm,
            altitude as u64
        );
    }
}

#[test]
fn authored_position_fallback_survives_default_fill_and_save_reload() {
    let mut f = Fixture::new();
    f.policy.baseline.parts[0].props.remove("lat");
    f.policy.baseline.parts[0].props.remove("lon");
    f.spec.nodes[0].position = Some(Position {
        lat_microdegrees: 10,
        lon_microdegrees: 20,
        altitude_mm: 3000,
    });
    let saved = f.policy.baseline.clone();
    assert!(f.run(&saved, &PathSelection::default()).is_ok());
    let mut absent = saved.clone();
    absent.parts[0].props.remove("altitudeMm");
    let checked = f.run(&absent, &PathSelection::default()).unwrap();
    assert_eq!(
        checked.prepared().resolved().nodes[0].position,
        f.spec.nodes[0].position
    );
    let reloaded: BoardSnapshot =
        serde_json::from_slice(&serde_json::to_vec(checked.prepared().board()).unwrap()).unwrap();
    assert!(f.run(&reloaded, &PathSelection::default()).is_ok());
    for altitude in [1.0, 3000.0, -0.0, 0.0000001] {
        let mut bad = absent.clone();
        bad.parts[0]
            .props
            .insert("altitudeMm".into(), PropertyValue::Number(altitude));
        assert!(f.run(&bad, &PathSelection::default()).is_err());
    }
    f.policy.baseline.parts[0]
        .props
        .insert("altitudeMm".into(), PropertyValue::Number(3000.0));
    assert!(f.trusted().is_err());
}

#[test]
fn incomplete_or_dual_position_sources_reject_even_when_unused() {
    let mut f = Fixture::new();
    f.spec.nodes[1].position = Some(Position {
        lat_microdegrees: 0,
        lon_microdegrees: 0,
        altitude_mm: 0,
    });
    assert!(f.trusted().is_err());
    let f = Fixture::new();
    for mutation in 0..4 {
        let mut board = f.policy.baseline.clone();
        match mutation {
            0 => {
                board.parts[1].props.remove("lon");
            }
            1 => {
                board.parts[1]
                    .props
                    .insert("lat".into(), PropertyValue::Number(90.1));
            }
            2 => {
                board.parts[1]
                    .props
                    .insert("lon".into(), PropertyValue::Number(f64::NAN));
            }
            _ => {
                board.parts[1]
                    .props
                    .insert("lat".into(), PropertyValue::Text("0".into()));
            }
        };
        assert!(f.run(&board, &PathSelection::default()).is_err());
    }
}

#[test]
fn shared_geometry_reference_nodes_need_not_be_transfer_endpoints() {
    let mut f = Fixture::new();
    f.policy.connections[0].length = LengthPolicy::Geometry;
    f.policy.baseline.connections[0].length_m = None;
    f.policy
        .control_mirrors
        .retain(|mirror| !matches!(mirror, ControlMirror::Length { .. }));
    f.spec
        .controls
        .retain(|control| !matches!(control, PathControl::Distance { .. }));
    f.spec_edit(|spec|{spec["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"ref_a","device":{"kind":"city"},"position":{"latMicrodegrees":0,"lonMicrodegrees":0,"altitudeMm":0}}),
        json!({"id":"ref_b","device":{"kind":"city"},"position":{"latMicrodegrees":0,"lonMicrodegrees":1000000,"altitudeMm":0}})]);
        spec["distances"][0]=json!({"kind":"greatCircle","id":"distance","fromNode":"ref_a","toNode":"ref_b"});});
    assert!(f.trusted().is_ok());
}

#[test]
fn every_delay_has_its_exact_selected_slot_and_directional_owner() {
    let mut f = Fixture::new();
    f.spec_edit(|spec|{spec["segments"].as_array_mut().unwrap().insert(0,json!({"kind":"delay","id":"send","from":"a","to":"a","delay":{"kind":"stack","profileId":"stack.kernel","direction":"send"}}));spec["routes"][0]["segments"]=json!(["send","wire"]);});
    f.policy.delay_owners.push(DelayOwner {
        segment_id: id("send"),
        part_id: id("part_a"),
        slot_id: id("send"),
    });
    assert!(f.trusted().is_ok());
    for mutation in 0..4 {
        let mut policy = f.policy.clone();
        match mutation {
            0 => policy.delay_owners.clear(),
            1 => policy.delay_owners[0].part_id = id("part_b"),
            2 => policy.delay_owners[0].slot_id = id("receive"),
            _ => policy.delay_owners.push(policy.delay_owners[0].clone()),
        };
        let old = std::mem::replace(&mut f.policy, policy);
        assert!(f.trusted().is_err());
        f.policy = old;
    }
}

#[test]
fn delay_only_bound_metal_actions_create_no_connections_or_resources() {
    let mut f = Fixture::new();
    f.spec_edit(|spec|{spec["nodes"].as_array_mut().unwrap().truncate(1);spec["resources"]=json!([]);spec["segments"]=json!([
        {"kind":"delay","id":"read1","from":"a","to":"a","delay":{"kind":"device","profileId":"device"}},
        {"kind":"delay","id":"read2","from":"a","to":"a","delay":{"kind":"device","profileId":"device"}}]);spec["routes"][0]["segments"]=json!(["read1","read2"]);spec["workload"]["message"]=json!({"kind":"raw","bytes":1});spec["controls"]=json!([]);});
    f.policy.baseline.parts.truncate(1);
    f.policy.baseline.connections.clear();
    f.policy.connections.clear();
    f.policy.control_mirrors.clear();
    f.policy.delay_owners = vec![
        DelayOwner {
            segment_id: id("read1"),
            part_id: id("part_a"),
            slot_id: id("read"),
        },
        DelayOwner {
            segment_id: id("read2"),
            part_id: id("part_a"),
            slot_id: id("read"),
        },
    ];
    let checked = f
        .run(&f.policy.baseline, &PathSelection::default())
        .unwrap();
    assert_eq!(checked.prepared().resolved().segments.len(), 2);
    assert!(checked.prepared().resolved().resources.is_empty());
    assert!(checked.prepared().board().connections.is_empty());
}

#[test]
fn exact_zone_bound_and_fixed_zone_fields_are_checked() {
    let mut f = Fixture::new();
    for index in 0..256 {
        f.policy.baseline.zones.push(serde_json::from_value(json!({"id":format!("zone{index:03}"),"type":"zone.rack","x":0,"y":0,"w":100,"h":100})).unwrap());
    }
    f.policy.baseline = canonicalize(&f.policy.baseline, &f.parts).unwrap();
    assert!(f.trusted().is_ok());
    let mut board = f.policy.baseline.clone();
    board.zones[0].x = 10.0;
    board.zones[0].w = 200.0;
    assert!(f.run(&board, &PathSelection::default()).is_ok());
    board.zones[0].locked = true;
    assert!(f.run(&board, &PathSelection::default()).is_err());
    board = f.policy.baseline.clone();
    let mut extra = board.zones[0].clone();
    extra.id = "zone256".into();
    board.zones.push(extra.clone());
    assert!(f.run(&board, &PathSelection::default()).is_err());
    f.policy.baseline.zones.push(extra);
    assert!(f.trusted().is_err());
}

#[test]
fn invalid_policy_mirrors_and_coverage_cannot_authorize_edits() {
    for mutation in 0..6 {
        let mut f = Fixture::new();
        match mutation {
            0 => f.policy.connections.clear(),
            1 => f.policy.connections[0].segment_id = id("absent"),
            2 => {
                if let ControlMirror::Configuration { part_ids, .. } =
                    &mut f.policy.control_mirrors[0]
                {
                    *part_ids = vec![id("part_b")];
                }
            }
            3 => {
                if let ControlMirror::Length { connection_ids, .. } =
                    &mut f.policy.control_mirrors[1]
                {
                    connection_ids.clear();
                }
            }
            4 => f
                .policy
                .control_mirrors
                .push(f.policy.control_mirrors[0].clone()),
            _ => {
                if let cogore_content::PropertySpec::String { editable, .. } = f
                    .parts
                    .parts
                    .get_mut("part.endpoint")
                    .unwrap()
                    .props
                    .get_mut("mode")
                    .unwrap()
                {
                    *editable = false;
                }
                f.rebind();
            }
        }
        assert!(f.trusted().is_err(), "{mutation}");
    }
}

#[test]
fn final_geometry_mismatch_keeps_caller_bytes_unchanged() {
    let f = Fixture::new();
    let mut board = f.policy.baseline.clone();
    board.parts[0]
        .props
        .insert("mode".into(), PropertyValue::Text("slow".into()));
    board.connections[0].length_m = Some(2.000001);
    let edit = selection(
        json!([{"kind":"profile","controlId":"rate","profileId":"eth.slow"},{"kind":"distance","controlId":"length","valueUm":2000000}]),
    );
    let before = (
        serde_json::to_vec(&board).unwrap(),
        serde_json::to_vec(&edit).unwrap(),
        serde_json::to_vec(&f.spec).unwrap(),
        serde_json::to_vec(&f.policy).unwrap(),
    );
    assert!(f.run(&board, &edit).is_err());
    assert_eq!(
        before,
        (
            serde_json::to_vec(&board).unwrap(),
            serde_json::to_vec(&edit).unwrap(),
            serde_json::to_vec(&f.spec).unwrap(),
            serde_json::to_vec(&f.policy).unwrap()
        )
    );
}

#[test]
fn an_unbound_geometry_gpu_cannot_add_hidden_compute_capacity() {
    let mut f = Fixture::new();
    f.spec_edit(|spec| {
        spec["nodes"].as_array_mut().unwrap().push(json!({"id":"hidden","device":{"kind":"gpu","profileId":"unmapped"},"position":{"latMicrodegrees":0,"lonMicrodegrees":0,"altitudeMm":0}}));
        spec["distances"].as_array_mut().unwrap().push(json!({"kind":"greatCircle","id":"unused","fromNode":"hidden","toNode":"a"}));
        spec["workload"]=json!({"kind":"pipeline","stages":[{"id":"stage","compute":{"kind":"gpuDecode","participants":["hidden"],"precision":"fp16","weightBytesPerParticipant":0,"operationsPerParticipant":"0"}}],"microbatches":1,"firstReleasePs":"0"});
    });
    assert!(f.trusted().unwrap_err().message.contains("pure geometry"));
}

#[test]
fn ambiguous_unused_slot_changes_cannot_bypass_empty_selection() {
    let mut f = Fixture::new();
    if let cogore_content::PropertySpec::String { values, .. } = f
        .parts
        .parts
        .get_mut("part.endpoint")
        .unwrap()
        .props
        .get_mut("mode")
        .unwrap()
    {
        values.push("shadow".into());
    }
    if let ConfigurationSource::Property { cases, .. } = &mut f.map.parts[0].configuration {
        let mut shadow = cases[0].clone();
        shadow.value = "shadow".into();
        shadow.configuration.delays[0].action = DelayAction::Stack {
            profile_id: ProfileId::new("stack.bypass").unwrap(),
            direction: StackDirection::Send,
        };
        cases.push(shadow);
    }
    f.rebind();
    assert!(
        f.trusted()
            .unwrap_err()
            .message
            .contains("exactly one configuration")
    );
    let mut board = f.policy.baseline.clone();
    board.parts[0]
        .props
        .insert("mode".into(), PropertyValue::Text("shadow".into()));
    assert!(
        f.run(&board, &PathSelection::default())
            .unwrap_err()
            .message
            .contains("exactly one configuration")
    );
}

#[test]
fn a_permitted_profile_needs_one_case_with_the_exact_target_settings() {
    let mut f = Fixture::new();
    if let ConfigurationSource::Property { cases, .. } = &mut f.map.parts[0].configuration
        && let Some(EgressBinding::Ethernet { queue, .. }) =
            &mut cases[1].configuration.ports[0].egress
    {
        queue.max_frames = 5;
    }
    assert!(
        f.trusted()
            .unwrap_err()
            .message
            .contains("exactly one configuration")
    );
}

#[test]
fn pcie_bus_binds_declared_ports_and_rejects_wire_fields() {
    let mut f = Fixture::new();
    let mut physics = serde_json::to_value(&f.physics).unwrap();
    physics["profiles"].as_array_mut().unwrap().push(json!({"kind":"pcie","id":"pcie","generation":"gen5","laneRateBps":32000000000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"100"}));
    f.physics = serde_json::from_value(physics).unwrap();
    f.map.physics.sha256 = PhysicsHash::new(physics_catalog_hash(&f.physics).unwrap()).unwrap();
    f.spec.physics = f.map.physics.clone();
    if let ConfigurationSource::Property { cases, .. } = &mut f.map.parts[0].configuration {
        for case in cases {
            case.configuration.ports[0].egress = Some(EgressBinding::Pcie {
                profile_id: ProfileId::new("pcie").unwrap(),
                lanes: 16,
                queue: QueueLimit {
                    capacity_bytes: 4096,
                    max_frames: 4,
                },
            });
            case.configuration.ports[1].receive = Some(Framing::Pcie);
        }
    }
    f.spec_edit(|spec|{spec["resources"][0]=json!({"kind":"pcieEgress","id":"egress","ownerNode":"a","port":"out","profileId":"pcie","lanes":16,"queue":{"capacityBytes":4096,"maxFrames":4}});
        spec["segments"][0]=json!({"kind":"bus","id":"wire","from":"a","to":"b","resourceId":"egress","boardConnectionId":"edge"});spec["controls"]=json!([]);spec["workload"]["message"]=json!({"kind":"raw","bytes":1500});});
    f.policy.control_mirrors.clear();
    f.policy.connections[0].length = LengthPolicy::Geometry;
    f.policy.baseline.connections[0].medium = None;
    f.policy.baseline.connections[0].length_m = None;
    assert!(f.trusted().is_ok());
    f.policy.baseline.connections[0].length_m = Some(0.0);
    assert!(f.trusted().is_err());
    f.policy.baseline.connections[0].length_m = None;
    f.policy.baseline.connections[0].medium = Some(cogore_content::Medium::Vacuum);
    assert!(f.trusted().is_err());
}

#[test]
fn invalid_unused_geometry_rejects_before_binding_is_issued() {
    let mut f = Fixture::new();
    f.spec_edit(|spec| {
        spec["geometries"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"chord","id":"obstructed","fromNode":"a","toNode":"b"}))
    });
    assert!(f.trusted().is_err());
}

#[test]
fn bound_gpu_and_switch_use_exact_map_records() {
    let mut f = Fixture::new();
    let mut physics = serde_json::to_value(&f.physics).unwrap();
    physics["profiles"].as_array_mut().unwrap().push(json!({"kind":"gpu","id":"gpu","hbmCapacityBytes":80000000000_u64,"hbmBytesPerSecond":3350000000000_u64,"peerBytesPerSecond":450000000000_u64,"peerTotalBytesPerSecond":900000000000_u64,"transferFixedPs":"3000000","precisions":[{"precision":"fp16","operationsPerSecond":1000000000000_u64}]}));
    f.physics = serde_json::from_value(physics).unwrap();
    f.map.physics.sha256 = PhysicsHash::new(physics_catalog_hash(&f.physics).unwrap()).unwrap();
    f.spec.physics = f.map.physics.clone();
    let mut gpu_part = f.parts.parts["part.endpoint"].clone();
    gpu_part.id = "part.gpu".into();
    f.parts.parts.insert(gpu_part.id.clone(), gpu_part);
    let mut switch_part = f.parts.parts["part.endpoint"].clone();
    switch_part.id = "part.switch".into();
    f.parts.parts.insert(switch_part.id.clone(), switch_part);
    let mut gpu_map = f.map.parts[0].clone();
    gpu_map.part_type = ProfileId::new("part.gpu").unwrap();
    gpu_map.device_kind = DeviceKind::Gpu;
    if let ConfigurationSource::Property { cases, .. } = &mut gpu_map.configuration {
        for case in cases {
            case.configuration.gpu_profile_id = Some(ProfileId::new("gpu").unwrap());
        }
    }
    let mut switch_map = f.map.parts[0].clone();
    switch_map.part_type = ProfileId::new("part.switch").unwrap();
    switch_map.device_kind = DeviceKind::Switch;
    f.map.parts.extend([gpu_map, switch_map]);
    f.policy.baseline.parts[0].part_type = "part.gpu".into();
    f.policy.baseline.parts[1].part_type = "part.switch".into();
    f.spec.nodes[0].device = NodeDevice::Gpu {
        profile_id: ProfileId::new("gpu").unwrap(),
    };
    f.spec.nodes[1].device = NodeDevice::Switch {};
    f.rebind();
    let checked = f
        .run(&f.policy.baseline, &PathSelection::default())
        .unwrap();
    assert!(
        matches!(&checked.prepared().resolved().nodes[0].device,NodeDevice::Gpu{profile_id} if profile_id.as_str()=="gpu")
    );
    assert_eq!(
        checked.prepared().resolved().nodes[1].device,
        NodeDevice::Switch {}
    );
    f.spec.nodes[0].device = NodeDevice::Gpu {
        profile_id: ProfileId::new("other").unwrap(),
    };
    assert!(f.trusted().unwrap_err().message.contains("GPU profile"));
}

#[test]
fn a_grouped_delay_selection_requires_all_owner_mirrors() {
    let mut f = Fixture::new();
    if let ConfigurationSource::Property { cases, .. } = &mut f.map.parts[0].configuration {
        cases[1].configuration.ports = cases[0].configuration.ports.clone();
        for slot in &mut cases[1].configuration.delays {
            if let DelayAction::Stack { profile_id, .. } = &mut slot.action {
                *profile_id = ProfileId::new("stack.bypass").unwrap();
            }
        }
    }
    f.spec_edit(|spec|{spec["segments"]=json!([
        {"kind":"delay","id":"send","from":"a","to":"a","delay":{"kind":"stack","profileId":"stack.kernel","direction":"send"}},
        spec["segments"][0].clone(),
        {"kind":"delay","id":"receive","from":"b","to":"b","delay":{"kind":"stack","profileId":"stack.kernel","direction":"receive"}}]);
        spec["routes"][0]["segments"]=json!(["send","wire","receive"]);spec["controls"]=json!([{"kind":"profile","id":"stack","target":{"kind":"delay","segmentIds":["send","receive"]},"allowedProfileIds":["stack.kernel","stack.bypass"]}]);});
    f.policy.delay_owners = vec![
        DelayOwner {
            segment_id: id("send"),
            part_id: id("part_a"),
            slot_id: id("send"),
        },
        DelayOwner {
            segment_id: id("receive"),
            part_id: id("part_b"),
            slot_id: id("receive"),
        },
    ];
    f.policy.control_mirrors = vec![ControlMirror::Configuration {
        control_id: id("stack"),
        part_ids: vec![id("part_a"), id("part_b")],
    }];
    let selected =
        selection(json!([{"kind":"profile","controlId":"stack","profileId":"stack.bypass"}]));
    let mut board = f.policy.baseline.clone();
    for part in &mut board.parts {
        part.props
            .insert("mode".into(), PropertyValue::Text("slow".into()));
    }
    assert!(f.run(&board, &selected).is_ok());
    board.parts[1]
        .props
        .insert("mode".into(), PropertyValue::Text("fast".into()));
    assert!(f.run(&board, &selected).is_err());
    assert!(f.run(&board, &PathSelection::default()).is_err());
}

#[test]
fn a_selected_route_reuses_one_declared_transfer_and_physical_resource() {
    let mut f = Fixture::new();
    f.spec_edit(|spec| {
        spec["routes"].as_array_mut().unwrap().push(json!({"id":"other","segments":["wire"]}));
        spec["controls"].as_array_mut().unwrap().push(json!({"kind":"route","id":"route","pathSetId":"main","slot":"send","allowedRouteIds":["route","other"]}));
    });
    graph::validate_graph(&f.spec, &f.physics).unwrap();
    let selected = selection(json!([{"kind":"route","controlId":"route","routeId":"other"}]));
    let checked = f.run(&f.policy.baseline, &selected).unwrap();
    assert_eq!(checked.prepared().resolved().resources.len(), 1);
    assert_eq!(
        checked.prepared().resolved().path_sets[0].bindings[0].route_id,
        id("other")
    );
    let mut board = f.policy.baseline.clone();
    board
        .connections
        .retain(|connection| connection.id != "edge");
    assert!(f.run(&board, &selected).is_err());
}

#[test]
fn explicit_chain_length_uses_the_sum_of_independently_rounded_legs() {
    let mut f = Fixture::new();
    f.policy.control_mirrors.clear();
    f.spec.controls.clear();
    f.spec_edit(|spec|{spec["distances"][0]["distanceUm"]=json!(500000000000_u64);spec["geometries"][0]=json!({"kind":"satelliteChain","id":"line","distanceId":"distance","altitudeMm":550000000,"links":5,"zigzagPpm":1000000,"forwardPsPerSatellite":"0"});});
    // These literal leg values are the approved independent geometry check.
    let expected = [
        550000000000_u64,
        108631752531,
        108631752531,
        108631752531,
        108631752531,
        108631752531,
        550000000000,
    ];
    f.policy.baseline.connections[0].length_m = Some(1_643_158.762655);
    let checked = f
        .run(&f.policy.baseline, &PathSelection::default())
        .unwrap();
    let compiled =
        geometry::compile_geometry(checked.prepared().resolved(), &f.physics, &BTreeMap::new())
            .unwrap();
    assert_eq!(
        compiled.geometries[&id("line")]
            .legs
            .iter()
            .map(|leg| leg.get())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        compiled.wires[&id("wire")].propagation_ps.get(),
        5_480_987_660
    );
    f.policy.baseline.connections[0].length_m = Some(1_643_158.762654);
    assert!(f.trusted().is_err());
}

#[test]
fn geometry_sum_above_board_length_bound_needs_geometry_ownership() {
    let mut f = Fixture::new();
    f.policy.control_mirrors.clear();
    f.spec.controls.clear();
    f.spec_edit(|spec|{spec["distances"][0]["distanceUm"]=json!(0);spec["geometries"][0]=json!({"kind":"satelliteChain","id":"line","distanceId":"distance","altitudeMm":1000000000000_u64,"links":1,"zigzagPpm":1000000,"forwardPsPerSatellite":"0"});});
    f.policy.baseline.connections[0].length_m = Some(1_000_000_000.0);
    assert!(f.trusted().unwrap_err().message.contains("leg sum"));
    f.policy.baseline.connections[0].length_m = None;
    f.policy.connections[0].length = LengthPolicy::Geometry;
    assert!(f.trusted().is_ok());
}
