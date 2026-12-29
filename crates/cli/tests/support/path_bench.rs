//! Round C1 test bench: one authored Path level's checked assets with an
//! edited level, source and policy. Grades run through the real draft pack.
#![allow(dead_code)]
#[path = "../../../../fixtures/support/path_current.rs"]
mod current;
use cogore_cli::path_pack::{DraftPathPack, PathDraftInput, PathGrade, PathGrader};
use cogore_content::{
    BoardSnapshot, BuiltLevel, CorePack, LevelSpec, ParValues, PartCatalog, PathModuleAssets,
    PriceTable, path::PhysicsVersion,
};
use cogore_sim::resources::Resources;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf};

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: PathBuf) -> Value {
    serde_json::from_slice(&fs::read(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub struct Bench {
    pub id: String,
    /// The full level JSON. `lab.source` is the Path source.
    pub level: Value,
    /// The policy record of this level (with any extension keys).
    pub policy: Value,
    /// Free test data (for example the board choices of one test).
    pub board: Value,
    physics: Vec<u8>,
    extension: Vec<u8>,
    map: Vec<u8>,
}

impl Bench {
    /// Load the checked assets of an authored level.
    pub fn load(id: &str) -> Self {
        let content = root().join("packages/content");
        let world = id.split('-').next().unwrap();
        let level = read(
            content
                .join("levels")
                .join(world)
                .join(format!("{id}.json")),
        );
        let assets = content.join("path").join(id);
        let policies = read(assets.join("board-policies.json"));
        let mut policy = policies[id].clone();
        policy.as_object_mut().unwrap().remove("answerMeasure");
        let extension = fs::read(if assets.join("extension.json").exists() {
            assets.join("extension.json")
        } else {
            content.join("catalog/path/extension.json")
        })
        .unwrap();
        let map: Value = read(assets.join("part-map.json"));
        let typed: PartCatalog = serde_json::from_slice(&extension).unwrap();
        let base = Resources::builtin();
        let version = map["partCatalog"]["version"].as_str().unwrap().to_owned();
        assert_eq!(
            map["partCatalog"]["sha256"],
            current::parts_hash(&base.catalog, &typed, &version)
        );
        Self {
            id: id.into(),
            level,
            policy,
            board: Value::Null,
            physics: fs::read(assets.join("physics.json")).unwrap(),
            extension,
            map: serde_json::to_vec_pretty(&map).unwrap(),
        }
    }
    pub fn source(&mut self) -> &mut Value {
        &mut self.level["lab"]["source"]
    }
    /// Make a Build level with these targets and a p99 star.
    pub fn build(&mut self, targets: Value) {
        let level = self.level.as_object_mut().unwrap();
        level.insert("type".into(), json!("build"));
        level.remove("estimate");
        level.remove("choose");
        level.remove("orderPuzzle");
        level.insert("targets".into(), targets);
        level.insert(
            "stars".into(),
            json!({"third": {"metric": "cost", "max": "par"}}),
        );
    }
    pub fn time(&mut self, ticks: u32, tick_seconds: f64) {
        self.level["time"] = json!({"ticks": ticks, "tickSeconds": tick_seconds});
    }
    /// Set the given board and the policy baseline together.
    pub fn given(&mut self, board: Value) {
        self.level["given"] = board.clone();
        self.policy["baseline"] = board;
    }
    pub fn given_board(&self) -> BoardSnapshot {
        serde_json::from_value(self.level["given"].clone()).unwrap()
    }
    pub fn draft(&self) -> Result<DraftPathPack, String> {
        let base = Resources::builtin();
        let spec: LevelSpec =
            serde_json::from_value(self.level.clone()).map_err(|e| e.to_string())?;
        let price: PriceTable = serde_json::from_value(read(
            root().join("packages/content/catalog/path/prices/2026-10-path-1.json"),
        ))
        .unwrap();
        let core = CorePack {
            schema: 1,
            content_version: "bench.c1.1".into(),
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
                self.id.clone(),
                BuiltLevel {
                    spec,
                    par: ParValues {
                        cost_usd_month: 0.0,
                        p99_ms: 0.0,
                        parts: 0,
                    },
                    boards: self.choice_boards(),
                },
            )]),
            challenges: BTreeMap::new(),
            bosses: None,
            concepts: BTreeMap::new(),
            comparisons: BTreeMap::new(),
            daily_reserve: BTreeMap::new(),
            duel_pool: vec![],
        };
        let sources = BTreeMap::from([(
            self.id.clone(),
            serde_json::to_vec(&self.level["lab"]["source"]).unwrap(),
        )]);
        let policies = serde_json::to_vec(&json!({ self.id.clone(): self.policy })).unwrap();
        let (modules, files) = modules();
        DraftPathPack::prepare(PathDraftInput {
            core: &core,
            original_sources: &sources,
            catalog_version: PhysicsVersion::new("1-2026-10-path-1").unwrap(),
            physics: &self.physics,
            parts_extension: &self.extension,
            part_map: &self.map,
            board_policies: &policies,
            modules,
            module_bytes: &files,
        })
        .map_err(|e| e.to_string())
    }
    /// The sealed Choose option boards of the level (empty for other types).
    pub fn choice_boards(&self) -> BTreeMap<String, BoardSnapshot> {
        let world = self.id.split('-').next().unwrap();
        let folder = root().join("packages/content/levels").join(world);
        let mut boards = BTreeMap::new();
        if let Some(rows) = self.level["choose"]["simulate"].as_object() {
            for row in rows.values() {
                let name = row["board"]["board"].as_str().unwrap().to_owned();
                let board: BoardSnapshot =
                    serde_json::from_value(read(folder.join(&name))).unwrap();
                boards.insert(name, board);
            }
        }
        boards
    }
    /// Grade a Choose answer with its sealed option board, without par.
    pub fn measure_choice(&self, option: &str) -> Result<PathGrade, String> {
        let draft = self.draft()?;
        let grader = PathGrader::new(&draft).map_err(|e| e.to_string())?;
        let name = self.level["choose"]["simulate"][option]["board"]["board"]
            .as_str()
            .unwrap()
            .to_owned();
        let board = &self.choice_boards()[&name];
        let request = serde_json::to_vec(&json!({ "board": board })).unwrap();
        let answer = cogore_content::PlayerAnswer::Choose {
            option: option.into(),
        };
        grader
            .measure_answer(&self.id, &request, Some(&answer))
            .map_err(|e| e.to_string())
    }
    /// Grade one board (and optional Survive checkpoints) without par.
    pub fn measure(&self, board: &Value, checkpoints: Option<Value>) -> Result<PathGrade, String> {
        let draft = self.draft()?;
        let grader = PathGrader::new(&draft).map_err(|e| e.to_string())?;
        let mut request = json!({ "board": board });
        if let Some(rows) = checkpoints {
            request["checkpoints"] = rows;
        }
        grader
            .measure(&self.id, &serde_json::to_vec(&request).unwrap())
            .map_err(|e| e.to_string())
    }
}

pub fn target(grade: &PathGrade, metric: &str) -> f64 {
    let value = serde_json::to_value(grade.report()).unwrap();
    value["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["metric"] == metric)
        .unwrap_or_else(|| panic!("no {metric} target"))["measured"]
        .as_f64()
        .unwrap()
}
pub fn limit(grade: &PathGrade, key: &str) -> Option<(bool, Option<f64>)> {
    grade
        .report()
        .limits
        .iter()
        .find(|row| row.text_key == key)
        .map(|row| (row.pass, row.measured))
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
