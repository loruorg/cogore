#![cfg(feature = "lab-codec")]
//! Private policy-stage tests. Full compilation and runtime proof remain required.
use cogore_content::path::*;
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog};
use serde_json::{Value, json};

#[path = "../src/path/validate_controls.rs"]
mod controls;
#[path = "../src/path/validate_graph.rs"]
mod graph;

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth.a","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.b","rateBps":100000000000_u64,"fixedPs":"10","forward":{"kind":"source"}},
        {"kind":"rawPort","id":"raw.a","rateBps":800000000000_u64,"fixedPs":"0"},
        {"kind":"rawPort","id":"raw.b","rateBps":800000000000_u64,"fixedPs":"10"},
        {"kind":"pcie","id":"pcie.a","generation":"gen5","laneRateBps":32000000000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"0"},
        {"kind":"pcie","id":"pcie.b","generation":"gen4","laneRateBps":16000000000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"0"},
        {"kind":"stack","id":"stack.kernel","mode":"kernel","sendPs":"6250000","receivePs":"6250000"},
        {"kind":"stack","id":"stack.bypass","mode":"bypass","sendPs":"2500000","receivePs":"2500000"},
        {"kind":"nicReceive","id":"nic.a","fixedPs":"100"},
        {"kind":"nicReceive","id":"nic.b","fixedPs":"200"},
        {"kind":"deviceDelay","id":"device.a","fixedPs":"100"},
        {"kind":"deviceDelay","id":"device.b","fixedPs":"200"},
        {"kind":"gpu","id":"gpu.a","hbmCapacityBytes":80000000000_u64,"hbmBytesPerSecond":3350000000000_u64,"peerBytesPerSecond":100000000000_u64,"peerTotalBytesPerSecond":200000000000_u64,"transferFixedPs":"0","precisions":[{"precision":"fp16","operationsPerSecond":1000000000000_u64}]},
        {"kind":"gpu","id":"gpu.b","hbmCapacityBytes":40000000000_u64,"hbmBytesPerSecond":1675000000000_u64,"peerBytesPerSecond":100000000000_u64,"peerTotalBytesPerSecond":200000000000_u64,"transferFixedPs":"0","precisions":[{"precision":"fp16","operationsPerSecond":500000000000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn input(catalog: &PhysicsCatalog) -> Value {
    json!({
        "kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000",
        "nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}},{"id":"c","device":{"kind":"endpoint"}},{"id":"gpu","device":{"kind":"gpu","profileId":"gpu.a"}}],
        "distances":[{"kind":"literal","id":"d","distanceUm":1000}],
        "geometries":[{"kind":"surface","id":"fiber","distanceId":"d","routeFactorPpm":1300000},{"kind":"surface","id":"fiber2","distanceId":"d","routeFactorPpm":1300000},{"kind":"length","id":"plain","lengthUm":1}],
        "resources":[{"kind":"ethernetEgress","id":"port","ownerNode":"a","port":"out","profileId":"eth.a","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}],
        "segments":[{"kind":"delay","id":"send","from":"a","to":"a","delay":{"kind":"stack","profileId":"stack.kernel","direction":"send"}},{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"port","geometryId":"fiber","medium":"smf"},{"kind":"delay","id":"receive","from":"b","to":"b","delay":{"kind":"stack","profileId":"stack.kernel","direction":"receive"}}],
        "routes":[{"id":"r","segments":["send","wire","receive"]},{"id":"short","segments":["wire"]}],
        "pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"r"}]}],
        "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"payload","bytes":1500},"releasePs":"0"},
        "controls":[
            {"kind":"distance","id":"distance","distanceId":"d","minUm":0,"maxUm":10000,"stepUm":1000},
            {"kind":"routeFactor","id":"factor","geometryIds":["fiber","fiber2"],"minPpm":1000000,"maxPpm":2000000,"stepPpm":10000},
            {"kind":"profile","id":"stack","target":{"kind":"delay","segmentIds":["send","receive"]},"allowedProfileIds":["stack.kernel","stack.bypass"]},
            {"kind":"route","id":"route","pathSetId":"main","slot":"send","allowedRouteIds":["r","short"]}
        ]
    })
}

fn decode(value: Value) -> PathSpec {
    serde_json::from_value(value).unwrap()
}
fn selection(values: Value) -> PathSelection {
    serde_json::from_value(json!({"controls":values})).unwrap()
}
fn policy(value: Value, catalog: &PhysicsCatalog) -> Result<(), PathError> {
    controls::validate_controls(&decode(value), catalog)
}
fn valid(value: Value, catalog: &PhysicsCatalog) -> PathSpec {
    let spec = decode(value);
    graph::validate_graph(&spec, catalog).unwrap();
    controls::validate_controls(&spec, catalog).unwrap();
    spec
}

fn compared(value: &mut Value) {
    let mut other = value["pathSets"][0].clone();
    other["id"] = json!("other");
    value["pathSets"].as_array_mut().unwrap().push(other);
    value["comparison"] = json!({"leftPathSetId":"main","rightPathSetId":"other","metric":"oneWay","crossover":{"kind":"distanceSweep","distanceId":"d","minUm":0,"maxUm":4000,"stepUm":1000}});
}

#[test]
fn absent_selection_keeps_every_authored_byte_and_all_array_orders() {
    let catalog = catalog();
    let spec = valid(input(&catalog), &catalog);
    let bytes = serde_json::to_vec(&spec).unwrap();
    let resolved = controls::select_controls(&spec, &PathSelection::default(), &catalog).unwrap();
    assert_eq!(serde_json::to_vec(&resolved).unwrap(), bytes);
    assert_eq!(serde_json::to_vec(&spec).unwrap(), bytes);
}

#[test]
fn all_four_selections_change_only_named_fields_and_do_not_depend_on_input_order() {
    let catalog = catalog();
    let value = input(&catalog);
    let spec = valid(value.clone(), &catalog);
    let mut edits = selection(json!([
        {"kind":"distance","controlId":"distance","valueUm":4000},
        {"kind":"routeFactor","controlId":"factor","valuePpm":1500000},
        {"kind":"profile","controlId":"stack","profileId":"stack.bypass"},
        {"kind":"route","controlId":"route","routeId":"short"}
    ]));
    let resolved = controls::select_controls(&spec, &edits, &catalog).unwrap();
    graph::validate_graph(&resolved, &catalog).unwrap();
    let mut expected = value.clone();
    expected["distances"][0]["distanceUm"] = json!(4000);
    expected["geometries"][0]["routeFactorPpm"] = json!(1500000);
    expected["geometries"][1]["routeFactorPpm"] = json!(1500000);
    expected["segments"][0]["delay"]["profileId"] = json!("stack.bypass");
    expected["segments"][2]["delay"]["profileId"] = json!("stack.bypass");
    expected["pathSets"][0]["bindings"][0]["routeId"] = json!("short");
    assert_eq!(serde_json::to_value(&resolved).unwrap(), expected);
    assert_eq!(serde_json::to_value(&spec).unwrap(), value);
    edits.controls.reverse();
    assert_eq!(
        controls::select_controls(&spec, &edits, &catalog).unwrap(),
        resolved
    );
}

#[test]
fn distance_and_factor_values_use_exact_inclusive_grids() {
    let catalog = catalog();
    let spec = valid(input(&catalog), &catalog);
    for (id, kind, field, good, bad) in [
        (
            "distance",
            "distance",
            "valueUm",
            vec![0, 1000, 10000],
            vec![1, 999, 10001],
        ),
        (
            "factor",
            "routeFactor",
            "valuePpm",
            vec![1000000, 1300000, 2000000],
            vec![1000001, 1299999, 2000001],
        ),
    ] {
        for value in good {
            let mut edit = json!({"kind":kind,"controlId":id});
            edit[field] = json!(value);
            controls::select_controls(&spec, &selection(json!([edit])), &catalog).unwrap();
        }
        for value in bad {
            let mut edit = json!({"kind":kind,"controlId":id});
            edit[field] = json!(value);
            assert!(controls::select_controls(&spec, &selection(json!([edit])), &catalog).is_err());
        }
    }
    for (path, value) in [
        ("/controls/0/minUm", json!(2000)),
        ("/controls/0/maxUm", json!(10500)),
        ("/controls/1/maxPpm", json!(1290000)),
        ("/controls/1/stepPpm", json!(30000)),
        ("/distances/0/distanceUm", json!(1001)),
        ("/geometries/1/routeFactorPpm", json!(1400000)),
    ] {
        let mut value_spec = input(&catalog);
        *value_spec.pointer_mut(path).unwrap() = value;
        assert!(policy(value_spec, &catalog).is_err(), "{path}");
    }
}

#[test]
fn control_targets_require_the_declared_record_kind_and_existing_references() {
    let catalog = catalog();
    for (path, value) in [
        ("/controls/0/distanceId", json!("missing")),
        ("/controls/1/geometryIds", json!(["plain"])),
        ("/controls/1/geometryIds", json!(["missing"])),
        ("/controls/2/target/segmentIds", json!(["wire"])),
        ("/controls/2/target/segmentIds", json!(["missing"])),
        ("/controls/3/pathSetId", json!("missing")),
        ("/controls/3/slot", json!("missing")),
        ("/controls/3/allowedRouteIds", json!(["r", "missing"])),
    ] {
        let mut spec = input(&catalog);
        *spec.pointer_mut(path).unwrap() = value;
        assert!(policy(spec, &catalog).is_err(), "{path}");
    }
    let mut spec = input(&catalog);
    spec["distances"][0] = json!({"kind":"greatCircle","id":"d","fromNode":"a","toNode":"b"});
    assert!(policy(spec, &catalog).is_err());
}

#[test]
fn base_profile_and_route_choices_must_be_present_and_preserve_profile_kind() {
    let catalog = catalog();
    for (path, value) in [
        ("/controls/2/allowedProfileIds", json!(["stack.bypass"])),
        (
            "/controls/2/allowedProfileIds",
            json!(["stack.kernel", "nic.a"]),
        ),
        (
            "/controls/2/allowedProfileIds",
            json!(["stack.kernel", "missing"]),
        ),
        ("/controls/3/allowedRouteIds", json!(["short"])),
    ] {
        let mut spec = input(&catalog);
        *spec.pointer_mut(path).unwrap() = value;
        assert!(policy(spec, &catalog).is_err(), "{path}");
    }
}

#[test]
fn resource_and_gpu_profile_targets_use_their_own_kind() {
    let catalog = catalog();
    for (resource_kind, base, next) in [
        ("ethernetEgress", "eth.a", "eth.b"),
        ("rawEgress", "raw.a", "raw.b"),
        ("pcieEgress", "pcie.a", "pcie.b"),
    ] {
        let mut value = input(&catalog);
        value["controls"] = json!([{"kind":"profile","id":"profile","target":{"kind":"resource","resourceId":"port"},"allowedProfileIds":[base,next]}]);
        value["resources"][0]["kind"] = json!(resource_kind);
        value["resources"][0]["profileId"] = json!(base);
        if resource_kind != "ethernetEgress" {
            value["resources"][0]
                .as_object_mut()
                .unwrap()
                .remove("mtuPayloadBytes");
        }
        if resource_kind == "pcieEgress" {
            value["resources"][0]["lanes"] = json!(16);
            value["segments"][1] =
                json!({"kind":"bus","id":"wire","from":"a","to":"b","resourceId":"port"});
        }
        let spec = valid(value, &catalog);
        let resolved = controls::select_controls(
            &spec,
            &selection(json!([{"kind":"profile","controlId":"profile","profileId":next}])),
            &catalog,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(resolved).unwrap()["resources"][0]["profileId"],
            next
        );
    }
    let mut value = input(&catalog);
    value["controls"] = json!([{"kind":"profile","id":"profile","target":{"kind":"gpu","nodeId":"gpu"},"allowedProfileIds":["gpu.a","gpu.b"]}]);
    let spec = valid(value.clone(), &catalog);
    let resolved = controls::select_controls(
        &spec,
        &selection(json!([{"kind":"profile","controlId":"profile","profileId":"gpu.b"}])),
        &catalog,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(resolved).unwrap()["nodes"][3]["device"]["profileId"],
        "gpu.b"
    );
    for id in ["a", "missing"] {
        value["controls"][0]["target"]["nodeId"] = json!(id);
        assert!(policy(value.clone(), &catalog).is_err());
    }
}

#[test]
fn grouped_delay_edits_preserve_direction_kind_and_common_base_profile() {
    let catalog = catalog();
    for (kind, base, next) in [
        ("nicReceive", "nic.a", "nic.b"),
        ("device", "device.a", "device.b"),
    ] {
        let mut value = input(&catalog);
        for at in [0, 2] {
            value["segments"][at]["delay"] = json!({"kind":kind,"profileId":base});
        }
        value["controls"][2]["allowedProfileIds"] = json!([base, next]);
        let spec = valid(value, &catalog);
        let resolved = controls::select_controls(
            &spec,
            &selection(json!([{"kind":"profile","controlId":"stack","profileId":next}])),
            &catalog,
        )
        .unwrap();
        let resolved = serde_json::to_value(resolved).unwrap();
        for at in [0, 2] {
            assert_eq!(
                resolved["segments"][at]["delay"],
                json!({"kind":kind,"profileId":next})
            );
        }
    }
    for replacement in [
        json!({"kind":"stack","profileId":"stack.bypass","direction":"receive"}),
        json!({"kind":"nicReceive","profileId":"nic.a"}),
    ] {
        let mut value = input(&catalog);
        value["segments"][2]["delay"] = replacement;
        assert!(policy(value, &catalog).is_err());
    }
}

#[test]
fn targets_cannot_belong_to_two_controls() {
    let catalog = catalog();
    for at in 0..4 {
        let mut value = input(&catalog);
        let mut repeated = value["controls"][at].clone();
        repeated["id"] = json!("other");
        value["controls"].as_array_mut().unwrap().push(repeated);
        assert!(policy(value, &catalog).is_err(), "{at}");
    }
    let mut value = input(&catalog);
    value["controls"].as_array_mut().unwrap().push(json!({"kind":"profile","id":"other","target":{"kind":"delay","segmentIds":["receive"]},"allowedProfileIds":["stack.kernel","stack.bypass"]}));
    assert!(policy(value, &catalog).is_err());
}

#[test]
fn route_controls_keep_both_endpoints() {
    let catalog = catalog();
    for (from, to) in [("b", "a"), ("a", "c"), ("c", "b")] {
        let mut value = input(&catalog);
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":"wrong","from":from,"to":to,"delay":{"kind":"device","profileId":"device.a"}}));
        value["routes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"wrong","segments":["wrong"]}));
        value["controls"][3]["allowedRouteIds"] = json!(["r", "wrong"]);
        assert!(policy(value, &catalog).is_err(), "{from}->{to}");
    }
}

#[test]
fn invalid_selected_id_kind_or_choice_is_atomic_after_a_valid_edit() {
    let catalog = catalog();
    let spec = valid(input(&catalog), &catalog);
    let before = serde_json::to_vec(&spec).unwrap();
    for bad in [
        json!({"kind":"distance","controlId":"missing","valueUm":0}),
        json!({"kind":"distance","controlId":"factor","valueUm":0}),
        json!({"kind":"profile","controlId":"stack","profileId":"nic.a"}),
        json!({"kind":"route","controlId":"route","routeId":"missing"}),
        json!({"kind":"routeFactor","controlId":"factor","valuePpm":1000001}),
    ] {
        let values =
            selection(json!([{"kind":"distance","controlId":"distance","valueUm":4000},bad]));
        assert!(controls::select_controls(&spec, &values, &catalog).is_err());
        assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    }
}

#[test]
fn programmatic_inputs_cannot_bypass_shape_and_uniqueness() {
    let catalog = catalog();
    let spec = valid(input(&catalog), &catalog);
    let mut values = selection(json!([{"kind":"distance","controlId":"distance","valueUm":0}]));
    values.controls.push(values.controls[0].clone());
    assert!(controls::select_controls(&spec, &values, &catalog).is_err());
    let values = PathSelection {
        controls: vec![ControlValue::Distance {
            control_id: PathId::new("distance").unwrap(),
            value_um: u64::MAX,
        }],
    };
    assert!(controls::select_controls(&spec, &values, &catalog).is_err());
    let mut spec = spec.clone();
    let PathControl::Distance { step_um, .. } = &mut spec.controls[0] else {
        unreachable!()
    };
    *step_um = 0;
    assert!(controls::validate_controls(&spec, &catalog).is_err());
}

#[test]
fn two_sets_require_a_comparison_naming_both_distinct_sets() {
    let catalog = catalog();
    let mut value = input(&catalog);
    compared(&mut value);
    valid(value.clone(), &catalog);
    let mut bad = value.clone();
    bad.as_object_mut().unwrap().remove("comparison");
    assert!(policy(bad, &catalog).is_err());
    for field in ["leftPathSetId", "rightPathSetId"] {
        let mut bad = value.clone();
        bad["comparison"][field] = json!("missing");
        assert!(policy(bad, &catalog).is_err());
    }
    let mut bad = value.clone();
    bad["comparison"]["rightPathSetId"] = json!("main");
    assert!(policy(bad, &catalog).is_err());
    value["pathSets"].as_array_mut().unwrap().pop();
    assert!(policy(value, &catalog).is_err());
}

#[test]
fn comparison_metric_matches_the_workload_kind() {
    let catalog = catalog();
    let mut value = input(&catalog);
    compared(&mut value);
    for metric in ["oneWay", "completion"] {
        value["comparison"]["metric"] = json!(metric);
        valid(value.clone(), &catalog);
    }
    value["comparison"]["metric"] = json!("rtt");
    assert!(policy(value.clone(), &catalog).is_err());
    value["workload"] = json!({"kind":"rtt","requestSlot":"send","responseSlot":"back","request":{"kind":"payload","bytes":64},"response":{"kind":"payload","bytes":0},"releasePs":"0","replyDelayPs":"0"});
    // This policy-only check leaves response-slot topology to workload validation.
    policy(value.clone(), &catalog).unwrap();
    value["comparison"]["metric"] = json!("oneWay");
    assert!(policy(value, &catalog).is_err());
}

#[test]
fn sweep_requires_a_literal_distance_used_by_both_selected_paths() {
    let catalog = catalog();
    let mut value = input(&catalog);
    compared(&mut value);
    for id in ["missing", "unused"] {
        let mut bad = value.clone();
        bad["distances"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"literal","id":"unused","distanceUm":0}));
        bad["comparison"]["crossover"]["distanceId"] = json!(id);
        assert!(policy(bad, &catalog).is_err());
    }
    let mut port = value["resources"][0].clone();
    port["id"] = json!("plain");
    port["port"] = json!("plain");
    value["resources"].as_array_mut().unwrap().push(port);
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":"plain","from":"a","to":"b","resourceId":"plain","geometryId":"plain","medium":"smf"}));
    value["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"plain","segments":["plain"]}));
    value["controls"][3]["allowedRouteIds"] = json!(["r", "plain"]);
    let spec = valid(value, &catalog);
    let before = serde_json::to_vec(&spec).unwrap();
    assert!(
        controls::select_controls(
            &spec,
            &selection(json!([{"kind":"route","controlId":"route","routeId":"plain"}])),
            &catalog
        )
        .is_err()
    );
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
}

#[test]
fn sweep_checks_each_grid_point_and_exact_count_limits() {
    let catalog = catalog();
    let mut value = input(&catalog);
    compared(&mut value);
    for (min, max, step) in [
        (0, 0, 1000),
        (1000, 0, 1000),
        (0, 2500, 1000),
        (0, 4000, 500),
        (0, 11000, 1000),
    ] {
        let mut bad = value.clone();
        bad["comparison"]["crossover"] =
            json!({"kind":"distanceSweep","distanceId":"d","minUm":min,"maxUm":max,"stepUm":step});
        assert!(policy(bad, &catalog).is_err(), "{min}/{max}/{step}");
    }
    value["controls"][0]["stepUm"] = json!(1);
    for (max, expected) in [(1, true), (4095, true), (4096, false)] {
        value["comparison"]["crossover"] =
            json!({"kind":"distanceSweep","distanceId":"d","minUm":0,"maxUm":max,"stepUm":1});
        assert_eq!(policy(value.clone(), &catalog).is_ok(), expected, "{max}");
    }
    // With no editable distance, the authored analysis grid still remains valid.
    value["controls"].as_array_mut().unwrap().remove(0);
    value["comparison"]["crossover"] = json!({"kind":"distanceSweep","distanceId":"d","minUm":0,"maxUm":1000000000000000_u64,"stepUm":1000000000000000_u64});
    policy(value, &catalog).unwrap();
}

#[test]
fn sweep_cannot_target_an_existing_computed_distance() {
    let catalog = catalog();
    let mut value = input(&catalog);
    compared(&mut value);
    value["controls"].as_array_mut().unwrap().remove(0);
    value["distances"][0] = json!({"kind":"greatCircle","id":"d","fromNode":"a","toNode":"b"});
    for at in [0, 1] {
        value["nodes"][at]["position"] =
            json!({"latMicrodegrees":0,"lonMicrodegrees":at*1000,"altitudeMm":0});
    }
    let spec = decode(value);
    graph::validate_graph(&spec, &catalog).unwrap();
    let error = controls::validate_controls(&spec, &catalog).unwrap_err();
    assert_eq!(error.path, "comparison.crossover");
    assert_eq!(error.message, "A sweep needs a literal distance.");
}

#[test]
fn raw_selection_and_comparison_records_reject_extra_duplicate_and_unknown_fields() {
    for raw in [
        r#"{"controls":[],"extra":true}"#,
        r#"{"controls":[],"controls":[]}"#,
        r#"{"controls":[{"kind":"unknown","controlId":"a"}]}"#,
        r#"{"controls":[{"kind":"distance","controlId":"a","valueUm":0,"extra":true}]}"#,
        r#"{"controls":[{"kind":"distance","controlId":"a","valueUm":0,"valueUm":1}]}"#,
        r#"{"controls":[{"kind":"distance","kind":"distance","controlId":"a","valueUm":0}]}"#,
    ] {
        assert!(serde_json::from_str::<PathSelection>(raw).is_err(), "{raw}");
    }
    for raw in [
        r#"{"kind":"unknown","resourceId":"a"}"#,
        r#"{"kind":"resource","resourceId":"a","extra":true}"#,
        r#"{"kind":"gpu","nodeId":"a","nodeId":"b"}"#,
    ] {
        assert!(serde_json::from_str::<ProfileTarget>(raw).is_err(), "{raw}");
    }
    for raw in [
        r#"{"leftPathSetId":"a","rightPathSetId":"b","metric":"oneWay","extra":true}"#,
        r#"{"leftPathSetId":"a","rightPathSetId":"b","metric":"unknown"}"#,
        r#"{"leftPathSetId":"a","rightPathSetId":"b","metric":"oneWay","crossover":null}"#,
        r#"{"leftPathSetId":"a","rightPathSetId":"b","metric":"oneWay","metric":"completion"}"#,
        r#"{"leftPathSetId":"a","rightPathSetId":"b","metric":"oneWay","crossover":{"kind":"distanceSweep","distanceId":"d","minUm":0,"maxUm":1,"stepUm":1,"extra":true}}"#,
    ] {
        assert!(
            serde_json::from_str::<PathComparison>(raw).is_err(),
            "{raw}"
        );
    }
}
