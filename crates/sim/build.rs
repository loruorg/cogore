use std::{env, fs, path::PathBuf};

#[path = "build/catalog.rs"]
mod catalog;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content");
    let dir = root.join("catalog/parts");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut parts = serde_json::Map::new();
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .expect("catalog directory")
        .map(|entry| entry.expect("catalog entry").path())
        .collect();
    paths.sort();
    for path in paths {
        if path.extension().is_some_and(|ext| ext == "json") {
            println!("cargo:rerun-if-changed={}", path.display());
            let part: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).expect("catalog file"))
                    .expect("catalog JSON");
            let id = part["id"].as_str().expect("catalog id");
            // These roles enter only through the checked V2 resource loader.
            // Keep all fixed model definitions, including queue.work, unchanged.
            if cogore_content::lab_scope::lab_part_scope(id)
                == Some(cogore_content::lab_scope::LabPartScope::WorkQueueV2)
            {
                continue;
            }
            parts.insert(id.into(), part);
        }
    }
    let value = serde_json::json!({"version":"1", "parts":parts});
    let typed: cogore_content::PartCatalog =
        serde_json::from_value(value.clone()).expect("typed built-in catalog");
    // Path validates the complete typed catalog against this fixed build identity.
    // Keep every field and serde default in the same serialization as runtime.
    let typed_bytes = serde_json::to_vec(&typed).expect("typed catalog identity bytes");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").expect("build output")).join("catalog-sha256.txt"),
        cogore_content::sha256(&typed_bytes),
    )
    .expect("write typed catalog identity");
    let protocols_path = root.join("catalog/protocols.json");
    let network_path = root.join("catalog/network.json");
    println!("cargo:rerun-if-changed={}", protocols_path.display());
    println!("cargo:rerun-if-changed={}", network_path.display());
    let protocols = serde_json::from_slice(&fs::read(protocols_path).expect("protocol file"))
        .expect("typed built-in protocols");
    let network = serde_json::from_slice(&fs::read(network_path).expect("network file"))
        .expect("typed built-in network");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").expect("build output")).join("catalog.bin"),
        catalog::encode(&typed, &protocols, &network),
    )
    .expect("write packed catalog");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").expect("build output")).join("catalog.json"),
        serde_json::to_vec(&value).expect("catalog encoding"),
    )
    .expect("write catalog");
}
