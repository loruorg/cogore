use cogore_cli::{
    build,
    source::{LOCALES, Source},
    verify,
};
use cogore_content::{CorePack, LocalePack};
use std::{fs, path::PathBuf};

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "cogore-reserve-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(path.join("daily-reserve")).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn thirty_named_reserves_load_with_real_private_solution_evidence() {
    let source = source();
    let levels = source.selected_levels(Some("daily-reserve")).unwrap();
    assert_eq!(levels.len(), 30);
    assert_eq!(levels[0].spec.id, "reserve-01");
    assert_eq!(levels[29].spec.id, "reserve-30");
    for level in &levels {
        assert!(source.is_reserve(level));
        source.text(level, "en").unwrap();
    }
    let proof = verify::validate_level_runs(&source, &levels[0]).unwrap();
    assert!(proof.reference.report.pass);
    assert_eq!(proof.reference.report.stars, 3);
    assert!(!proof.naive.report.pass);
    assert!(!proof.blank.report.pass);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert!(!proof.alternatives.is_empty());
    assert!(proof.alternatives.iter().all(|output| output.report.pass));
    assert!(source.load_reserve("reserve-31").is_err());
    assert!(source.load_reserve("reserve-1").is_err());
    assert!(source.load_reserve("../reserve-01").is_err());
}

#[test]
fn missing_or_unknown_reserve_files_cannot_pass_the_complete_pool_check() {
    let mut source = source();
    let scratch = Scratch::new();
    for number in 1..=29 {
        let filename = format!("reserve-{number:02}.json");
        fs::copy(
            source.content.join("daily-reserve").join(&filename),
            scratch.0.join("daily-reserve").join(filename),
        )
        .unwrap();
    }
    source.content = scratch.0.clone();
    assert!(
        source
            .daily_reserve()
            .err()
            .unwrap()
            .to_string()
            .contains("reserve-30")
    );
    fs::write(scratch.0.join("daily-reserve/unlisted.json"), "{}").unwrap();
    let message = source.daily_reserve().err().unwrap().to_string();
    assert!(message.contains("reserve-30") && message.contains("unlisted"));
}

#[test]
fn campaign_and_reserve_selection_remains_separate_and_deduplicated() {
    let source = source();
    let levels = source
        .selected_levels(Some("signal-01,reserve-01,reserve-01"))
        .unwrap();
    assert_eq!(levels.len(), 2);
    assert_eq!(levels[0].spec.id, "signal-01");
    assert_eq!(levels[1].spec.id, "reserve-01");
    assert!(!source.is_reserve(&levels[0]));
    assert!(source.is_reserve(&levels[1]));
}

#[test]
fn all_requires_the_complete_campaign_instead_of_skipping_missing_levels() {
    let mut source = source();
    let scratch = Scratch::new();
    let destination = scratch.0.join("levels/signal");
    fs::create_dir_all(&destination).unwrap();
    for entry in fs::read_dir(source.content.join("levels/signal")).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("signal-01.")
        {
            fs::copy(entry.path(), destination.join(entry.file_name())).unwrap();
        }
    }
    source.content = scratch.0.clone();
    assert_eq!(source.selected_levels(Some("signal-01")).unwrap().len(), 1);
    let error = source
        .selected_levels(Some("all"))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("signal-02"), "{error}");
    assert!(!error.contains("selector matches no"), "{error}");
}

#[test]
fn every_reserve_has_all_locale_texts_and_real_solution_proof() {
    let source = source();
    let levels = source.daily_reserve().unwrap();
    assert_eq!(levels.len(), 30);
    let mut locale_count = 0;
    for level in levels {
        for locale in LOCALES {
            source.text(&level, locale).unwrap_or_else(|error| {
                panic!("{} {locale}: {error}", level.spec.id);
            });
            locale_count += 1;
        }
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{}: {error}", level.spec.id));
        assert!(proof.reference.report.pass, "{}", level.spec.id);
        assert_eq!(proof.reference.report.stars, 3, "{}", level.spec.id);
        assert!(!proof.naive.report.pass, "{}", level.spec.id);
        assert!(!proof.blank.report.pass, "{}", level.spec.id);
        assert!(proof.margins.iter().all(|margin| margin.pass));
        assert!(proof.alternatives.iter().all(|run| run.report.pass));
    }
    assert_eq!(locale_count, 330);
}

#[test]
fn built_reserves_keep_private_solutions_out_of_public_pack_files() {
    let mut source = source();
    let scratch = Scratch::new();
    // Keep all test output local to this test, including private run evidence.
    source.root = scratch.0.clone();
    let levels = source
        .selected_levels(Some("signal-01,reserve-01"))
        .unwrap();
    let output = scratch.0.join("public-packs");
    let manifest = build::build(&source, &levels, &["en"], &output, false).unwrap();
    let core: CorePack =
        serde_json::from_slice(&fs::read(output.join(&manifest.core.path)).unwrap()).unwrap();
    assert_eq!(core.levels.len(), 1);
    assert_eq!(core.daily_reserve.len(), 1);
    assert!(core.levels.contains_key("signal-01"));
    assert!(core.daily_reserve.contains_key("reserve-01"));
    assert!(core.daily_reserve["reserve-01"].boards.is_empty());
    assert!(core.levels["signal-01"].boards.is_empty());
    assert!(core.daily_reserve["reserve-01"].par.cost_usd_month > 0.0);
    let locale: LocalePack = serde_json::from_slice(
        &fs::read(output.join(&manifest.locales[&cogore_content::Locale::En].path)).unwrap(),
    )
    .unwrap();
    assert_eq!(locale.levels.len(), 1);
    assert_eq!(locale.daily_reserve.len(), 1);
    assert!(locale.daily_reserve.contains_key("reserve-01"));
    let mut names = fs::read_dir(output.join(&manifest.content_version))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, ["core.json", "en.json"]);
}
