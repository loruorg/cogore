#![cfg(feature = "labs")]
//! Private map proof. No catalog is published by these tests.
use cogore_content::{PartCatalog, PartSpec, PhysicsCatalog, path::*};
use cogore_sim::resources;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[allow(dead_code)]
#[path = "../src/labs/path/part_map.rs"]
mod part_map;
use part_map::*;

fn part(id: &str) -> PartSpec {
    let mut part: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/parts/host.gpu.h100.json"
    ))
    .unwrap();
    part["id"] = json!(id);
    part["props"] = json!({"mode":{"type":"string","default":"fast","values":["fast","slow"],"editable":true},
        "altitudeMm":{"type":"number","default":0,"min":0,"max":1000000000000_u64,"integer":true,"editable":false}});
    part["ports"] = json!([
        {"id":"out","dir":"out","protocols":["tcp"],"maxLinks":256,"defaultSide":"right"},
        {"id":"in","dir":"in","protocols":["tcp"],"maxLinks":256,"defaultSide":"left"},
        {"id":"both","dir":"both","protocols":["tcp"],"maxLinks":256,"defaultSide":"right"}]);
    serde_json::from_value(part).unwrap()
}

fn physics() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth","rateBps":400000000000_u64,"fixedPs":"17000","forward":{"kind":"source"}},
        {"kind":"rawPort","id":"raw","rateBps":3600000000000_u64,"fixedPs":"3000000"},
        {"kind":"pcie","id":"pcie","generation":"gen5","laneRateBps":32000000000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"10"},
        {"kind":"deviceDelay","id":"device","fixedPs":"100000"},
        {"kind":"nicReceive","id":"nic","fixedPs":"1000"},
        {"kind":"stack","id":"stack","mode":"kernel","sendPs":"6250000","receivePs":"6250000"},
        {"kind":"gpu","id":"gpu","hbmCapacityBytes":80000000000_u64,"hbmBytesPerSecond":3350000000000_u64,"peerBytesPerSecond":450000000000_u64,"peerTotalBytesPerSecond":900000000000_u64,"transferFixedPs":"3000000","precisions":[{"precision":"fp16","operationsPerSecond":1000000000000_u64}]}]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn config(kind: &str) -> Value {
    let egress = match kind {
        "raw" => {
            json!({"kind":"raw","profileId":"raw","queue":{"capacityBytes":4096,"maxFrames":4}})
        }
        "pcie" => {
            json!({"kind":"pcie","profileId":"pcie","lanes":16,"queue":{"capacityBytes":4096,"maxFrames":4}})
        }
        _ => {
            json!({"kind":"ethernet","profileId":"eth","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}})
        }
    };
    json!({"ports":[{"portId":"out","egress":egress},{"portId":"in","receive":kind}],
        "delays":[{"slotId":"read","action":{"kind":"device","profileId":"device"}}]})
}

struct Fixture {
    base: PartCatalog,
    extension: PartCatalog,
    physics: PhysicsCatalog,
    map: Value,
}
impl Fixture {
    fn new() -> Self {
        let base = PartCatalog {
            version: "base.1".into(),
            parts: BTreeMap::from([("shared.endpoint".into(), part("shared.endpoint"))]),
        };
        let extension = PartCatalog {
            version: "extension.1".into(),
            parts: BTreeMap::from([("hw.gpu.h100".into(), part("hw.gpu.h100"))]),
        };
        let physics = physics();
        let mut gpu = config("raw");
        gpu["gpuProfileId"] = json!("gpu");
        let map = json!({"schema":1,"version":"map.1","partCatalog":{"version":"effective.1","sha256":"0".repeat(64)},
            "physics":{"version":physics.version,"sha256":physics_catalog_hash(&physics).unwrap()},"parts":[
                {"partType":"shared.endpoint","availability":"shared","deviceKind":"endpoint","configuration":{"kind":"property","key":"mode","cases":[{"value":"fast","configuration":config("ethernet")},{"value":"slow","configuration":config("ethernet")}]},"altitude":{"kind":"property","key":"altitudeMm"}},
                {"partType":"hw.gpu.h100","availability":"pathOnly","deviceKind":"gpu","configuration":{"kind":"fixed","value":gpu},"altitude":{"kind":"fixed","altitudeMm":0}}]});
        let mut result = Self {
            base,
            extension,
            physics,
            map,
        };
        result.rebind();
        result
    }
    fn rebind(&mut self) {
        let mut effective = self.base.clone();
        effective.version = "effective.1".into();
        effective.parts.extend(self.extension.parts.clone());
        self.map["partCatalog"]["sha256"] =
            json!(digest(b"cogore/path/parts/v1\0", &effective).unwrap());
        self.map["physics"]["sha256"] = json!(physics_catalog_hash(&self.physics).unwrap());
    }
    fn run(&self) -> Result<ValidatedPathPartMap, PathError> {
        let map = PathPartMap::parse_json(self.map.to_string().as_bytes())?;
        validate_path_part_map(
            &map,
            &self.base,
            &self.extension,
            &PhysicsVersion::new("effective.1").unwrap(),
            &self.physics,
        )
    }
}

#[test]
fn exact_provenance_profiles_and_canonical_bytes_are_bound() {
    let fixture = Fixture::new();
    let checked = fixture.run().unwrap();
    assert_eq!(checked.parts().version, "effective.1");
    assert_eq!(checked.parts().parts.len(), 2);
    assert_eq!(
        checked.mapping("hw.gpu.h100").unwrap().device_kind,
        DeviceKind::Gpu
    );
    assert_eq!(checked.map_sha256().len(), 64);
    assert_eq!(checked.catalog_sha256().len(), 64);
    assert_eq!(
        canonical_bytes(&json!({"z":[2,1],"a":{"é":3,"b":4}})).unwrap(),
        "{\"a\":{\"b\":4,\"é\":3},\"z\":[2,1]}".as_bytes()
    );
    assert_eq!(
        canonical_bytes(checked.map()).unwrap(),
        canonical_bytes(&serde_json::from_str::<PathPartMap>(&fixture.map.to_string()).unwrap())
            .unwrap()
    );
}

#[test]
fn empty_map_is_valid_without_authorizing_any_part() {
    let mut f = Fixture::new();
    f.map["parts"] = json!([]);
    let checked = f.run().unwrap();
    assert!(checked.mapping("host.gpu.h100").is_err());
    assert!(checked.mapping("hw.gpu.h100").is_err());
}

#[test]
fn raw_map_rejects_lost_fraction_duplicate_null_and_unknown_fields() {
    let f = Fixture::new();
    let raw = f.map.to_string();
    for token in [
        "1.00000000000000001",
        "1000000000000000.1",
        "1e-999",
        "-0",
        "9007199254740992",
    ] {
        assert!(
            PathPartMap::parse_json(
                raw.replace("\"schema\":1", &format!("\"schema\":{token}"))
                    .as_bytes()
            )
            .is_err(),
            "{token}"
        );
    }
    for token in ["1.0", "1000e-3"] {
        assert!(
            PathPartMap::parse_json(
                raw.replace("\"schema\":1", &format!("\"schema\":{token}"))
                    .as_bytes()
            )
            .is_ok()
        );
    }
    assert!(PathPartMap::parse_json(raw.replacen('{', "{\"schema\":1,", 1).as_bytes()).is_err());
    for (pointer, value) in [
        (
            "/parts/0/configuration/cases/0/configuration/gpuProfileId",
            Value::Null,
        ),
        (
            "/parts/0/configuration/cases/0/configuration/ports/0/receive",
            Value::Null,
        ),
    ] {
        let mut value_map = f.map.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        value_map.pointer_mut(parent).unwrap()[key] = value;
        assert!(PathPartMap::parse_json(value_map.to_string().as_bytes()).is_err());
    }
    let mut unknown = f.map.clone();
    unknown["parts"][0]["extra"] = json!(true);
    assert!(PathPartMap::parse_json(unknown.to_string().as_bytes()).is_err());
    assert!(PathPartMap::parse_json(&vec![b' '; 2 * 1024 * 1024 + 1]).is_err());
}

#[test]
fn catalog_origin_and_same_version_mutation_are_checked() {
    for mutation in 0..5 {
        let mut f = Fixture::new();
        match mutation {
            0 => {
                f.map["parts"][0]["availability"] = json!("pathOnly");
            }
            1 => {
                f.extension
                    .parts
                    .insert("shared.endpoint".into(), part("shared.endpoint"));
                f.rebind();
            }
            2 => {
                f.base.parts.get_mut("shared.endpoint").unwrap().glyph = "changed".into();
            }
            3 => {
                f.map["partCatalog"]["version"] = json!("other");
            }
            _ => {
                f.base.parts.get_mut("shared.endpoint").unwrap().id = "different".into();
                f.rebind();
            }
        }
        assert!(f.run().is_err(), "{mutation}");
    }
    let mut f = Fixture::new();
    f.map["physics"]["sha256"] = json!("0".repeat(64));
    assert!(f.run().is_err());
}

#[test]
fn labels_and_legacy_names_never_select_a_device_kind() {
    let mut f = Fixture::new();
    let part = f.base.parts.get_mut("shared.endpoint").unwrap();
    part.family = "gpu".into();
    part.glyph = "hw.gpu.h100".into();
    f.rebind();
    assert_eq!(
        f.run()
            .unwrap()
            .mapping("shared.endpoint")
            .unwrap()
            .device_kind,
        DeviceKind::Endpoint
    );
    let legacy: PartSpec = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/parts/host.gpu.h100.json"
    ))
    .unwrap();
    assert!(legacy.ports.is_empty());
    f.base.parts.insert(legacy.id.clone(), legacy);
    f.rebind();
    assert!(f.run().unwrap().mapping("host.gpu.h100").is_err());
}

#[test]
fn every_unused_case_profile_port_and_slot_is_checked() {
    for mutation in 0..9 {
        let mut f = Fixture::new();
        let config = &mut f.map["parts"][0]["configuration"]["cases"][1]["configuration"];
        match mutation {
            0 => config["ports"][0]["egress"]["profileId"] = json!("missing"),
            1 => config["ports"][0]["egress"]["profileId"] = json!("raw"),
            2 => config["ports"][0]["portId"] = json!("in"),
            3 => config["ports"][1]["portId"] = json!("out"),
            4 => {
                let row = config["ports"][0].clone();
                config["ports"].as_array_mut().unwrap().push(row);
            }
            5 => config["ports"][0] = json!({"portId":"out"}),
            6 => config["delays"][0]["action"]["profileId"] = json!("nic"),
            7 => {
                let row = config["delays"][0].clone();
                config["delays"].as_array_mut().unwrap().push(row);
            }
            _ => config["gpuProfileId"] = json!("gpu"),
        }
        assert!(f.run().is_err(), "{mutation}");
    }
}

#[test]
fn gpu_uses_one_direction_rate_and_exact_fixed_cost() {
    for (field, value) in [
        ("rateBps", json!(7200000000000_u64)),
        ("fixedPs", json!("3000001")),
    ] {
        let mut f = Fixture::new();
        let mut p = serde_json::to_value(&f.physics).unwrap();
        p["profiles"][1][field] = value;
        f.physics = serde_json::from_value(p).unwrap();
        f.rebind();
        assert!(f.run().unwrap_err().message.contains("one-direction"));
    }
    for mutation in [json!("device"), Value::Null] {
        let mut f = Fixture::new();
        f.map["parts"][1]["configuration"]["value"]["gpuProfileId"] = mutation;
        assert!(f.run().is_err());
    }
}

#[test]
fn finite_selector_set_and_default_match_exactly() {
    for mutation in 0..5 {
        let mut f = Fixture::new();
        match mutation {
            0 => {
                f.map["parts"][0]["configuration"]["cases"][1]["value"] = json!("unknown");
            }
            1 => {
                f.map["parts"][0]["configuration"]["cases"][1]["value"] = json!("fast");
            }
            2 => {
                f.map["parts"][0]["configuration"]["cases"] = json!([]);
            }
            3 => {
                f.map["parts"][0]["configuration"]["key"] = json!("nested.mode");
            }
            _ => {
                if let cogore_content::PropertySpec::String { default, .. } = f
                    .base
                    .parts
                    .get_mut("shared.endpoint")
                    .unwrap()
                    .props
                    .get_mut("mode")
                    .unwrap()
                {
                    *default = "missing".into();
                }
                f.rebind();
            }
        };
        assert!(f.run().is_err(), "{mutation}");
    }
}

#[test]
fn altitude_defaults_are_checked_before_rounding_and_numeric_bounds_hold() {
    for value in [-0.0, 0.0000001, -1.0, 1_000_000_000_001.0, f64::INFINITY] {
        let mut f = Fixture::new();
        if let cogore_content::PropertySpec::Number { default, .. } = f
            .base
            .parts
            .get_mut("shared.endpoint")
            .unwrap()
            .props
            .get_mut("altitudeMm")
            .unwrap()
        {
            *default = value;
        }
        f.rebind();
        assert!(f.run().is_err(), "{value}");
    }
    for value in [0, 1_000_000_000_000_u64] {
        let mut f = Fixture::new();
        f.map["parts"][1]["altitude"]["altitudeMm"] = json!(value);
        assert!(f.run().is_ok());
    }
    for (field, value) in [
        ("mtuPayloadBytes", json!(45)),
        ("mtuPayloadBytes", json!(9001)),
        ("queue", json!({"capacityBytes":16777217,"maxFrames":1})),
        ("queue", json!({"capacityBytes":1,"maxFrames":8193})),
    ] {
        let mut f = Fixture::new();
        f.map["parts"][0]["configuration"]["cases"][0]["configuration"]["ports"][0]["egress"]
            [field] = value;
        assert!(f.run().is_err());
    }
}

#[test]
fn pcie_lanes_and_both_port_capabilities_are_exact() {
    let mut f = Fixture::new();
    f.map["parts"][0]["configuration"] = json!({"kind":"fixed","value":config("pcie")});
    assert!(f.run().is_ok());
    for lanes in [0, 3, 5, 17] {
        let mut bad = f.map.clone();
        bad["parts"][0]["configuration"]["value"]["ports"][0]["egress"]["lanes"] = json!(lanes);
        let old = std::mem::replace(&mut f.map, bad);
        assert!(f.run().is_err());
        f.map = old;
    }
    let egress = config("raw")["ports"][0]["egress"].clone();
    f.map["parts"][0]["configuration"]["value"]["ports"] =
        json!([{"portId":"both","receive":"raw","egress":egress}]);
    assert!(f.run().is_ok());
}

#[test]
fn row_totals_reject_before_lookup_and_programmatic_shape_is_rechecked() {
    let f = Fixture::new();
    let mut map = PathPartMap::parse_json(f.map.to_string().as_bytes()).unwrap();
    let mut row = map.parts[0].clone();
    if let ConfigurationSource::Property { cases, .. } = &mut row.configuration {
        cases.resize(64, cases[0].clone());
    }
    map.parts = vec![row.clone(); 17];
    let error = validate_path_part_map(
        &map,
        &f.base,
        &f.extension,
        &PhysicsVersion::new("effective.1").unwrap(),
        &f.physics,
    )
    .unwrap_err();
    assert!(error.message.contains("1024"));
    if let ConfigurationSource::Property { cases, .. } = &mut row.configuration {
        for case in cases {
            case.configuration
                .ports
                .resize(64, case.configuration.ports[0].clone());
            case.configuration
                .delays
                .resize(64, case.configuration.delays[0].clone());
        }
    }
    map.parts = vec![row; 2];
    let error = validate_path_part_map(
        &map,
        &f.base,
        &f.extension,
        &PhysicsVersion::new("effective.1").unwrap(),
        &f.physics,
    )
    .unwrap_err();
    assert!(error.message.contains("8192"));
    map = PathPartMap::parse_json(f.map.to_string().as_bytes()).unwrap();
    map.schema = 2;
    assert!(
        validate_path_part_map(
            &map,
            &f.base,
            &f.extension,
            &PhysicsVersion::new("effective.1").unwrap(),
            &f.physics
        )
        .is_err()
    );
}

#[test]
fn all_source_bytes_stay_fixed_on_success_and_late_failure() {
    let mut f = Fixture::new();
    let before = serde_json::to_vec(&f.map).unwrap();
    f.run().unwrap();
    assert_eq!(serde_json::to_vec(&f.map).unwrap(), before);
    f.map["parts"][1]["configuration"]["value"]["ports"][0]["egress"]["profileId"] =
        json!("absent");
    let before = serde_json::to_vec(&f.map).unwrap();
    assert!(f.run().is_err());
    assert_eq!(serde_json::to_vec(&f.map).unwrap(), before);
}

#[test]
fn exact_configuration_and_row_totals_pass_then_one_extra_row_rejects() {
    let mut f = Fixture::new();
    f.base.parts.clear();
    f.extension.parts.clear();
    let names: Vec<String> = (0..64).map(|index| format!("case{index}")).collect();
    let mut rows = Vec::new();
    for index in 0..16 {
        let name = format!("part.{index}");
        let mut p = part(&name);
        if let cogore_content::PropertySpec::String {
            values, default, ..
        } = p.props.get_mut("mode").unwrap()
        {
            *values = names.clone();
            *default = names[0].clone();
        }
        let prototype = p.ports[0].clone();
        p.ports = (0..9)
            .map(|at| {
                let mut port = prototype.clone();
                port.id = format!("p{at}");
                port
            })
            .collect();
        f.base.parts.insert(name.clone(), p);
        let ports:Vec<Value>=(0..8).map(|at|json!({"portId":format!("p{at}"),"egress":{"kind":"ethernet","profileId":"eth","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":4}}})).collect();
        let cases: Vec<Value> = names
            .iter()
            .map(|name| json!({"value":name,"configuration":{"ports":ports,"delays":[]}}))
            .collect();
        rows.push(json!({"partType":name,"availability":"shared","deviceKind":"endpoint","configuration":{"kind":"property","key":"mode","cases":cases},"altitude":{"kind":"fixed","altitudeMm":0}}));
    }
    f.map["parts"] = json!(rows);
    f.rebind();
    assert!(f.run().is_ok());
    let mut extra =
        f.map["parts"][0]["configuration"]["cases"][0]["configuration"]["ports"][0].clone();
    extra["portId"] = json!("p8");
    f.map["parts"][0]["configuration"]["cases"][0]["configuration"]["ports"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    assert!(f.run().unwrap_err().message.contains("8192"));
}

#[test]
fn map_part_bound_is_256_and_a_valid_catalog_mutation_changes_identity() {
    let mut f = Fixture::new();
    f.base.parts.clear();
    f.extension.parts.clear();
    let rows:Vec<Value>=(0..256).map(|index|{let name=format!("part.{index}");f.base.parts.insert(name.clone(),part(&name));json!({"partType":name,"availability":"shared","deviceKind":"endpoint","configuration":{"kind":"fixed","value":{"ports":[],"delays":[]}},"altitude":{"kind":"fixed","altitudeMm":0}})}).collect();
    f.map["parts"] = json!(rows);
    f.rebind();
    assert!(f.run().is_ok());
    let mut extra = f.map["parts"][0].clone();
    extra["partType"] = json!("part.256");
    f.map["parts"].as_array_mut().unwrap().push(extra);
    assert!(f.run().is_err());
    let mut f = Fixture::new();
    if let cogore_content::HardwareProfile::EthernetPort { fixed_ps, .. } =
        &mut f.physics.profiles[0]
    {
        *fixed_ps = cogore_content::Ps::new(1);
    }
    assert!(f.run().unwrap_err().path.contains("physics"));
}

#[test]
fn map_and_policy_digest_domains_match_independent_literal_bytes() {
    let map_bytes=br#"{"partCatalog":{"sha256":"0000000000000000000000000000000000000000000000000000000000000000","version":"parts.1"},"parts":[],"physics":{"sha256":"1111111111111111111111111111111111111111111111111111111111111111","version":"physics.1"},"schema":1,"version":"map.1"}"#;
    let map = PathPartMap::parse_json(map_bytes).unwrap();
    assert_eq!(canonical_bytes(&map).unwrap(), map_bytes);
    assert_eq!(
        digest(b"cogore/path/part-map/v1\0", &map).unwrap(),
        "a6b29b9a4ae3d8f0927c3867f63aa4aec584195e07e5bd3b133249de9a21251c"
    );
    let policy_bytes=br#"{"baseline":{"catalogVersion":"1","connections":[],"parts":[],"priceTable":"2026-10","schema":1,"zones":[]},"connections":[],"controlMirrors":[],"delayOwners":[],"kind":"fixedTopology","schema":1}"#;
    let policy: FixedBoardPolicy = serde_json::from_slice(policy_bytes).unwrap();
    assert_eq!(canonical_bytes(&policy).unwrap(), policy_bytes);
    assert_eq!(
        digest(b"cogore/path/board-policy/v1\0", &policy).unwrap(),
        "fd1b90d41c7b7ce9db8d2d51c909513dddb6dd1c214277d8ae3d275cfab9bd31"
    );
}
