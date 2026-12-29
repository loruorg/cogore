#![allow(
    clippy::duplicate_mod,
    reason = "The two independent author fixtures each include the same read-only catalog hash helper."
)]
#[path = "../../../cli/tests/support/light_routes.rs"]
mod light_routes;
#[path = "../../../cli/tests/support/metal01.rs"]
mod metal;
use super::*;
use cogore_content::{PlayerAnswer, sha256};
use serde_json::json;
use std::{fs, path::PathBuf};

struct Fixture {
    directory: PathBuf,
    report: TestReport,
}
impl Fixture {
    fn new() -> Self {
        let f = metal::Fixture::load(false);
        let checked = f.check().unwrap();
        Self::write(&checked, &f.modules, "metal-01")
    }
    fn write(
        checked: &cogore_cli::path_pack::ValidatedPathAuthorPack,
        modules: &PathModuleAssets,
        id: &str,
    ) -> Self {
        let directory =
            std::env::temp_dir().join(format!("cogore-path-api-{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&directory).unwrap();
        for (name, bytes) in checked.draft().files() {
            let path = directory.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        let bytes = checked.draft().manifest_bytes();
        fs::write(directory.join("manifest.json"), bytes).unwrap();
        fs::write(directory.join("path-deployment.json"), serde_json::to_vec(&json!({
            "schema":1,"manifest":{"path":"manifest.json","sha256":sha256(bytes),"bytes":bytes.len()},
            "modules":modules
        })).unwrap()).unwrap();
        Self {
            directory,
            report: checked.evidence()[id].reference().report().clone(),
        }
    }
    fn load(&self) -> Result<(Arc<CorePack>, Arc<PathContent>), Error> {
        self.load_level("metal-01")
    }
    fn load_level(&self, id: &str) -> Result<(Arc<CorePack>, Arc<PathContent>), Error> {
        let (core, path) = crate::content::load_bundle(&self.directory.join("manifest.json"))?;
        Ok((
            core,
            path.get(id)
                .cloned()
                .ok_or("Missing checked Path content")?,
        ))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn input(core: &CorePack) -> SimInput {
    let built = &core.levels["metal-01"];
    SimInput {
        level: built.spec.clone(),
        board: built.spec.given.clone(),
        seed: built.spec.seed,
        options: cogore_sim::SimOptions {
            sandbox: false,
            visual: false,
            timeline: false,
            ..Default::default()
        },
        answer: Some(PlayerAnswer::Estimate {
            value: 1004.0,
            unit: "us".into(),
        }),
        checkpoints: vec![],
        lab: None,
        par: Some(built.par.clone()),
    }
}

#[test]
fn configured_path_build_grades_directly_and_rejects_forged_claims() {
    let fixture = Fixture::new();
    let (core, checked) = fixture.load().unwrap();
    let mut input = input(&core);
    let verdict = checked.verify(&input, &fixture.report, None, None).unwrap();
    assert!(verdict.accepted);
    assert!(verdict.differences.is_empty());
    assert_eq!(verdict.report.stars, 3);
    assert_eq!(verdict.report.p99_ms, 1.004);
    assert_eq!(checked.board_hash(&input.board).unwrap().len(), 64);
    input.answer = Some(PlayerAnswer::Estimate {
        value: 5.0,
        unit: "us".into(),
    });
    let verdict = checked.verify(&input, &fixture.report, None, None).unwrap();
    assert!(!verdict.accepted && !verdict.report.pass);
    assert!(!verdict.differences.is_empty());
    input.answer = None;
    assert!(
        !checked
            .verify(&input, &fixture.report, None, None)
            .unwrap()
            .accepted
    );
    input.lab = input.level.lab.clone();
    assert!(checked.verify(&input, &fixture.report, None, None).is_err());
    input.lab = None;
    input.options.sandbox = true;
    assert!(checked.verify(&input, &fixture.report, None, None).is_err());
}

#[test]
fn configured_path_build_requires_exact_manifest_and_resource_files() {
    let fixture = Fixture::new();
    let manifest = fixture.directory.join("manifest.json");
    let original = fs::read(&manifest).unwrap();
    let mut changed = original.clone();
    changed.push(b' ');
    fs::write(&manifest, changed).unwrap();
    assert!(fixture.load().is_err());
    fs::write(&manifest, &original).unwrap();
    assert!(fixture.load().is_ok());
    let m: PackManifest = serde_json::from_slice(&original).unwrap();
    let path_asset = fixture.directory.join(m.path.unwrap().path);
    let resources: PathPackResources =
        serde_json::from_slice(&fs::read(path_asset).unwrap()).unwrap();
    fs::write(fixture.directory.join(resources.physics.path), b"{}").unwrap();
    assert!(fixture.load().is_err());
}

#[test]
fn raw_core_and_missing_build_authority_cannot_enable_path_grading() {
    let fixture = Fixture::new();
    let m: PackManifest =
        serde_json::from_slice(&fs::read(fixture.directory.join("manifest.json")).unwrap())
            .unwrap();
    assert!(crate::content::load_bundle(&fixture.directory.join(m.core.path)).is_err());
    fs::remove_file(fixture.directory.join("path-deployment.json")).unwrap();
    assert!(fixture.load().is_err());
}

#[test]
fn bounded_assets_reject_escape_and_oversize_before_use() {
    let fixture = Fixture::new();
    let root = fixture.directory.canonicalize().unwrap();
    let row = PackAsset {
        path: "../manifest.json".into(),
        sha256: "0".repeat(64),
        bytes: 1,
    };
    assert!(asset(&root, &row, 64).is_err());
    let row = PackAsset {
        path: "manifest.json".into(),
        sha256: "0".repeat(64),
        bytes: 65,
    };
    assert!(asset(&root, &row, 64).is_err());
}

#[test]
fn path_selection_is_closed_optional_and_absent_from_old_request_bytes() {
    let fixture = Fixture::new();
    let (core, checked) = fixture.load().unwrap();
    let input = input(&core);
    let mut value = json!({"levelRef":"metal-01","board":input.board,"seed":input.seed.to_string(),
        "mode":"practice","clientReport":fixture.report,"durationMs":0});
    let request: crate::models::RunRequest = serde_json::from_value(value.clone()).unwrap();
    assert!(request.path_selection.is_none());
    assert!(
        serde_json::to_value(&request)
            .unwrap()
            .get("pathSelection")
            .is_none()
    );
    value["pathSelection"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<crate::models::RunRequest>(value.clone()).is_err());
    value["pathSelection"] = json!({"controls":[],"source":{}});
    assert!(serde_json::from_value::<crate::models::RunRequest>(value.clone()).is_err());
    value["pathSelection"] =
        json!({"controls":[{"kind":"distance","controlId":"unknown","valueUm":10}]});
    let request: crate::models::RunRequest = serde_json::from_value(value).unwrap();
    assert!(
        checked
            .verify(
                &input,
                &fixture.report,
                request.path_selection.as_ref(),
                None
            )
            .is_err()
    );
}

#[test]
fn an_index_adds_a_separate_pack_and_rejects_duplicate_level_owners() {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for row in fs::read_dir(from).unwrap() {
            let row = row.unwrap();
            if row.file_type().unwrap().is_dir() {
                copy(&row.path(), &to.join(row.file_name()));
            } else {
                fs::copy(row.path(), to.join(row.file_name())).unwrap();
            }
        }
    }
    let fixture = Fixture::new();
    let main_directory =
        std::env::temp_dir().join(format!("cogore-path-index-{}", uuid::Uuid::now_v7()));
    let cleanup = Fixture {
        directory: main_directory.clone(),
        report: fixture.report.clone(),
    };
    let (core, _) = fixture.load().unwrap();
    let subpath = format!("path/{}/manifest.json", core.content_version);
    copy(
        &fixture.directory,
        main_directory.join(&subpath).parent().unwrap(),
    );
    let mut normal = (*core).clone();
    normal.content_version = "main-index-test".into();
    normal.levels.clear();
    let bytes = serde_json::to_vec(&normal).unwrap();
    fs::write(main_directory.join("core.json"), &bytes).unwrap();
    let main_manifest = PackManifest {
        schema: 1,
        content_version: normal.content_version.clone(),
        sim_version: normal.sim_version.clone(),
        core: PackAsset {
            path: "core.json".into(),
            sha256: sha256(&bytes),
            bytes: bytes.len() as u64,
        },
        locales: Default::default(),
        path: None,
    };
    fs::write(
        main_directory.join("manifest.json"),
        serde_json::to_vec(&main_manifest).unwrap(),
    )
    .unwrap();
    let bytes = fs::read(fixture.directory.join("manifest.json")).unwrap();
    let descriptor = PackAsset {
        path: subpath,
        sha256: sha256(&bytes),
        bytes: bytes.len() as u64,
    };
    fs::write(
        main_directory.join("path-builds.json"),
        serde_json::to_vec(&json!({"schema":1,"packs":[descriptor]})).unwrap(),
    )
    .unwrap();
    let (main, paths) = crate::content::load_bundle(&main_directory.join("manifest.json")).unwrap();
    assert!(main.levels.is_empty());
    assert_eq!(paths.len(), 1);
    assert_eq!(paths["metal-01"].core.content_version, core.content_version);
    assert!(
        paths["metal-01"]
            .verify(&input(&core), &fixture.report, None, None)
            .unwrap()
            .accepted
    );
    fs::write(
        main_directory.join("path-builds.json"),
        serde_json::to_vec(&json!({"schema":1,"packs":[descriptor,descriptor]})).unwrap(),
    )
    .unwrap();
    assert!(crate::content::load_bundle(&main_directory.join("manifest.json")).is_err());

    // A Path challenge stage in the main pack needs its checked pack (`<challenge>-<stage>`).
    let mut with_stage = normal.clone();
    with_stage.content_version = "main-stage-test".into();
    let mut spec: cogore_content::ChallengeSpec = serde_json::from_str(include_str!(
        "../../../../packages/content/challenges/work-queue.json"
    ))
    .unwrap();
    // Only the built stage matters here; the queue stages of this spec need other prices.
    spec.stages.clear();
    with_stage.challenges.insert(
        "metal".into(),
        cogore_content::BuiltChallenge {
            spec,
            stages: [("01".to_string(), core.levels["metal-01"].clone())].into(),
        },
    );
    let bytes = serde_json::to_vec(&with_stage).unwrap();
    fs::write(main_directory.join("core.json"), &bytes).unwrap();
    let stage_main = PackManifest {
        content_version: with_stage.content_version.clone(),
        core: PackAsset {
            path: "core.json".into(),
            sha256: sha256(&bytes),
            bytes: bytes.len() as u64,
        },
        ..main_manifest.clone()
    };
    fs::write(
        main_directory.join("manifest.json"),
        serde_json::to_vec(&stage_main).unwrap(),
    )
    .unwrap();
    fs::write(
        main_directory.join("path-builds.json"),
        serde_json::to_vec(&json!({"schema":1,"packs":[descriptor]})).unwrap(),
    )
    .unwrap();
    let (main, paths) = crate::content::load_bundle(&main_directory.join("manifest.json")).unwrap();
    assert_eq!(main.challenges["metal"].stages.len(), 1);
    assert!(paths.contains_key("metal-01"));
    fs::remove_file(main_directory.join("path-builds.json")).unwrap();
    assert!(crate::content::load_bundle(&main_directory.join("manifest.json")).is_err());
    drop(cleanup);
}

#[test]
fn an_indexed_pack_reads_shared_modules_from_the_content_root() {
    // Shared module pairs (path/modules/<key>/) are stored once under the content root.
    let mut author = metal::Fixture::load(false);
    let rename = |row: &mut PackAsset| {
        let name = row.path.rsplit('/').next().unwrap().to_owned();
        row.path = format!("path/modules/0123456789abcdef/{name}");
    };
    let old = author.files.clone();
    author.files.clear();
    let modules = &mut author.modules;
    for row in [
        &mut modules.core_js,
        &mut modules.core_wasm,
        &mut modules.labs_js,
        &mut modules.labs_wasm,
    ]
    .into_iter()
    .chain(
        modules
            .grade
            .iter_mut()
            .flat_map(|g| [&mut g.js, &mut g.wasm]),
    ) {
        let bytes = old[&row.path].clone();
        rename(row);
        author.files.insert(row.path.clone(), bytes);
    }
    let built = author.check().unwrap();
    let fixture = Fixture::write(&built, &author.modules, "metal-01");
    let version = built.draft().manifest().content_version.clone();
    let main_directory =
        std::env::temp_dir().join(format!("cogore-path-shared-{}", uuid::Uuid::now_v7()));
    let cleanup = Fixture {
        directory: main_directory.clone(),
        report: fixture.report.clone(),
    };
    let pack = main_directory.join("path").join(&version);
    for (name, bytes) in built.draft().files() {
        let file = if name.starts_with("path/modules/") {
            main_directory.join(name)
        } else {
            pack.join(name)
        };
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    for name in ["manifest.json", "path-deployment.json"] {
        fs::copy(fixture.directory.join(name), pack.join(name)).unwrap();
    }
    let (core, _) = fixture.load().unwrap();
    let mut normal = (*core).clone();
    normal.content_version = "main-shared-test".into();
    normal.levels.clear();
    let bytes = serde_json::to_vec(&normal).unwrap();
    fs::write(main_directory.join("core.json"), &bytes).unwrap();
    let main_manifest = PackManifest {
        schema: 1,
        content_version: normal.content_version.clone(),
        sim_version: normal.sim_version.clone(),
        core: PackAsset {
            path: "core.json".into(),
            sha256: sha256(&bytes),
            bytes: bytes.len() as u64,
        },
        locales: Default::default(),
        path: None,
    };
    fs::write(
        main_directory.join("manifest.json"),
        serde_json::to_vec(&main_manifest).unwrap(),
    )
    .unwrap();
    let bytes = fs::read(pack.join("manifest.json")).unwrap();
    let descriptor = PackAsset {
        path: format!("path/{version}/manifest.json"),
        sha256: sha256(&bytes),
        bytes: bytes.len() as u64,
    };
    fs::write(
        main_directory.join("path-builds.json"),
        serde_json::to_vec(&json!({"schema":1,"packs":[descriptor]})).unwrap(),
    )
    .unwrap();
    let (_, paths) = crate::content::load_bundle(&main_directory.join("manifest.json")).unwrap();
    assert!(
        paths["metal-01"]
            .verify(&input(&core), &fixture.report, None, None)
            .unwrap()
            .accepted
    );
    // A shared module in the pack folder only is not found: there is no second location.
    fs::create_dir_all(pack.join("path")).unwrap();
    fs::rename(
        main_directory.join("path/modules"),
        pack.join("path/modules"),
    )
    .unwrap();
    assert!(crate::content::load_bundle(&main_directory.join("manifest.json")).is_err());
    drop(cleanup);
}

#[test]
fn light_api_grades_exact_alternative_controls_and_raw_altitude_tokens() {
    for id in ["light-02", "light-07"] {
        let author = light_routes::Fixture::load(id);
        let built = author.check().unwrap();
        let fixture = Fixture::write(&built, &author.modules, id);
        let (core, checked) = fixture.load_level(id).unwrap();
        let level = &core.levels[id];
        let evidence = &built.evidence()[id];
        for (reference, report) in
            std::iter::once((&level.spec.reference, evidence.reference().report())).chain(
                level
                    .spec
                    .alternatives
                    .iter()
                    .zip(evidence.alternatives().iter().map(|g| g.report())),
            )
        {
            let request = &author.fixtures[id].requests[&reference.board];
            let value: serde_json::Value = serde_json::from_slice(request).unwrap();
            let selection = value
                .get("selection")
                .map(|v| serde_json::from_value(v.clone()).unwrap());
            let input = SimInput {
                level: level.spec.clone(),
                board: serde_json::from_value(value["board"].clone()).unwrap(),
                seed: level.spec.seed,
                options: cogore_sim::SimOptions::default(),
                answer: author.fixtures[id].answers.get(&reference.board).cloned(),
                checkpoints: vec![],
                lab: None,
                par: Some(level.par.clone()),
            };
            let result = checked
                .verify(&input, report, selection.as_ref(), None)
                .unwrap();
            assert!(result.accepted, "{id} {}", reference.board);
            if id == "light-02" {
                let raw = serde_json::to_string(&input.board).unwrap();
                assert!(raw.contains("35786000000.0"));
                let changed = raw.replacen("35786000000.0", "35786000000.0000000000001", 1);
                assert_eq!(
                    serde_json::from_str::<cogore_content::BoardSnapshot>(&changed).unwrap(),
                    input.board
                );
                let raw = serde_json::value::RawValue::from_string(changed).unwrap();
                assert!(
                    checked
                        .verify(&input, report, selection.as_ref(), Some(&raw))
                        .is_err()
                );
            }
        }
    }
}
