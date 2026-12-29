#![cfg(feature = "labs")]
//! Private geometry-stage tests. Runtime and native/WASM equality remain separate gates.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, Ps, path::*};
use cogore_sim::{geo, physical_timing};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[path = "../src/labs/path/compile_geometry.rs"]
mod geometry;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"rawPort","id":"raw.test","rateBps":100_000_000_000_u64,"fixedPs":"17000"},
        {"kind":"deviceDelay","id":"device.test","fixedPs":"23000"}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn fixture(catalog: &PhysicsCatalog) -> Value {
    json!({
        "kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000","nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[{"kind":"literal","id":"d","distanceUm":100_000_000}],
        "geometries":[{"kind":"length","id":"g","lengthUm":100_000_000}],
        "resources":[{"kind":"rawEgress","id":"r","ownerNode":"a","port":"out","profileId":"raw.test","queue":{"capacityBytes":4096,"maxFrames":1}}],
        "segments":[{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"r","geometryId":"g","medium":"vacuum"}],
        "routes":[{"id":"route","segments":["wire"]}],"pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":{"kind":"raw","bytes":1},"releasePs":"0"},"controls":[]
    })
}

fn pos(lat: i32, lon: i32, altitude: u64) -> Value {
    json!({"latMicrodegrees":lat,"lonMicrodegrees":lon,"altitudeMm":altitude})
}

fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}

fn parse_spec(value: Value) -> PathSpec {
    serde_json::from_value(value).unwrap()
}

fn compile(value: Value, catalog: &PhysicsCatalog) -> geometry::CompiledGeometrySet {
    let spec = parse_spec(value);
    graph::validate_graph(&spec, catalog).unwrap();
    geometry::compile_geometry(&spec, catalog, &BTreeMap::new()).unwrap()
}

fn reject(value: Value, catalog: &PhysicsCatalog, expected: &str) {
    // Call this stage directly, so a graph-stage rejection cannot hide an adapter defect.
    let error =
        geometry::compile_geometry(&parse_spec(value), catalog, &BTreeMap::new()).unwrap_err();
    assert!(
        error.to_string().contains(expected),
        "Expected {expected:?}, got {error}"
    );
}

fn lengths(result: &geometry::CompiledGeometrySet) -> Vec<u64> {
    result.geometries[&id("g")]
        .legs
        .iter()
        .map(|leg| leg.get())
        .collect()
}

fn propagation(result: &geometry::CompiledGeometrySet) -> u64 {
    result.wires[&id("wire")].propagation_ps.get()
}

fn integer_propagation(length: u64, index: u64) -> u64 {
    // Independent integer evaluation of the approved micrometer/ppm law.
    (u128::from(length) * u128::from(index)).div_ceil(299_792_458) as u64
}

fn circle(value: &mut Value, first: Value, second: Value) {
    value["nodes"][0]["position"] = first;
    value["nodes"][1]["position"] = second;
    value["distances"][0] = json!({"kind":"greatCircle","id":"d","fromNode":"a","toNode":"b"});
    value["geometries"][0] =
        json!({"kind":"surface","id":"g","distanceId":"d","routeFactorPpm":1_000_000});
}

fn satellite(
    value: &mut Value,
    distance: u64,
    altitude: u64,
    links: u64,
    zigzag: u64,
    forward: u64,
) {
    value["distances"][0]["distanceUm"] = json!(distance);
    value["geometries"][0] = json!({"kind":"satelliteChain","id":"g","distanceId":"d","altitudeMm":altitude,
        "links":links,"zigzagPpm":zigzag,"forwardPsPerSatellite":forward.to_string()});
}

fn towers(value: &mut Value, count: usize, step: i32, altitude: u64, forward: u64) {
    let names: Vec<_> = (0..count).map(|at| format!("tower-{at}")).collect();
    value["nodes"] = json!(names.iter().enumerate().map(|(at, name)|
        json!({"id":name,"device":{"kind":"tower"},"position":pos(0, at as i32 * step, altitude)})).collect::<Vec<_>>());
    value["resources"][0]["ownerNode"] = json!(names[0]);
    value["segments"][0]["from"] = json!(names[0]);
    value["segments"][0]["to"] = json!(names[count - 1]);
    value["segments"][0]["medium"] = json!("air");
    value["geometries"][0] =
        json!({"kind":"towerChain","id":"g","nodes":names,"forwardPsPerTower":forward.to_string()});
}

#[test]
fn literal_lengths_use_all_media_and_add_no_endpoint_or_profile_cost() {
    let catalog = catalog();
    // Approved independent Decimal corpus: 100 m with each catalog group index.
    for (medium, expected) in [
        ("dac", 500_347),
        ("smf", 489_739),
        ("mmf", 493_675),
        ("hcf", 334_565),
        ("air", 333_665),
        ("vacuum", 333_565),
    ] {
        let mut value = fixture(&catalog);
        value["segments"][0]["medium"] = json!(medium);
        value["segments"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"delay","id":"delay","from":"b","to":"b",
            "delay":{"kind":"device","profileId":"device.test"}}));
        value["routes"][0]["segments"] = json!(["wire", "delay"]);
        let spec = parse_spec(value);
        let before = serde_json::to_vec(&spec).unwrap();
        graph::validate_graph(&spec, &catalog).unwrap();
        let result = geometry::compile_geometry(&spec, &catalog, &BTreeMap::new()).unwrap();
        assert_eq!(result.distances[&id("d")].get(), 100_000_000);
        assert_eq!(lengths(&result), [100_000_000]);
        assert_eq!(result.geometries[&id("g")].required_medium, None);
        assert_eq!(result.geometries[&id("g")].forwarding_ps, Ps::new(0));
        assert_eq!(result.wires.len(), 1);
        assert_eq!(
            result.wires[&id("wire")],
            physical_timing::TimingTerms {
                propagation_ps: Ps::new(expected),
                ..physical_timing::TimingTerms::ZERO
            }
        );
        assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    }
}

#[test]
fn surfaces_use_exact_half_up_micrometers_and_independent_fiber_values() {
    let catalog = catalog();
    for (distance, factor, expected) in [(1, 1_499_999, 1), (1, 1_500_000, 2), (3, 1_500_000, 5)] {
        let mut value = fixture(&catalog);
        value["distances"][0]["distanceUm"] = json!(distance);
        value["geometries"][0] =
            json!({"kind":"surface","id":"g","distanceId":"d","routeFactorPpm":factor});
        assert_eq!(lengths(&compile(value, &catalog)), [expected]);
    }
    for (factor, expected) in [
        (1_000_000, 27_278_451_415_u64),
        (1_080_000, 29_460_727_528),
        (1_200_000, 32_734_141_698),
        (1_320_000, 36_007_555_868),
    ] {
        let mut value = fixture(&catalog);
        value["distances"][0]["distanceUm"] = json!(5_570_000_000_000_u64);
        value["geometries"][0] =
            json!({"kind":"surface","id":"g","distanceId":"d","routeFactorPpm":factor});
        value["segments"][0]["medium"] = json!("smf");
        assert_eq!(propagation(&compile(value, &catalog)), expected);
    }
}

#[test]
fn great_circle_adapter_matches_independent_integer_geometry_values() {
    let catalog = catalog();
    // Approved 80-digit Decimal results, not values obtained from this adapter.
    for (a, b, expected) in [
        (pos(0, 0, 0), pos(0, 90_000_000, 0), 10_007_543_398_010_u64),
        (pos(0, 0, 0), pos(0, 180_000_000, 0), 20_015_086_796_021),
        (pos(0, 0, 0), pos(0, 179_999_999, 0), 20_015_086_684_826),
        (
            pos(51_507_400, -127_800, 0),
            pos(40_712_800, -74_006_000, 0),
            5_570_222_179_738,
        ),
    ] {
        for (from, to) in [(a.clone(), b.clone()), (b, a)] {
            let mut value = fixture(&catalog);
            circle(&mut value, from, to);
            let result = compile(value, &catalog);
            assert_eq!(result.distances[&id("d")].get(), expected);
            assert_eq!(lengths(&result), [expected]);
            assert_eq!(
                propagation(&result),
                integer_propagation(expected, 1_000_000)
            );
        }
    }
}

#[test]
fn longitude_and_poles_compile_without_changing_authored_position_bytes() {
    let catalog = catalog();
    for (a, b) in [
        (pos(0, 180_000_000, 0), pos(0, -180_000_000, 0)),
        (
            pos(90_000_000, -45_000_000, 0),
            pos(90_000_000, 123_456_789, 0),
        ),
    ] {
        let mut value = fixture(&catalog);
        circle(&mut value, a, b);
        let spec = parse_spec(value);
        let before = serde_json::to_vec(&spec).unwrap();
        let result = geometry::compile_geometry(&spec, &catalog, &BTreeMap::new()).unwrap();
        assert_eq!(lengths(&result), [0]);
        assert_eq!(propagation(&result), 0);
        assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    }
}

#[test]
fn slant_adapter_keeps_elevation_and_geostationary_assumptions() {
    let catalog = catalog();
    for (altitude, elevation, expected) in [
        (550_000_000_u64, 90_000_000, 550_000_000_000_u64),
        (550_000_000, 25_000_000, 1_123_277_001_578),
        (550_000_000, 1, 2_703_812_012_456),
        (35_786_000_000, 90_000_000, 35_786_000_000_000),
        (1_000_000_000_000, 90_000_000, 1_000_000_000_000_000),
    ] {
        let mut value = fixture(&catalog);
        value["nodes"][0]["position"] = pos(0, 0, 0);
        value["geometries"][0] = json!({"kind":"slant","id":"g","groundNode":"a","altitudeMm":altitude,"elevationMicrodegrees":elevation});
        let result = compile(value, &catalog);
        assert_eq!(lengths(&result), [expected]);
        assert_eq!(
            propagation(&result),
            integer_propagation(expected, 1_000_000)
        );
    }
    let mut value = fixture(&catalog);
    value["nodes"][0]["position"] = pos(0, 0, 1);
    value["geometries"][0] = json!({"kind":"slant","id":"g","groundNode":"a","altitudeMm":550_000_000,"elevationMicrodegrees":25_000_000});
    reject(value, &catalog, "slant geometry");
}

#[test]
fn chord_and_literal_length_support_geostationary_and_earth_moon_distances() {
    let catalog = catalog();
    for (altitude, expected_length, expected_ps) in [
        (550_000_000_u64, 550_000_000_000_u64, 1_834_602_524_u64),
        (35_786_000_000, 35_786_000_000_000, 119_369_247_108),
        (384_400_000_000, 384_400_000_000_000, 1_282_220_381_942),
    ] {
        let mut value = fixture(&catalog);
        value["nodes"][0]["position"] = pos(0, 0, 0);
        value["nodes"][1]["position"] = pos(0, 0, altitude);
        value["geometries"][0] = json!({"kind":"chord","id":"g","fromNode":"a","toNode":"b"});
        let result = compile(value, &catalog);
        assert_eq!(lengths(&result), [expected_length]);
        assert_eq!(propagation(&result), expected_ps);
    }
    let mut value = fixture(&catalog);
    value["geometries"][0]["lengthUm"] = json!(384_400_000_000_000_u64);
    assert_eq!(propagation(&compile(value, &catalog)), 1_282_220_381_942);
}

#[test]
fn satellite_chain_rounds_each_leg_once_and_owns_each_forward_once() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    satellite(
        &mut value,
        5_570_000_000_000,
        550_000_000,
        5,
        1_100_000,
        50_000_000,
    );
    let result = compile(value, &catalog);
    assert_eq!(
        lengths(&result),
        [
            550_000_000_000,
            1_329_136_151_481,
            1_329_136_151_481,
            1_329_136_151_481,
            1_329_136_151_481,
            1_329_136_151_481,
            550_000_000_000
        ]
    );
    assert_eq!(
        result.geometries[&id("g")].required_medium,
        Some(Medium::Vacuum)
    );
    let terms = result.wires[&id("wire")];
    assert_eq!(terms.propagation_ps, Ps::new(25_836_809_936));
    assert_eq!(terms.switching_ps, Ps::new(300_000_000));
    assert_eq!(terms.total().unwrap(), Ps::new(26_136_809_936));
    assert_eq!(
        terms,
        physical_timing::TimingTerms {
            propagation_ps: terms.propagation_ps,
            switching_ps: terms.switching_ps,
            ..physical_timing::TimingTerms::ZERO
        }
    );
}

#[test]
fn a_chain_has_one_ceiling_but_separate_wire_actions_keep_separate_ceilings() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    satellite(&mut value, 500_000_000_000, 550_000_000, 5, 1_000_000, 0);
    assert_eq!(propagation(&compile(value, &catalog)), 5_480_987_660);
    let legs = [
        550_000_000_000_u64,
        108_631_752_531,
        108_631_752_531,
        108_631_752_531,
        108_631_752_531,
        108_631_752_531,
        550_000_000_000,
    ];
    let mut value = fixture(&catalog);
    value["nodes"] = json!(
        (0..=legs.len())
            .map(|at| json!({"id":format!("n-{at}"),"device":{"kind":"endpoint"}}))
            .collect::<Vec<_>>()
    );
    value["geometries"] = json!(
        legs.iter()
            .enumerate()
            .map(|(at, length)| json!({"kind":"length","id":format!("g-{at}"),"lengthUm":length}))
            .collect::<Vec<_>>()
    );
    value["resources"] = json!(legs.iter().enumerate().map(|(at, _)| json!({"kind":"rawEgress","id":format!("r-{at}"),"ownerNode":format!("n-{at}"),"port":"out","profileId":"raw.test","queue":{"capacityBytes":0,"maxFrames":0}})).collect::<Vec<_>>());
    value["segments"] = json!(legs.iter().enumerate().map(|(at, _)| json!({"kind":"wire","id":format!("wire-{at}"),"from":format!("n-{at}"),"to":format!("n-{}",at+1),"resourceId":format!("r-{at}"),"geometryId":format!("g-{at}"),"medium":"vacuum"})).collect::<Vec<_>>());
    value["routes"][0]["segments"] = json!(
        (0..legs.len())
            .map(|at| format!("wire-{at}"))
            .collect::<Vec<_>>()
    );
    let result = compile(value, &catalog);
    assert_eq!(
        result
            .wires
            .values()
            .map(|terms| terms.propagation_ps.get())
            .sum::<u64>(),
        5_480_987_663
    );
}

#[test]
fn a_chain_total_can_exceed_the_limit_for_one_leg() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    satellite(
        &mut value,
        0,
        1_000_000_000_000,
        1,
        1_000_000,
        3_600_000_000_000_000,
    );
    let result = compile(value, &catalog);
    assert_eq!(
        lengths(&result),
        [1_000_000_000_000_000, 0, 1_000_000_000_000_000]
    );
    assert_eq!(
        result.wires[&id("wire")].switching_ps.get(),
        7_200_000_000_000_000
    );
    assert_eq!(
        propagation(&result),
        integer_propagation(2_000_000_000_000_000, 1_000_000)
    );
}

#[test]
fn towers_keep_each_leg_and_only_intermediate_forwarding() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    towers(&mut value, 3, 250_000, 200_000, 3000);
    let result = compile(value, &catalog);
    assert_eq!(lengths(&result), [27_799_582_273, 27_799_582_273]);
    assert_eq!(
        result.geometries[&id("g")].required_medium,
        Some(Medium::Air)
    );
    assert_eq!(propagation(&result), 185_514_488);
    assert_eq!(result.wires[&id("wire")].switching_ps.get(), 3000);
    assert_eq!(
        result.wires[&id("wire")].total().unwrap().get(),
        185_517_488
    );
    let mut value = fixture(&catalog);
    towers(&mut value, 2, 250_000, 200_000, 3000);
    assert_eq!(
        compile(value, &catalog).wires[&id("wire")]
            .switching_ps
            .get(),
        0
    );
    let mut value = fixture(&catalog);
    towers(&mut value, 128, 1000, 200_000, 3000);
    let result = compile(value, &catalog);
    assert_eq!(lengths(&result).len(), 127);
    assert_eq!(result.wires[&id("wire")].switching_ps.get(), 126 * 3000);
}

#[test]
fn geometry_references_and_positions_must_exist_even_when_unused() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    value["geometries"].as_array_mut().unwrap().push(
        json!({"kind":"surface","id":"unused","distanceId":"missing","routeFactorPpm":1_000_000}),
    );
    reject(value, &catalog, "geometry reference does not exist");
    let mut value = fixture(&catalog);
    value["segments"][0]["geometryId"] = json!("missing");
    reject(value, &catalog, "geometry reference does not exist");
    let mut value = fixture(&catalog);
    value["nodes"][0]["position"] = pos(0, 0, 0);
    value["nodes"][1]["position"] = pos(0, 1, 0);
    value["geometries"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"chord","id":"unused","fromNode":"a","toNode":"b"}));
    // The used wire still has a valid literal length. The unused chord must
    // run its clearance check, not only its reference checks.
    reject(value, &catalog, "passes through Earth");
    for kind in ["greatCircle", "chord", "slant"] {
        let mut value = fixture(&catalog);
        if kind == "greatCircle" {
            value["distances"][0] = json!({"kind":kind,"id":"d","fromNode":"a","toNode":"b"});
        } else if kind == "chord" {
            value["geometries"][0] = json!({"kind":kind,"id":"g","fromNode":"a","toNode":"b"});
        } else {
            value["geometries"][0] = json!({"kind":kind,"id":"g","groundNode":"a","altitudeMm":550_000_000,"elevationMicrodegrees":90_000_000});
        }
        reject(value, &catalog, "needs a position");
    }
}

#[test]
fn trusted_board_positions_are_complete_unambiguous_and_do_not_change_the_spec() {
    let catalog = catalog();
    let mut unused = fixture(&catalog);
    unused["nodes"][0]["boardPartId"] = json!("part-a");
    // A geometry-unused node does not require a coordinate source.
    compile(unused, &catalog);
    let mut value = fixture(&catalog);
    circle(&mut value, pos(0, 0, 0), pos(0, 90_000_000, 0));
    value["nodes"][0]["boardPartId"] = json!("part-a");
    // A bound node can retain authored coordinates if the board has no coordinates.
    compile(value.clone(), &catalog);
    value["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("position");
    let spec = parse_spec(value);
    let before = serde_json::to_vec(&spec).unwrap();
    let board = BTreeMap::from([(id("a"), geo::Position::new(0, 0, 0).unwrap())]);
    let result = geometry::compile_geometry(&spec, &catalog, &board).unwrap();
    assert_eq!(lengths(&result), [10_007_543_398_010]);
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    assert!(geometry::compile_geometry(&spec, &catalog, &BTreeMap::new()).is_err());
    let mut unknown = board.clone();
    unknown.insert(id("missing"), geo::Position::new(0, 0, 0).unwrap());
    assert!(
        geometry::compile_geometry(&spec, &catalog, &unknown)
            .unwrap_err()
            .message
            .contains("does not exist")
    );
    let mut unbound = board;
    unbound.insert(id("b"), geo::Position::new(0, 90_000_000, 0).unwrap());
    assert!(
        geometry::compile_geometry(&spec, &catalog, &unbound)
            .unwrap_err()
            .message
            .contains("board-bound")
    );
    let mut value = fixture(&catalog);
    value["nodes"][0]["boardPartId"] = json!("part-a");
    value["nodes"][0]["position"] = pos(0, 0, 0);
    // The node is unused by geometry; two sources must still reject.
    let board = BTreeMap::from([(id("a"), geo::Position::new(0, 0, 0).unwrap())]);
    assert!(
        geometry::compile_geometry(&parse_spec(value), &catalog, &board)
            .unwrap_err()
            .message
            .contains("both authored and board")
    );
}

#[test]
fn chain_media_and_tower_device_kinds_are_checked_in_this_stage() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    satellite(&mut value, 500_000_000_000, 550_000_000, 5, 1_000_000, 0);
    value["segments"][0]["medium"] = json!("air");
    reject(value, &catalog, "wire medium");
    let mut value = fixture(&catalog);
    towers(&mut value, 3, 250_000, 200_000, 0);
    value["segments"][0]["medium"] = json!("vacuum");
    reject(value, &catalog, "wire medium");
    let mut value = fixture(&catalog);
    towers(&mut value, 3, 250_000, 200_000, 0);
    value["nodes"][1]["device"] = json!({"kind":"endpoint"});
    reject(value, &catalog, "needs tower nodes");
    let mut value = fixture(&catalog);
    towers(&mut value, 3, 250_000, 200_000, 0);
    value["nodes"][1]
        .as_object_mut()
        .unwrap()
        .remove("position");
    reject(value, &catalog, "needs a position");
}

#[test]
fn obstructed_chords_tower_legs_and_satellite_links_reject_without_tolerance() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    value["nodes"][0]["position"] = pos(0, 0, 0);
    value["nodes"][1]["position"] = pos(0, 1, 0);
    value["geometries"][0] = json!({"kind":"chord","id":"g","fromNode":"a","toNode":"b"});
    reject(value, &catalog, "passes through Earth");
    let mut value = fixture(&catalog);
    towers(&mut value, 3, 2_000_000, 200_000, 0);
    reject(value, &catalog, "passes through Earth");
    let mut value = fixture(&catalog);
    satellite(&mut value, 20_015_086_796_021, 550_000_000, 1, 1_000_000, 0);
    reject(value, &catalog, "passes through Earth");
}

#[test]
fn satellite_central_angle_uses_the_exact_rounded_antipodal_limit() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    satellite(
        &mut value,
        20_015_086_796_021,
        550_000_000,
        64,
        1_000_000,
        0,
    );
    let result = compile(value.clone(), &catalog);
    assert_eq!(lengths(&result).len(), 66);
    value["distances"][0]["distanceUm"] = json!(20_015_086_796_022_u64);
    reject(value, &catalog, "central angle");
}

#[test]
fn compiled_surface_slant_and_chord_legs_cannot_exceed_one_billion_meters() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    value["distances"][0]["distanceUm"] = json!(1_000_000_000_000_000_u64);
    value["geometries"][0] =
        json!({"kind":"surface","id":"g","distanceId":"d","routeFactorPpm":4_000_000});
    reject(value, &catalog, "length");
    let mut value = fixture(&catalog);
    value["nodes"][0]["position"] = pos(0, 0, 0);
    value["geometries"][0] = json!({"kind":"slant","id":"g","groundNode":"a","altitudeMm":1_000_000_000_000_u64,"elevationMicrodegrees":1});
    reject(value, &catalog, "compiled leg");
    let mut value = fixture(&catalog);
    value["nodes"][0]["position"] = pos(0, 0, 1_000_000_000_000);
    value["nodes"][1]["position"] = pos(0, 90_000_000, 1_000_000_000_000);
    value["geometries"][0] = json!({"kind":"chord","id":"g","fromNode":"a","toNode":"b"});
    reject(value, &catalog, "compiled leg");
}

#[test]
fn catalog_identity_and_programmatic_bounds_reject_before_compilation() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    value["physics"]["version"] = json!("different");
    reject(value, &catalog, "physics.version");
    let mut value = fixture(&catalog);
    value["physics"]["sha256"] = json!("0".repeat(64));
    reject(value, &catalog, "physics.sha256");
    let mut bad_catalog = catalog.clone();
    bad_catalog.media[0].group_index_ppm += 1;
    assert!(
        geometry::compile_geometry(
            &parse_spec(fixture(&catalog)),
            &bad_catalog,
            &BTreeMap::new()
        )
        .is_err()
    );
    let mut changed_catalog = catalog.clone();
    if let HardwareProfile::RawPort { fixed_ps, .. } = &mut changed_catalog.profiles[0] {
        *fixed_ps = Ps::new(17_001);
    }
    changed_catalog.validate().unwrap();
    assert_eq!(changed_catalog.version, catalog.version);
    let error = geometry::compile_geometry(
        &parse_spec(fixture(&catalog)),
        &changed_catalog,
        &BTreeMap::new(),
    )
    .unwrap_err();
    assert_eq!(error.path, "physics.sha256");
    let mut value = fixture(&catalog);
    satellite(&mut value, 1, 550_000_000, 1, 1_000_000, 0);
    for mutation in 0..5 {
        let mut spec = parse_spec(value.clone());
        if let PathGeometry::SatelliteChain {
            links,
            altitude_mm,
            zigzag_ppm,
            forward_ps_per_satellite,
            ..
        } = &mut spec.geometries[0]
        {
            match mutation {
                0 => *links = u64::MAX,
                1 => *altitude_mm = u64::MAX,
                2 => *zigzag_ppm = u64::MAX,
                3 => *forward_ps_per_satellite = Ps::new(u64::MAX),
                _ => *links = 0,
            }
        }
        let error = geometry::compile_geometry(&spec, &catalog, &BTreeMap::new()).unwrap_err();
        assert_eq!(
            error.path, "path",
            "shape must reject before conversion or arithmetic"
        );
    }
    for position in [
        Position {
            lat_microdegrees: 90_000_001,
            lon_microdegrees: 0,
            altitude_mm: 0,
        },
        Position {
            lat_microdegrees: 0,
            lon_microdegrees: -180_000_001,
            altitude_mm: 0,
        },
        Position {
            lat_microdegrees: 0,
            lon_microdegrees: 0,
            altitude_mm: u64::MAX,
        },
    ] {
        let mut spec = parse_spec(fixture(&catalog));
        spec.nodes[0].position = Some(position);
        assert_eq!(
            geometry::compile_geometry(&spec, &catalog, &BTreeMap::new())
                .unwrap_err()
                .path,
            "path"
        );
    }
    let mut spec = parse_spec(fixture(&catalog));
    spec.geometries.push(spec.geometries[0].clone());
    assert_eq!(
        geometry::compile_geometry(&spec, &catalog, &BTreeMap::new())
            .unwrap_err()
            .path,
        "path"
    );
}

#[test]
fn shared_geometry_keeps_medium_specific_wire_terms_and_input_order_independence() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    value["resources"].as_array_mut().unwrap().push(json!({"kind":"rawEgress","id":"back","ownerNode":"b","port":"out","profileId":"raw.test","queue":{"capacityBytes":0,"maxFrames":0}}));
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":"back","from":"b","to":"a","resourceId":"back","geometryId":"g","medium":"smf"}));
    let first = compile(value.clone(), &catalog);
    assert_eq!(first.wires[&id("wire")].propagation_ps.get(), 333_565);
    assert_eq!(first.wires[&id("back")].propagation_ps.get(), 489_739);
    for field in ["nodes", "resources", "segments", "distances", "geometries"] {
        value[field].as_array_mut().unwrap().reverse();
    }
    assert_eq!(compile(value, &catalog), first);
}

#[test]
fn two_directed_wires_can_share_chord_reference_points_other_than_their_endpoints() {
    let catalog = catalog();
    let mut value = fixture(&catalog);
    value["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"ground-reference","device":{"kind":"ground"},"position":pos(0,0,0)}),
        json!({"id":"satellite-reference","device":{"kind":"satellite"},"position":pos(0,0,550_000_000)}),
    ]);
    value["geometries"][0] = json!({"kind":"chord","id":"g","fromNode":"ground-reference","toNode":"satellite-reference"});
    value["resources"].as_array_mut().unwrap().push(json!({"kind":"rawEgress","id":"back","ownerNode":"b","port":"out","profileId":"raw.test","queue":{"capacityBytes":0,"maxFrames":0}}));
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":"back","from":"b","to":"a","resourceId":"back","geometryId":"g","medium":"vacuum"}));
    // The later trusted board adapter checks bound physical connections. This
    // geometry stage uses the authored reference points for both wire actions.
    let result = compile(value, &catalog);
    assert_eq!(lengths(&result), [550_000_000_000]);
    assert_eq!(propagation(&result), 1_834_602_524);
    assert_eq!(result.wires[&id("wire")], result.wires[&id("back")]);
}
