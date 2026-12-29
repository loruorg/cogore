use super::*;
use cogore_llm::{
    content_translation::{TranslationProof, TranslationReview, VerifiedTranslation},
    jev,
};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::PathBuf};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "cogore-attempt-{}-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        Self(root.canonicalize().unwrap())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn binding(id: &str) -> Binding {
    Binding {
        text_id: id.into(),
        page_challenges: None,
        locale: "fr".into(),
        source_hash: "a".repeat(64),
        level_hash: "b".repeat(64),
        task_hash: cogore_llm::content_translation::task_hash().unwrap(),
        glossary_hash: "d".repeat(64),
    }
}
fn text() -> cogore_content::LevelText {
    serde_json::from_str(include_str!(
        "../../../../packages/content/text/en/levels/signal/signal-01.json"
    ))
    .unwrap()
}
fn accepted(b: &Binding) -> VerifiedTranslation {
    let mut answers = serde_json::Map::new();
    for (key, question) in jev::task("translation_qa").unwrap().questions {
        let value = match question {
            jev::Question::Noul { .. } => json!({"type":"noul","noul":0.99}),
            jev::Question::Score { criteria, .. } => {
                let legend: BTreeMap<_, _> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i.to_string(), s))
                    .collect();
                let probabilities: BTreeMap<_, _> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, _)| (i.to_string(), if i + 1 == criteria.len() { 1. } else { 0. }))
                    .collect();
                json!({"type":"score","score":criteria.len()-1,"confidence":0.99,"legend":legend,"probabilities":probabilities})
            }
            _ => panic!("unexpected question"),
        };
        answers.insert(key, value);
    }
    let text = text();
    VerifiedTranslation {
        proof: TranslationProof {
            level_id: b.text_id.clone(),
            locale: cogore_content::Locale::Fr,
            source_hash: b.source_hash.clone(),
            text_hash: hash(&text).unwrap(),
            task_hash: b.task_hash.clone(),
            glossary_hash: b.glossary_hash.clone(),
            decisions: serde_json::from_value(json!({"answers":answers})).unwrap(),
        },
        text,
    }
}
fn candidate(store: &mut Store, b: &Binding) {
    store.consume(std::slice::from_ref(b)).unwrap();
    store
        .generated(
            &BTreeMap::from([(b.text_id.clone(), text())]),
            &BTreeMap::new(),
            std::slice::from_ref(b),
        )
        .unwrap();
}

#[test]
fn unknown_requests_use_attempts_but_saved_candidate_resumes_only_qa() {
    for qa in [false, true] {
        let root = Scratch::new();
        let b = binding("signal-01");
        let mut store = Store::open(&root.0).unwrap();
        store.ensure(b.clone(), None).unwrap();
        if qa {
            candidate(&mut store, &b);
            store.judging(&b).unwrap();
        } else {
            store.consume(std::slice::from_ref(&b)).unwrap();
        }
        drop(store);
        let mut store = Store::open(&root.0).unwrap();
        store.recover(&b).unwrap();
        assert_eq!(store.record(&b).unwrap().consumed, 1);
        assert!(matches!(
            store.record(&b).unwrap().phase,
            Phase::Review { .. }
        ));
        store.consume(std::slice::from_ref(&b)).unwrap();
        drop(store);
        let mut store = Store::open(&root.0).unwrap();
        store.recover(&b).unwrap();
        assert_eq!(store.record(&b).unwrap().consumed, 2);
        assert!(store.consume(std::slice::from_ref(&b)).is_err());
    }
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b.clone(), None).unwrap();
    candidate(&mut store, &b);
    drop(store);
    let mut store = Store::open(&root.0).unwrap();
    store.recover(&b).unwrap();
    assert!(matches!(
        store.record(&b).unwrap().phase,
        Phase::Candidate { .. }
    ));
    assert!(store.consume(std::slice::from_ref(&b)).is_err());
    store.judging(&b).unwrap();
    assert_eq!(store.record(&b).unwrap().consumed, 1);
}

#[test]
fn legacy_one_can_pass_and_legacy_two_is_preserved() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    let review = TranslationReview {
        source_hash: b.source_hash.clone(),
        attempts: 1,
        reason: "Old QA failure".into(),
    };
    let path = root.0.join("packages/content/text/fr/_review.json");
    crate::source::write_json(
        &path,
        &BTreeMap::from([(b.text_id.clone(), review.clone())]),
    )
    .unwrap();
    store.ensure(b.clone(), Some(&review)).unwrap();
    candidate(&mut store, &b);
    store.judging(&b).unwrap();
    store.accepted(&b, accepted(&b)).unwrap();
    assert_eq!(store.record(&b).unwrap().consumed, 2);
    assert!(matches!(
        store.record(&b).unwrap().phase,
        Phase::Accepted { .. }
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    let b = binding("signal-02");
    let mut review = review;
    review.attempts = 2;
    crate::source::write_json(
        &path,
        &BTreeMap::from([(b.text_id.clone(), review.clone())]),
    )
    .unwrap();
    let before = fs::read(&path).unwrap();
    store.ensure(b.clone(), Some(&review)).unwrap();
    store.recover(&b).unwrap();
    assert!(store.consume(std::slice::from_ref(&b)).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn first_review_becomes_the_second_result_publication_base() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b.clone(), None).unwrap();
    store.consume(std::slice::from_ref(&b)).unwrap();
    store
        .generated(
            &BTreeMap::new(),
            &BTreeMap::from([(b.text_id.clone(), "First invalid reply".into())]),
            std::slice::from_ref(&b),
        )
        .unwrap();
    let review: serde_json::Value = serde_json::from_slice(
        &fs::read(root.0.join("packages/content/text/fr/_review.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(review[&b.text_id]["attempts"], 1);
    candidate(&mut store, &b);
    store.judging(&b).unwrap();
    store.accepted(&b, accepted(&b)).unwrap();
    assert_eq!(
        fs::read_to_string(root.0.join("packages/content/text/fr/_review.json")).unwrap(),
        "{}"
    );
    drop(store);
    let mut store = Store::open(&root.0).unwrap();
    store.recover(&b).unwrap();
    assert!(store.consume(std::slice::from_ref(&b)).is_err());
}

#[test]
fn source_and_binding_changes_do_not_reset_records() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b.clone(), None).unwrap();
    store.consume(std::slice::from_ref(&b)).unwrap();
    let path = root
        .0
        .join(".local/content-translation-attempts/v1/state.json");
    let before = fs::read(&path).unwrap();
    for field in ["source", "level", "task", "glossary"] {
        let mut bad = b.clone();
        match field {
            "source" => bad.source_hash = "e".repeat(64),
            "level" => bad.level_hash = "e".repeat(64),
            "task" => bad.task_hash = "e".repeat(64),
            _ => bad.glossary_hash = "e".repeat(64),
        };
        assert!(store.ensure(bad, None).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn imported_first_review_cannot_claim_a_saved_first_candidate_or_request() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store
        .ensure(
            b.clone(),
            Some(&TranslationReview {
                source_hash: b.source_hash.clone(),
                attempts: 1,
                reason: "Imported review".into(),
            }),
        )
        .unwrap();
    drop(store);
    let path = root
        .0
        .join(".local/content-translation-attempts/v1/state.json");
    let original: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for phase in [
        Phase::GenerationUnknown,
        Phase::Candidate { text: text() },
        Phase::QaUnknown { text: text() },
        Phase::Accepted {
            result: accepted(&b),
        },
    ] {
        let mut invalid = original.clone();
        invalid["records"][0]["phase"] = serde_json::to_value(phase).unwrap();
        fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(Store::open(&root.0).is_err());
    }
    fs::write(&path, serde_json::to_vec(&original).unwrap()).unwrap();
    assert!(Store::open(&root.0).is_ok());
}

#[test]
fn unrelated_edits_do_not_get_overwritten() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b.clone(), None).unwrap();
    candidate(&mut store, &b);
    store.judging(&b).unwrap();
    let path = root
        .0
        .join("packages/content/text/fr/levels/signal/signal-01.json");
    crate::source::write_json(&path, &json!({"unrelated":"edit"})).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(store.accepted(&b, accepted(&b)).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    drop(store);
    let mut store = Store::open(&root.0).unwrap();
    assert!(store.recover(&b).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn corrupt_and_duplicate_state_never_uses_a_temporary_fallback() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b, None).unwrap();
    drop(store);
    let path = root
        .0
        .join(".local/content-translation-attempts/v1/state.json");
    let bytes = fs::read(&path).unwrap();
    let original: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let mut bad = Vec::new();
    let mut v = original.clone();
    v["version"] = json!(2);
    bad.push(v);
    let mut v = original.clone();
    v["extra"] = json!(true);
    bad.push(v);
    let mut v = original.clone();
    v["records"][0]["consumed"] = json!(3);
    bad.push(v);
    let mut v = original.clone();
    v["records"][0]["consumed"] = json!(1);
    bad.push(v);
    let mut v = original.clone();
    v["records"][0]["binding"]["locale"] = json!("../en");
    bad.push(v);
    let mut v = original.clone();
    v["records"][0]["binding"]["sourceHash"] = json!("bad");
    bad.push(v);
    let mut v = original.clone();
    v["records"]
        .as_array_mut()
        .unwrap()
        .push(original["records"][0].clone());
    bad.push(v);
    fs::write(path.with_file_name(".translation-valid.tmp"), &bytes).unwrap();
    for value in bad {
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(Store::open(&root.0).is_err());
    }
    fs::write(&path, b"{").unwrap();
    assert!(Store::open(&root.0).is_err());
}

#[cfg(unix)]
#[test]
fn private_files_and_symlinks_have_explicit_rules() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b, None).unwrap();
    drop(store);
    let folder = root.0.join(".local/content-translation-attempts/v1");
    for name in ["lock", "state.json"] {
        assert_eq!(
            fs::metadata(folder.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    let state = folder.join("state.json");
    fs::rename(&state, folder.join("saved.json")).unwrap();
    symlink(folder.join("saved.json"), &state).unwrap();
    assert!(Store::open(&root.0).is_err());
}

#[test]
fn oversized_state_and_sequence_overflow_stop_before_dispatch() {
    let root = Scratch::new();
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.ensure(b.clone(), None).unwrap();
    drop(store);
    let path = root
        .0
        .join(".local/content-translation-attempts/v1/state.json");
    let bytes = fs::read(&path).unwrap();
    let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(MAX_BYTES as u64 + 1).unwrap();
    drop(file);
    assert!(Store::open(&root.0).is_err());
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["sequence"] = json!(u64::MAX);
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut store = Store::open(&root.0).unwrap();
    assert!(store.consume(std::slice::from_ref(&b)).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn failed_atomic_consumption_never_dispatches_a_partial_batch() {
    for fault in ["before-file-sync", "before-rename", "after-rename"] {
        let root = Scratch::new();
        let bindings = [binding("signal-01"), binding("signal-02")];
        let mut store = Store::open(&root.0).unwrap();
        for b in &bindings {
            store.ensure(b.clone(), None).unwrap();
        }
        store.fault = Some(fault);
        let mut dispatches = 0;
        if store.consume(&bindings).is_ok() {
            dispatches += 1;
        }
        assert_eq!(dispatches, 0);
        assert!(store.consume(&bindings).is_err());
        drop(store);
        let store = Store::open(&root.0).unwrap();
        let expected = u8::from(fault == "after-rename");
        for b in &bindings {
            assert_eq!(store.record(b).unwrap().consumed, expected);
        }
    }
}

#[test]
fn accepted_receipt_recovers_each_partial_publication_after_an_owned_review() {
    for fault in ["before-publication", "after-text", "after-proof"] {
        let root = Scratch::new();
        let b = binding("signal-01");
        let mut store = Store::open(&root.0).unwrap();
        store.ensure(b.clone(), None).unwrap();
        store.consume(std::slice::from_ref(&b)).unwrap();
        store
            .generated(
                &BTreeMap::new(),
                &BTreeMap::from([(b.text_id.clone(), "First failure".into())]),
                std::slice::from_ref(&b),
            )
            .unwrap();
        candidate(&mut store, &b);
        store.judging(&b).unwrap();
        store.fault = Some(fault);
        let result = accepted(&b);
        assert!(store.accepted(&b, result.clone()).is_err());
        drop(store);
        let mut store = Store::open(&root.0).unwrap();
        store.recover(&b).unwrap();
        assert!(matches!(
            store.record(&b).unwrap().phase,
            Phase::Accepted { .. }
        ));
        assert_eq!(store.record(&b).unwrap().consumed, 2);
        let base = root.0.join("packages/content/text/fr");
        assert_eq!(
            fs::read(base.join("levels/signal/signal-01.json")).unwrap(),
            serde_json::to_vec_pretty(&result.text).unwrap()
        );
        let proofs: serde_json::Value =
            serde_json::from_slice(&fs::read(base.join("_qa.json")).unwrap()).unwrap();
        assert_eq!(
            proofs[&b.text_id],
            serde_json::to_value(&result.proof).unwrap()
        );
        assert_eq!(fs::read_to_string(base.join("_review.json")).unwrap(), "{}");
        assert!(store.consume(std::slice::from_ref(&b)).is_err());
    }
}

#[test]
fn lock_child() {
    let Some(root) = std::env::var_os("COGORE_ATTEMPT_LOCK_CHILD") else {
        return;
    };
    let root = PathBuf::from(root);
    let b = binding("signal-01");
    let mut store = Store::open(&root).unwrap();
    store.ensure(b.clone(), None).unwrap();
    store.consume(std::slice::from_ref(&b)).unwrap();
    fs::write(root.join("child-ready"), b"ready").unwrap();
    loop {
        std::thread::park_timeout(std::time::Duration::from_millis(100));
    }
}

#[test]
fn os_lock_excludes_another_process_and_killed_owner_keeps_consumption() {
    let root = Scratch::new();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "translate::attempts::tests::lock_child",
            "--nocapture",
        ])
        .env("COGORE_ATTEMPT_LOCK_CHILD", &root.0)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while !root.0.join("child-ready").exists()
        && started.elapsed() < std::time::Duration::from_secs(5)
    {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let ready = root.0.join("child-ready").exists();
    let excluded = if ready {
        Store::open(&root.0).is_err()
    } else {
        false
    };
    let _ = child.kill();
    child.wait().unwrap();
    assert!(ready);
    assert!(excluded);
    let b = binding("signal-01");
    let mut store = Store::open(&root.0).unwrap();
    store.recover(&b).unwrap();
    assert_eq!(store.record(&b).unwrap().consumed, 1);
}

#[test]
fn page_attempts_reuse_the_lock_and_recover_without_changing_level_bytes() {
    use cogore_llm::content_translation::authored_page::{AuthoredPage, SeoText};
    let root = Scratch::new();
    let old = binding("signal-01");
    assert!(
        serde_json::to_value(&old)
            .unwrap()
            .get("pageChallenges")
            .is_none()
    );
    let mut level = Store::open(&root.0).unwrap();
    level.ensure(old.clone(), None).unwrap();
    let level_state = fs::read(
        root.0
            .join(".local/content-translation-attempts/v1/state.json"),
    )
    .unwrap();
    assert!(PageStore::open(&root.0).is_err());
    drop(level);
    let mut b = binding("challenge:work-queue");
    b.page_challenges = Some(vec!["work-queue".into()]);
    let page = AuthoredPage {
        page_id: b.text_id.clone(),
        challenges: BTreeMap::new(),
        ui: [("start".into(), "Start".into())].into(),
        prerequisites: BTreeMap::new(),
        seo: SeoText {
            title: "Local test".into(),
            description: "Local test".into(),
        },
    };
    let mut pages = PageStore::open(&root.0).unwrap();
    pages.ensure(b.clone(), None).unwrap();
    pages.consume(std::slice::from_ref(&b)).unwrap();
    pages
        .generated(
            &[(b.text_id.clone(), page.clone())].into(),
            &BTreeMap::new(),
            std::slice::from_ref(&b),
        )
        .unwrap();
    pages.judging(&b).unwrap();
    drop(pages);
    let mut pages = PageStore::open(&root.0).unwrap();
    pages.recover(&b).unwrap();
    assert_eq!(pages.record(&b).unwrap().consumed, 1);
    assert!(matches!(
        pages.record(&b).unwrap().phase,
        Phase::Review { .. }
    ));
    pages.consume(std::slice::from_ref(&b)).unwrap();
    pages
        .generated(
            &[(b.text_id.clone(), page)].into(),
            &BTreeMap::new(),
            std::slice::from_ref(&b),
        )
        .unwrap();
    let candidate = pages.judging(&b).unwrap();
    let mut p = accepted(&b).proof;
    p.text_hash = hash(&candidate).unwrap();
    pages
        .accepted(
            &b,
            VerifiedTranslation {
                text: candidate,
                proof: p,
            },
        )
        .unwrap();
    drop(pages);
    assert!(
        root.0
            .join("packages/content/text/fr/pages/challenge-work-queue.json")
            .is_file()
    );
    assert_eq!(
        fs::read(
            root.0
                .join(".local/content-translation-attempts/v1/state.json")
        )
        .unwrap(),
        level_state
    );
    let level = Store::open(&root.0).unwrap();
    assert!(matches!(level.record(&old).unwrap().phase, Phase::Ready));
}

#[test]
fn page_attempt_scope_rejects_duplicate_or_absent_challenge_identity() {
    let root = Scratch::new();
    for ids in [
        None,
        Some(vec![]),
        Some(vec!["work-queue".into(), "work-queue".into()]),
        Some(vec!["other".into()]),
    ] {
        let mut store = PageStore::open(&root.0).unwrap();
        let mut b = binding("challenge:work-queue");
        b.page_challenges = ids;
        assert!(store.ensure(b, None).is_err());
    }
}
