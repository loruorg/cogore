//! A challenge stage that is a Path level gets its own checked Path pack, built from the
//! shared assets of its challenge. Minimal module bytes are valid closure fixtures.
#[path = "support/metal01.rs"]
mod metal;
use cogore_cli::{path_pack::publish::build_level, source::Source};
use std::{fs, path::PathBuf};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let value = Self(std::env::temp_dir().join(format!(
            "path-stage-publisher-{}-{}",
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
fn one_stage_of_each_path_challenge_publishes_with_its_own_policy() {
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
    for (challenge, id) in [
        ("trading-link", "trading-link-s1"),
        ("training-cluster", "training-cluster-s2"),
    ] {
        let output = scratch.0.join(id);
        let manifest = build_level(&source, id, &modules, &["en"], &output).unwrap();
        assert!(manifest.content_version.starts_with("dev-path-"));
        let bytes = fs::read(output.join("manifest.json")).unwrap();
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("path-deployment.json")).unwrap())
                .unwrap();
        assert_eq!(record["manifest"]["sha256"], cogore_content::sha256(&bytes));
        let proof: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("path-author-proof.json")).unwrap())
                .unwrap();
        assert_eq!(proof["levelIds"], serde_json::json!([id]));
        assert_eq!(proof["reference"]["pass"], true);
        assert_eq!(proof["reference"]["stars"], 3);
        assert_eq!(proof["naive"]["pass"], false);
        assert_eq!(proof["blank"]["pass"], false);
        // The pack holds only this stage: its level, its policy record, its English text.
        let manifest_value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let read = |key: &str| -> serde_json::Value {
            let path = manifest_value[key]["path"].as_str().unwrap();
            serde_json::from_slice(&fs::read(output.join(path)).unwrap()).unwrap()
        };
        let core = read("core");
        assert_eq!(
            core["levels"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [id]
        );
        let resources = read("path");
        let policies: serde_json::Value = serde_json::from_slice(
            &fs::read(output.join(resources["boardPolicies"]["path"].as_str().unwrap())).unwrap(),
        )
        .unwrap();
        assert_eq!(
            policies.as_object().unwrap().keys().collect::<Vec<_>>(),
            [id]
        );
        let shared: serde_json::Value = serde_json::from_slice(
            &fs::read(
                metal::root()
                    .join("packages/content/path")
                    .join(challenge)
                    .join("board-policies.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(policies[id], shared[id]);
        let english = manifest_value["locales"]["en"]["path"].as_str().unwrap();
        let words: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join(english)).unwrap()).unwrap();
        let text: serde_json::Value = serde_json::from_slice(
            &fs::read(
                metal::root()
                    .join("packages/content/text/en/challenges")
                    .join(format!("{challenge}.json")),
            )
            .unwrap(),
        )
        .unwrap();
        let stage = id.rsplit_once('-').unwrap().1;
        assert_eq!(words["levels"][id], text["stages"][stage]);
        // A stage pack carries English text only, and the output folder must be new.
        assert!(build_level(&source, id, &modules, &["en", "fr"], &scratch.0.join("fr")).is_err());
        assert!(build_level(&source, id, &modules, &["en"], &output).is_err());
    }
    // A challenge with a normal final stage has no Path burn-in pack.
    assert!(
        build_level(
            &source,
            "url-shortener-burn-in",
            &modules,
            &["en"],
            &scratch.0.join("burn-in")
        )
        .is_err()
    );
    // A stage that the challenge does not have is not a level.
    assert!(
        build_level(
            &source,
            "training-cluster-s9",
            &modules,
            &["en"],
            &scratch.0.join("s9")
        )
        .is_err()
    );
}
