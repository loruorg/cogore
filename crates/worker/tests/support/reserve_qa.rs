//! These QA answers are local test fixtures, not external language approval.
use super::*;
use cogore_llm::{
    content_translation::{self, TranslationProof},
    jev,
};
use std::collections::BTreeMap;

#[tokio::test]
async fn manual_translation_without_qa_stays_private() {
    let source = source();
    let built = &source.core.levels["signal-01"];
    let english = &source.english.levels["signal-01"];
    let result = daily::translate(
        None,
        None,
        &built.spec,
        english,
        &BTreeMap::new(),
        &BTreeMap::from([(Locale::Fr, english.clone())]),
    )
    .await
    .unwrap();
    assert!(result.review.contains(&Locale::Fr));
    assert!(!result.texts.contains_key(&Locale::Fr));
    assert!(result.proofs.is_empty());
}

fn proof(
    id: &str,
    locale: Locale,
    english: &LevelText,
    text: &LevelText,
    terms: &BTreeMap<String, String>,
) -> TranslationProof {
    let task = jev::task(content_translation::QA_TASK).unwrap();
    let answers = task
        .questions
        .into_iter()
        .map(|(key, question)| {
            let answer = match question {
                jev::Question::Noul { .. } => jev::Answer::Noul { noul: 0.99 },
                jev::Question::Score { criteria, .. } => jev::Answer::Score {
                    score: (criteria.len() - 1) as f64,
                    confidence: Some(0.99),
                    legend: criteria
                        .iter()
                        .enumerate()
                        .map(|(i, name)| (i.to_string(), name.clone()))
                        .collect(),
                    probabilities: criteria
                        .iter()
                        .enumerate()
                        .map(|(i, _)| {
                            (
                                i.to_string(),
                                if i + 1 == criteria.len() { 1.0 } else { 0.0 },
                            )
                        })
                        .collect(),
                },
                _ => panic!("Unexpected translation QA question"),
            };
            (key, answer)
        })
        .collect();
    TranslationProof {
        level_id: id.into(),
        locale,
        source_hash: sha256(&serde_json::to_vec(english).unwrap()),
        text_hash: sha256(&serde_json::to_vec(text).unwrap()),
        task_hash: content_translation::task_hash().unwrap(),
        glossary_hash: sha256(&serde_json::to_vec(terms).unwrap()),
        decisions: jev::Decisions { answers },
    }
}

struct PrivateFixture(PathBuf);
impl PrivateFixture {
    fn new() -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let copy =
            std::env::temp_dir().join(format!("cogore_reserve_qa_{}", Uuid::now_v7().simple()));
        std::fs::create_dir_all(copy.join("packages/content/text")).unwrap();
        for entry in std::fs::read_dir(root.join("packages/content")).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() != "text" {
                std::os::unix::fs::symlink(
                    entry.path(),
                    copy.join("packages/content").join(entry.file_name()),
                )
                .unwrap();
            }
        }
        std::os::unix::fs::symlink(root.join("packages/i18n"), copy.join("packages/i18n")).unwrap();
        let all: BTreeMap<Locale, BTreeMap<String, String>> = serde_json::from_slice(
            &std::fs::read(root.join("packages/i18n/glossary.json")).unwrap(),
        )
        .unwrap();
        for locale in Locale::ALL {
            let name = serde_json::to_value(locale).unwrap();
            let name = name.as_str().unwrap();
            let from = root.join("packages/content/text").join(name);
            let to = copy.join("packages/content/text").join(name);
            std::fs::create_dir_all(&to).unwrap();
            for entry in std::fs::read_dir(&from).unwrap() {
                let entry = entry.unwrap();
                if entry.file_name() != "_qa.json" {
                    std::os::unix::fs::symlink(entry.path(), to.join(entry.file_name())).unwrap();
                }
            }
            if locale == Locale::En {
                continue;
            }
            let mut proofs = BTreeMap::new();
            for number in 1..=30 {
                let id = format!("reserve-{number:02}");
                let english = serde_json::from_slice(
                    &std::fs::read(
                        root.join(format!("packages/content/text/en/daily-reserve/{id}.json")),
                    )
                    .unwrap(),
                )
                .unwrap();
                let text = serde_json::from_slice(
                    &std::fs::read(from.join(format!("daily-reserve/{id}.json"))).unwrap(),
                )
                .unwrap();
                proofs.insert(
                    id.clone(),
                    proof(&id, locale, &english, &text, &all[&locale]),
                );
            }
            std::fs::write(to.join("_qa.json"), serde_json::to_vec(&proofs).unwrap()).unwrap();
        }
        Self(copy)
    }
}
impl Drop for PrivateFixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn reserve_publication_rechecks_all_proof_fields_without_a_provider() {
    let private = PrivateFixture::new();
    let mut source = source();
    source.load_private(&private.0).unwrap();
    let id = "reserve-01";
    let valid = daily::validate(&source, source.reserve_candidates[id].clone()).unwrap();
    let terms: BTreeMap<Locale, Value> = serde_json::from_slice(
        &std::fs::read(private.0.join("packages/i18n/glossary.json")).unwrap(),
    )
    .unwrap();
    let approved = source.reserve_publication(id, &valid, &terms).unwrap();
    assert_eq!(approved.texts.len(), 11);
    assert_eq!(approved.proofs.len(), 10);
    assert!(approved.review.is_empty());
    for change in 0..9 {
        let mut altered = source.clone();
        let mut valid = valid.clone();
        let mut terms = terms.clone();
        let proof = altered
            .reserve_translation_proofs
            .get_mut(id)
            .unwrap()
            .get_mut(&Locale::Fr)
            .unwrap();
        match change {
            0 => {
                altered
                    .reserve_translation_proofs
                    .get_mut(id)
                    .unwrap()
                    .remove(&Locale::Fr);
            }
            1 => valid.text.brief.push('!'),
            2 => altered
                .reserve_texts
                .get_mut(id)
                .unwrap()
                .get_mut(&Locale::Fr)
                .unwrap()
                .brief
                .push('!'),
            3 => proof.task_hash = "old".into(),
            4 => {
                terms.get_mut(&Locale::Fr).unwrap()["cache"] = json!("changed");
            }
            5 => proof.locale = Locale::De,
            6 => proof.level_id = "reserve-02".into(),
            7 => proof.decisions.answers.clear(),
            _ => proof.text_hash = "old".into(),
        }
        let published = altered.reserve_publication(id, &valid, &terms).unwrap();
        assert!(!published.texts.contains_key(&Locale::Fr), "case {change}");
        assert!(published.review.contains(&Locale::Fr), "case {change}");
        assert!(published.texts.contains_key(&Locale::En));
    }
}

#[tokio::test]
async fn midnight_reserve_publishes_all_eleven_currently_approved_locale_assets() {
    let private = PrivateFixture::new();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::env::var("CONTENT_PACK_PATH").unwrap_or_else(|_| {
        root.join("apps/web/public/packs/manifest.json")
            .to_string_lossy()
            .into()
    });
    let f = Fixture::with_config(vec![
        ("CONTENT_PACK_PATH".into(), manifest),
        (
            "DAILY_SOURCE_PATH".into(),
            private.0.to_string_lossy().into(),
        ),
        (
            "GLOSSARY_PATH".into(),
            private
                .0
                .join("packages/i18n/glossary.json")
                .to_string_lossy()
                .into(),
        ),
    ])
    .await;
    let date = f.clock.now().date() + time::Duration::days(1);
    let midnight = date.midnight().assume_utc() + time::Duration::seconds(1);
    f.clock
        .advance(midnight.unix_timestamp() - f.clock.unix_seconds());
    f.enqueue("daily.publish", date).await;
    assert!(f.worker.run_once().await.unwrap());
    let row = sqlx::query("SELECT status,texts,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "published");
    let texts: Value = row.get("texts");
    let meta: Value = row.get("gen_meta");
    assert_eq!(texts.as_object().unwrap().len(), 11);
    assert_eq!(meta["translationProofs"].as_object().unwrap().len(), 10);
    assert_eq!(meta["reviewLocales"], json!([]));
    assert_eq!(meta["translationQa"], "current_proofs");
    let id = meta["reserveId"].as_str().unwrap();
    for locale in Locale::ALL {
        let name = serde_json::to_value(locale).unwrap();
        let name = name.as_str().unwrap();
        let key = meta["packUrls"][name]
            .as_str()
            .unwrap()
            .strip_prefix("http://localhost:59000/cogore-public/")
            .unwrap();
        let bytes = f
            .store
            .get(&Path::from(key))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let pack: LocalePack = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(pack.locale, locale);
        assert_eq!(json!(pack.levels[id]), texts[name]);
        if locale != Locale::En {
            assert_ne!(texts[name]["title"], texts["en"]["title"]);
            let image = meta["packUrls"][format!("og-{name}")].as_str().unwrap();
            assert_ne!(Some(image), meta["packUrls"]["og"].as_str());
            let image_key = image
                .strip_prefix("http://localhost:59000/cogore-public/")
                .unwrap();
            let png = f
                .store
                .get(&Path::from(image_key))
                .await
                .unwrap()
                .bytes()
                .await
                .unwrap();
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            assert!(meta["packUrls"][format!("preview-{name}")].is_string());
        }
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM llm_calls")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    f.close().await;
}
