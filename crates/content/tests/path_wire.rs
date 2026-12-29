#![cfg(feature = "lab-codec")]
use cogore_content::{PhysicsCatalog, path::*};
use serde_json::{Value, json};

fn spec() -> Value {
    let catalog = PhysicsCatalog::parse_json(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    json!({
        "kind":"path","schema":1,"physics":{"version":"1","sha256":physics_catalog_hash(&catalog).unwrap()},
        "horizonPs":"1000000000",
        "nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[{"kind":"length","id":"length","lengthUm":100000000}],
        "resources":[{"kind":"ethernetEgress","id":"out","ownerNode":"a","port":"out","profileId":"port.400g","mtuPayloadBytes":1500,"queue":{"capacityBytes":0,"maxFrames":0}}],
        "segments":[{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"out","geometryId":"length","medium":"smf"}],
        "routes":[{"id":"route","segments":["wire"]}],
        "pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"send","message":{"kind":"payload","bytes":1500},"releasePs":"0"},
        "controls":[]
    })
}

#[test]
fn closed_path_shape_round_trips_with_omitted_optionals() {
    let value = spec();
    let decoded: PathSpec = serde_json::from_value(value.clone()).unwrap();
    decoded.validate_shape().unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), value);
    let selection: PathSelection = serde_json::from_str(r#"{"controls":[]}"#).unwrap();
    assert_eq!(
        serde_json::to_string(&selection).unwrap(),
        r#"{"controls":[]}"#
    );
}

#[test]
fn native_and_browser_use_the_same_workload_shapes_including_singleton_local_groups() {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/path-shapes.json"
    ))
    .unwrap();
    for workload in fixtures["workloads"].as_array().unwrap() {
        let decoded: PathWorkload = serde_json::from_value(workload.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), *workload);
    }
    let decoded: PathSpec = serde_json::from_value(fixtures["spec"].clone()).unwrap();
    decoded.validate_shape().unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), fixtures["spec"]);
}

#[test]
fn optional_fields_reject_null_and_empty_devices_reject_extra_fields() {
    for pointer in [
        "/comparison",
        "/nodes/0/boardPartId",
        "/nodes/0/position",
        "/segments/0/boardConnectionId",
    ] {
        let mut value = spec();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        value
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.into(), Value::Null);
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{pointer}"
        );
    }
    for kind in [
        "endpoint",
        "switch",
        "nic",
        "stack",
        "bus",
        "city",
        "landing",
        "ground",
        "satellite",
        "tower",
    ] {
        let value = json!({"kind":kind});
        assert!(serde_json::from_value::<NodeDevice>(value.clone()).is_ok());
        let mut extra = value;
        extra["profileId"] = json!("port.400g");
        assert!(
            serde_json::from_value::<NodeDevice>(extra).is_err(),
            "{kind}"
        );
    }
    let duplicate = serde_json::to_string(&spec())
        .unwrap()
        .replacen('{', "{\"schema\":1,", 1);
    assert!(serde_json::from_str::<PathSpec>(&duplicate).is_err());
    let mut extra = spec();
    extra["event"] = json!({"at":1});
    assert!(serde_json::from_value::<PathSpec>(extra).is_err());
}

#[test]
fn exact_integer_numbers_accept_integral_tokens_but_reject_bad_bounds() {
    let mut value = spec();
    value["schema"] = json!(1.0);
    value["resources"][0]["mtuPayloadBytes"] = json!(1.5e3);
    assert!(serde_json::from_value::<PathSpec>(value).is_ok());
    for bad in [
        json!(-0.0),
        json!(-1),
        json!(0.5),
        json!(9007199254740992_u64),
        json!("0"),
        json!(true),
        json!(null),
    ] {
        let mut value = spec();
        value["geometries"][0]["lengthUm"] = bad;
        assert!(serde_json::from_value::<PathSpec>(value).is_err());
    }
    let mut value: PathSpec = serde_json::from_value(spec()).unwrap();
    value.schema = 2;
    assert!(value.validate_shape().is_err());
    for wire in [
        r#"{"latMicrodegrees":0.0,"lonMicrodegrees":1e3,"altitudeMm":0}"#,
        r#"{"latMicrodegrees":-90000000,"lonMicrodegrees":180000000,"altitudeMm":1000000000000}"#,
    ] {
        serde_json::from_str::<Position>(wire).unwrap();
    }
    assert!(
        serde_json::from_str::<Position>(
            r#"{"latMicrodegrees":90000001,"lonMicrodegrees":0,"altitudeMm":0}"#
        )
        .is_err()
    );
}

#[test]
fn horizon_uses_one_nonzero_decimal_string_with_a_one_hour_bound() {
    for good in ["1", "3600000000000000"] {
        let mut value = spec();
        value["horizonPs"] = json!(good);
        serde_json::from_value::<PathSpec>(value).unwrap();
    }
    for bad in [
        json!("0"),
        json!("01"),
        json!(1),
        json!("3600000000000001"),
        json!("18446744073709551616"),
    ] {
        let mut value = spec();
        value["horizonPs"] = bad;
        assert!(serde_json::from_value::<PathSpec>(value).is_err());
    }
    let count: Count64 = serde_json::from_str(r#""18446744073709551615""#).unwrap();
    assert_eq!(count.get(), u64::MAX);
    assert_eq!(
        serde_json::to_string(&count).unwrap(),
        r#""18446744073709551615""#
    );
}

#[test]
fn bounded_arrays_reject_excess_input_and_required_arrays_cannot_be_missing() {
    for (name, max) in [
        ("nodes", 128),
        ("geometries", 256),
        ("resources", 256),
        ("segments", 256),
        ("routes", 128),
        ("pathSets", 2),
    ] {
        let mut value = spec();
        let item = value[name][0].clone();
        value[name] = json!(vec![item; max + 1]);
        assert!(serde_json::from_value::<PathSpec>(value).is_err(), "{name}");
    }
    for name in [
        "nodes",
        "distances",
        "geometries",
        "resources",
        "segments",
        "routes",
        "pathSets",
        "controls",
    ] {
        let mut value = spec();
        value.as_object_mut().unwrap().remove(name);
        assert!(serde_json::from_value::<PathSpec>(value).is_err(), "{name}");
    }
}

#[test]
fn all_profile_targets_and_control_values_have_the_approved_wire_names() {
    for value in [
        json!({"kind":"resource","resourceId":"r"}),
        json!({"kind":"gpu","nodeId":"n"}),
        json!({"kind":"delay","segmentIds":["a","b"]}),
    ] {
        let target: ProfileTarget = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(target).unwrap(), value);
    }
    assert!(
        serde_json::from_value::<ProfileTarget>(json!({"kind":"delays","segmentIds":["a"]}))
            .is_err()
    );
    for value in [
        json!({"kind":"distance","controlId":"c","valueUm":0}),
        json!({"kind":"routeFactor","controlId":"c","valuePpm":1000000}),
        json!({"kind":"profile","controlId":"c","profileId":"port.400g"}),
        json!({"kind":"route","controlId":"c","routeId":"r"}),
    ] {
        let control: ControlValue = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(control).unwrap(), value);
    }
}

#[test]
fn identifiers_and_physics_binding_reject_aliases_and_unbounded_strings() {
    for bad in ["", "a/b", "line\n", "é", "has space"] {
        assert!(PathId::new(bad).is_err());
    }
    assert!(PathId::new("a".repeat(33)).is_err());
    for bad in ["Port", ".port", "port/one", "port\n"] {
        assert!(ProfileId::new(bad).is_err());
    }
    assert!(PhysicsHash::new("A".repeat(64)).is_err());
    assert!(PhysicsVersion::new("1/2").is_err());
    assert!(serde_json::from_str::<PhysicsBinding>(r#"{"version":"1","sha256":"abc"}"#).is_err());
}

#[test]
fn physics_identity_matches_independent_exact_bytes_and_keeps_array_order() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/physics-identity.json"
    ))
    .unwrap();
    let catalog = PhysicsCatalog::parse_json(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    assert_eq!(
        physics_catalog_bytes(&catalog).unwrap(),
        fixture["canonical"].as_str().unwrap().as_bytes()
    );
    assert_eq!(
        physics_catalog_hash(&catalog).unwrap(),
        fixture["sha256"].as_str().unwrap()
    );
    let mut changed = catalog.clone();
    changed.media.swap(0, 1);
    assert_ne!(
        physics_catalog_hash(&catalog).unwrap(),
        physics_catalog_hash(&changed).unwrap()
    );
}

#[test]
fn all_authored_times_have_field_bounds_without_reducing_the_ps_scalar() {
    fn fields(value: &Value, prefix: &str, out: &mut Vec<String>) {
        match value {
            Value::Object(rows) => {
                for (key, value) in rows {
                    let path = format!("{prefix}/{key}");
                    if matches!(
                        key.as_str(),
                        "horizonPs"
                            | "releasePs"
                            | "replyDelayPs"
                            | "firstReleasePs"
                            | "intervalPs"
                            | "alphaPs"
                            | "durationPs"
                            | "forwardPsPerSatellite"
                            | "forwardPsPerTower"
                    ) {
                        out.push(path);
                    } else {
                        fields(value, &path, out);
                    }
                }
            }
            Value::Array(rows) => {
                for (index, value) in rows.iter().enumerate() {
                    fields(value, &format!("{prefix}/{index}"), out);
                }
            }
            _ => {}
        }
    }
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/path-shapes.json"
    ))
    .unwrap();
    let mut cases = Vec::new();
    for workload in fixtures["workloads"].as_array().unwrap() {
        let mut value = fixtures["spec"].clone();
        value["workload"] = workload.clone();
        cases.push(value);
    }
    for geometry in fixtures["geometries"].as_array().unwrap() {
        let mut value = fixtures["spec"].clone();
        value["geometries"][0] = geometry.clone();
        cases.push(value);
    }
    let mut covered = std::collections::BTreeSet::new();
    for value in cases {
        serde_json::from_value::<PathSpec>(value.clone()).unwrap();
        let mut times = Vec::new();
        fields(&value, "", &mut times);
        for path in times {
            let name = path.rsplit('/').next().unwrap();
            covered.insert(name.to_owned());
            for time in [
                "0",
                "1",
                "3600000000000000",
                "3600000000000001",
                "18446744073709551615",
            ] {
                let mut changed = value.clone();
                *changed.pointer_mut(&path).unwrap() = json!(time);
                let valid = time == "1"
                    || time == "3600000000000000"
                    || (time == "0" && !matches!(name, "horizonPs" | "durationPs"));
                assert_eq!(
                    serde_json::from_value::<PathSpec>(changed).is_ok(),
                    valid,
                    "{path}={time}"
                );
            }
        }
    }
    assert_eq!(covered.len(), 9);
    let ps: cogore_content::Ps = serde_json::from_str(r#""18446744073709551615""#).unwrap();
    assert_eq!(ps.get(), u64::MAX);
}

#[test]
fn repeated_keys_reject_at_the_wire_and_programmatic_shape_boundaries() {
    for pointer in [
        "/nodes",
        "/geometries",
        "/resources",
        "/segments",
        "/routes",
        "/pathSets",
        "/routes/0/segments",
        "/pathSets/0/bindings",
    ] {
        let mut value = spec();
        let items = value.pointer_mut(pointer).unwrap().as_array_mut().unwrap();
        items.push(items[0].clone());
        assert!(
            serde_json::from_value::<PathSpec>(value).is_err(),
            "{pointer}"
        );
    }
    let mut decoded: PathSpec = serde_json::from_value(spec()).unwrap();
    decoded.nodes.push(decoded.nodes[0].clone());
    assert!(decoded.validate_shape().is_err());
    for value in [
        json!({"kind":"profile","id":"c","target":{"kind":"delay","segmentIds":["a","a"]},"allowedProfileIds":["one"]}),
        json!({"kind":"profile","id":"c","target":{"kind":"gpu","nodeId":"a"},"allowedProfileIds":["one","one"]}),
        json!({"kind":"route","id":"c","pathSetId":"main","slot":"send","allowedRouteIds":["a","a"]}),
        json!({"kind":"routeFactor","id":"c","geometryIds":["a","a"],"minPpm":1000000,"maxPpm":1000000,"stepPpm":1}),
    ] {
        assert!(serde_json::from_value::<PathControl>(value).is_err());
    }
    let control = json!({"kind":"distance","controlId":"c","valueUm":0});
    assert!(
        serde_json::from_value::<PathSelection>(json!({"controls":[control,control]})).is_err()
    );
}

#[test]
fn compute_only_pipeline_has_no_route_binding() {
    let mut value = spec();
    value["pathSets"][0]["bindings"] = json!([]);
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"compute","compute":{"kind":"fixed","durationPs":"1"}}],"microbatches":1,"firstReleasePs":"0"});
    let decoded: PathSpec = serde_json::from_value(value.clone()).unwrap();
    decoded.validate_shape().unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), value);
}
