use cogore_cli::source;
use cogore_cli::{
    challenge,
    source::{LOCALES, Source, read_json},
};
use cogore_content::{BuiltChallenge, Locale};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[path = "support/work_queue_v1_source.rs"]
mod v1_fixture;

fn source() -> Source {
    v1_fixture::source()
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn isolated() -> (Scratch, Source) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut source = source();
    let path = std::env::temp_dir().join(format!(
        "cogore-challenge-pack-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let content = scratch.0.join("content");
    fs::create_dir_all(content.join("challenges")).unwrap();
    for item in fs::read_dir(source.content.join("challenges")).unwrap() {
        let item = item.unwrap();
        if item
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with("work-queue") && name.ends_with(".json"))
        {
            fs::copy(
                item.path(),
                content.join("challenges").join(item.file_name()),
            )
            .unwrap();
        }
    }
    for locale in LOCALES {
        let relative = Path::new("text")
            .join(locale)
            .join("challenges/work-queue.json");
        fs::create_dir_all(content.join(&relative).parent().unwrap()).unwrap();
        fs::copy(source.content.join(&relative), content.join(relative)).unwrap();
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

#[test]
fn development_bundle_contains_checked_stages_all_texts_and_real_native_evidence() {
    let built = challenge::build_development(&source(), "work-queue", &LOCALES).unwrap();
    assert_eq!(built.built().spec.id, "work-queue");
    assert_eq!(built.built().stages.len(), 6);
    assert_eq!(built.texts().len(), 11);
    assert!(built.texts().contains_key(&Locale::En));
    let evidence = built.evidence();
    assert_eq!(evidence.scope, "local development only");
    assert!(!evidence.translation_qa_approved);
    assert_eq!(evidence.checked_locales.len(), 11);
    assert_eq!(evidence.stages.len(), 6);
    assert_eq!(evidence.carried.len(), 2);
    assert_ne!(
        evidence.carried[0].board_hash,
        evidence.carried[1].board_hash
    );
    assert_eq!(evidence.rejected_boards.len(), 36);
    assert!(
        evidence
            .rejected_boards
            .iter()
            .all(|row| row.error.is_some()
                || row.report.as_ref().is_some_and(|out| !out.report.pass))
    );
    for stage in &built.built().spec.stages {
        let level = &built.built().stages[&stage.id];
        assert_eq!(level.spec.id, stage.level.id);
        assert_eq!(
            serde_json::to_value(&level.spec).unwrap(),
            serde_json::to_value(&stage.level).unwrap()
        );
        assert!(
            level.boards.is_empty(),
            "Solved designs must remain local author evidence"
        );
        assert_eq!(level.par.cost_usd_month, 20.0);
        assert_eq!(
            level.par.cost_usd_month,
            evidence.stages[&stage.id].par.cost_usd_month
        );
        let proof = &evidence.stages[&stage.id];
        assert!(proof.reference.report.pass);
        assert_eq!(proof.reference.report.stars, 3);
        assert!(proof.margins.iter().all(|margin| margin.pass));
        assert!(!proof.naive.report.pass && !proof.blank.report.pass);
        assert_eq!(proof.alternatives.len(), 1);
        assert!(proof.alternatives[0].report.pass);
    }
    for design in &evidence.carried {
        assert_eq!(design.stages.len(), 6);
        assert!(design.stages.values().all(|run| run.report.pass));
        assert!(design.burn_in.report.pass);
        assert_ne!(design.burn_in.hash, design.stages["s6"].hash);
    }
    let encoded = serde_json::to_vec(built.built()).unwrap();
    let decoded: BuiltChallenge = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(
        serde_json::to_value(&decoded).unwrap(),
        serde_json::to_value(built.built()).unwrap()
    );
    let (packed, texts, proof) = built.into_parts();
    assert_eq!(packed.spec.id, proof.id);
    assert_eq!(texts.len(), 11);
}

#[test]
fn missing_naive_witness_or_a_passing_unedited_stage_cannot_enter_a_pack() {
    let (_scratch, source) = isolated();
    change(
        &source,
        "challenges/work-queue.s1.naive.run.json",
        |value| value["expectedFailure"]["textKey"] = json!("lab.workQueue.notObserved"),
    );
    let error = challenge::build_development(&source, "work-queue", &["en"])
        .err()
        .unwrap();
    assert!(
        error
            .to_string()
            .contains("naive failure does not show the intended concept"),
        "{error}"
    );

    let (_scratch, source) = isolated();
    change(&source, "challenges/work-queue.json", |value| {
        let ops = value["stages"][4]["level"]["lab"]["source"]["operations"]
            .as_array_mut()
            .unwrap();
        for op in ops {
            if op["atMs"] == 110 {
                op["action"]["kind"] = json!("complete");
            }
            if op["atMs"] == 111 {
                op["action"]["kind"] = json!("fail");
            }
        }
    });
    let error = challenge::build_development(&source, "work-queue", &["en"])
        .err()
        .unwrap();
    assert!(
        error.to_string().contains("the unedited board passes"),
        "{error}"
    );
}

#[test]
fn an_observed_queue_failure_cannot_claim_an_unrelated_level_concept() {
    let (_scratch, source) = isolated();
    change(&source, "challenges/work-queue.json", |value| {
        value["stages"][0]["level"]["concepts"] = json!(["concurrency", "idempotency"]);
    });
    change(
        &source,
        "challenges/work-queue.s1.naive.run.json",
        |value| value["expectedFailure"]["concept"] = json!("idempotency"),
    );
    let error = challenge::build_development(&source, "work-queue", &["en"])
        .err()
        .unwrap();
    assert!(
        error
            .to_string()
            .contains("naive failure does not show the intended concept idempotency"),
        "{error}"
    );
}

#[test]
fn final_carried_design_and_official_fault_are_rechecked_before_assembly() {
    let (_scratch, source) = isolated();
    change(&source, "challenges/work-queue.json", |value| {
        value["burnIn"]["events"] = json!([])
    });
    let error = challenge::build_development(&source, "work-queue", &["en"])
        .err()
        .unwrap();
    assert!(
        error
            .to_string()
            .contains("different seed and a worker fault"),
        "{error}"
    );

    let (_scratch, source) = isolated();
    change(&source, "challenges/work-queue.json", |value| {
        value["burnIn"]["events"] =
            json!([{"kind":"fail","part":"wqWorker0002","at":0.301,"duration":0.2}]);
    });
    let error = challenge::build_development(&source, "work-queue", &["en"])
        .err()
        .unwrap();
    assert!(error.to_string().contains("fails final burn-in"), "{error}");
}

#[test]
fn partial_text_or_attribution_is_rejected_even_in_local_development() {
    let (_scratch, source) = isolated();
    change(&source, "text/fr/challenges/work-queue.json", |value| {
        value["stages"].as_object_mut().unwrap().remove("s4");
    });
    assert!(challenge::build_development(&source, "work-queue", &["en", "fr"]).is_err());

    let (_scratch, source) = isolated();
    change(&source, "text/ja/challenges/work-queue.json", |value| {
        value["attribution"] = json!(" ")
    });
    let error = challenge::build_development(&source, "work-queue", &["ja"])
        .err()
        .unwrap();
    assert!(
        error.to_string().contains("attribution are required"),
        "{error}"
    );
}

#[test]
fn unknown_duplicate_and_empty_scopes_do_not_produce_a_development_bundle() {
    let source = source();
    assert!(challenge::build_development(&source, "not-a-challenge", &["en"]).is_err());
    assert!(challenge::build_development(&source, "work-queue", &[]).is_err());
    assert!(challenge::build_development(&source, "work-queue", &["en", "en"]).is_err());
    assert!(challenge::build_development(&source, "work-queue", &["xx"]).is_err());
}

#[test]
fn source_paths_and_stage_identity_stay_inside_the_checked_challenge() {
    let (_scratch, source) = isolated();
    change(&source, "challenges/work-queue.json", |value| {
        value["stages"][0]["level"]["reference"]["board"] = json!("../outside.json")
    });
    assert!(challenge::build_development(&source, "work-queue", &["en"]).is_err());

    let (_scratch, source) = isolated();
    change(&source, "challenges/work-queue.json", |value| {
        value["stages"][1]["level"]["id"] = json!("work-queue-s1")
    });
    let error = challenge::build_development(&source, "work-queue", &["en"])
        .err()
        .unwrap();
    assert!(
        error.to_string().contains("identity or model is invalid"),
        "{error}"
    );
}
