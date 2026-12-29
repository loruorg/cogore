//! Frozen scenarios test old model rules. They are not campaign content.
use cogore_cli::source::{LoadedLevel, Source, read_json};
use cogore_content::{LevelText, validate};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, sync::Once};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retired-levels")
}

pub fn fixture_ids() -> Vec<String> {
    let manifest: serde_json::Value = read_json(&root().join("manifest.json")).unwrap();
    serde_json::from_value(manifest["ids"].clone()).unwrap()
}

fn verify_bytes() {
    static CHECKED: Once = Once::new();
    CHECKED.call_once(|| {
        let manifest: serde_json::Value = read_json(&root().join("manifest.json")).unwrap();
        for (path, row) in manifest["files"].as_object().unwrap() {
            let bytes = fs::read(root().join(path)).unwrap();
            let actual: String = Sha256::digest(bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            assert_eq!(Some(actual.as_str()), row["sha256"].as_str(), "{path}");
        }
    });
}

pub fn load(source: &Source, id: &str) -> LoadedLevel {
    if !fixture_ids().iter().any(|value| value == id) {
        return source.load_level(id).unwrap();
    }
    verify_bytes();
    assert!(source.load_level(id).is_err(), "retired campaign ID: {id}");
    let world = id.split_once('-').unwrap().0;
    let path = root().join("levels").join(world).join(format!("{id}.json"));
    let level = LoadedLevel {
        spec: read_json(&path).unwrap(),
        path,
    };
    assert_eq!(level.spec.id, id);
    source.check_level(&level.spec).unwrap();
    source.check_reference_unlocks(&level).unwrap();
    text(source, &level, "en");
    level
}

pub fn text(source: &Source, level: &LoadedLevel, locale: &str) -> LevelText {
    if !fixture_ids().iter().any(|id| id == &level.spec.id) {
        return source.text(level, locale).unwrap();
    }
    verify_bytes();
    assert!(cogore_cli::source::LOCALES.contains(&locale));
    let world = level.spec.id.split_once('-').unwrap().0;
    let path = root()
        .join("text")
        .join(locale)
        .join("levels")
        .join(world)
        .join(format!("{}.json", level.spec.id));
    let text: LevelText = read_json(&path).unwrap();
    validate::validate_level_text(&level.spec, &text).unwrap();
    text
}
