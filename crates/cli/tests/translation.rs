use cogore_cli::{
    Result, build,
    source::{Source, write_json},
    translate,
};
use cogore_content::{LevelText, Locale};
use cogore_llm::{
    Decisions,
    content_translation::{
        self, TranslationBatch, TranslationProof, TranslationReview, VerifiedTranslation,
    },
    jev,
};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::PathBuf};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn context() -> (Scratch, Source, cogore_cli::source::LoadedLevel, LevelText) {
    let original = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = original.load_level("signal-01").unwrap();
    let english = original.text(&level, "en").unwrap();
    // Tests run in parallel and the clock can repeat, so a counter keeps the folders apart.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let scratch = Scratch(std::env::temp_dir().join(format!(
            "cogore-translation-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
    let mut source = original.clone();
    source.root = scratch.0.clone();
    source.content = source.root.join("packages/content");
    write_json(
        &source.root.join("packages/i18n/glossary.json"),
        &json!({"fr":{"cache":"cache"}}),
    )
    .unwrap();
    write_json(&source.text_path(&level, "en").unwrap(), &english).unwrap();
    write_json(&source.text_path(&level, "fr").unwrap(), &english).unwrap();
    (scratch, source, level, english)
}
fn hash(value: &impl serde::Serialize) -> String {
    cogore_content::sha256(&serde_json::to_vec(value).unwrap())
}
fn passing() -> Decisions {
    let mut answers = serde_json::Map::new();
    for (key, question) in jev::task(content_translation::QA_TASK).unwrap().questions {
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
    serde_json::from_value(json!({"answers":answers})).unwrap()
}
#[test]
fn accepted_text_and_current_qa_are_required_before_locale_output() -> Result<()> {
    let (_scratch, source, level, english) = context();
    let levels = vec![level];
    let level = &levels[0];
    let output = source.root.join("output");
    let error = build::build(&source, &levels, &["fr"], &output, false)
        .unwrap_err()
        .to_string();
    assert!(error.contains("translation_qa"));
    assert!(!output.exists());
    let mut translated = english.clone();
    translated.title = "Ce serveur chauffe".into();
    let proof = TranslationProof {
        level_id: level.spec.id.clone(),
        locale: Locale::Fr,
        source_hash: hash(&english),
        text_hash: hash(&translated),
        task_hash: content_translation::task_hash()?,
        glossary_hash: hash(&translate::glossary(&source, "fr")?),
        decisions: passing(),
    };
    translate::store_batch(
        &source,
        &levels,
        "fr",
        TranslationBatch {
            accepted: BTreeMap::from([(
                level.spec.id.clone(),
                VerifiedTranslation {
                    text: translated.clone(),
                    proof: proof.clone(),
                },
            )]),
            review: BTreeMap::new(),
        },
    )?;
    translate::require_publication_proof(&source, &levels, "fr")?;
    assert_eq!(source.text(level, "fr")?.title, translated.title);
    let mut old_task = jev::task(content_translation::QA_TASK)?;
    let jev::Question::Noul { instructions, .. } =
        old_task.questions.get_mut("placeholders").unwrap()
    else {
        panic!("placeholder question must stay noul")
    };
    *instructions = "Are all placeholders in braces kept exactly as in the source?".into();
    let mut old_proof = proof.clone();
    old_proof.task_hash = hash(&json!({"questions":old_task.questions,"policy":old_task.policy}));
    assert_ne!(old_proof.task_hash, proof.task_hash);
    let proof_path = source.content.join("text/fr/_qa.json");
    write_json(
        &proof_path,
        &BTreeMap::from([(level.spec.id.clone(), old_proof)]),
    )?;
    assert!(translate::require_publication_proof(&source, &levels, "fr").is_err());
    assert!(build::build(&source, &levels, &["fr"], &output, false).is_err());
    assert!(!output.exists());
    write_json(
        &proof_path,
        &BTreeMap::from([(level.spec.id.clone(), proof)]),
    )?;
    translate::require_publication_proof(&source, &levels, "fr")?;
    // Current text bytes, source bytes, glossary, and task decisions all form the proof.
    let mut changed = translated.clone();
    changed.title = "Un autre titre".into();
    write_json(&source.text_path(level, "fr")?, &changed)?;
    assert!(translate::require_publication_proof(&source, &levels, "fr").is_err());
    write_json(&source.text_path(level, "fr")?, &translated)?;
    let mut changed = english.clone();
    changed.title = "A changed source".into();
    write_json(&source.text_path(level, "en")?, &changed)?;
    assert!(translate::require_publication_proof(&source, &levels, "fr").is_err());
    write_json(&source.text_path(level, "en")?, &english)?;
    write_json(
        &source.root.join("packages/i18n/glossary.json"),
        &json!({"fr":{"cache":"mémoire cache"}}),
    )?;
    assert!(translate::require_publication_proof(&source, &levels, "fr").is_err());
    translate::require_publication_proof(&source, &levels, "en")?;
    Ok(())
}
#[test]
fn failed_translation_keeps_previous_bytes_and_has_a_review_record() -> Result<()> {
    let (_scratch, source, level, english) = context();
    let path = source.text_path(&level, "fr")?;
    let before = fs::read(&path)?;
    let id = level.spec.id.clone();
    translate::store_batch(
        &source,
        &[level],
        "fr",
        TranslationBatch {
            accepted: BTreeMap::new(),
            review: BTreeMap::from([(
                id.clone(),
                TranslationReview {
                    source_hash: hash(&english),
                    attempts: 2,
                    reason: "The quality gate did not pass".into(),
                },
            )]),
        },
    )?;
    assert_eq!(fs::read(path)?, before);
    let review: serde_json::Value =
        serde_json::from_slice(&fs::read(source.content.join("text/fr/_review.json"))?)?;
    assert_eq!(review[&id]["attempts"], 2);
    assert_eq!(review[&id]["sourceHash"], hash(&english));
    Ok(())
}
#[test]
fn translation_scope_uses_existing_sources_without_weakening_explicit_all() {
    let source = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let levels = translate::selected(&source, None).unwrap();
    assert!(levels.iter().any(|v| v.spec.id == "signal-01"));
    for id in ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] {
        assert!(levels.iter().any(|v| v.spec.id == id), "{id}");
        let explicit = translate::selected(&source, Some(id)).unwrap();
        assert_eq!(explicit.len(), 1);
        assert_eq!(explicit[0].spec.id, id);
    }
    // Translation must not add Path parts to the ordinary source catalog.
    assert!(source.load_level("metal-01").is_err());
    assert!(!source.catalog.parts.contains_key("hw.nvme"));
    let mixed = translate::selected(&source, Some("light-07,signal-01,light-07")).unwrap();
    assert_eq!(
        mixed.iter().map(|v| v.spec.id.as_str()).collect::<Vec<_>>(),
        vec!["signal-01", "light-07"]
    );
    assert_eq!(levels.iter().filter(|v| source.is_reserve(v)).count(), 30);
    // An explicit "all" loads every catalog level. It fails while one is missing, so it
    // never shrinks to the authored subset.
    let all = translate::selected(&source, Some("all")).unwrap();
    assert_eq!(all.len(), cogore_cli::expected::LEVELS.len());
    assert!(all.iter().any(|v| v.spec.id == "fabric-03"));
    assert_eq!(
        translate::selected(&source, Some("signal-01,reserve-01"))
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn path_translation_uses_only_its_local_extension_and_keeps_normal_catalog() -> Result<()> {
    let original = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let (scratch, mut source, _, _) = context();
    source.catalog = original.catalog.clone();
    source.prices = original.prices.clone();
    let before = serde_json::to_vec(&source.catalog)?;
    let levels = source.content.join("levels/metal");
    fs::create_dir_all(&levels)?;
    for entry in fs::read_dir(original.content.join("levels/metal"))? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && entry.file_name().to_string_lossy().starts_with("metal-01.")
        {
            fs::copy(entry.path(), levels.join(entry.file_name()))?;
        }
    }
    let prices = source.content.join("catalog/path/prices");
    fs::create_dir_all(&prices)?;
    for entry in fs::read_dir(original.content.join("catalog/path/prices"))? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            fs::copy(entry.path(), prices.join(entry.file_name()))?;
        }
    }
    let local = source.content.join("path/metal-01/extension.json");
    let extension: serde_json::Value = serde_json::from_slice(&fs::read(
        original.content.join("catalog/path/extension.json"),
    )?)?;
    write_json(&local, &extension)?;
    // A per-level extension must be selected before the global fallback.
    write_json(
        &source.content.join("catalog/path/extension.json"),
        &json!({}),
    )?;
    assert_eq!(
        translate::selected(&source, Some("metal-01"))?[0].spec.id,
        "metal-01"
    );
    assert_eq!(serde_json::to_vec(&source.catalog)?, before);
    assert!(source.load_level("metal-01").is_err());

    let mut invalid = extension.clone();
    invalid["parts"]["hw.nvme"]["id"] = json!("another.id");
    write_json(&local, &invalid)?;
    assert!(translate::selected(&source, Some("metal-01")).is_err());

    let mut invalid = extension.clone();
    invalid["parts"]["hw.nvme"]["behaviour"] = json!("service");
    write_json(&local, &invalid)?;
    assert!(translate::selected(&source, Some("metal-01")).is_err());

    let (base_id, base_part) = original.catalog.parts.first_key_value().unwrap();
    let mut base_part = serde_json::to_value(base_part)?;
    base_part["behaviour"] = json!("path");
    let mut invalid = extension;
    invalid["parts"][base_id] = base_part;
    write_json(&local, &invalid)?;
    assert!(translate::selected(&source, Some("metal-01")).is_err());
    fs::write(&local, vec![b' '; 2 * 1024 * 1024 + 1])?;
    assert!(
        translate::selected(&source, Some("metal-01"))
            .err()
            .unwrap()
            .to_string()
            .contains("byte limit")
    );
    fs::remove_file(local)?;
    assert!(translate::selected(&source, Some("metal-01")).is_err());
    assert_eq!(serde_json::to_vec(&source.catalog)?, before);
    drop(scratch);
    Ok(())
}
