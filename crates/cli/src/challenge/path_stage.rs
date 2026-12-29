//! Path lab stages of a challenge (round C1). A challenge with Path stages
//! keeps its shared Path assets in `packages/content/path/<challenge id>/`:
//! `physics.json`, `part-map.json`, `board-policies.json` (one record per stage
//! level ID) and an optional `extension.json` (else the shared Path catalog).
//! Each stage runs in a draft Path pack with the same checked native grader as
//! a Path level. A challenge with no Path stage never reaches this module.
use crate::{
    Result,
    path_pack::{
        DraftPathPack, PathAuthorFixtures, PathDraftInput, PathGrade, PathGrader,
        ValidatedPathAuthorPack,
    },
    source::{LoadedLevel, Source, read_json},
    verify::Evidence,
};
use cogore_content::{
    BoardSnapshot, BuiltLevel, CorePack, LabSpec, LevelSpec, ParValues, PartCatalog,
    PathModuleAssets, PriceTable, path::PhysicsVersion,
};
use cogore_sim::{SimError, SimOutput};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fs, path::PathBuf};

const RESOURCE: u64 = 2 * 1024 * 1024;
const POLICIES: u64 = 8 * 1024 * 1024;

pub fn is_path(level: &LevelSpec) -> bool {
    matches!(level.lab, Some(LabSpec::Path { .. }))
}

fn challenge_id(level_id: &str) -> Result<&str> {
    level_id
        .rsplit_once('-')
        .map(|(id, _)| id)
        .ok_or_else(|| format!("{level_id}: a stage level ID needs a stage suffix").into())
}

fn bytes(path: PathBuf, limit: u64) -> Result<Vec<u8>> {
    let size = fs::metadata(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .len();
    if size > limit {
        return Err(format!("{} exceeds its byte limit", path.display()).into());
    }
    Ok(fs::read(&path)?)
}

fn assets_dir(source: &Source, challenge: &str) -> PathBuf {
    source.content.join("path").join(challenge)
}

fn extension_bytes(source: &Source, challenge: &str) -> Result<Vec<u8>> {
    let local = assets_dir(source, challenge).join("extension.json");
    bytes(
        if local.exists() {
            local
        } else {
            source.content.join("catalog/path/extension.json")
        },
        RESOURCE,
    )
}

/// The source with the Path parts and Path price tables, when the challenge
/// file has a Path stage. Every other challenge keeps the plain source.
pub fn source_for(source: &Source, id: &str) -> Result<Option<Source>> {
    let path = source.content.join("challenges").join(format!("{id}.json"));
    if !path.is_file() {
        return Ok(None);
    }
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    let has_path = raw["stages"].as_array().is_some_and(|stages| {
        stages
            .iter()
            .any(|stage| stage["level"]["lab"]["kind"] == "path")
    });
    if !has_path {
        return Ok(None);
    }
    let extension: PartCatalog = serde_json::from_slice(&extension_bytes(source, id)?)?;
    // As in the Path level build: the extension part records win.
    let mut extended = source.clone();
    extended.catalog.parts.extend(extension.parts);
    for file in crate::source::json_files(&source.content.join("catalog/path/prices"))? {
        let price: PriceTable = read_json(&file)?;
        extended
            .prices
            .entry(price.version.clone())
            .or_insert(price);
    }
    Ok(Some(extended))
}

#[derive(Deserialize)]
struct RawChallenge<'a> {
    #[serde(borrow)]
    stages: Vec<RawStage<'a>>,
}
#[derive(Deserialize)]
struct RawStage<'a> {
    id: String,
    #[serde(borrow)]
    level: RawLevel<'a>,
}
#[derive(Deserialize)]
struct RawLevel<'a> {
    #[serde(borrow, default)]
    lab: Option<RawLab<'a>>,
}
#[derive(Deserialize)]
struct RawLab<'a> {
    #[serde(borrow)]
    source: Option<&'a RawValue>,
}

/// Shared native inputs of one challenge.
struct Assets {
    physics: Vec<u8>,
    extension: Vec<u8>,
    map: Vec<u8>,
    catalog_version: PhysicsVersion,
    policies: Vec<u8>,
    sources: BTreeMap<String, Vec<u8>>,
}

fn assets(source: &Source, challenge: &str) -> Result<Assets> {
    let dir = assets_dir(source, challenge);
    let map = bytes(dir.join("part-map.json"), RESOURCE)?;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MapIdentity {
        part_catalog: CatalogIdentity,
    }
    #[derive(Deserialize)]
    struct CatalogIdentity {
        version: PhysicsVersion,
    }
    let identity: MapIdentity = serde_json::from_slice(&map)?;
    let raw = fs::read(
        source
            .content
            .join("challenges")
            .join(format!("{challenge}.json")),
    )?;
    let parsed: RawChallenge<'_> = serde_json::from_slice(&raw)?;
    let mut sources = BTreeMap::new();
    for stage in parsed.stages {
        // A stage file omits the level ID: it is <challenge>-<stage>.
        if let Some(raw) = stage.level.lab.and_then(|lab| lab.source) {
            sources.insert(
                format!("{challenge}-{}", stage.id),
                raw.get().as_bytes().to_vec(),
            );
        }
    }
    Ok(Assets {
        physics: bytes(dir.join("physics.json"), RESOURCE)?,
        extension: extension_bytes(source, challenge)?,
        map,
        catalog_version: identity.part_catalog.version,
        policies: bytes(dir.join("board-policies.json"), POLICIES)?,
        sources,
    })
}

fn modules() -> (PathModuleAssets, BTreeMap<String, Vec<u8>>) {
    // Author proof runs the native engine. These fixed bytes stand in for the
    // browser module closure, as in the Path level author tests.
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

/// One-stage inputs: the level (maybe with changed limits, seed or events),
/// its policy record and its original source bytes.
struct StageInput {
    core: CorePack,
    sources: BTreeMap<String, Vec<u8>>,
    policies: Vec<u8>,
    assets: Assets,
    modules: PathModuleAssets,
    files: BTreeMap<String, Vec<u8>>,
}
impl StageInput {
    fn new(
        source: &Source,
        level: &LevelSpec,
        par: Option<&ParValues>,
        boards: BTreeMap<String, BoardSnapshot>,
    ) -> Result<Self> {
        let challenge = challenge_id(&level.id)?;
        let assets = assets(source, challenge)?;
        let all: BTreeMap<String, Box<RawValue>> = serde_json::from_slice(&assets.policies)?;
        let policy = all.get(&level.id).ok_or_else(|| {
            format!(
                "{}: packages/content/path/{challenge}/board-policies.json has no record for this stage",
                level.id
            )
        })?;
        let policies = serde_json::to_vec(&BTreeMap::from([(level.id.clone(), policy)]))?;
        let raw = assets
            .sources
            .get(&level.id)
            .cloned()
            .ok_or_else(|| format!("{}: the stage has no Path source", level.id))?;
        let base = cogore_sim::resources::Resources::builtin();
        let core = CorePack {
            schema: 1,
            content_version: format!("stage.{}.1", level.id.replace('-', "")),
            sim_version: cogore_sim::SIM_VERSION.into(),
            catalog: base.catalog.clone(),
            work_queue_v2_catalog: None,
            protocols: base.protocols.clone(),
            network: base.network.clone(),
            prices: source.prices.clone(),
            levels: BTreeMap::from([(
                level.id.clone(),
                BuiltLevel {
                    spec: level.clone(),
                    par: par.cloned().unwrap_or(ParValues {
                        cost_usd_month: 0.0,
                        p99_ms: 0.0,
                        parts: 0,
                    }),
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
        Ok(Self {
            core,
            sources: BTreeMap::from([(level.id.clone(), raw)]),
            policies,
            assets,
            modules,
            files,
        })
    }
    fn input(&self) -> PathDraftInput<'_> {
        PathDraftInput {
            core: &self.core,
            original_sources: &self.sources,
            catalog_version: self.assets.catalog_version.clone(),
            physics: &self.assets.physics,
            parts_extension: &self.assets.extension,
            part_map: &self.assets.map,
            board_policies: &self.policies,
            modules: self.modules.clone(),
            module_bytes: &self.files,
        }
    }
}

fn output(grade: &PathGrade) -> SimOutput {
    let mut hash = [0_u8; 32];
    let hex = grade.grade_hash().as_str().as_bytes();
    for (at, byte) in hash.iter_mut().enumerate() {
        let digit = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
        *byte = digit(hex[2 * at]) << 4 | digit(hex[2 * at + 1]);
    }
    SimOutput {
        report: grade.report().clone(),
        timeline: Default::default(),
        postmortem: grade.postmortem().to_vec(),
        visual: None,
        hash,
    }
}

fn request(
    source: &Source,
    level: &LoadedLevel,
    reference: &cogore_content::BoardReference,
) -> Result<Vec<u8>> {
    let path = source
        .board_path(level, reference)?
        .with_extension("request.json");
    if path.exists() {
        return Ok(fs::read(path)?);
    }
    let board = source.load_board(level, reference)?;
    let fixture = source.run_fixture(level, reference)?;
    let mut request = serde_json::json!({ "board": board });
    if !fixture.checkpoints.is_empty() {
        request["checkpoints"] = serde_json::to_value(&fixture.checkpoints)?;
    }
    Ok(serde_json::to_vec(&request)?)
}

/// The sealed author proof of one Path stage: reference with three stars at
/// its measured par, naive and blank fail, alternatives pass.
pub fn validate(source: &Source, level: &LoadedLevel) -> Result<Evidence> {
    let spec = &level.spec;
    let mut boards = BTreeMap::new();
    let mut requests = BTreeMap::new();
    let mut answers = BTreeMap::new();
    let mut naive_failure = None;
    for reference in std::iter::once(&spec.reference)
        .chain(std::iter::once(&spec.naive))
        .chain(&spec.alternatives)
    {
        boards.insert(
            reference.board.clone(),
            source.load_board(level, reference)?,
        );
        requests.insert(reference.board.clone(), request(source, level, reference)?);
        let fixture = source.run_fixture(level, reference)?;
        if let Some(answer) = fixture.answer {
            answers.insert(reference.board.clone(), answer);
        }
        if reference.board == spec.naive.board {
            naive_failure = fixture.expected_failure;
        }
    }
    let intended_failure = naive_failure
        .ok_or_else(|| format!("{}: the naive board needs an expectedFailure", spec.id))?;
    let stage = StageInput::new(source, spec, None, boards)?;
    let fixtures = BTreeMap::from([(
        spec.id.clone(),
        PathAuthorFixtures {
            requests,
            answers,
            naive_failure: intended_failure.clone(),
        },
    )]);
    let checked = ValidatedPathAuthorPack::check(stage.input(), &fixtures)
        .map_err(|error| format!("{}: {error}", spec.id))?;
    let evidence = &checked.evidence()[&spec.id];
    Ok(Evidence {
        id: spec.id.clone(),
        par: evidence.par().clone(),
        margins: evidence.margins().to_vec(),
        reference: output(evidence.reference()),
        naive: output(evidence.naive()),
        blank: output(evidence.blank()),
        alternatives: evidence.alternatives().iter().map(output).collect(),
        choices: BTreeMap::new(),
        intended_failure,
    })
}

/// Grade one board on a Path stage level (par given: with stars). A board that
/// the fixed Path policy rejects is an invalid board, as in the fluid engine.
pub fn run(
    source: &Source,
    level: &LevelSpec,
    board: BoardSnapshot,
    par: Option<&ParValues>,
) -> Result<std::result::Result<SimOutput, SimError>> {
    let stage = StageInput::new(source, level, par, BTreeMap::new())?;
    let draft =
        DraftPathPack::prepare(stage.input()).map_err(|error| format!("{}: {error}", level.id))?;
    let grader = PathGrader::new(&draft)?;
    let request = serde_json::to_vec(&serde_json::json!({ "board": board }))?;
    let grade = if par.is_some() {
        grader.grade(&level.id, &request)
    } else {
        grader.measure(&level.id, &request)
    };
    Ok(match grade {
        Ok(grade) => Ok(output(&grade)),
        Err(error) => Err(SimError::Invalid(error.to_string())),
    })
}
