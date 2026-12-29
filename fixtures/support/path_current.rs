//! Test support for current catalog identity. Historical fixture files stay exact.
#![allow(dead_code)]
use cogore_content::{PackAsset, PartCatalog};
use serde_json::{Value, value::RawValue};
use std::{collections::BTreeMap, path::Path};

fn sorted(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Object(rows) => {
            out.push(b'{');
            let ordered: BTreeMap<_, _> = rows.iter().collect();
            for (at, (key, value)) in ordered.into_iter().enumerate() {
                if at > 0 {
                    out.push(b',')
                }
                serde_json::to_writer(&mut *out, key).unwrap();
                out.push(b':');
                sorted(value, out)
            }
            out.push(b'}');
        }
        Value::Array(rows) => {
            out.push(b'[');
            for (at, row) in rows.iter().enumerate() {
                if at > 0 {
                    out.push(b',')
                }
                sorted(row, out)
            }
            out.push(b']');
        }
        _ => serde_json::to_writer(out, value).unwrap(),
    }
}
pub fn parts_hash(base: &PartCatalog, extension: &PartCatalog, version: &str) -> String {
    let mut effective = base.clone();
    effective.version = version.into();
    for (key, row) in &extension.parts {
        assert!(effective.parts.insert(key.clone(), row.clone()).is_none());
    }
    let mut bytes = b"cogore/path/parts/v1\0".to_vec();
    sorted(&serde_json::to_value(&effective).unwrap(), &mut bytes);
    cogore_content::sha256(&bytes)
}
fn exact_integers(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            let n = number.as_f64().unwrap();
            if n.fract() == 0.0
                && n.abs() <= 9_007_199_254_740_991.0
                && !(n == 0.0 && n.is_sign_negative())
            {
                *number = serde_json::Number::from(n as i64);
            }
        }
        Value::Array(rows) => rows.iter_mut().for_each(exact_integers),
        Value::Object(rows) => rows.values_mut().for_each(exact_integers),
        _ => {}
    }
}
pub fn semantic_reply(raw: &str) -> Value {
    fn visit(value: &mut Value) {
        match value {
            Value::Object(rows) => {
                for key in ["inputHash", "resultHash", "pendingStateHash"] {
                    if let Some(hash) = rows.remove(key) {
                        let hash = hash.as_str().unwrap();
                        assert_eq!(hash.len(), 64);
                        assert!(
                            hash.bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                        );
                    }
                }
                for value in rows.values_mut() {
                    visit(value)
                }
            }
            Value::Array(rows) => rows.iter_mut().for_each(visit),
            _ => {}
        }
    }
    let mut value: Value = serde_json::from_str(raw).unwrap();
    visit(&mut value);
    value
}
fn update(asset: &mut Value, files: &BTreeMap<String, Vec<u8>>) {
    let bytes = &files[asset["path"].as_str().unwrap()];
    asset["bytes"] = serde_json::json!(bytes.len());
    asset["sha256"] = serde_json::json!(cogore_content::sha256(bytes));
}
pub struct CurrentFixture {
    pub manifest: Vec<u8>,
    pub files: BTreeMap<String, Vec<u8>>,
    pub proof: Value,
}
pub fn current_fixture(root: &Path) -> CurrentFixture {
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    let proof: Value = serde_json::from_slice(&read("proof.json")).unwrap();
    let original = read("manifest.json");
    assert_eq!(
        cogore_content::sha256(&original),
        proof["manifest"]["sha256"]
    );
    let mut manifest: Value = serde_json::from_slice(&original).unwrap();
    let resource_path = manifest["path"]["path"].as_str().unwrap().to_owned();
    let mut resource: Value = serde_json::from_slice(&read(&resource_path)).unwrap();
    let descriptors = std::iter::once(&manifest["core"])
        .chain(std::iter::once(&manifest["path"]))
        .chain(["physics", "partsExtension", "partMap", "boardPolicies"].map(|key| &resource[key]))
        .chain(["coreJs", "coreWasm", "labsJs", "labsWasm"].map(|key| &proof["modules"][key]));
    let mut files = BTreeMap::new();
    for descriptor in descriptors {
        let asset: PackAsset = serde_json::from_value(descriptor.clone()).unwrap();
        let bytes = read(&asset.path);
        assert_eq!(bytes.len() as u64, asset.bytes);
        assert_eq!(cogore_content::sha256(&bytes), asset.sha256);
        assert!(files.insert(asset.path, bytes).is_none());
    }
    let core_path = manifest["core"]["path"].as_str().unwrap().to_owned();
    let map_path = resource["partMap"]["path"].as_str().unwrap().to_owned();
    let extension: PartCatalog =
        serde_json::from_slice(&files[resource["partsExtension"]["path"].as_str().unwrap()])
            .unwrap();
    let core = &files[&core_path];
    let fields: BTreeMap<&str, &RawValue> = serde_json::from_slice(core).unwrap();
    let old_catalog: PartCatalog = serde_json::from_str(fields["catalog"].get()).unwrap();
    let mut map: Value = serde_json::from_slice(&files[&map_path]).unwrap();
    let version = map["partCatalog"]["version"].as_str().unwrap().to_owned();
    assert_eq!(
        map["partCatalog"]["sha256"],
        parts_hash(&old_catalog, &extension, &version)
    );
    let base = cogore_sim::resources::Resources::builtin();
    let mut current = serde_json::to_value(&base.catalog).unwrap();
    exact_integers(&mut current);
    let current = serde_json::to_vec(&current).unwrap();
    let start = fields["catalog"].get().as_ptr() as usize - core.as_ptr() as usize;
    let end = start + fields["catalog"].get().len();
    let new_core = [&core[..start], current.as_slice(), &core[end..]].concat();
    // Every original source byte outside the catalog slice is retained.
    assert_eq!(&new_core[..start], &core[..start]);
    assert_eq!(&new_core[start + current.len()..], &core[end..]);
    files.insert(core_path, new_core);
    map["partCatalog"]["sha256"] =
        serde_json::json!(parts_hash(&base.catalog, &extension, &version));
    files.insert(map_path, serde_json::to_vec(&map).unwrap());
    update(&mut resource["core"], &files);
    update(&mut resource["partMap"], &files);
    files.insert(resource_path, serde_json::to_vec(&resource).unwrap());
    update(&mut manifest["core"], &files);
    update(&mut manifest["path"], &files);
    CurrentFixture {
        manifest: serde_json::to_vec(&manifest).unwrap(),
        files,
        proof,
    }
}
