//! Prints the current catalog identity of each Path part map, for a catalog
//! change: `cargo run -p cogore-sim --example path_catalog_shas`.
//! Each line: map file, recorded sha256, current sha256.
#[path = "../../../fixtures/support/path_current.rs"]
mod current;

use cogore_content::PartCatalog;
use std::{fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = root.join("packages/content");
    let base = &cogore_sim::resources::Resources::builtin().catalog;
    let mut maps = vec![(
        content.join("catalog/path/part-map.json"),
        content.join("catalog/path/extension.json"),
    )];
    let mut levels: Vec<_> = fs::read_dir(content.join("path"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("part-map.json").is_file())
        .collect();
    levels.sort();
    for level in levels {
        let extension = if level.join("extension.json").is_file() {
            level.join("extension.json")
        } else {
            content.join("catalog/path/extension.json")
        };
        maps.push((level.join("part-map.json"), extension));
    }
    for (map_path, extension_path) in maps {
        let map: serde_json::Value = serde_json::from_slice(&fs::read(&map_path).unwrap()).unwrap();
        let extension: PartCatalog =
            serde_json::from_slice(&fs::read(&extension_path).unwrap()).unwrap();
        let version = map["partCatalog"]["version"].as_str().unwrap();
        let recorded = map["partCatalog"]["sha256"].as_str().unwrap();
        println!(
            "{} {} {}",
            map_path.strip_prefix(&root).unwrap_or(&map_path).display(),
            recorded,
            current::parts_hash(base, &extension, version)
        );
    }
}
