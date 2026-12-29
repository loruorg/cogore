//! Private staged-content validation. Public Source::load stays unchanged.
use cogore_cli::{
    Result, build, challenge,
    source::{LOCALES, LoadedLevel, Source, read_json, write_json},
    verify,
};
use cogore_content::{
    BoardSnapshot, LabSpec, LevelSpec, ParValues, PartCatalog, PartSpec, PriceTable, PropertyValue,
    sha256, work_queue_v2::WorkQueueSpecV2,
};
use cogore_sim::{SimInput, SimOptions, labs::checked_queue::WorkQueueAnyView};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

const ROLES: [&str; 6] = [
    "queue.producer",
    "queue.worker",
    "queue.inbox",
    "queue.dispatcher",
    "queue.records",
    "queue.timer",
];

fn require(condition: bool, message: impl Into<String>) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into().into())
    }
}
fn pin_stage(stage: &Path) -> Result<Value> {
    let manifest: Value = read_json(&stage.join("manifest.json"))?;
    let files = manifest["files"]
        .as_object()
        .ok_or("No staged file manifest.")?;
    require(files.len() == 67, "The reviewed stage must have 67 files.")?;
    for (name, descriptor) in files {
        require(
            Path::new(name)
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
            "Invalid staged path.",
        )?;
        let bytes = fs::read(stage.join(name))?;
        require(
            descriptor["bytes"].as_u64() == Some(bytes.len() as u64)
                && descriptor["sha256"].as_str() == Some(sha256(&bytes).as_str()),
            format!("Changed staged file {name}."),
        )?;
    }
    Ok(manifest)
}
fn overlay(root: &Path, stage: &Path) -> Result<Source> {
    // This keeps all public catalog-count, expected-ID, price and protocol checks.
    let mut source = Source::load(root)?;
    let catalog: PartCatalog = read_json(&stage.join("catalog.json"))?;
    require(
        catalog.version == "work-queue-v2-draft",
        "Unexpected private catalog identity.",
    )?;
    require(
        catalog
            .parts
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            == ROLES.into_iter().collect(),
        "The overlay must contain exactly six queue roles.",
    )?;
    let table: PriceTable =
        read_json(&stage.join("packages/content/prices/2026-10-work-queue-v2-draft.json"))?;
    require(
        table.version == "2026-10-work-queue-v2-draft" && table.currency == "USD",
        "Unexpected private price table.",
    )?;
    for (id, part) in &catalog.parts {
        let file: PartSpec =
            read_json(&stage.join(format!("packages/content/catalog/parts/{id}.json")))?;
        require(
            serde_json::to_value(&file)? == serde_json::to_value(part)?,
            format!("Catalog/file mismatch for {id}."),
        )?;
        require(
            part.id == *id
                && part.unlock_world == "queue"
                && table.items.contains_key(&part.price_item),
            format!("Invalid role metadata {id}."),
        )?;
        part.fill_and_validate(&mut Default::default())?;
        require(
            !source.catalog.parts.contains_key(id),
            format!("Private role {id} already exists in the public source."),
        )?;
    }
    require(
        table
            .items
            .values()
            .all(|item| item.usd.is_finite() && item.usd >= 0.0),
        "Invalid private price.",
    )?;
    source.catalog.version = catalog.version;
    source.catalog.parts.extend(catalog.parts);
    require(
        source.prices.insert(table.version.clone(), table).is_none(),
        "Private price version already exists.",
    )?;
    source.content = stage.join("packages/content");
    Ok(source)
}
fn copy_content(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if entry.file_name() == "node_modules" {
            continue;
        }
        let kind = entry.file_type()?;
        require(
            !kind.is_symlink(),
            "Private content copy cannot follow a symlink.",
        )?;
        let destination = to.join(entry.file_name());
        if kind.is_dir() {
            copy_content(&entry.path(), &destination)?;
        } else {
            require(kind.is_file(), "Private content copy needs regular files.")?;
            fs::copy(entry.path(), destination)?;
        }
    }
    Ok(())
}
fn queue_source(level: &LevelSpec) -> Result<&WorkQueueSpecV2> {
    match level.lab.as_ref() {
        Some(LabSpec::WorkQueueV2 { source }) => Ok(source),
        _ => Err("Expected the V2 source.".into()),
    }
}
fn input(level: &LevelSpec, board: BoardSnapshot, par: &ParValues) -> SimInput {
    SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        options: SimOptions {
            visual: false,
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(par.clone()),
    }
}
fn boundary_run(
    source: &Source,
    level: &LevelSpec,
    board: &BoardSnapshot,
    par: &ParValues,
    expected: bool,
    label: &str,
    output: &Path,
) -> Result<Value> {
    let simulator = verify::simulator(source, level)?;
    let selected = input(level, board.clone(), par);
    let report = simulator.run(&selected)?;
    let mut session = simulator.checked_work_queue(&selected)?;
    session.finish()?;
    let WorkQueueAnyView::V2(view) = session.view()? else {
        return Err("Checked host returned V1.".into());
    };
    let record = json!({"label":label,"board":board,"output":report,"view":view});
    // Save actual failure data before an assertion can stop the driver.
    write_json(&output.join(format!("{label}.json")), &record)?;
    require(
        report.report.pass == expected && view.result.passed == expected,
        format!("Unexpected native outcome for {label}; see its saved record."),
    )?;
    require(
        report.report.cost_usd_month <= 48.0 && view.result.cursor < 4096,
        format!("Cost or event bound failed for {label}."),
    )?;
    Ok(
        json!({"label":label,"passed":report.report.pass,"inputHash":view.input_hash,"reportHash":report.hash,"costUsdMonth":report.report.cost_usd_month,"events":view.result.cursor,"attempts":view.result.processing_attempts,"witnesses":view.result.witnesses,"completed":view.result.completed,"deadLetters":view.result.dead_letters}),
    )
}
fn numeric_boundaries(
    source: &Source,
    built: &cogore_content::BuiltChallenge,
    output: &Path,
) -> Result<Vec<Value>> {
    let last = built.stages.get("s6").ok_or("No final stage.")?;
    let source_spec = queue_source(&last.spec)?;
    let loaded = LoadedLevel {
        path: source.content.join("challenges/work-queue.json"),
        spec: last.spec.clone(),
    };
    let mut final_level = last.spec.clone();
    final_level.seed = built.spec.burn_in.seed;
    final_level.events.extend(built.spec.burn_in.events.clone());
    let mut result = Vec::new();
    for (design, reference) in std::iter::once(&last.spec.reference)
        .chain(&last.spec.alternatives)
        .enumerate()
    {
        let board =
            cogore_content::canonicalize(&source.load_board(&loaded, reference)?, &source.catalog)?;
        let mut cases = Vec::new();
        for part in &board.parts {
            let fields = match part.part_type.as_str() {
                "queue.inbox" => vec![
                    ("capacityJobs", vec![1, 2, 3, 8]),
                    (
                        "maxAttempts",
                        vec![
                            source_spec.policy.max_attempts.min,
                            source_spec.policy.max_attempts.max,
                        ],
                    ),
                ],
                "queue.dispatcher" => vec![(
                    "visibilityTimeoutMs",
                    vec![
                        source_spec.policy.visibility_timeout_ms.min,
                        source_spec.policy.visibility_timeout_ms.max,
                    ],
                )],
                "queue.timer" => vec![(
                    "retryDelayMs",
                    vec![
                        source_spec.policy.retry_delay_ms.min,
                        source_spec.policy.retry_delay_ms.max,
                    ],
                )],
                _ => vec![],
            };
            for (key, values) in fields {
                for value in values.into_iter().collect::<BTreeSet<_>>() {
                    let mut changed = board.clone();
                    changed
                        .parts
                        .iter_mut()
                        .find(|node| node.id == part.id)
                        .ok_or("Missing selected actor.")?
                        .props
                        .insert(key.into(), PropertyValue::Number(value as f64));
                    cases.push((format!("d{design}-{}-{key}-{value}", part.id), changed));
                }
            }
        }
        for (name, board) in cases {
            let capacity = board
                .parts
                .iter()
                .find(|node| node.part_type == "queue.inbox")
                .and_then(|node| node.props.get("capacityJobs"))
                .and_then(PropertyValue::number)
                .ok_or("No Inbox capacity.")?;
            for (stage, level, needed) in [("s6", &last.spec, 2.0), ("final", &final_level, 3.0)] {
                result.push(boundary_run(
                    source,
                    level,
                    &board,
                    &last.par,
                    capacity >= needed,
                    &format!("{name}-{stage}"),
                    output,
                )?);
            }
        }
    }
    require(
        result.len() == 44,
        "Expected 44 distinct staged numeric boundary runs.",
    )?;
    Ok(result)
}
fn validate(root: &Path, stage: &Path, output: &Path) -> Result<()> {
    let manifest = pin_stage(stage)?;
    write_json(&output.join("input-manifest.json"), &manifest)?;
    let mut source = overlay(root, stage)?;
    let copied_content = output.join("packages/content");
    copy_content(&root.join("packages/content"), &copied_content)?;
    copy_content(&stage.join("packages/content"), &copied_content)?;
    source.root = output.to_owned();
    source.content = copied_content;
    let spec = source.challenge("work-queue")?;
    for (index, stage) in spec.stages.iter().enumerate() {
        let path = root.join(format!(
            "crates/sim/tests/fixtures/work_queue_v2/sources/s{}.json",
            index + 1
        ));
        let previous = WorkQueueSpecV2::parse_json(&fs::read(&path)?)?;
        require(
            queue_source(&stage.level)? == &previous,
            format!(
                "Stage {} changed from the saved 2096-case matrix source.",
                stage.id
            ),
        )?;
    }
    require(
        serde_json::to_value(&spec.burn_in)?
            == json!({"seed":"20261005","events":[{"at":0.144,"kind":"fail","part":"wqWorker0001","zone":null,"duration":0.01}]}),
        "The protected final changed from the saved matrix.",
    )?;
    let mut final_source =
        queue_source(&spec.stages.last().ok_or("No sixth stage.")?.level)?.clone();
    final_source.operations.push(serde_json::from_value(json!({"id":"wq-fault-v2-0-0","atMs":144,"action":{"kind":"pauseWorker","workerId":"wqWorker0001","durationMs":10}}))?);
    final_source
        .operations
        .sort_by_key(|operation| operation.at_ms);
    let final_bytes =
        fs::read(root.join("crates/sim/tests/fixtures/work_queue_v2/sources/burn-in.json"))?;
    let previous_final = WorkQueueSpecV2::parse_json(&final_bytes)?;
    require(
        final_source == previous_final,
        "The final source differs from the saved matrix.",
    )?;
    // Reuse the previous exact source/policy matrix. New checks use staged prices,
    // catalog permissions, protected anchors, targets and full native reports.
    let validated = challenge::build_development(&source, "work-queue", &LOCALES)?;
    write_json(&output.join("author-evidence.json"), validated.evidence())?;
    write_json(&output.join("built-challenge.json"), validated.built())?;
    require(
        validated.evidence().stages.len() == 6 && validated.evidence().carried.len() == 2,
        "Incomplete author evidence.",
    )?;
    for stage in validated.evidence().stages.values() {
        require(
            stage.reference.report.cost_usd_month == 32.0
                && stage.alternatives.len() == 1
                && stage.alternatives[0].report.cost_usd_month == 40.0,
            format!("Unexpected actual invoice for {}.", stage.id),
        )?;
    }
    require(
        validated
            .evidence()
            .route_removals
            .iter()
            .any(|row| row.report.as_ref().is_some_and(|run| run.report.pass)),
        "No passing unused-route removal was recorded.",
    )?;
    require(
        validated.evidence().route_removals.iter().any(|row| {
            row.error.is_some() || row.report.as_ref().is_some_and(|run| !run.report.pass)
        }),
        "No failed active-route removal was recorded.",
    )?;
    let boundaries = numeric_boundaries(&source, validated.built(), output)?;
    let pack = build::build_with_challenges(
        &source,
        &[],
        &["en"],
        &output.join("packs"),
        false,
        std::slice::from_ref(&validated),
    )?;
    require(
        pack.locales.len() == 11,
        "Private pack must keep all eleven challenge drafts.",
    )?;
    write_json(
        &output.join("summary.json"),
        &json!({"scope":"Private staged V2 content only. No public, WASM, browser or translation approval.","simVersion":cogore_sim::SIM_VERSION,"catalogVersion":source.catalog.version,"sourceHash":validated.evidence().source_hash,"stages":6,"carriedDesigns":2,"checkedLocales":LOCALES,"routeRemovals":validated.evidence().route_removals.len(),"translationQaApproved":false,"reusedSourceMatrixCases":2096,"numericBoundaries":boundaries,"pack":pack}),
    )?;
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    require(
        args.len() == 3,
        "Usage: work_queue_v2_content ROOT STAGE NEW_OUTPUT_DIRECTORY",
    )?;
    let root = PathBuf::from(&args[0]).canonicalize()?;
    let stage = PathBuf::from(&args[1]).canonicalize()?;
    let requested = PathBuf::from(&args[2]);
    let output = requested
        .parent()
        .ok_or("Output needs a parent.")?
        .canonicalize()?
        .join(
            requested
                .file_name()
                .ok_or("Output needs a directory name.")?,
        );
    require(
        output.starts_with(root.join(".local").canonicalize()?),
        "Private output must stay in workspace .local.",
    )?;
    fs::create_dir(&output)?;
    if let Err(error) = validate(&root, &stage, &output) {
        write_json(
            &output.join("failure.json"),
            &json!({"error":error.to_string(),"scope":"Private native content driver"}),
        )?;
        return Err(error);
    }
    println!(
        "Private V2 content checks passed. Evidence: {}",
        output.display()
    );
    Ok(())
}
