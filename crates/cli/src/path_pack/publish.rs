//! Checked local Path pack output. This is a partial development build.
use super::{PathAuthorFixtures, PathDraftInput, ValidatedPathAuthorPack, encode};
use crate::{
    Result,
    source::{Source, read_json},
};
use cogore_content::*;
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

const META: usize = 64 * 1024;
const RESOURCE: usize = 2 * 1024 * 1024;

fn bytes(path: &Path, limit: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > limit as u64 {
        return Err("A Path build input exceeds its limit.".into());
    }
    let mut data = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut data)?;
    if data.len() > limit {
        return Err("A Path build input exceeds its limit.".into());
    }
    Ok(data)
}
fn local(root: &Path, relative: &str) -> Result<std::path::PathBuf> {
    let path = Path::new(relative);
    if path.is_absolute()
        || path.components().any(|p| {
            !matches!(
                p,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
    {
        return Err("A Path build asset path is invalid.".into());
    }
    let root = root.canonicalize()?;
    let path = root.join(path).canonicalize()?;
    if !path.starts_with(root) {
        return Err("A Path build asset leaves its directory.".into());
    }
    Ok(path)
}
fn insert(files: &mut BTreeMap<String, Vec<u8>>, name: String, data: Vec<u8>) -> Result<PackAsset> {
    let row = PackAsset {
        path: name.clone(),
        sha256: sha256(&data),
        bytes: data.len() as u64,
    };
    if files.insert(name, data).is_some() {
        return Err("Path output paths repeat.".into());
    }
    Ok(row)
}
#[derive(Deserialize)]
struct RawLevel<'a> {
    #[serde(borrow)]
    lab: RawLab<'a>,
}
#[derive(Deserialize)]
struct RawLab<'a> {
    #[serde(borrow)]
    source: &'a serde_json::value::RawValue,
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

/// The original source bytes of one challenge stage, from its challenge file.
fn stage_source(level: &crate::source::LoadedLevel, stage: &str) -> Result<Vec<u8>> {
    let original = bytes(&level.path, 8 * 1024 * 1024)?;
    let raw: RawChallenge<'_> = serde_json::from_slice(&original)?;
    let mut found = raw.stages.iter().filter(|row| row.id == stage);
    match (found.next(), found.next()) {
        (Some(row), None) => Ok(row.level.lab.source.get().as_bytes().to_vec()),
        _ => Err("The challenge file needs exactly one record for this stage.".into()),
    }
}

/// The board policy file of a stage pack: only the record of this stage (`stage`), under
/// the level ID of the pack (`id`). A burn-in pack keeps the record of the final stage.
fn stage_policy(policies: &[u8], stage: &str, id: &str) -> Result<Vec<u8>> {
    let all: BTreeMap<String, Box<serde_json::value::RawValue>> = serde_json::from_slice(policies)?;
    let record = all
        .get(stage)
        .ok_or("The challenge Path assets have no board policy for this stage.")?;
    Ok(serde_json::to_vec(&BTreeMap::from([(id, record)]))?)
}

/// A pack of a challenge: one Path stage (training-cluster-s1), or the burn-in
/// (training-cluster-burn-in), which is the final stage with the burn-in seed and events.
struct StagePack {
    challenge: String,
    /// The stage whose source, policy record and text the pack uses (s4 for a burn-in).
    stage: String,
    level: crate::source::LoadedLevel,
    burn_in: bool,
}

/// Author requests, answers and boards of the reference, naive, alternative and option
/// boards of one level, and the failure witness of its naive board.
struct AuthorBoards {
    boards: BTreeMap<String, BoardSnapshot>,
    requests: BTreeMap<String, Vec<u8>>,
    answers: BTreeMap<String, PlayerAnswer>,
    naive_failure: Option<crate::source::ExpectedFailure>,
}

fn author_boards(source: &Source, level: &crate::source::LoadedLevel) -> Result<AuthorBoards> {
    let mut boards = BTreeMap::new();
    let mut requests = BTreeMap::new();
    let mut answers = BTreeMap::new();
    let mut naive_failure = None;
    for reference in std::iter::once(&level.spec.reference)
        .chain(std::iter::once(&level.spec.naive))
        .chain(&level.spec.alternatives)
        .chain(
            level
                .spec
                .choose
                .iter()
                .flat_map(|c| c.simulate.values().map(|v| &v.board)),
        )
    {
        let board = source.load_board(level, reference)?;
        let fixture = source.run_fixture(level, reference)?;
        if fixture.lab.is_some() || !fixture.checkpoints.is_empty() || fixture.edits.is_some() {
            return Err(
                "Path author fixtures cannot replace labs or use unsupported checkpoints.".into(),
            );
        }
        let options = cogore_sim::SimOptions::default();
        let request_file = source
            .board_path(level, reference)?
            .with_extension("request.json");
        let request = if request_file.exists() {
            let raw = bytes(&request_file, RESOURCE)?;
            #[derive(Deserialize)]
            struct RequestBoard {
                board: BoardSnapshot,
            }
            let checked: RequestBoard = serde_json::from_slice(&raw)?;
            if checked.board != board {
                return Err("A Path author request differs from its fixed board.".into());
            }
            // Keep the original bytes. The sealed loader checks all request keys,
            // repeated keys, controls, and options before it accepts the evidence.
            raw
        } else {
            serde_json::to_vec(&serde_json::json!({"board":board,"options":options}))?
        };
        requests.insert(reference.board.clone(), request);
        boards.insert(reference.board.clone(), board);
        if let Some(answer) = fixture.answer {
            answers.insert(reference.board.clone(), answer);
        }
        if reference.board == level.spec.naive.board {
            naive_failure = fixture.expected_failure;
        }
    }
    Ok(AuthorBoards {
        boards,
        requests,
        answers,
        naive_failure,
    })
}

/// A one-level core pack with no other content.
fn level_core(source: &Source, extended: &Source, built: BuiltLevel) -> CorePack {
    CorePack {
        schema: 1,
        content_version: String::new(),
        sim_version: cogore_sim::SIM_VERSION.into(),
        catalog: source.catalog.clone(),
        work_queue_v2_catalog: None,
        protocols: source.protocols.clone(),
        network: source.network.clone(),
        prices: extended.prices.clone(),
        levels: BTreeMap::from([(built.spec.id.clone(), built)]),
        challenges: BTreeMap::new(),
        bosses: None,
        concepts: BTreeMap::new(),
        comparisons: BTreeMap::new(),
        daily_reserve: BTreeMap::new(),
        duel_pool: vec![],
    }
}

const NO_PAR: ParValues = ParValues {
    cost_usd_month: 0.0,
    p99_ms: 0.0,
    parts: 0,
};

/// Inputs of a Path pack that do not depend on its level.
struct SharedInputs<'a> {
    physics: &'a [u8],
    extension: &'a [u8],
    map: &'a [u8],
    catalog_version: path::PhysicsVersion,
    modules: &'a PathModuleAssets,
    module_files: &'a BTreeMap<String, Vec<u8>>,
}

/// The measured par of the final stage, from the same author proof as its own stage pack.
/// The burn-in grades against it, as the native challenge check does.
fn final_stage_par(
    source: &Source,
    extended: &Source,
    pack: &StagePack,
    policies: &[u8],
    shared: &SharedInputs<'_>,
) -> Result<ParValues> {
    let id = format!("{}-{}", pack.challenge, pack.stage);
    let level = crate::challenge::author_stage(source, &id)?
        .ok_or("The final stage of the burn-in is not a stage level.")?;
    let author = author_boards(extended, &level)?;
    let sources = BTreeMap::from([(id.clone(), stage_source(&level, &pack.stage)?)]);
    let policies = stage_policy(policies, &id, &id)?;
    let mut core = level_core(
        source,
        extended,
        BuiltLevel {
            spec: level.spec.clone(),
            par: NO_PAR,
            boards: author.boards,
        },
    );
    core.content_version = "dev-path-final-stage".into();
    let fixtures = BTreeMap::from([(
        id.clone(),
        PathAuthorFixtures {
            requests: author.requests,
            answers: author.answers,
            naive_failure: author
                .naive_failure
                .ok_or("The naive Path fixture has no failure witness.")?,
        },
    )]);
    let proof = ValidatedPathAuthorPack::check(
        PathDraftInput {
            core: &core,
            original_sources: &sources,
            catalog_version: shared.catalog_version.clone(),
            physics: shared.physics,
            parts_extension: shared.extension,
            part_map: shared.map,
            board_policies: &policies,
            modules: shared.modules.clone(),
            module_bytes: shared.module_files,
        },
        &fixtures,
    )?;
    Ok(proof.evidence()[&id].par().clone())
}

/// English stage text from the challenge text file. A stage pack has no other locale:
/// the challenge pack carries the translations.
fn stage_text(source: &Source, challenge: &str, stage: &str, locale: &str) -> Result<LevelText> {
    if locale != "en" {
        return Err("A Path stage pack carries only its English text.".into());
    }
    let text: ChallengeText = read_json(
        &source
            .content
            .join("text/en/challenges")
            .join(format!("{challenge}.json")),
    )?;
    text.stages
        .get(stage)
        .cloned()
        .ok_or_else(|| "The challenge text has no record for this stage.".into())
}

/// All source fields are local author inputs. No player request reaches this function.
pub fn build_level(
    source: &Source,
    id: &str,
    module_directory: &Path,
    locales: &[&str],
    output: &Path,
) -> Result<PackManifest> {
    if output.exists() {
        return Err("The Path output directory must not exist.".into());
    }
    // A challenge stage (training-cluster-s1) uses the shared assets of its challenge
    // (content/path/<challenge>/) and keeps only its own board policy record. The
    // burn-in (training-cluster-burn-in) keeps the record of the final stage.
    let stage = match crate::challenge::generic::path_burn_in(source, id)? {
        Some((level, stage)) => Some(StagePack {
            challenge: id
                .strip_suffix(crate::challenge::generic::BURN_IN_SUFFIX)
                .ok_or("A burn-in level ID needs its suffix.")?
                .to_owned(),
            stage,
            level,
            burn_in: true,
        }),
        None => crate::challenge::author_stage(source, id)?
            .map(|level| -> Result<_> {
                let (challenge, stage) = id
                    .rsplit_once('-')
                    .ok_or("A stage level ID needs a stage suffix.")?;
                Ok(StagePack {
                    challenge: challenge.to_owned(),
                    stage: stage.to_owned(),
                    level,
                    burn_in: false,
                })
            })
            .transpose()?,
    };
    let resource = source
        .content
        .join("path")
        .join(stage.as_ref().map_or(id, |pack| pack.challenge.as_str()));
    let physics = bytes(&resource.join("physics.json"), RESOURCE)?;
    let extension_file = if resource.join("extension.json").exists() {
        resource.join("extension.json")
    } else {
        source.content.join("catalog/path/extension.json")
    };
    let extension = bytes(&extension_file, RESOURCE)?;
    let map = bytes(&resource.join("part-map.json"), RESOURCE)?;
    let all_policies = bytes(&resource.join("board-policies.json"), 8 * 1024 * 1024)?;
    let policies = match &stage {
        Some(pack) => stage_policy(
            &all_policies,
            &format!("{}-{}", pack.challenge, pack.stage),
            id,
        )?,
        None => all_policies.clone(),
    };
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MapIdentity {
        part_catalog: CatalogIdentity,
    }
    #[derive(Deserialize)]
    struct CatalogIdentity {
        version: path::PhysicsVersion,
    }
    let typed_map: MapIdentity = serde_json::from_slice(&map)?;
    let typed_extension: PartCatalog = serde_json::from_slice(&extension)?;
    let mut extended = source.clone();
    extended.catalog.parts.extend(typed_extension.parts);
    for path in crate::source::json_files(&source.content.join("catalog/path/prices"))? {
        let price: PriceTable = read_json(&path)?;
        if extended
            .prices
            .insert(price.version.clone(), price)
            .is_some()
        {
            return Err("A Path price table repeats a normal price table.".into());
        }
    }
    let level = match &stage {
        Some(pack) => pack.level.clone(),
        None => extended.load_level(id)?,
    };
    if !matches!(level.spec.lab, Some(LabSpec::Path { .. })) || level.spec.id != id {
        return Err("The selected level is not a Path level.".into());
    }
    let sources = match &stage {
        Some(pack) => BTreeMap::from([(id.to_owned(), stage_source(&level, &pack.stage)?)]),
        None => {
            let original = bytes(&level.path, RESOURCE)?;
            let raw: RawLevel<'_> = serde_json::from_slice(&original)?;
            BTreeMap::from([(id.to_owned(), raw.lab.source.get().as_bytes().to_vec())])
        }
    };
    let AuthorBoards {
        boards,
        requests,
        answers,
        naive_failure,
    } = author_boards(&extended, &level)?;
    let modules: PathModuleAssets =
        serde_json::from_slice(&bytes(&module_directory.join("module-assets.json"), META)?)?;
    let mut module_files = BTreeMap::new();
    for row in [
        &modules.core_js,
        &modules.core_wasm,
        &modules.labs_js,
        &modules.labs_wasm,
    ]
    .into_iter()
    .chain(modules.grade.iter().flat_map(|g| [&g.js, &g.wasm]))
    {
        let data = bytes(&local(module_directory, &row.path)?, RESOURCE)?;
        if row.bytes != data.len() as u64
            || row.sha256 != sha256(&data)
            || module_files.insert(row.path.clone(), data).is_some()
        {
            return Err("A Path module differs from its fixed descriptor.".into());
        }
    }
    // Check actual JS imports and actual WASM before a native proof can be written.
    let status = Command::new("node")
        .arg(source.root.join("tools/path-resource-check.mjs"))
        .arg(module_directory.canonicalize()?)
        .status()?;
    if !status.success() {
        return Err("The Path module closure check failed.".into());
    }
    let mut texts = BTreeMap::new();
    if locales.is_empty() || !locales.contains(&"en") {
        return Err("A Path pack needs its English text.".into());
    }
    for locale in locales {
        let text = match &stage {
            Some(pack) => stage_text(&extended, &pack.challenge, &pack.stage, locale)?,
            None => {
                crate::translate::require_publication_proof(
                    &extended,
                    std::slice::from_ref(&level),
                    locale,
                )?;
                extended.text(&level, locale)?
            }
        };
        cogore_content::validate::validate_level_text(&level.spec, &text)?;
        let key: Locale = serde_json::from_value(serde_json::json!(locale))?;
        if texts.insert(key, text).is_some() {
            return Err("A Path locale repeats.".into());
        }
    }
    // A burn-in grades against the measured par of its final stage, as the native
    // challenge check does. Other packs measure their own par in the author proof.
    let par = match &stage {
        Some(pack) if pack.burn_in => final_stage_par(
            source,
            &extended,
            pack,
            &all_policies,
            &SharedInputs {
                physics: &physics,
                extension: &extension,
                map: &map,
                catalog_version: typed_map.part_catalog.version.clone(),
                modules: &modules,
                module_files: &module_files,
            },
        )?,
        _ => NO_PAR,
    };
    let burn_in = stage.as_ref().is_some_and(|pack| pack.burn_in);
    let mut core = level_core(
        source,
        &extended,
        BuiltLevel {
            spec: level.spec.clone(),
            par,
            boards,
        },
    );
    let digest = encode::bounded_json(
        &(
            encode::encode_core(&core, &sources)?,
            &physics,
            &extension,
            &map,
            &policies,
            &module_files,
            &texts,
            &requests,
            &answers,
            &naive_failure,
        ),
        64 * 1024 * 1024,
    )?;
    core.content_version = format!("dev-path-{}", &sha256(&digest)[..16]);
    let fixtures = BTreeMap::from([(
        id.to_owned(),
        PathAuthorFixtures {
            requests,
            answers,
            naive_failure: naive_failure.ok_or("The naive Path fixture has no failure witness.")?,
        },
    )]);
    let input = PathDraftInput {
        core: &core,
        original_sources: &sources,
        catalog_version: typed_map.part_catalog.version,
        physics: &physics,
        parts_extension: &extension,
        part_map: &map,
        board_policies: &policies,
        modules: modules.clone(),
        module_bytes: &module_files,
    };
    let proof = if burn_in {
        ValidatedPathAuthorPack::check_burn_in(input, &fixtures)?
    } else {
        ValidatedPathAuthorPack::check(input, &fixtures)?
    };
    let mut files = proof.draft().files().clone();
    let mut manifest = proof.draft().manifest().clone();
    for (locale, text) in texts {
        let key = serde_json::to_value(locale)?
            .as_str()
            .ok_or("Invalid locale")?
            .to_owned();
        let pack = LocalePack {
            schema: 1,
            content_version: manifest.content_version.clone(),
            locale,
            levels: BTreeMap::from([(id.to_owned(), text)]),
            challenges: BTreeMap::new(),
            bosses: None,
            concepts: BTreeMap::new(),
            comparisons: BTreeMap::new(),
            daily_reserve: BTreeMap::new(),
        };
        let row = insert(
            &mut files,
            format!("{}/{key}.json", manifest.content_version),
            encode::bounded_json(&pack, RESOURCE)?,
        )?;
        manifest.locales.insert(locale, row);
    }
    let manifest_bytes = encode::bounded_json(&manifest, META)?;
    let final_pack = cogore_sim::labs::path::PathDeployment::from_build(
        path::PhysicsHash::new(sha256(&manifest_bytes))?,
        modules.clone(),
    )?
    .load(&manifest_bytes, |row, limit| {
        let data = files
            .get(&row.path)
            .ok_or_else(|| path::PathError::at("build", "Missing output asset"))?;
        if data.len() > limit {
            return Err(path::PathError::at("build", "Output exceeds bound"));
        }
        Ok(data.clone())
    })?;
    // Locale hashes change manifest authority. Prove the final native reports too.
    let session = final_pack.session(id, 1)?;
    let evidence = &proof.evidence()[id];
    for (reference, expected) in std::iter::once((&level.spec.reference, evidence.reference()))
        .chain(std::iter::once((&level.spec.naive, evidence.naive())))
        .chain(level.spec.alternatives.iter().zip(evidence.alternatives()))
    {
        let f = &fixtures[id];
        let grade = if level.spec.level_type == LevelType::Estimate {
            session.grade_author_board(
                &f.requests[&reference.board],
                f.answers.get(&reference.board),
                &reference.board,
                true,
            )?
        } else {
            session.grade(
                &f.requests[&reference.board],
                f.answers.get(&reference.board),
            )?
        };
        if grade.report() != expected.report() {
            return Err("Final Path publication changed an authored report.".into());
        }
    }
    let blank = session.grade(
        &serde_json::to_vec(&serde_json::json!({"board":level.spec.given}))?,
        None,
    )?;
    if blank.report() != evidence.blank().report() {
        return Err("Final Path publication changed the blank report.".into());
    }
    if let Some(choose) = &level.spec.choose {
        for (option, outcome) in &choose.simulate {
            let f = &fixtures[id];
            let grade = session.grade(
                &f.requests[&outcome.board.board],
                f.answers.get(&outcome.board.board),
            )?;
            if grade.report() != evidence.choices()[option].report() {
                return Err("Final Path publication changed an option report.".into());
            }
        }
    }
    let manifest_row = insert(&mut files, "manifest.json".into(), manifest_bytes)?;
    insert(
        &mut files,
        "path-deployment.json".into(),
        encode::bounded_json(
            &serde_json::json!({"schema":1,"manifest":manifest_row,"modules":modules}),
            META,
        )?,
    )?;
    let mut author_proof = serde_json::json!({"schema":1,"complete":false,"scope":"checked partial development Path pack","levelIds":[id],"manifest":manifest_row,"reference":evidence.reference().report(),"naive":evidence.naive().report(),"blank":evidence.blank().report(),"alternatives":evidence.alternatives().iter().map(|g|g.report()).collect::<Vec<_>>(),"choices":evidence.choices().iter().map(|(id,g)|(id,g.report())).collect::<BTreeMap<_,_>>() });
    // A burn-in pack names its challenge and final stage. Its reference passes at the
    // par of that stage, so it can have fewer than three stars.
    if let Some(pack) = stage.as_ref().filter(|pack| pack.burn_in) {
        author_proof["burnIn"] = serde_json::json!({
            "challenge": pack.challenge,
            "stage": format!("{}-{}", pack.challenge, pack.stage),
            "par": evidence.par(),
        });
    }
    insert(
        &mut files,
        "path-author-proof.json".into(),
        encode::bounded_json(&author_proof, RESOURCE)?,
    )?;
    fs::create_dir_all(output)?;
    let final_manifest = files
        .remove("manifest.json")
        .ok_or("Missing final manifest")?;
    for (name, data) in files {
        let destination = output.join(name);
        fs::create_dir_all(destination.parent().ok_or("Missing output parent")?)?;
        use std::io::Write;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)?
            .write_all(&data)?;
    }
    use std::io::Write;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output.join("manifest.json"))?
        .write_all(&final_manifest)?;
    Ok(manifest)
}
