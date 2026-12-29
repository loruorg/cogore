//! The burn-in pack of a Path challenge (training-cluster-burn-in) is what the web runs
//! after the final stage. It must give the same report as the native challenge check: for
//! each final design (reference and alternatives) and for the naive board of the final
//! stage. Minimal module bytes are valid closure fixtures.
use cogore_cli::{
    challenge::{
        ValidatedChallenge,
        generic::{BURN_IN_SUFFIX, burn_in_level, path_stage},
    },
    path_pack::publish::build_level,
    source::Source,
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(path: PathBuf) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Write minimal module bytes and their descriptors, as the Path author tests do.
fn write_modules(directory: &std::path::Path) {
    let asset = |path: &str, bytes: &[u8]| {
        let file = directory.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
        cogore_content::PackAsset {
            path: path.into(),
            sha256: cogore_content::sha256(bytes),
            bytes: bytes.len() as u64,
        }
    };
    let modules = cogore_content::PathModuleAssets {
        core_js: asset(
            "modules/core.js",
            b"export const wasm=new URL('core_bg.wasm',import.meta.url);",
        ),
        core_wasm: asset("modules/core_bg.wasm", b"\0asm\x01\0\0\0"),
        labs_js: asset(
            "modules/labs.js",
            b"export const wasm=new URL('labs_bg.wasm',import.meta.url);",
        ),
        labs_wasm: asset("modules/labs_bg.wasm", b"\0asm\x01\0\0\0"),
        grade: None,
    };
    fs::write(
        directory.join("module-assets.json"),
        serde_json::to_vec(&modules).unwrap(),
    )
    .unwrap();
}

pub fn burn_in_pack_matches_the_challenge_check(id: &str, checked: &ValidatedChallenge) {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "path-burn-in-{id}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    let modules = scratch.0.join("modules");
    fs::create_dir_all(&modules).unwrap();
    write_modules(&modules);
    let source = Source::load(&root()).unwrap();
    let level_id = format!("{id}{BURN_IN_SUFFIX}");
    let output = scratch.0.join(&level_id);
    build_level(&source, &level_id, &modules, &["en"], &output).unwrap();
    let proof = read(output.join("path-author-proof.json"));
    assert_eq!(proof["levelIds"], json!([level_id]));
    let spec = &checked.built().spec;
    let last = spec.stages.last().unwrap();
    let evidence = checked.evidence();
    let par = &evidence.stages[&last.id].par;
    assert_eq!(
        proof["burnIn"],
        json!({"challenge": id, "stage": format!("{id}-{}", last.id), "par": par})
    );
    // The final designs: the same reports as the burn-in of the challenge check.
    let design = |name: &str| {
        let row = evidence
            .carried
            .iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("{id}: no final design {name}"));
        serde_json::to_value(&row.burn_in.report).unwrap()
    };
    assert_eq!(proof["reference"], design("reference"));
    assert_eq!(proof["reference"]["pass"], true);
    let alternatives = proof["alternatives"].as_array().unwrap();
    assert_eq!(alternatives.len(), last.level.alternatives.len());
    for (index, report) in alternatives.iter().enumerate() {
        assert_eq!(*report, design(&format!("alternative-{}", index + 1)));
    }
    // The naive board of the final stage in the same burn-in run.
    let extended = path_stage::source_for(&source, id).unwrap().unwrap();
    let naive = serde_json::from_slice(
        &fs::read(
            root()
                .join("packages/content/challenges")
                .join(format!("{id}.{}.naive.json", last.id)),
        )
        .unwrap(),
    )
    .unwrap();
    let run = path_stage::run(&extended, &burn_in_level(spec).unwrap(), naive, Some(par))
        .unwrap()
        .unwrap();
    assert!(!run.report.pass);
    assert_eq!(proof["naive"], serde_json::to_value(&run.report).unwrap());
    // The pack holds the final stage source and policy record under the burn-in ID, and
    // the final stage level with the burn-in seed and events.
    let manifest = read(output.join("manifest.json"));
    let asset = |key: &str| read(output.join(manifest[key]["path"].as_str().unwrap()));
    let core = asset("core");
    let level = &core["levels"][&level_id]["spec"];
    let mut expected = serde_json::to_value(burn_in_level(spec).unwrap()).unwrap();
    expected["id"] = json!(level_id);
    assert_eq!(level["seed"], expected["seed"]);
    assert_eq!(level["events"], expected["events"]);
    assert_eq!(level["given"], expected["given"]);
    assert_eq!(
        core["levels"][&level_id]["par"],
        serde_json::to_value(par).unwrap()
    );
    let resources = asset("path");
    let policies = read(output.join(resources["boardPolicies"]["path"].as_str().unwrap()));
    let shared = read(
        root()
            .join("packages/content/path")
            .join(id)
            .join("board-policies.json"),
    );
    assert_eq!(
        policies,
        json!({ &level_id: shared[format!("{id}-{}", last.id)] })
    );
}
