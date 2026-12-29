//! Baseline-versus-new evidence dump for every authored Path level.
//! Run: PATH_COMPARE_OUT=DIR cargo test -p cogore-cli --test path_compare -- --ignored
//! Each level writes one JSON file with the sealed author grades and the full
//! reference run reply. Two trees give equal files when the engine did not change.
#[path = "../../../fixtures/support/path_current.rs"]
mod current;
use cogore_cli::path_pack::{PathAuthorFixtures, PathDraftInput, ValidatedPathAuthorPack};
use cogore_content::{
    BuiltLevel, CorePack, LevelSpec, ParValues, PartCatalog, PathModuleAssets, PhysicsCatalog,
    PriceTable, path::PhysicsVersion,
};
use cogore_sim::resources::Resources;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read<T: serde::de::DeserializeOwned>(path: impl AsRef<Path>) -> T {
    let path = path.as_ref();
    serde_json::from_slice(&fs::read(path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn modules() -> (PathModuleAssets, BTreeMap<String, Vec<u8>>) {
    let mut files = BTreeMap::new();
    let mut asset = |path: &str, bytes: &[u8]| {
        files.insert(path.into(), bytes.to_vec());
        cogore_content::PackAsset {
            path: path.into(),
            sha256: cogore_content::sha256(bytes),
            bytes: bytes.len() as u64,
        }
    };
    let modules = PathModuleAssets {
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
    (modules, files)
}

fn dump(id: &str) -> Value {
    let root = root();
    let content = root.join("packages/content");
    let world = id.split('-').next().unwrap();
    let folder = content.join("levels").join(world);
    let assets = content.join("path").join(id);
    let level: LevelSpec = read(folder.join(format!("{id}.json")));
    let base = Resources::builtin();
    let extension = fs::read(if assets.join("extension.json").exists() {
        assets.join("extension.json")
    } else {
        content.join("catalog/path/extension.json")
    })
    .unwrap();
    let typed_extension: PartCatalog = serde_json::from_slice(&extension).unwrap();
    let physics = fs::read(assets.join("physics.json")).unwrap();
    let typed_physics = PhysicsCatalog::parse_json(std::str::from_utf8(&physics).unwrap()).unwrap();
    let physics_hash = cogore_content::path::physics_catalog_hash(&typed_physics).unwrap();
    let map: Value = read(assets.join("part-map.json"));
    let version = map["partCatalog"]["version"].as_str().unwrap().to_owned();
    let parts_hash = current::parts_hash(&base.catalog, &typed_extension, &version);
    let mut boards = BTreeMap::new();
    let mut requests = BTreeMap::new();
    let mut answers = BTreeMap::new();
    let mut naive_failure = None;
    for reference in std::iter::once(&level.reference)
        .chain(std::iter::once(&level.naive))
        .chain(&level.alternatives)
        .chain(
            level
                .choose
                .iter()
                .flat_map(|c| c.simulate.values().map(|row| &row.board)),
        )
    {
        if boards.contains_key(&reference.board) {
            continue;
        }
        let path = folder.join(&reference.board);
        let board: cogore_content::BoardSnapshot = read(&path);
        let fixture: cogore_cli::source::RunFixture = read(path.with_extension("run.json"));
        let request_file = path.with_extension("request.json");
        let request = if request_file.exists() {
            fs::read(&request_file).unwrap()
        } else {
            serde_json::to_vec(&json!({"board":board,"options":cogore_sim::SimOptions::default()}))
                .unwrap()
        };
        requests.insert(reference.board.clone(), request);
        boards.insert(reference.board.clone(), board);
        if let Some(answer) = fixture.answer {
            answers.insert(reference.board.clone(), answer);
        }
        if reference.board == level.naive.board {
            naive_failure = fixture.expected_failure;
        }
    }
    let raw: Value = read(folder.join(format!("{id}.json")));
    let sources = BTreeMap::from([(
        id.to_owned(),
        serde_json::to_vec(&raw["lab"]["source"]).unwrap(),
    )]);
    let price: PriceTable = read(content.join("catalog/path/prices/2026-10-path-1.json"));
    let given = level.given.clone();
    let core = CorePack {
        schema: 1,
        content_version: format!("compare.{}.1", id.replace('-', "")),
        sim_version: cogore_sim::SIM_VERSION.into(),
        catalog: base.catalog.clone(),
        work_queue_v2_catalog: None,
        protocols: base.protocols.clone(),
        network: base.network.clone(),
        prices: BTreeMap::from([
            (base.prices.version.clone(), base.prices.clone()),
            (price.version.clone(), price),
        ]),
        levels: BTreeMap::from([(
            id.into(),
            BuiltLevel {
                spec: level,
                par: ParValues {
                    cost_usd_month: 0.0,
                    p99_ms: 0.0,
                    parts: 0,
                },
                boards,
            },
        )]),
        challenges: BTreeMap::new(),
        bosses: None,
        concepts: BTreeMap::new(),
        comparisons: BTreeMap::new(),
        daily_reserve: BTreeMap::new(),
        duel_pool: vec![],
    };
    let (modules, files) = modules();
    let map_bytes = serde_json::to_vec_pretty(&map).unwrap();
    let policies = fs::read(assets.join("board-policies.json")).unwrap();
    let input = PathDraftInput {
        core: &core,
        original_sources: &sources,
        catalog_version: PhysicsVersion::new("1-2026-10-path-1").unwrap(),
        physics: &physics,
        parts_extension: &extension,
        part_map: &map_bytes,
        board_policies: &policies,
        modules,
        module_bytes: &files,
    };
    let fixtures = BTreeMap::from([(
        id.to_owned(),
        PathAuthorFixtures {
            requests: requests.clone(),
            answers,
            naive_failure: naive_failure.expect("naive expectedFailure"),
        },
    )]);
    let mut out = json!({
        "id": id,
        "physicsHash": physics_hash,
        "partsHash": parts_hash,
        "mapPhysics": map["physics"]["sha256"],
        "mapParts": map["partCatalog"]["sha256"],
    });
    let checked = match ValidatedPathAuthorPack::check(input, &fixtures) {
        Ok(checked) => checked,
        Err(error) => {
            out["error"] = json!(error.to_string());
            return out;
        }
    };
    let grade = |grade: &cogore_sim::labs::path::PathGrade| -> Value {
        json!({
            "json": serde_json::from_slice::<Value>(&grade.to_json().unwrap()).unwrap(),
            "reply": cogore_content::sha256(grade.native_reply()),
        })
    };
    let evidence = &checked.evidence()[id];
    out["par"] = serde_json::to_value(evidence.par()).unwrap();
    out["reference"] = grade(evidence.reference());
    out["naive"] = grade(evidence.naive());
    out["blank"] = grade(evidence.blank());
    out["alternatives"] = evidence.alternatives().iter().map(grade).collect();
    out["choices"] = evidence
        .choices()
        .iter()
        .map(|(key, value)| (key.clone(), grade(value)))
        .collect::<serde_json::Map<_, _>>()
        .into();
    out["margins"] = serde_json::to_value(evidence.margins()).unwrap();
    let session = checked.draft().native().session(id, 1).unwrap();
    let mut runs = serde_json::Map::new();
    for (key, request) in &requests {
        let full = session.run(request, cogore_sim::labs::path::PathRunDetail::Full);
        let summary = session.run(request, cogore_sim::labs::path::PathRunDetail::Summary);
        runs.insert(
            key.clone(),
            json!({
                "full": full.map(|b| cogore_content::sha256(&b)).map_err(|e| e.to_string()),
                "summary": summary.map(|b| cogore_content::sha256(&b)).map_err(|e| e.to_string()),
            }),
        );
    }
    let blank = serde_json::to_vec(&json!({ "board": given })).unwrap();
    runs.insert(
        "blank".into(),
        json!({
            "full": session
                .run(&blank, cogore_sim::labs::path::PathRunDetail::Full)
                .map(|b| cogore_content::sha256(&b))
                .map_err(|e| e.to_string()),
        }),
    );
    out["runs"] = runs.into();
    out
}

/// A challenge folder (shared stage assets): the built challenge and its
/// evidence (stage reports, carried boards, burn-in).
fn dump_challenge(id: &str) -> Value {
    let source = cogore_cli::source::Source::load(&root()).unwrap();
    match cogore_cli::challenge::build_development(&source, id, &["en"]) {
        Ok(checked) => json!({
            "id": id,
            "built": serde_json::to_value(checked.built()).unwrap(),
            "evidence": serde_json::to_value(checked.evidence()).unwrap(),
        }),
        Err(error) => json!({ "id": id, "error": error.to_string() }),
    }
}

#[test]
#[ignore = "evidence dump for the baseline comparison"]
fn compare_dump() {
    let directory = PathBuf::from(std::env::var_os("PATH_COMPARE_OUT").expect("PATH_COMPARE_OUT"));
    fs::create_dir_all(&directory).unwrap();
    let mut ids: Vec<String> = fs::read_dir(root().join("packages/content/path"))
        .unwrap()
        .map(|row| row.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    ids.sort();
    for id in ids {
        let world = id.split('-').next().unwrap();
        let level = root()
            .join("packages/content/levels")
            .join(world)
            .join(format!("{id}.json"));
        let value = if level.exists() {
            dump(&id)
        } else {
            dump_challenge(&id)
        };
        fs::write(
            directory.join(format!("{id}.json")),
            serde_json::to_vec_pretty(&value).unwrap(),
        )
        .unwrap();
        println!("dumped {id}");
    }
}
