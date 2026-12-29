#![allow(dead_code)]
#[path = "../../../../fixtures/support/path_current.rs"]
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

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read<T: serde::de::DeserializeOwned>(path: impl AsRef<Path>) -> T {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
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
    pub fn load(prepare_map: bool) -> Self {
        let root = root();
        let content = root.join("packages/content");
        let folder = content.join("levels/fabric");
        let assets = content.join("path/fabric-03");
        let level: LevelSpec = read(folder.join("fabric-03.json"));
        let row = cogore_cli::expected::LEVELS
            .iter()
            .find(|row| row.id == "fabric-03")
            .unwrap();
        assert_eq!(level.concepts, row.concepts);
        assert_eq!(level.level_type, row.level_type);
        assert_eq!(level.span, row.span);
        assert_eq!(level.order, row.order);
        let base = Resources::builtin();
        let extension = fs::read(assets.join("extension.json")).unwrap();
        let typed_extension: PartCatalog = serde_json::from_slice(&extension).unwrap();
        let physics = fs::read(assets.join("physics.json")).unwrap();
        let typed_physics =
            PhysicsCatalog::parse_json(std::str::from_utf8(&physics).unwrap()).unwrap();
        let mut map: Value = read(assets.join("part-map.json"));
        assert_eq!(
            map["physics"]["sha256"],
            cogore_content::path::physics_catalog_hash(&typed_physics).unwrap()
        );
        let version = map["partCatalog"]["version"].as_str().unwrap().to_owned();
        let hash = current::parts_hash(&base.catalog, &typed_extension, &version);
        if prepare_map {
            map["partCatalog"]["sha256"] = json!(hash);
        } else {
            assert_eq!(
                map["partCatalog"]["sha256"], hash,
                "Author map must match the exact compiled base catalog"
            );
        }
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
                    .as_ref()
                    .unwrap()
                    .simulate
                    .values()
                    .map(|row| &row.board),
            )
        {
            let path = folder.join(&reference.board);
            let board: cogore_content::BoardSnapshot = read(&path);
            let fixture: cogore_cli::source::RunFixture = read(path.with_extension("run.json"));
            requests.insert(
                reference.board.clone(),
                serde_json::to_vec(&json!({"board":board})).unwrap(),
            );
            boards.insert(reference.board.clone(), board);
            answers.insert(reference.board.clone(), fixture.answer.unwrap());
            if reference.board == level.naive.board {
                naive_failure = fixture.expected_failure;
            }
        }
        let raw: Value = read(folder.join("fabric-03.json"));
        let sources = BTreeMap::from([(
            "fabric-03".into(),
            serde_json::to_vec(&raw["lab"]["source"]).unwrap(),
        )]);
        let price: PriceTable = read(content.join("catalog/path/prices/2026-10-path-1.json"));
        let core = CorePack {
            schema: 1,
            content_version: "author.fabric03.1".into(),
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
                "fabric-03".into(),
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
                "fabric-03".into(),
                PathAuthorFixtures {
                    requests,
                    answers,
                    naive_failure: naive_failure.unwrap(),
                },
            )]),
        }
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
        ValidatedPathAuthorPack::check(self.input(), &self.fixtures)
    }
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
        .chain(
            modules
                .grade
                .iter()
                .flat_map(|grade| [&grade.js, &grade.wasm]),
        ) {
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
