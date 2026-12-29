//! The generic challenge model: stages on the normal engines, carried boards,
//! the burn-in, text and the command line. The pilot url-shortener is the fixture.
use cogore_cli::{
    challenge::{self, generic},
    source::{LOCALES, Source, read_json},
};
use cogore_content::{BoardSnapshot, Locale};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

const ID: &str = "url-shortener";

/// A change to a JSON file and the error text that it must cause.
type Mutation = Box<dyn Fn(&mut Value)>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn source() -> Source {
    Source::load(&root()).unwrap()
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A content folder with only the pilot files and its prerequisite level files.
fn isolated() -> (Scratch, Source) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut source = source();
    let path = std::env::temp_dir().join(format!(
        "cogore-challenge-generic-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let scratch = Scratch(path);
    let content = scratch.0.join("content");
    fs::create_dir_all(content.join("challenges")).unwrap();
    for item in fs::read_dir(source.content.join("challenges")).unwrap() {
        let item = item.unwrap();
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with(&format!("{ID}.")) {
            fs::copy(item.path(), content.join("challenges").join(name)).unwrap();
        }
    }
    let text = Path::new("text/en/challenges").join(format!("{ID}.json"));
    fs::create_dir_all(content.join(&text).parent().unwrap()).unwrap();
    fs::copy(source.content.join(&text), content.join(&text)).unwrap();
    let spec: Value =
        read_json(&source.content.join("challenges").join(format!("{ID}.json"))).unwrap();
    for prerequisite in spec["prerequisites"].as_array().unwrap() {
        let id = prerequisite.as_str().unwrap();
        let world = id.split('-').next().unwrap();
        let relative = Path::new("levels").join(world).join(format!("{id}.json"));
        fs::create_dir_all(content.join(&relative).parent().unwrap()).unwrap();
        fs::copy(source.content.join(&relative), content.join(&relative)).unwrap();
    }
    source.content = content;
    (scratch, source)
}

fn change(source: &Source, relative: &str, mutate: impl FnOnce(&mut Value)) {
    let path = source.content.join(relative);
    let mut value: Value = read_json(&path).unwrap();
    mutate(&mut value);
    fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
}

fn spec_file() -> String {
    format!("challenges/{ID}.json")
}

fn lint_error(source: &Source) -> String {
    challenge::lint(source, ID, &LOCALES)
        .err()
        .unwrap()
        .to_string()
}

#[test]
fn the_pilot_builds_with_checked_stages_carried_boards_and_burn_in() {
    let built = challenge::build_development(&source(), ID, &LOCALES).unwrap();
    let spec = &built.built().spec;
    assert_eq!(spec.stages.len(), 4);
    assert_eq!(built.built().stages.len(), 4);
    for (index, stage) in spec.stages.iter().enumerate() {
        assert_eq!(stage.carry_board, index > 0);
        let level = &built.built().stages[&stage.id];
        assert!(level.boards.is_empty(), "Solved boards stay local evidence");
        assert_eq!(level.spec.id, format!("{ID}-s{}", index + 1));
    }
    let evidence = built.evidence();
    assert_eq!(evidence.scope, "local development only");
    assert!(!evidence.translation_qa_approved);
    assert_eq!(evidence.stages.len(), 4);
    for proof in evidence.stages.values() {
        assert!(proof.reference.report.pass);
        assert_eq!(proof.reference.report.stars, 3);
        assert!(proof.margins.iter().all(|margin| margin.pass));
        assert!(!proof.naive.report.pass && !proof.blank.report.pass);
        assert!(proof.alternatives.iter().all(|run| run.report.pass));
    }
    // Each carried reference fails the next stage: three carry runs.
    let carried: Vec<_> = evidence
        .rejected_boards
        .iter()
        .filter(|row| row.kind == "carried")
        .collect();
    assert_eq!(carried.len(), 3);
    assert!(
        carried
            .iter()
            .all(|row| row.report.as_ref().is_some_and(|run| !run.report.pass))
    );
    // Stage 4 adds given items, so s1 to s3 form one segment and s4 another.
    // The s3 designs pass s1 to s3; the final designs pass s4 and the burn-in.
    assert_eq!(evidence.regressions.len(), 6);
    assert!(
        evidence
            .regressions
            .iter()
            .all(|row| row.design.starts_with("s3 ") && row.report.report.pass)
    );
    assert_eq!(evidence.carried.len(), 2);
    for design in &evidence.carried {
        assert_eq!(design.stages.len(), 1);
        assert!(design.stages.values().all(|run| run.report.pass));
        assert!(design.burn_in.report.pass);
        assert_ne!(design.burn_in.hash, design.stages["s4"].hash);
    }
    assert!(built.texts().contains_key(&Locale::En));
    assert_eq!(
        evidence.checked_locales.len() + evidence.missing_locales.len(),
        11
    );
    let summary = evidence.summary();
    assert_eq!(summary["id"], ID);
    assert_eq!(summary["regressions"].as_array().unwrap().len(), 6);
    assert_eq!(summary["carried"].as_array().unwrap().len(), 2);
}

#[test]
fn a_carried_stage_starts_from_the_carried_board_plus_new_given_items() {
    let spec = source().challenge(ID).unwrap();
    let s3 = &spec.stages[2].level.given;
    let s4 = &spec.stages[3].level.given;
    let player: BoardSnapshot = read_json(
        &source()
            .content
            .join("challenges")
            .join(format!("{ID}.s3.ref.json")),
    )
    .unwrap();
    let start = generic::carry(&player, s4);
    for part in &s4.parts {
        assert!(start.parts.iter().any(|known| known.id == part.id));
    }
    // The player's own parts and links stay.
    for part in &player.parts {
        assert!(start.parts.iter().any(|known| known.id == part.id));
    }
    assert_eq!(start.connections.len(), player.connections.len());
    let added = s4.parts.len() - s3.parts.len();
    assert_eq!(start.parts.len(), player.parts.len() + added);
    // Carrying twice adds nothing.
    let again = generic::carry(&start, s4);
    assert_eq!(again.parts.len(), start.parts.len());
}

#[test]
fn selection_names_planned_challenges_once() {
    assert_eq!(
        challenge::selected_ids(Some("work-queue,url-shortener")).unwrap(),
        ["work-queue", "url-shortener"]
    );
    assert!(challenge::selected_ids(None).unwrap().is_empty());
    for bad in ["nope", "url-shortener,url-shortener", "url-shortener,", " "] {
        assert!(challenge::selected_ids(Some(bad)).is_err(), "{bad}");
    }
    assert!(challenge::is_challenge("rate-limiter"));
    assert!(!challenge::is_challenge("signal-01"));
}

#[test]
fn author_stages_load_challenge_levels_but_not_the_queue_lab() {
    let source = source();
    let stage = challenge::author_stage(&source, "url-shortener-s2")
        .unwrap()
        .unwrap();
    assert_eq!(stage.spec.id, "url-shortener-s2");
    assert_eq!(stage.spec.order, 2);
    assert!(
        challenge::author_stage(&source, "work-queue-s1")
            .unwrap()
            .is_none()
    );
    assert!(
        challenge::author_stage(&source, "signal-01")
            .unwrap()
            .is_none()
    );
    assert!(challenge::author_stage(&source, "url-shortener-s9").is_err());
}

#[test]
fn the_loader_fills_the_latest_prerequisite_world() {
    let (_scratch, source) = isolated();
    change(&source, &spec_file(), |value| {
        for stage in value["stages"].as_array_mut().unwrap() {
            stage["level"].as_object_mut().unwrap().remove("world");
        }
    });
    let spec = source.challenge(ID).unwrap();
    assert!(
        spec.stages
            .iter()
            .all(|stage| serde_json::to_value(stage.level.world).unwrap() == "queue")
    );
    assert_eq!(
        generic::prerequisite_world(&["scale-01".into(), "cache-02".into(), "queue-01".into()]),
        Some("queue")
    );
    challenge::lint(&source, ID, &LOCALES).unwrap();
}

#[test]
fn structure_rules_name_the_stage_and_the_fix() {
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "the stage world must be queue",
            Box::new(|value| value["stages"][1]["level"]["world"] = json!("scale")),
        ),
        (
            "challenge stages are Build tasks",
            Box::new(|value| value["stages"][2]["level"]["type"] = json!("tune")),
        ),
        (
            "stage concepts must be IDs",
            Box::new(|value| value["stages"][0]["level"]["concepts"] = json!(["load balancing"])),
        ),
        (
            "must keep every given item",
            Box::new(|value| {
                value["stages"][1]["level"]["given"]["parts"][1]["props"]["vcpu"] = json!(3)
            }),
        ),
        (
            "must be locked",
            Box::new(|value| {
                let parts = value["stages"][3]["level"]["given"]["parts"]
                    .as_array_mut()
                    .unwrap();
                for part in parts.iter_mut().filter(|part| part["id"] == "stats") {
                    part["locked"] = json!(false);
                }
            }),
        ),
        (
            "the carried board must stay legal",
            Box::new(|value| {
                value["stages"][3]["level"]["limits"]["allowedParts"] = json!(["log.kafka"])
            }),
        ),
        (
            "its own seed",
            Box::new(|value| value["burnIn"]["seed"] = value["stages"][3]["level"]["seed"].clone()),
        ),
        (
            "must be in packages/content/challenges and start with ./url-shortener.",
            Box::new(|value| {
                value["stages"][0]["level"]["alternatives"][0]["board"] =
                    json!("./other.s1.alt.json")
            }),
        ),
        (
            "prerequisite level does not exist",
            Box::new(|value| value["prerequisites"] = json!(["queue-01", "boss-shortener"])),
        ),
        (
            "must have ID s2",
            Box::new(|value| value["stages"][1]["id"] = json!("two")),
        ),
    ];
    for (expected, mutate) in cases {
        let (_scratch, source) = isolated();
        change(&source, &spec_file(), |value| mutate(value));
        let error = lint_error(&source);
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn a_missing_prerequisite_file_and_text_rules_fail_before_any_run() {
    let (_scratch, source) = isolated();
    fs::remove_file(source.content.join("levels/cache/cache-02.json")).unwrap();
    assert!(lint_error(&source).contains("prerequisite cache-02 has no level file yet"));

    let text = format!("text/en/challenges/{ID}.json");
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "attribution must be",
            Box::new(|value| value["attribution"] = json!("Names belong to owners.")),
        ),
        (
            "en title is empty or longer than 40",
            Box::new(|value| {
                value["title"] = json!("A very long challenge title that is over forty")
            }),
        ),
        (
            "title, brief, focus, burnIn and attribution are required",
            Box::new(|value| value["focus"] = json!(" ")),
        ),
        (
            "stage text IDs must match",
            Box::new(|value| {
                value["stages"].as_object_mut().unwrap().remove("s3");
            }),
        ),
        (
            "the concept card needs one number",
            Box::new(|value| {
                value["stages"]["s2"]["concept_card"] = json!("A hot row is a hard limit.")
            }),
        ),
        (
            "em dash",
            Box::new(|value| {
                value["stages"]["s1"]["hints"][0] = json!("Watch the API \u{2014} it is slow.")
            }),
        ),
    ];
    for (expected, mutate) in cases {
        let (_scratch, source) = isolated();
        change(&source, &text, |value| mutate(value));
        let error = lint_error(&source);
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn other_locales_are_checked_when_present_and_listed_when_missing() {
    let (_scratch, source) = isolated();
    let english: Value =
        read_json(&source.content.join(format!("text/en/challenges/{ID}.json"))).unwrap();
    let fr = source.content.join(format!("text/fr/challenges/{ID}.json"));
    fs::create_dir_all(fr.parent().unwrap()).unwrap();
    // A translation keeps the structure; English words are enough for this check.
    fs::write(&fr, serde_json::to_vec_pretty(&english).unwrap()).unwrap();
    let (_, text) = generic::lint(&source, ID, &LOCALES).unwrap();
    assert!(text.texts.contains_key(&Locale::Fr));
    assert_eq!(text.missing.len(), 9);
    assert!(!text.missing.contains(&"fr".to_owned()));

    let mut broken = english.clone();
    broken["stages"]["s1"]["hints"] = json!(["One.", "Two."]);
    fs::write(&fr, serde_json::to_vec_pretty(&broken).unwrap()).unwrap();
    assert!(generic::lint(&source, ID, &LOCALES).is_err());
    assert!(generic::lint(&source, ID, &["en", "en"]).is_err());
    assert!(generic::lint(&source, ID, &["xx"]).is_err());
}

#[test]
fn a_stage_without_new_work_and_a_failing_burn_in_cannot_build() {
    // Stage 2 becomes a copy of stage 1, so the carried s1 reference passes it.
    let (_scratch, source) = isolated();
    change(&source, &spec_file(), |value| {
        let first = value["stages"][0]["level"].clone();
        let second = &mut value["stages"][1]["level"];
        for key in ["traffic", "targets", "events", "limits", "stars"] {
            second[key] = first[key].clone();
        }
    });
    let error = challenge::build_development(&source, ID, &["en"])
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("s2: the carried s1 reference already passes"),
        "{error}"
    );

    // The links database never comes back during the burn-in.
    let (_scratch, source) = isolated();
    change(&source, &spec_file(), |value| {
        value["burnIn"]["events"] = json!([{"kind": "fail", "at": 5, "part": "links"}]);
    });
    let error = challenge::build_development(&source, ID, &["en"])
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("fails the burn-in"), "{error}");
}

#[test]
fn the_command_line_validates_lints_and_rejects_unknown_challenges() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_cogore"))
            .args(args)
            .arg("--root")
            .arg(root())
            .output()
            .unwrap()
    };
    let lint = run(&["content", "lint", "--challenge", ID]);
    assert!(
        lint.status.success(),
        "{}",
        String::from_utf8_lossy(&lint.stderr)
    );
    assert!(String::from_utf8_lossy(&lint.stdout).contains("1 challenges"));
    let unknown = run(&["content", "validate", "--challenge", "nope"]);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("Unknown challenge nope"));
    let stage = run(&["board", "new", "--level", "url-shortener-s1"]);
    assert!(stage.status.success());
    let board: Value = serde_json::from_slice(&stage.stdout).unwrap();
    assert!(
        board["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|part| part["id"] == "users")
    );
}

#[test]
fn the_second_pilot_has_two_stage_segments() {
    let built = challenge::build_development(&source(), "rate-limiter", &["en"]).unwrap();
    let evidence = built.evidence();
    assert_eq!(evidence.stages.len(), 4);
    // Stage 3 adds the US API and box, so s1 and s2 form the first segment.
    assert_eq!(evidence.regressions.len(), 4);
    assert!(
        evidence
            .regressions
            .iter()
            .all(|row| row.design.starts_with("s2 "))
    );
    assert_eq!(evidence.carried.len(), 2);
    assert!(
        evidence
            .carried
            .iter()
            .all(|design| design.stages.len() == 2
                && design.stages.values().all(|run| run.report.pass)
                && design.burn_in.report.pass)
    );
    assert_eq!(built.texts().len(), 1);
}
