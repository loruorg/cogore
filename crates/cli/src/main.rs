use cogore_cli::{
    Result,
    source::{LOCALES, RunFixture, Source, find_root, read_json, write_json},
    text::validate_translation,
    verify::{report_summary, validate_level_runs},
};
use std::{env, path::PathBuf, process::ExitCode};

#[derive(Default)]
struct Args {
    selector: Option<String>,
    challenge: Option<String>,
    boss: Option<String>,
    locale: Option<String>,
    root: Option<PathBuf>,
    output: Option<PathBuf>,
    board: Option<PathBuf>,
    fixture: Option<PathBuf>,
    pack: Option<PathBuf>,
    modules: Option<PathBuf>,
    dated_source: Option<PathBuf>,
    release_input: Option<PathBuf>,
    json: bool,
    complete: bool,
    partial: bool,
}
fn arguments(values: &[String]) -> Result<Args> {
    let mut args = Args::default();
    let mut i = 0;
    while i < values.len() {
        match values[i].as_str() {
            "--json" => args.json = true,
            "--complete" => args.complete = true,
            "--partial" => args.partial = true,
            "--all-locales" => args.locale = Some("all".into()),
            "--world" | "--level" | "--challenge" | "--boss" | "--locale" | "--root"
            | "--output" | "--board" | "--fixture" | "--pack" | "--modules" | "--dated-source"
            | "--release-input" => {
                let name = &values[i];
                i += 1;
                let value = values
                    .get(i)
                    .ok_or_else(|| format!("{name} needs a value"))?;
                match name.as_str() {
                    "--world" | "--level" => args.selector = Some(value.clone()),
                    "--challenge" => args.challenge = Some(value.clone()),
                    "--boss" => args.boss = Some(value.clone()),
                    "--locale" => args.locale = Some(value.clone()),
                    "--root" => args.root = Some(PathBuf::from(value)),
                    "--output" => args.output = Some(PathBuf::from(value)),
                    "--board" => args.board = Some(PathBuf::from(value)),
                    "--fixture" => args.fixture = Some(PathBuf::from(value)),
                    "--pack" => args.pack = Some(PathBuf::from(value)),
                    "--modules" => args.modules = Some(PathBuf::from(value)),
                    "--dated-source" => args.dated_source = Some(PathBuf::from(value)),
                    "--release-input" => args.release_input = Some(PathBuf::from(value)),
                    _ => unreachable!(),
                }
            }
            value if value.starts_with('-') => return Err(format!("Unknown option {value}").into()),
            value => {
                if args.selector.replace(value.to_owned()).is_some() {
                    return Err("Choose one level or world selector".into());
                }
            }
        }
        i += 1;
    }
    if args.complete && args.partial {
        return Err("Choose either --complete or --partial".into());
    }
    Ok(args)
}
fn selected_locales<'a>(
    requested: Option<&'a str>,
    selector: Option<&str>,
    complete: bool,
) -> Vec<&'a str> {
    match requested {
        Some("all") => LOCALES.to_vec(),
        Some(locale) => vec![locale],
        None if complete || matches!(selector, Some("all" | "daily-reserve")) => LOCALES.to_vec(),
        None => vec!["en"],
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
fn run() -> Result<()> {
    let raw: Vec<String> = env::args().skip(1).collect();
    if raw.is_empty() || raw[0] == "--help" {
        println!(
            "cogore content inventory [--json]\ncogore content lint [LEVEL|WORLD] [--challenge ID[,ID]] [--locale en|all]\ncogore content validate [LEVEL|WORLD] [--challenge ID[,ID]] [--boss BOSS[,BOSS]] [--complete] [--json]\ncogore content lint|validate concepts [--locale en|all] [--json]\ncogore content lint code [--json]\ncogore content build [LEVEL|WORLD] [--challenge ID[,ID]] [--boss BOSS[,BOSS]] --partial [--locale en|all] [--output DIR]\ncogore content translate [LEVEL|WORLD] --locale fr|all\ncogore content page-qa --pack DIR --locale fr|all [--challenge ID[,ID]]\ncogore content page-release --pack DIR --dated-source FILE --output FILE\ncogore content page-release-check --pack DIR --dated-source FILE --release-input FILE\ncogore content path-build --level LEVEL|CHALLENGE-sN|CHALLENGE-burn-in --modules DIR --partial --output DIR\ncogore content preview LEVEL|WORLD [--output DIR]\ncogore board new --level LEVEL|CHALLENGE-sN [--output FILE]\ncogore sim run --level LEVEL|BOSS-sN|CHALLENGE-sN --board FILE [--fixture FILE] [--output FILE]\nThe all selector checks the current depth levels and all 11 locales by default. Three-stage core boss validation is still required for campaign completion. It does not claim a complete release. The daily-reserve selector requires 30 scenarios and checks all 11 locales by default. A reserve-01 selector checks one draft. A comma-separated list selects more than one world or level, such as signal,wire. Level and world selectors are partial scopes. A core boss ID (boss-shortener, boss-likes, boss-continents) in the selector or in --boss runs its three stages, the carried boards, the burn-in and the review-level checks with content validate, and its structure and English text with content lint. With content build, it runs the same checks and puts the boss stages with their par in a development pack. --challenge ID[,ID] (such as work-queue,url-shortener) runs every stage, the carried boards and the burn-in with content validate and content build, and checks the structure and text with content lint. It checks English and each other locale that has a text file; a missing locale is listed and allowed only in development. It does not grant translation QA or release approval. A release check requires --complete or no selector, all content, and all 11 locales."
        );
        return Ok(());
    }
    if raw.len() < 2 {
        return Err("A command and subcommand are required; use --help".into());
    }
    let args = arguments(&raw[2..])?;
    if args.boss.is_some()
        && (raw[0] != "content" || !matches!(raw[1].as_str(), "build" | "lint" | "validate"))
    {
        return Err(
            "--boss is supported by content build, content lint and content validate".into(),
        );
    }
    if args.challenge.is_some()
        && (raw[0] != "content"
            || !matches!(raw[1].as_str(), "build" | "lint" | "validate" | "page-qa"))
    {
        return Err(
            "--challenge is supported by content build, content lint, content validate and content page-qa"
                .into(),
        );
    }
    let root = match args.root {
        Some(path) => path,
        None => find_root(&env::current_dir()?)?,
    };
    let source = Source::load(&root)?;
    if raw[0] == "content"
        && matches!(
            raw[1].as_str(),
            "page-qa" | "page-release" | "page-release-check"
        )
    {
        use cogore_cli::translate::pages::{Inputs, qa, release};
        if args.selector.is_some() || args.complete || args.partial {
            return Err("Page commands do not use a level selector or pack-scope flags".into());
        }
        let pack = args.pack.as_deref().ok_or("Page commands need --pack")?;
        let inputs = Inputs::load(&source.root, pack)?;
        if raw[1] == "page-qa" {
            let ids: Vec<String> = args
                .challenge
                .map(|ids| ids.split(',').map(str::to_owned).collect())
                .unwrap_or_else(|| inputs.core.challenges.keys().cloned().collect());
            let locale = args
                .locale
                .as_deref()
                .ok_or("content page-qa needs --locale")?;
            let locales: Vec<_> = if locale == "all" {
                LOCALES.iter().copied().filter(|v| *v != "en").collect()
            } else {
                vec![locale]
            };
            return tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?
                .block_on(qa::configured(&source, &inputs, &ids, &locales));
        }
        let dated: release::DatedSource = read_json(
            args.dated_source
                .as_deref()
                .ok_or("Page release needs --dated-source")?,
        )?;
        if raw[1] == "page-release" {
            let checked = release::derive(&source, &inputs, &dated)?;
            write_json(
                args.output
                    .as_deref()
                    .ok_or("Page release needs --output")?,
                &checked,
            )?;
            println!("Checked challenge page release input written.");
        } else {
            let checked = read_json(
                args.release_input
                    .as_deref()
                    .ok_or("Page release check needs --release-input")?,
            )?;
            release::verify(&source, &inputs, &dated, &checked)?;
            println!("Challenge page release input matches its current source and QA.");
        }
        return Ok(());
    }

    if raw[0] == "sim" && raw[1] == "run" {
        let id = args.selector.as_deref().ok_or("sim run needs --level")?;
        let level = match cogore_cli::core_boss::author_stage(&source, id)? {
            Some(stage) => stage,
            None => match cogore_cli::challenge::author_stage(&source, id)? {
                Some(stage) => stage,
                None => source.load_level(id)?,
            },
        };
        let board = read_json(args.board.as_deref().ok_or("sim run needs --board")?)?;
        let fixture: RunFixture = args
            .fixture
            .as_deref()
            .map(read_json)
            .transpose()?
            .unwrap_or_default();
        let simulator = cogore_cli::verify::simulator(&source, &level.spec)?;
        let output = simulator.run(&cogore_sim::SimInput {
            seed: level.spec.seed,
            level: level.spec,
            board,
            answer: fixture.answer,
            checkpoints: fixture.checkpoints,
            lab: fixture.lab,
            par: None,
            options: cogore_sim::SimOptions {
                edits: fixture.edits,
                visual: false,
                timeline: true,
                ..Default::default()
            },
        })?;
        if let Some(path) = args.output {
            write_json(&path, &output)?;
        } else {
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        return Ok(());
    }
    if raw[0] == "content" && raw[1] == "path-build" {
        if !args.partial || args.complete {
            return Err("Path builds currently require --partial.".into());
        }
        let id = args
            .selector
            .as_deref()
            .ok_or("Path build needs one --level")?;
        let modules = args
            .modules
            .as_deref()
            .ok_or("Path build needs --modules")?;
        let output = args.output.as_deref().ok_or("Path build needs --output")?;
        let locales = selected_locales(args.locale.as_deref(), Some(id), false);
        let manifest =
            cogore_cli::path_pack::publish::build_level(&source, id, modules, &locales, output)?;
        println!("{}", serde_json::to_string(&manifest)?);
        return Ok(());
    }
    if raw[0] == "content" && raw[1] == "inventory" {
        let inventory = source.inventory();
        if args.json {
            println!("{}", serde_json::to_string_pretty(&inventory)?);
        } else {
            println!(
                "{} of {} levels. {} of {} challenges. {} missing data or locale files. Complete: {}.",
                inventory.levels,
                inventory.expected_levels,
                inventory.challenges,
                inventory.expected_challenges,
                inventory.missing.len(),
                inventory.complete
            );
        }
        return Ok(());
    }
    if raw[0] == "board" && raw[1] == "new" {
        let id = args.selector.as_deref().ok_or("board new needs --level")?;
        let level = match cogore_cli::core_boss::author_stage(&source, id)? {
            Some(stage) => stage,
            None => match cogore_cli::challenge::author_stage(&source, id)? {
                Some(stage) => stage,
                None => source.load_level(id)?,
            },
        };
        if let Some(path) = args.output {
            write_json(&path, &level.spec.given)?;
        } else {
            println!("{}", serde_json::to_string_pretty(&level.spec.given)?);
        }
        return Ok(());
    }
    if raw[0] != "content" {
        return Err("Unknown command; use --help".into());
    }
    // Concept and comparison pages (/learn, /vs). Lint checks files and text; validate
    // also runs every mini board and comparison case in the simulator.
    if matches!(raw[1].as_str(), "lint" | "validate")
        && args.selector.as_deref() == Some("concepts")
    {
        let pages = cogore_cli::concepts::load(&source)?;
        let locales = selected_locales(args.locale.as_deref(), None, false);
        let mut summary = cogore_cli::concepts::check(&source, &pages, &locales)?;
        if raw[1] == "validate" {
            cogore_cli::concepts::measure(&source, &pages, &mut summary);
        }
        if args.json {
            println!("{}", serde_json::to_string_pretty(&summary)?);
        } else {
            for line in &summary.results {
                println!("{line}");
            }
            for line in &summary.errors {
                eprintln!("{line}");
            }
            println!(
                "Concept pages: {} core and {} sub-concept pages. Comparisons: {} with {} cases. Simulator runs: {}. Pages without a text file in a requested locale: {}. Failed checks: {}.",
                summary.core_concepts,
                summary.sub_concepts,
                summary.comparisons,
                summary.cases,
                summary.runs,
                summary.missing_locales.len(),
                summary.errors.len()
            );
        }
        if !summary.errors.is_empty() {
            return Err(format!("{} concept page checks failed", summary.errors.len()).into());
        }
        return Ok(());
    }
    // Code practice problems (/code): English files with links to concepts and levels.
    if raw[1] == "lint" && args.selector.as_deref() == Some("code") {
        let summary = cogore_cli::code::lint(&source.content)?;
        if args.json {
            println!("{}", serde_json::to_string_pretty(&summary)?);
        } else {
            for line in &summary.errors {
                eprintln!("{line}");
            }
            println!(
                "Code problems: {} pass. Failed checks: {}.",
                summary.passed.len(),
                summary.errors.len()
            );
        }
        if !summary.errors.is_empty() {
            return Err(format!("{} code problem checks failed", summary.errors.len()).into());
        }
        return Ok(());
    }
    if raw[1] == "translate" {
        let locale = args
            .locale
            .as_deref()
            .ok_or("content translate needs --locale")?;
        let locales: Vec<_> = if locale == "all" {
            LOCALES
                .iter()
                .copied()
                .filter(|locale| *locale != "en")
                .collect()
        } else {
            vec![locale]
        };
        let levels = cogore_cli::translate::selected(&source, args.selector.as_deref())?;
        println!(
            "Translation scope: {} authored English texts. Existing current QA proofs will be kept.",
            levels.len()
        );
        return tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?
            .block_on(cogore_cli::translate::configured(
                &source, &levels, &locales,
            ));
    }
    let (mut bosses, selector) = cogore_cli::core_boss::split_selector(args.selector.as_deref());
    let (flagged, rest) = cogore_cli::core_boss::split_selector(args.boss.as_deref());
    if let Some(rest) = rest {
        return Err(format!("--boss names core bosses only, not {rest}").into());
    }
    for id in flagged {
        if !bosses.contains(&id) {
            bosses.push(id);
        }
    }
    if !bosses.is_empty() && !matches!(raw[1].as_str(), "build" | "lint" | "validate") {
        return Err("Use core bosses with content build, content lint or content validate".into());
    }
    let complete =
        args.complete || (args.selector.is_none() && args.challenge.is_none() && bosses.is_empty());
    if complete {
        cogore_cli::release::check_release(&source)?;
        // A release scope runs the three-stage checks of every core boss too.
        for id in cogore_cli::expected::CORE_BOSSES {
            if !bosses.iter().any(|boss| boss == id) {
                bosses.push((*id).to_owned());
            }
        }
    }
    let levels = if selector.is_none() && (args.challenge.is_some() || !bosses.is_empty()) {
        vec![]
    } else {
        source.selected_levels(selector.as_deref())?
    };
    let mut challenge_ids = cogore_cli::challenge::selected_ids(args.challenge.as_deref())?;
    if complete {
        for id in cogore_cli::expected::CHALLENGES {
            if !challenge_ids.iter().any(|known| known == id) {
                challenge_ids.push((*id).to_owned());
            }
        }
    }
    // Lint checks structure and text only. Validate lists each failed challenge; build stops.
    let mut challenge_failures = vec![];
    let mut challenges = vec![];
    for id in challenge_ids.iter().filter(|_| raw[1] != "lint") {
        match cogore_cli::challenge::build_development(&source, id, &LOCALES) {
            Ok(challenge) => challenges.push(challenge),
            Err(error) if raw[1] == "validate" => {
                challenge_failures.push(serde_json::json!({ "id": id, "error": error.to_string() }))
            }
            Err(error) => return Err(error),
        }
    }
    let reserve_scope = args.selector.as_deref() == Some("daily-reserve");
    let campaign_scope = args.selector.as_deref() == Some("all");
    let locales = selected_locales(args.locale.as_deref(), args.selector.as_deref(), complete);
    for level in &levels {
        let english = source.text(level, "en")?;
        for locale in &locales {
            let text = source.text(level, locale)?;
            validate_translation(
                &serde_json::to_value(&english)?,
                &serde_json::to_value(text)?,
                locale,
            )?;
        }
        for board in std::iter::once(&level.spec.reference)
            .chain(std::iter::once(&level.spec.naive))
            .chain(&level.spec.alternatives)
        {
            source.load_board(level, board)?;
        }
    }
    // Curriculum lints (CUR-02 to CUR-10, CUR-14) for the selected campaign levels.
    if matches!(raw[1].as_str(), "lint" | "validate") {
        cogore_cli::lint_curriculum::check(&source, &levels)?;
    }
    match raw[1].as_str() {
        "preview" => {
            let output = args
                .output
                .unwrap_or_else(|| source.root.join(".local/content-previews"));
            for level in &levels {
                for path in cogore_cli::preview::render(&source, level, &output)? {
                    println!("{}", path.display());
                }
            }
        }
        "lint" => {
            for id in &bosses {
                cogore_cli::core_boss::lint(&source, id)?;
            }
            for id in &challenge_ids {
                cogore_cli::challenge::lint(&source, id, &LOCALES)?;
            }
            println!(
                "{} scope: {} levels, {} core bosses, {} challenges and {} locale(s) passed content and copy checks. Simulation was not run.",
                if complete { "Release" } else { "Partial" },
                levels.len(),
                bosses.len(),
                challenge_ids.len(),
                locales.len()
            )
        }
        "validate" => {
            let mut results = vec![];
            let mut failures = challenge_failures.clone();
            for level in &levels {
                match validate_level_runs(&source, level) {
                    Ok(proof) => results.push(report_summary(&proof)),
                    Err(error) => failures.push(
                        serde_json::json!({ "id": level.spec.id, "error": error.to_string() }),
                    ),
                }
            }
            let mut boss_results = vec![];
            for id in &bosses {
                match cogore_cli::core_boss::validate(&source, id) {
                    Ok(proof) => boss_results.push(proof.summary()),
                    Err(error) => {
                        failures.push(serde_json::json!({ "id": id, "error": error.to_string() }))
                    }
                }
            }
            if args.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &serde_json::json!({"complete":complete&&failures.is_empty(),"scopeComplete":((reserve_scope&&levels.len()==30)||(campaign_scope&&levels.len()==cogore_cli::expected::CAMPAIGN_LEVEL_COUNT))&&locales.len()==LOCALES.len()&&failures.is_empty(),"pass":failures.is_empty(),"scope":if complete {"release"}else if reserve_scope {"daily-reserve"}else if campaign_scope {"campaign"}else{"partial"},"localeCount":locales.len(),"levelCount":levels.len(),"expectedLevelCount":if reserve_scope {30}else{cogore_cli::expected::CAMPAIGN_LEVEL_COUNT},"levels":results,"bossCount":boss_results.len(),"bosses":boss_results,"challengeCount":challenges.len(),"challenges":challenges.iter().map(|entry|entry.evidence().summary()).collect::<Vec<_>>(),"failures":failures})
                    )?
                );
            } else {
                for result in results {
                    println!(
                        "{}: reference passes; naive and unedited boards fail; alternatives pass. Par: {}.",
                        result["id"], result["par"]
                    );
                }
                for result in &boss_results {
                    println!(
                        "{}: three stages pass with margin; each carried board fails the next stage; the final boards pass every stage and the burn-in. Review levels: {}.",
                        result["id"], result["reviewLevels"]
                    );
                }
                for entry in &challenges {
                    let evidence = entry.evidence();
                    println!(
                        "{}: {} stages pass with margin; {} carried boards fail their next stage; {} final designs pass their stage segment and the burn-in; {} earlier segment runs pass. Text checked: {}. Missing locales: {}.",
                        evidence.id,
                        evidence.stages.len(),
                        evidence
                            .rejected_boards
                            .iter()
                            .filter(|row| row.kind == "carried")
                            .count(),
                        evidence.carried.len(),
                        evidence.regressions.len(),
                        serde_json::to_string(&evidence.checked_locales)?,
                        serde_json::to_string(&evidence.missing_locales)?
                    );
                }
                for failure in &failures {
                    eprintln!(
                        "{}",
                        failure["error"].as_str().unwrap_or("Validation failed")
                    );
                }
                if failures.is_empty() {
                    println!(
                        "{} validation passed for {} levels, {} core bosses and {} challenges.",
                        if complete { "Release" } else { "Partial" },
                        levels.len(),
                        bosses.len(),
                        challenges.len()
                    );
                }
            }
            if !failures.is_empty() {
                return Err(format!(
                    "{} of {} level, boss and challenge run checks failed",
                    failures.len(),
                    levels.len() + bosses.len() + challenge_ids.len()
                )
                .into());
            }
        }
        "build" => {
            if !complete && !args.partial {
                return Err(
                    "A partial build needs --partial. It cannot be used as a release pack.".into(),
                );
            }
            let output = args
                .output
                .unwrap_or_else(|| source.root.join("apps/web/public/packs"));
            let mut built_bosses = vec![];
            if !complete {
                for id in &bosses {
                    built_bosses.push(cogore_cli::core_boss::build_development(
                        &source, id, &LOCALES,
                    )?);
                }
            }
            let manifest = cogore_cli::build::build_with_content(
                &source,
                &levels,
                &locales,
                &output,
                complete,
                &challenges,
                &built_bosses,
            )?;
            println!(
                "Partial development pack {} contains {} levels, {} challenges, {} core bosses and {} locales. Wrote {}.",
                manifest.content_version,
                levels.len(),
                challenges.len(),
                built_bosses.len(),
                manifest.locales.len(),
                output.display()
            );
        }
        _ => return Err("Unknown content command; use --help".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_scopes_default_to_every_locale_and_draft_scopes_stay_explicit() {
        for selector in [Some("all"), Some("daily-reserve")] {
            assert_eq!(selected_locales(None, selector, false), LOCALES);
            assert_eq!(selected_locales(Some("en"), selector, false), ["en"]);
        }
        assert_eq!(selected_locales(None, None, true), LOCALES);
        assert_eq!(selected_locales(None, Some("signal-01"), false), ["en"]);
        assert_eq!(
            selected_locales(Some("all"), Some("signal-01"), false),
            LOCALES
        );
    }
}
