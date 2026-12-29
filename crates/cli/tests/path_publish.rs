//! Test native author publication and byte authority. Minimal module bytes are
//! valid closure fixtures; browser execution is a separate acceptance gate.
#[path = "support/metal01.rs"]
mod metal;
use cogore_cli::{path_pack::publish::build_level, source::Source};
use std::{fs, path::PathBuf};
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let value = Self(std::env::temp_dir().join(format!(
                "path-publisher-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            )));
        fs::create_dir_all(&value.0).unwrap();
        value
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn checked_publication_uses_real_author_sources_and_rejects_changed_modules() {
    let scratch = Scratch::new();
    let fixture = metal::Fixture::load(false);
    let modules = scratch.0.join("modules");
    fs::create_dir_all(&modules).unwrap();
    for (name, bytes) in &fixture.files {
        let file = modules.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    fs::write(
        modules.join("module-assets.json"),
        serde_json::to_vec(&fixture.modules).unwrap(),
    )
    .unwrap();
    let source = Source::load(&metal::root()).unwrap();
    for id in ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] {
        let output = scratch.0.join(id);
        let manifest = build_level(&source, id, &modules, &["en"], &output).unwrap();
        assert!(manifest.content_version.starts_with("dev-path-"));
        assert!(manifest.locales.contains_key(&cogore_content::Locale::En));
        let bytes = fs::read(output.join("manifest.json")).unwrap();
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("path-deployment.json")).unwrap())
                .unwrap();
        assert_eq!(record["manifest"]["sha256"], cogore_content::sha256(&bytes));
        let proof: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("path-author-proof.json")).unwrap())
                .unwrap();
        assert_eq!(proof["complete"], false);
        assert_eq!(proof["reference"]["stars"], 3);
        assert_eq!(proof["naive"]["pass"], false);
        assert_eq!(proof["blank"]["pass"], false);
        assert!(build_level(&source, id, &modules, &["en"], &output).is_err());
    }
    fs::write(modules.join(&fixture.modules.labs_wasm.path), b"changed").unwrap();
    let output = scratch.0.join("must-not-exist");
    assert!(build_level(&source, "metal-01", &modules, &["en"], &output).is_err());
    assert!(!output.exists());
}

#[test]
fn planetary_path_parts_unlock_in_light_and_not_in_metal() {
    let mut source = Source::load(&metal::root()).unwrap();
    let extension: cogore_content::PartCatalog = serde_json::from_slice(
        &fs::read(source.content.join("catalog/path/extension.json")).unwrap(),
    )
    .unwrap();
    source.catalog.parts.extend(extension.parts);
    let mut level: cogore_content::LevelSpec = serde_json::from_slice(
        &fs::read(source.content.join("levels/light/light-01.json")).unwrap(),
    )
    .unwrap();
    source.check_board_unlocks(&level, &level.given).unwrap();
    level.world = serde_json::from_value(serde_json::json!("metal")).unwrap();
    // A supplied part is exempt. The same planetary parts placed by the player are not.
    source.check_board_unlocks(&level, &level.given).unwrap();
    let board = level.given.clone();
    level.given.parts.clear();
    assert!(source.check_board_unlocks(&level, &board).is_err());
}
