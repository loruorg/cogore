#![cfg(feature = "lab-codec")]

use cogore_content::{PackManifest, PathPackResources};
use serde_json::{Value, json};

fn asset(path: &str) -> Value {
    json!({"path":path,"sha256":"0".repeat(64),"bytes":1})
}

fn manifest() -> Value {
    json!({
        "schema":1,"contentVersion":"test-pack","simVersion":"1.1.0",
        "core":asset("test-pack/core.json"),"locales":{"en":asset("test-pack/en.json")}
    })
}

fn resources() -> Value {
    json!({
        "schema":1,"capability":"path-v1","contentVersion":"test-pack","simVersion":"1.1.0",
        "core":asset("test-pack/core.json"),"catalogVersion":"path-1",
        "physics":asset("path/physics.json"),"partsExtension":asset("path/parts.json"),
        "partMap":asset("path/map.json"),"boardPolicies":asset("path/policies.json"),
        "modules":{
            "coreJs":asset("wasm/core.js"),"coreWasm":asset("wasm/core.wasm"),
            "labsJs":asset("wasm/labs.js"),"labsWasm":asset("wasm/labs.wasm")
        }
    })
}

#[test]
fn omitted_path_keeps_the_existing_manifest_wire_bytes() {
    let value: PackManifest = serde_json::from_value(manifest()).unwrap();
    assert!(value.path.is_none());
    assert_eq!(
        serde_json::to_vec(&value).unwrap(),
        include_bytes!("fixtures/manifest-before-path.compact.json")
    );
    // The CLI writer uses to_vec_pretty with no final newline.
    assert_eq!(
        serde_json::to_vec_pretty(&value).unwrap(),
        include_bytes!("fixtures/manifest-before-path.pretty.json")
    );
}

#[test]
fn path_asset_is_optional_but_a_present_record_must_be_closed() {
    let mut value = manifest();
    value["path"] = asset("path/resources.json");
    let decoded: PackManifest = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(decoded.path.as_ref().unwrap().path, "path/resources.json");
    assert_eq!(serde_json::to_value(decoded).unwrap(), value);
    for bad in [Value::Null, json!("path/resources.json"), json!({})] {
        let mut changed = value.clone();
        changed["path"] = bad;
        assert!(serde_json::from_value::<PackManifest>(changed).is_err());
    }
    value["path"]["module"] = json!("unapproved.js");
    assert!(serde_json::from_value::<PackManifest>(value).is_err());
}

#[test]
fn lazy_path_record_requires_exact_schema_capability_and_module_slots() {
    let original = resources();
    let parsed: PathPackResources = serde_json::from_value(original.clone()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), original);
    for (field, bad) in [
        ("schema", json!(0)),
        ("schema", json!(2)),
        ("schema", json!(1.0)),
        ("schema", json!("1")),
        ("capability", json!("path-v2")),
        ("catalogVersion", json!("")),
        ("modules", json!({})),
    ] {
        let mut changed = original.clone();
        changed[field] = bad;
        assert!(serde_json::from_value::<PathPackResources>(changed).is_err());
    }
    for field in ["coreJs", "coreWasm", "labsJs", "labsWasm"] {
        let mut changed = original.clone();
        changed["modules"].as_object_mut().unwrap().remove(field);
        assert!(serde_json::from_value::<PathPackResources>(changed).is_err());
    }
    let mut unknown = original.clone();
    unknown["modules"]["remote"] = asset("remote.js");
    assert!(serde_json::from_value::<PathPackResources>(unknown).is_err());
    let mut unknown = original.clone();
    unknown["policy"] = json!({});
    assert!(serde_json::from_value::<PathPackResources>(unknown).is_err());
    let repeated = serde_json::to_string(&original)
        .unwrap()
        .replacen("{", "{\"schema\":1,", 1);
    assert!(serde_json::from_str::<PathPackResources>(&repeated).is_err());
    assert!(serde_json::from_value::<PathPackResources>(original).is_ok());
}

#[test]
fn manifest_schema_excludes_null_path_and_resource_schema_is_closed() {
    let schema = serde_json::to_value(schemars::schema_for!(PackManifest)).unwrap();
    assert_eq!(schema["properties"]["path"]["$ref"], "#/$defs/PackAsset");
    assert!(
        !schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("path"))
    );
    let schema = serde_json::to_value(schemars::schema_for!(PathPackResources)).unwrap();
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["properties"]["schema"]["const"], 1);
    assert_eq!(
        schema["$defs"]["PathModuleAssets"]["additionalProperties"],
        false
    );
}
