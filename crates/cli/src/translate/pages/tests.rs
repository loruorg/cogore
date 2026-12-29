use super::*;
use cogore_content::{BuiltChallenge, ChallengeSpec, ChallengeText};
use cogore_llm::jev::{self, Answer, Decisions, Question};
use release::{DatedLocale, DatedSource};
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    root: PathBuf,
    inputs: Inputs,
    source: Source,
    dated: DatedSource,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn decisions() -> Decisions {
    Decisions {
        answers: jev::task("translation_qa")
            .unwrap()
            .questions
            .into_iter()
            .map(|(id, q)| {
                let value = match q {
                    Question::Noul { .. } => Answer::Noul { noul: 1. },
                    Question::Score { criteria, .. } => Answer::Score {
                        score: (criteria.len() - 1) as f64,
                        confidence: Some(1.),
                        legend: criteria
                            .iter()
                            .enumerate()
                            .map(|(i, s)| (i.to_string(), s.clone()))
                            .collect(),
                        probabilities: criteria
                            .iter()
                            .enumerate()
                            .map(|(i, _)| {
                                (i.to_string(), if i + 1 == criteria.len() { 1. } else { 0. })
                            })
                            .collect(),
                    },
                    _ => unreachable!(),
                };
                (id, value)
            })
            .collect(),
    }
}
fn json(path: &Path, value: &impl Serialize) {
    crate::source::write_json(path, value).unwrap();
}
fn fixture() -> Fixture {
    let root = std::env::temp_dir().join(format!(
        "cogore-page-qa-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).unwrap();
    let pack = root.join("pack");
    fs::create_dir(&pack).unwrap();
    let spec: ChallengeSpec = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/content/challenges/work-queue.json"
    )))
    .unwrap();
    let words: ChallengeText = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/content/text/en/challenges/work-queue.json"
    )))
    .unwrap();
    let mut second = spec.clone();
    second.id = "second-queue".into();
    let core = CorePack {
        schema: 1,
        content_version: "local-page-fixture".into(),
        sim_version: "1.1.0".into(),
        catalog: Default::default(),
        work_queue_v2_catalog: None,
        protocols: serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/content/catalog/protocols.json"
        )))
        .unwrap(),
        network: serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/content/catalog/network.json"
        )))
        .unwrap(),
        prices: BTreeMap::new(),
        levels: BTreeMap::new(),
        challenges: [
            (
                spec.id.clone(),
                BuiltChallenge {
                    spec,
                    stages: BTreeMap::new(),
                },
            ),
            (
                second.id.clone(),
                BuiltChallenge {
                    spec: second,
                    stages: BTreeMap::new(),
                },
            ),
        ]
        .into(),
        bosses: None,
        concepts: BTreeMap::new(),
        comparisons: BTreeMap::new(),
        daily_reserve: BTreeMap::new(),
        duel_pool: vec![],
    };
    let bytes = serde_json::to_vec(&core).unwrap();
    fs::write(pack.join("core.json"), &bytes).unwrap();
    let core_asset = PackAsset {
        path: "core.json".into(),
        sha256: sha256(&bytes),
        bytes: bytes.len() as u64,
    };
    let mut manifest = PackManifest {
        schema: 1,
        content_version: core.content_version.clone(),
        sim_version: core.sim_version.clone(),
        core: core_asset,
        locales: BTreeMap::new(),
        path: None,
    };
    let seo = SeoText {
        title: "Local metadata fixture".into(),
        description: words.brief.clone(),
    };
    let mut meta = serde_json::Map::new();
    for locale in [Locale::En, Locale::Fr] {
        let name = locale_name(locale).unwrap();
        let text = LocalePack {
            schema: 1,
            content_version: core.content_version.clone(),
            locale,
            levels: [
                (
                    "queue-02".into(),
                    serde_json::from_str(include_str!(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../packages/content/text/en/levels/queue/queue-02.json"
                    )))
                    .unwrap(),
                ),
                (
                    "queue-03".into(),
                    serde_json::from_str(include_str!(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../packages/content/text/en/levels/queue/queue-03.json"
                    )))
                    .unwrap(),
                ),
            ]
            .into(),
            challenges: [
                ("work-queue".into(), words.clone()),
                ("second-queue".into(), words.clone()),
            ]
            .into(),
            bosses: None,
            concepts: BTreeMap::new(),
            comparisons: BTreeMap::new(),
            daily_reserve: BTreeMap::new(),
        };
        let bytes = serde_json::to_vec(&text).unwrap();
        let file = format!("{name}.json");
        fs::write(pack.join(&file), &bytes).unwrap();
        manifest.locales.insert(
            locale,
            PackAsset {
                path: file,
                sha256: sha256(&bytes),
                bytes: bytes.len() as u64,
            },
        );
        json(
            &root
                .join("packages/i18n/messages")
                .join(format!("{name}.json")),
            &serde_json::json!({"start":"Start","stages":"Stages {count}","challenge.world":"World","world.queue":"Queue"}),
        );
        meta.insert(
            name,
            serde_json::json!({"catalog":seo,"challenges":{"work-queue":seo,"second-queue":seo}}),
        );
    }
    json(&pack.join("manifest.json"), &manifest);
    json(
        &root.join("apps/web/src/lib/challenge-pages.json"),
        &serde_json::json!({"schema":1,"locales":meta}),
    );
    json(
        &root.join("packages/i18n/glossary.json"),
        &serde_json::json!({"en":{"queue":"queue"},"fr":{"queue":"file"}}),
    );
    let inputs = Inputs::load(&root, &pack).unwrap();
    let source = Source {
        root: root.clone(),
        content: root.join("packages/content"),
        catalog: core.catalog.clone(),
        protocols: core.protocols.clone(),
        network: core.network.clone(),
        prices: core.prices.clone(),
    };
    let dated = DatedSource {
        schema: 1,
        content_version: core.content_version,
        last_modified: "2026-10-04".into(),
        core_sha256: inputs.manifest.core.sha256.clone(),
        metadata_sha256: inputs.metadata_hash.clone(),
        locales: [
            (
                Locale::En,
                DatedLocale {
                    locale_sha256: inputs.manifest.locales[&Locale::En].sha256.clone(),
                    ui_sha256: inputs.ui_hashes[&Locale::En].clone(),
                    challenges: vec!["second-queue".into(), "work-queue".into()],
                },
            ),
            (
                Locale::Fr,
                DatedLocale {
                    locale_sha256: inputs.manifest.locales[&Locale::Fr].sha256.clone(),
                    ui_sha256: inputs.ui_hashes[&Locale::Fr].clone(),
                    challenges: vec!["work-queue".into()],
                },
            ),
        ]
        .into(),
    };
    Fixture {
        root,
        inputs,
        source,
        dated,
    }
}
fn approve_fixture(f: &Fixture) {
    // Only local test decisions. This helper never writes to the source repository.
    let ids = &f.dated.locales[&Locale::Fr].challenges;
    let en = f.inputs.pages(Locale::En, ids).unwrap();
    let fr = f.inputs.pages(Locale::Fr, ids).unwrap();
    let terms = glossary(&f.source, "fr").unwrap();
    let proofs: BTreeMap<_, _> = fr
        .iter()
        .map(|(id, text)| {
            (
                id.clone(),
                TranslationProof {
                    level_id: id.clone(),
                    locale: Locale::Fr,
                    source_hash: authored_page::source_hash(&en[id]).unwrap(),
                    text_hash: authored_page::source_hash(text).unwrap(),
                    task_hash: content_translation::task_hash().unwrap(),
                    glossary_hash: attempts::hash(&terms).unwrap(),
                    decisions: decisions(),
                },
            )
        })
        .collect();
    json(&f.root.join("packages/content/text/fr/_qa.json"), &proofs);
}
#[test]
fn release_uses_exact_per_locale_catalog_and_qa() {
    let f = fixture();
    assert!(release::derive(&f.source, &f.inputs, &f.dated).is_err());
    approve_fixture(&f);
    let result = release::derive(&f.source, &f.inputs, &f.dated).unwrap();
    assert_eq!(
        result.locales[&Locale::Fr].page_ids,
        vec!["challenge-index", "challenge:work-queue"]
    );
    assert_eq!(result.locales[&Locale::En].page_ids.len(), 3);
    release::verify(&f.source, &f.inputs, &f.dated, &result).unwrap();
    let mut bad = result.clone();
    bad.locales
        .get_mut(&Locale::Fr)
        .unwrap()
        .page_ids
        .push("challenge:second-queue".into());
    assert!(release::verify(&f.source, &f.inputs, &f.dated, &bad).is_err());
}
#[test]
fn false_dates_changed_resources_and_unknown_or_duplicate_ids_fail_closed() {
    let f = fixture();
    approve_fixture(&f);
    for value in ["", "2026-02-30", "2026-00-01", "2026-1-01"] {
        let mut d = f.dated.clone();
        d.last_modified = value.into();
        assert!(release::derive(&f.source, &f.inputs, &d).is_err());
    }
    for field in ["core", "metadata", "locale", "ui", "unknown", "duplicate"] {
        let mut d = f.dated.clone();
        match field {
            "core" => d.core_sha256 = "0".repeat(64),
            "metadata" => d.metadata_sha256 = "0".repeat(64),
            "locale" => d.locales.get_mut(&Locale::Fr).unwrap().locale_sha256 = "0".repeat(64),
            "ui" => d.locales.get_mut(&Locale::Fr).unwrap().ui_sha256 = "0".repeat(64),
            "unknown" => d.locales.get_mut(&Locale::Fr).unwrap().challenges = vec!["absent".into()],
            _ => d
                .locales
                .get_mut(&Locale::Fr)
                .unwrap()
                .challenges
                .push("work-queue".into()),
        }
        assert!(
            release::derive(&f.source, &f.inputs, &d).is_err(),
            "{field}"
        );
    }
}
#[test]
fn a_catalog_approval_cannot_admit_an_extra_challenge() {
    let mut f = fixture();
    approve_fixture(&f);
    f.dated
        .locales
        .get_mut(&Locale::Fr)
        .unwrap()
        .challenges
        .push("second-queue".into());
    assert!(release::derive(&f.source, &f.inputs, &f.dated).is_err());
    assert!(
        f.inputs
            .pages(Locale::Fr, &["work-queue".into(), "work-queue".into()])
            .is_err()
    );
}
#[test]
fn asset_corruption_and_locale_identity_mismatch_are_rejected() {
    let f = fixture();
    let pack = f.root.join("pack");
    fs::write(pack.join("fr.json"), b"{}").unwrap();
    assert!(Inputs::load(&f.root, &pack).is_err());
}

#[test]
fn changed_or_missing_local_prerequisite_title_blocks_publication() {
    let mut f = fixture();
    approve_fixture(&f);
    release::derive(&f.source, &f.inputs, &f.dated).unwrap();
    let title = &mut f
        .inputs
        .locales
        .get_mut(&Locale::Fr)
        .unwrap()
        .levels
        .get_mut("queue-02")
        .unwrap()
        .title;
    title.push_str(" changed");
    assert!(release::derive(&f.source, &f.inputs, &f.dated).is_err());
    f.inputs
        .locales
        .get_mut(&Locale::Fr)
        .unwrap()
        .levels
        .remove("queue-02");
    assert!(f.inputs.pages(Locale::Fr, &["work-queue".into()]).is_err());
    assert!(release::derive(&f.source, &f.inputs, &f.dated).is_err());
}

#[test]
fn changed_glossary_ui_and_seo_require_new_page_proofs() {
    for field in ["glossary", "ui", "seo", "world-label", "world-name"] {
        let mut f = fixture();
        approve_fixture(&f);
        release::derive(&f.source, &f.inputs, &f.dated).unwrap();
        match field {
            "glossary" => json(
                &f.root.join("packages/i18n/glossary.json"),
                &serde_json::json!({"en":{"queue":"queue"},"fr":{"queue":"new term"}}),
            ),
            "world-label" | "world-name" => {
                let key = if field == "world-label" {
                    "challenge.world"
                } else {
                    "world.queue"
                };
                f.inputs
                    .ui
                    .get_mut(&Locale::Fr)
                    .unwrap()
                    .insert(key.into(), "Changed label".into());
            }
            "ui" => {
                f.inputs
                    .ui
                    .get_mut(&Locale::Fr)
                    .unwrap()
                    .insert("start".into(), "Start again".into());
            }
            _ => {
                f.inputs
                    .metadata
                    .locales
                    .get_mut(&Locale::Fr)
                    .unwrap()
                    .challenges
                    .get_mut("work-queue")
                    .unwrap()
                    .title
                    .push_str(" changed");
            }
        }
        assert!(
            release::derive(&f.source, &f.inputs, &f.dated).is_err(),
            "{field}"
        );
    }
}

#[cfg(feature = "integration-tests")]
#[path = "http_tests.rs"]
mod http_tests;

#[test]
fn every_selected_world_needs_a_bound_label() {
    let mut f = fixture();
    f.inputs
        .core
        .challenges
        .get_mut("second-queue")
        .unwrap()
        .spec
        .stages[0]
        .level
        .world = cogore_content::World::Wire;
    assert!(f.inputs.pages(Locale::En, &["work-queue".into()]).is_ok());
    assert!(
        f.inputs
            .pages(Locale::En, &["work-queue".into(), "second-queue".into()])
            .is_err()
    );
    f.inputs
        .ui
        .get_mut(&Locale::En)
        .unwrap()
        .insert("world.wire".into(), "Wire".into());
    assert!(
        f.inputs
            .pages(Locale::En, &["work-queue".into(), "second-queue".into()])
            .is_ok()
    );
    f.inputs
        .ui
        .get_mut(&Locale::En)
        .unwrap()
        .remove("challenge.world");
    assert!(f.inputs.pages(Locale::En, &["work-queue".into()]).is_err());
}

fn write_asset(folder: &Path, name: &str, value: &impl Serialize) -> PackAsset {
    let bytes = serde_json::to_vec(value).unwrap();
    fs::create_dir_all(folder.join(name).parent().unwrap()).unwrap();
    fs::write(folder.join(name), &bytes).unwrap();
    PackAsset {
        path: name.into(),
        sha256: sha256(&bytes),
        bytes: bytes.len() as u64,
    }
}

#[test]
fn a_path_prerequisite_takes_its_title_from_its_path_pack() {
    let mut f = fixture();
    let pack = f.root.join("pack");
    let english = f.inputs.locales[&Locale::En].clone();
    let title = english.levels["queue-03"].title.clone();
    // A Path pack with the level text, as path-builds.json lists it.
    let version = "dev-path-0123456789abcdef";
    let folder = pack.join("path").join(version);
    let mut words = english.clone();
    words.content_version = version.into();
    words.challenges = BTreeMap::new();
    words.levels.retain(|id, _| id == "queue-03");
    let locale = write_asset(&folder, &format!("{version}/en.json"), &words);
    let manifest = PackManifest {
        schema: 1,
        content_version: version.into(),
        sim_version: "1.1.0".into(),
        core: locale.clone(),
        locales: [(Locale::En, locale.clone())].into(),
        path: Some(locale),
    };
    let entry = write_asset(&pack, &format!("path/{version}/manifest.json"), &manifest);
    json(
        &pack.join("path-builds.json"),
        &serde_json::json!({"schema":1,"packs":[entry]}),
    );
    let titles = path_titles(&pack).unwrap();
    assert_eq!(titles[&(Locale::En, "queue-03".to_string())], title);
    // The ordinary locale pack has no text for the Path level.
    f.inputs
        .locales
        .get_mut(&Locale::En)
        .unwrap()
        .levels
        .remove("queue-03");
    assert!(f.inputs.pages(Locale::En, &["work-queue".into()]).is_err());
    f.inputs.path_titles = titles;
    let pages = f.inputs.pages(Locale::En, &["work-queue".into()]).unwrap();
    assert_eq!(
        pages["challenge:work-queue"].prerequisites["queue-03"],
        title
    );
    // Only the same locale counts: a French page needs a French title.
    f.inputs
        .locales
        .get_mut(&Locale::Fr)
        .unwrap()
        .levels
        .remove("queue-03");
    assert!(f.inputs.pages(Locale::Fr, &["work-queue".into()]).is_err());
    // A changed Path pack file fails closed.
    fs::write(folder.join(format!("{version}/en.json")), b"{}").unwrap();
    assert!(path_titles(&pack).is_err());
}

#[test]
fn the_catalog_page_holds_the_catalog_text_of_every_challenge() {
    let f = fixture();
    let ids = ["second-queue".to_string(), "work-queue".to_string()];
    let pages = f.inputs.pages(Locale::En, &ids).unwrap();
    let full = &pages["challenge:work-queue"].challenges["work-queue"];
    let listed = &pages["challenge-index"].challenges["work-queue"];
    assert_eq!(
        (&listed.title, &listed.focus, &listed.brief),
        (&full.title, &full.focus, &full.brief)
    );
    for (id, stage) in &listed.stages {
        assert_eq!(stage.title, full.stages[id].title);
        assert!(stage.brief.is_empty() && stage.explanation.is_empty());
    }
    assert!(!full.stages.values().next().unwrap().brief.is_empty());
    // All authored challenges and the current English UI fit in one catalog page.
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = repository.join("packages/content/text/en/challenges");
    let mut challenges = BTreeMap::new();
    for file in crate::source::json_files(&folder).unwrap() {
        let words: ChallengeText = read_json(&file).unwrap();
        let id = file.file_stem().unwrap().to_string_lossy().to_string();
        challenges.insert(id, catalog_text(&words));
    }
    assert!(challenges.len() >= 41);
    let index = AuthoredPage {
        page_id: "challenge-index".into(),
        challenges,
        ui: page_ui(&read_json(&repository.join("packages/i18n/messages/en.json")).unwrap()),
        prerequisites: BTreeMap::new(),
        seo: pages["challenge-index"].seo.clone(),
    };
    assert!(authored_page::valid_source(&index).unwrap());
}
