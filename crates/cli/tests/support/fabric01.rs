#![allow(dead_code)]
#[path = "../../../../fixtures/support/path_current.rs"]
mod current;
use cogore_cli::path_pack::{
    DraftPathPack, PathAuthorFixtures, PathDraftInput, PathGrader, ValidatedPathAuthorPack,
};
use cogore_content::{
    BuiltLevel, CorePack, LevelSpec, LevelText, ParValues, PartCatalog, PathModuleAssets,
    PhysicsCatalog, PlayerAnswer, PriceTable, path::PhysicsVersion,
};
use cogore_sim::resources::Resources;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub const ID: &str = "fabric-01";

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read<T: serde::de::DeserializeOwned>(path: impl AsRef<Path>) -> T {
    let path = path.as_ref();
    serde_json::from_slice(&fs::read(path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn world() -> &'static str {
    ID.split('-').next().unwrap()
}
pub struct Fixture {
    pub core: CorePack,
    pub sources: BTreeMap<String, Vec<u8>>,
    pub physics: Vec<u8>,
    pub extension: Vec<u8>,
    pub map: Vec<u8>,
    pub policies: Vec<u8>,
    pub modules: PathModuleAssets,
    pub files: BTreeMap<String, Vec<u8>>,
    pub fixtures: BTreeMap<String, PathAuthorFixtures>,
}
impl Fixture {
    pub fn load() -> Self {
        let root = root();
        let content = root.join("packages/content");
        let folder = content.join("levels").join(world());
        let assets = content.join("path").join(ID);
        let level: LevelSpec = read(folder.join(format!("{ID}.json")));
        let row = cogore_cli::expected::LEVELS
            .iter()
            .find(|row| row.id == ID)
            .unwrap();
        assert_eq!(level.concepts, row.concepts);
        assert_eq!(level.level_type, row.level_type);
        assert_eq!(level.span, row.span);
        assert_eq!(level.order, row.order);
        let base = Resources::builtin();
        let extension = fs::read(if assets.join("extension.json").exists() {
            assets.join("extension.json")
        } else {
            content.join("catalog/path/extension.json")
        })
        .unwrap();
        let typed_extension: PartCatalog = serde_json::from_slice(&extension).unwrap();
        let physics = fs::read(assets.join("physics.json")).unwrap();
        let typed_physics =
            PhysicsCatalog::parse_json(std::str::from_utf8(&physics).unwrap()).unwrap();
        let physics_hash = cogore_content::path::physics_catalog_hash(&typed_physics).unwrap();
        let map: Value = read(assets.join("part-map.json"));
        let version = map["partCatalog"]["version"].as_str().unwrap().to_owned();
        let parts_hash = current::parts_hash(&base.catalog, &typed_extension, &version);
        if std::env::var_os("PATH_AUTHOR_HASHES").is_some() {
            println!("HASHES {ID} physics={physics_hash} parts={parts_hash}");
        }
        assert_eq!(map["physics"]["sha256"], physics_hash, "physics hash");
        assert_eq!(map["partCatalog"]["sha256"], parts_hash, "parts hash");
        let mut catalog = base.catalog.clone();
        catalog.version = version;
        catalog.parts.extend(typed_extension.parts);
        cogore_content::validate_level(&level, &catalog).unwrap();
        cogore_cli::math::validate(&level).unwrap();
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
                let request = fs::read(&request_file).unwrap();
                let value: Value = serde_json::from_slice(&request).unwrap();
                assert_eq!(
                    serde_json::from_value::<cogore_content::BoardSnapshot>(value["board"].clone())
                        .unwrap(),
                    board
                );
                request
            } else {
                serde_json::to_vec(
                    &json!({"board":board,"options":cogore_sim::SimOptions::default()}),
                )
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
        let raw: Value = read(folder.join(format!("{ID}.json")));
        let sources = BTreeMap::from([(
            ID.to_owned(),
            serde_json::to_vec(&raw["lab"]["source"]).unwrap(),
        )]);
        let price: PriceTable = read(content.join("catalog/path/prices/2026-10-path-1.json"));
        let core = CorePack {
            schema: 1,
            content_version: format!("author.{}.1", ID.replace('-', "")),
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
                ID.into(),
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
        let (modules, files) = native_modules();
        Self {
            core,
            sources,
            physics,
            extension,
            map: serde_json::to_vec_pretty(&map).unwrap(),
            policies: fs::read(assets.join("board-policies.json")).unwrap(),
            modules,
            files,
            fixtures: BTreeMap::from([(
                ID.into(),
                PathAuthorFixtures {
                    requests,
                    answers,
                    naive_failure: naive_failure.expect("naive expectedFailure"),
                },
            )]),
        }
    }
    pub fn spec(&self) -> &LevelSpec {
        &self.core.levels[ID].spec
    }
    pub fn input(&self) -> PathDraftInput<'_> {
        PathDraftInput {
            core: &self.core,
            original_sources: &self.sources,
            catalog_version: PhysicsVersion::new("1-2026-10-path-1").unwrap(),
            physics: &self.physics,
            parts_extension: &self.extension,
            part_map: &self.map,
            board_policies: &self.policies,
            modules: self.modules.clone(),
            module_bytes: &self.files,
        }
    }
    pub fn check(&self) -> cogore_cli::Result<ValidatedPathAuthorPack> {
        let checked = ValidatedPathAuthorPack::check(self.input(), &self.fixtures);
        if checked.is_err() || std::env::var_os("PATH_AUTHOR_DIAGNOSE").is_some() {
            self.diagnose();
        }
        checked
    }
    /// Author aid: grade every declared board without the sealed proof and print it.
    pub fn diagnose(&self) {
        let draft = match DraftPathPack::prepare(self.input()) {
            Ok(draft) => draft,
            Err(error) => {
                println!("DIAGNOSE {ID} draft error: {error}");
                return;
            }
        };
        let grader = match PathGrader::new(&draft) {
            Ok(grader) => grader,
            Err(error) => {
                println!("DIAGNOSE {ID} grader error: {error}");
                return;
            }
        };
        let fixture = &self.fixtures[ID];
        let mut rows: Vec<(String, Vec<u8>, Option<PlayerAnswer>)> = fixture
            .requests
            .iter()
            .map(|(key, request)| {
                (
                    key.clone(),
                    request.clone(),
                    fixture.answers.get(key).cloned(),
                )
            })
            .collect();
        rows.push((
            "blank".into(),
            serde_json::to_vec(&json!({"board":self.spec().given})).unwrap(),
            None,
        ));
        for (key, request, answer) in rows {
            if let Ok(grade) = grader.measure(ID, &request) {
                println!(
                    "DIAGNOSE {ID} {key} plain: {}",
                    json!({"targets": grade.report().targets.iter().map(|t| json!({"metric":t.metric,"measured":t.measured})).collect::<Vec<_>>()})
                );
            }
            match grader.measure_answer(ID, &request, answer.as_ref()) {
                Ok(grade) => {
                    let report = grade.report();
                    let reply: Value = serde_json::from_slice(grade.native_reply()).unwrap();
                    let messages: Vec<Value> = reply["result"]["identity"]["messages"]
                        .as_array()
                        .map(|rows| {
                            rows.iter()
                                .take(8)
                                .map(|m| json!({"latencyPs":m["latencyPs"],"outcome":m["outcome"],"critical":m["criticalPath"]}))
                                .collect()
                        })
                        .unwrap_or_default();
                    println!(
                        "DIAGNOSE {ID} {key}: {}",
                        json!({
                            "pass": report.pass,
                            "stars": report.stars,
                            "p50": report.p50_ms,
                            "p99": report.p99_ms,
                            "cost": report.cost_usd_month,
                            "parts": report.parts,
                            "targets": report.targets.iter().map(|t| json!({"metric":t.metric,"measured":t.measured,"max":t.max,"min":t.min,"pass":t.pass})).collect::<Vec<_>>(),
                            "limits": report.limits.iter().filter(|l| !l.pass).map(|l| json!({"kind":l.kind,"key":l.text_key,"measured":l.measured,"max":l.maximum})).collect::<Vec<_>>(),
                            "postmortem": grade.postmortem().iter().map(|c| json!({"metric":c.metric,"key":c.text_key,"value":c.value})).collect::<Vec<_>>(),
                            "messages": messages,
                        })
                    );
                }
                Err(error) => println!("DIAGNOSE {ID} {key}: error {error}"),
            }
        }
    }
    pub fn text(&self) -> LevelText {
        let text: LevelText = read(
            root()
                .join("packages/content/text/en/levels")
                .join(world())
                .join(format!("{ID}.json")),
        );
        cogore_content::validate::validate_level_text(self.spec(), &text).unwrap();
        text
    }
    pub fn request(&self, board: &str) -> &[u8] {
        &self.fixtures[ID].requests[board]
    }
}

/// Shared author gates for every new path-worlds level.
pub fn common_text_rules(f: &Fixture) {
    let text = f.text();
    assert_eq!(text.hints.len(), 3);
    assert!(text.title.chars().count() <= 40);
    assert!(text.brief.chars().count() <= 280);
    assert!(text.concept_card.chars().any(|c| c.is_ascii_digit()));
    let all = serde_json::to_string(&text).unwrap();
    assert!(!all.contains('\u{2014}') && !all.contains('!') && !all.contains('$'));
    if let Some(steps) = &text.steps {
        assert!(
            steps
                .values()
                .all(|s| !s.chars().any(|c| c.is_ascii_digit()))
        );
    }
    for board in f.core.levels[ID].boards.values() {
        for part in &board.parts {
            assert_eq!(part.id.len(), 12, "{}", part.id);
            assert!(part.id.bytes().all(|b| b.is_ascii_alphanumeric()));
        }
    }
}

/// Shared sealed proof: reference three stars, naive and blank fail, alternatives pass.
pub fn common_proof(f: &Fixture) -> ValidatedPathAuthorPack {
    let checked = f.check().unwrap();
    let evidence = &checked.evidence()[ID];
    assert!(evidence.reference().report().pass);
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(!evidence.naive().report().pass);
    assert!(!evidence.blank().report().pass);
    assert!(evidence.alternatives().iter().all(|a| a.report().pass));
    assert!(evidence.margins().iter().all(|m| m.pass));
    if let Some(directory) = std::env::var_os("PATH_AUTHOR_REPORTS") {
        let choices: BTreeMap<_, _> = evidence
            .choices()
            .iter()
            .map(|(key, grade)| (key, grade.report()))
            .collect();
        let alternatives: Vec<_> = evidence.alternatives().iter().map(|a| a.report()).collect();
        fs::write(
            PathBuf::from(directory).join(format!("{ID}.json")),
            serde_json::to_vec_pretty(&json!({"reference":evidence.reference().report(),"naive":evidence.naive().report(),"naivePostmortem":evidence.naive().postmortem(),"blank":evidence.blank().report(),"alternatives":alternatives,"choices":choices,"par":evidence.par(),"margins":evidence.margins()})).unwrap(),
        )
        .unwrap();
    }
    checked
}

// These bytes are only native loader inputs. Real module tests use the explicit
// directory, and browser acceptance must run the actual WASM separately.
fn native_modules() -> (PathModuleAssets, BTreeMap<String, Vec<u8>>) {
    let mut files = BTreeMap::new();
    if let Some(directory) = std::env::var_os("PATH_CORE_MODULES") {
        let directory = PathBuf::from(directory);
        let modules: PathModuleAssets = read(directory.join("module-assets.json"));
        for row in [
            &modules.core_js,
            &modules.core_wasm,
            &modules.labs_js,
            &modules.labs_wasm,
        ]
        .into_iter()
        .chain(modules.grade.iter().flat_map(|g| [&g.js, &g.wasm]))
        {
            let bytes = fs::read(directory.join(&row.path)).unwrap();
            assert_eq!(bytes.len() as u64, row.bytes);
            assert_eq!(cogore_content::sha256(&bytes), row.sha256);
            files.insert(row.path.clone(), bytes);
        }
        return (modules, files);
    }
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
