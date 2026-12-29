//! Code practice problems (/code): every problem in the source passes the lint, and the
//! lint finds each kind of broken file.
use cogore_cli::code::{self, Links, Summary};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn content() -> std::path::PathBuf {
    root().join("packages/content")
}

fn fixture() -> Value {
    serde_json::from_slice(
        &fs::read(root().join("packages/schema/fixtures/code-problem.json")).unwrap(),
    )
    .unwrap()
}

/// Lints one file named `{name}.json` in its own folder.
fn lint_one(name: &str, problem: &Value, forbidden: &[String]) -> Summary {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "cogore-code-lint-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(format!("{name}.json")), problem.to_string()).unwrap();
    let summary = code::check(&folder, &Links::load(&content()).unwrap(), forbidden).unwrap();
    fs::remove_dir_all(&folder).unwrap();
    summary
}

#[test]
fn every_source_problem_passes_the_lint() {
    let summary = code::lint(&content()).unwrap();
    assert!(summary.errors.is_empty(), "{:#?}", summary.errors);
}

#[test]
fn the_fixture_passes() {
    let summary = lint_one("bike-dock", &fixture(), &[]);
    assert_eq!(summary.errors, Vec::<String>::new());
    assert_eq!(summary.passed, ["bike-dock"]);
}

#[test]
fn the_lint_finds_each_kind_of_broken_file() {
    // A path such as `rubric.1.id` names the field to change. An empty path keeps the
    // fixture and names the file `other-name.json`.
    let cases = [
        ("", json!(null), "must match the file name"),
        ("brief", json!("x".repeat(281)), "/brief"),
        ("minutes", json!(90), "/minutes"),
        ("rubric.0.weight", json!(0.3), "weights add up to"),
        ("rubric.1.id", json!("modeling"), "rubric id \"modeling\""),
        ("rubric.1.id", json!("style"), "/rubric/1/id"),
        (
            "concepts",
            json!(["concurrency", "made-up-idea"]),
            "concept \"made-up-idea\"",
        ),
        ("relatedLevels", json!(["queue-99"]), "level \"queue-99\""),
        ("story", json!("Two riders \u{2014} one bike."), "em dash"),
        ("writeup.approach", json!("word ".repeat(601)), "601 words"),
        ("hints", json!(["one", "two"]), "/hints"),
        ("debrief", json!(["a", "b", "c"]), "/debrief"),
        ("extra", json!(true), "extra"),
    ];
    for (path, value, expected) in cases {
        let mut problem = fixture();
        let name = if path.is_empty() {
            "other-name"
        } else {
            let mut field = &mut problem;
            for key in path.split('.') {
                field = match key.parse::<usize>() {
                    Ok(index) => &mut field[index],
                    Err(_) => &mut field[key],
                };
            }
            *field = value;
            "bike-dock"
        };
        let summary = lint_one(name, &problem, &[]);
        assert!(
            summary.errors.iter().any(|error| error.contains(expected)),
            "{expected}: {:#?}",
            summary.errors
        );
        assert!(summary.passed.is_empty());
    }
}

#[test]
fn a_forbidden_term_fails_without_printing_the_term() {
    let mut problem = fixture();
    problem["story"] = json!("A rider read about docks in Secret Handbook.");
    let summary = lint_one("bike-dock", &problem, &["Secret HANDBOOK".into()]);
    assert_eq!(
        summary.errors,
        ["bike-dock.json: the copy uses a forbidden term"]
    );
}
