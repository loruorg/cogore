#[path = "../../../fixtures/support/path_current.rs"]
mod current;
use cogore_content::{BoardSnapshot, PartCatalog};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf};
fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let id = std::env::var("LIGHT_PREP_ID").unwrap();
    assert!(id == "light-02" || id == "light-07");
    let assets = root.join("packages/content/path").join(&id);
    let ext: PartCatalog = serde_json::from_slice(
        &fs::read(if assets.join("extension.json").exists() {
            assets.join("extension.json")
        } else {
            root.join("packages/content/catalog/path/extension.json")
        })
        .unwrap(),
    )
    .unwrap();
    let base = &cogore_sim::resources::Resources::builtin().catalog;
    let mut map: Value =
        serde_json::from_slice(&fs::read(assets.join("part-map.json")).unwrap()).unwrap();
    let version = map["partCatalog"]["version"].as_str().unwrap().to_owned();
    map["partCatalog"]["sha256"] = json!(current::parts_hash(base, &ext, &version));
    let mut catalog = base.clone();
    catalog.version = version;
    catalog.parts.extend(ext.parts);
    let mut boards = BTreeMap::new();
    for option in if id == "light-02" {
        vec!["ref", "naive"]
    } else {
        vec!["ref", "naive", "alt"]
    } {
        let path = format!("./{id}.{option}.json");
        let board: BoardSnapshot = serde_json::from_slice(
            &fs::read(root.join("packages/content/levels/light").join(&path)).unwrap(),
        )
        .unwrap();
        boards.insert(
            path,
            cogore_content::canonicalize(&board, &catalog).unwrap(),
        );
    }
    let destination = std::env::var_os("LIGHT_PREP_OUTPUT").expect("Set a private output path");
    fs::write(
        destination,
        serde_json::to_vec_pretty(
            &json!({"map":map,"boards":boards,"sourceRoot":env!("CARGO_MANIFEST_DIR")}),
        )
        .unwrap(),
    )
    .unwrap();
}
