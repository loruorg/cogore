//! Authored challenge-page QA. The existing proof and Jev policy are unchanged.
use super::{
    QA_TASK, TranslationError, TranslationProof, VerifiedTranslation, fingerprint,
    placeholder_counts, retryable, same_structure, task_hash,
};
use crate::{JevClient, jev};
use cogore_content::{ChallengeText, Locale};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeoText {
    pub title: String,
    pub description: String,
}

/// Every authored string that the page can show is in this QA payload.
/// UI is the full selected catalog; a missing localized key cannot use English.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthoredPage {
    pub page_id: String,
    pub challenges: BTreeMap<String, ChallengeText>,
    pub ui: BTreeMap<String, String>,
    pub prerequisites: BTreeMap<String, String>,
    pub seo: SeoText,
}

/// The index page holds the full UI catalog, so the limit leaves room for catalog growth.
pub const MAX_PAGE_BYTES: usize = 1_048_576;

pub fn valid_id(id: &str) -> bool {
    id == "challenge-index"
        || id.strip_prefix("challenge:").is_some_and(|id| {
            !id.is_empty()
                && id.len() <= 64
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !id.starts_with('-')
                && !id.ends_with('-')
        })
}

pub fn valid_source(page: &AuthoredPage) -> Result<bool, TranslationError> {
    let valid = valid_id(&page.page_id)
        && (1..=41).contains(&page.challenges.len())
        && !page.ui.is_empty()
        && page.ui.len() <= 10_000
        && page.ui.values().all(|value| !value.trim().is_empty())
        && page
            .prerequisites
            .values()
            .all(|value| !value.trim().is_empty())
        && page.seo.title.trim() == page.seo.title
        && page.seo.description.trim() == page.seo.description
        && (1..=200).contains(&page.seo.title.chars().count())
        && (120..=155).contains(&page.seo.description.chars().count())
        && page.challenges.iter().all(|(id, text)| {
            valid_id(&format!("challenge:{id}"))
                && !text.title.trim().is_empty()
                && !text.focus.trim().is_empty()
                && (1..=280).contains(&text.brief.chars().count())
                && (4..=6).contains(&text.stages.len())
        })
        && (page.page_id == "challenge-index"
            || (page.challenges.len() == 1
                && page
                    .challenges
                    .contains_key(&page.page_id["challenge:".len()..])));
    Ok(valid
        && serde_json::to_vec(page)?.len() <= MAX_PAGE_BYTES
        && cogore_content::validate::lint_text_value(&serde_json::to_value(page)?).is_ok())
}

pub fn valid_text(source: &AuthoredPage, text: &AuthoredPage) -> Result<bool, TranslationError> {
    Ok(valid_source(source)?
        && valid_source(text)?
        && source.page_id == text.page_id
        && same_structure(&serde_json::to_value(source)?, &serde_json::to_value(text)?))
}

pub fn source_hash(page: &AuthoredPage) -> Result<String, TranslationError> {
    fingerprint(page)
}

pub fn proof_matches(
    source: &AuthoredPage,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
    text: &AuthoredPage,
    proof: &TranslationProof,
) -> Result<bool, TranslationError> {
    Ok(locale != Locale::En
        && proof.level_id == source.page_id
        && proof.locale == locale
        && proof.source_hash == fingerprint(source)?
        && proof.text_hash == fingerprint(text)?
        && proof.task_hash == task_hash()?
        && proof.glossary_hash == fingerprint(glossary)?
        && valid_text(source, text)?
        && jev::gate(QA_TASK, &proof.decisions) == jev::Gate::Pass)
}

pub enum Judged {
    Accepted(Box<VerifiedTranslation<AuthoredPage>>),
    Review(String),
}

/// One QA request. Its caller must first save the unknown-attempt state.
/// Inputs are authored repository text, never a player's board or account data.
pub async fn judge(
    jev: &JevClient,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
    source: &AuthoredPage,
    text: &AuthoredPage,
) -> Result<Judged, TranslationError> {
    if locale == Locale::En || !valid_text(source, text)? {
        return Err(TranslationError::Input(
            "Page QA requires a complete authored translation",
        ));
    }
    let english = serde_json::to_value(source)?;
    let translated = serde_json::to_value(text)?;
    let input = json!({
        "source_en": english,
        "translation": translated,
        "locale": locale,
        "glossary_terms": glossary,
        "placeholder_counts": {
            "source": placeholder_counts(&english),
            "translation": placeholder_counts(&translated),
        },
    });
    let decision = jev
        .decide_for(
            "content.translation_qa",
            input,
            jev::task(QA_TASK)?.questions,
        )
        .await;
    let decisions = match decision {
        Ok(value) => value,
        Err(error) if retryable(&error) => {
            return Ok(Judged::Review(
                "The page quality check did not return a valid decision.".into(),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if jev::gate(QA_TASK, &decisions) != jev::Gate::Pass {
        return Ok(Judged::Review(
            "The page translation quality gate did not pass.".into(),
        ));
    }
    Ok(Judged::Accepted(Box::new(VerifiedTranslation {
        text: text.clone(),
        proof: TranslationProof {
            level_id: source.page_id.clone(),
            locale,
            source_hash: fingerprint(source)?,
            text_hash: fingerprint(text)?,
            task_hash: task_hash()?,
            glossary_hash: fingerprint(glossary)?,
            decisions,
        },
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jev::{Answer, Decisions, Question};

    fn page() -> AuthoredPage {
        let words: ChallengeText = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/content/text/en/challenges/work-queue.json"
        )))
        .unwrap();
        AuthoredPage {
            page_id: "challenge:work-queue".into(), challenges: [("work-queue".into(),words)].into(),
            ui: [("start".into(), "Start {count}".into())].into(),
            prerequisites: [("queue-02".into(), "Claim one job".into())].into(),
            seo: SeoText {title:"Design a queue".into(),description:"Build a queue for workers that run at the same time. Recover failed work and retain jobs that cannot finish. Keep the full design within 48 USD/mo.".into()},
        }
    }
    fn decisions() -> Decisions {
        Decisions {
            answers: jev::task(QA_TASK)
                .unwrap()
                .questions
                .into_iter()
                .map(|(key, q)| {
                    let answer = match q {
                        Question::Noul { .. } => Answer::Noul { noul: 1. },
                        Question::Score { criteria, .. } => Answer::Score {
                            score: (criteria.len() - 1) as f64,
                            confidence: Some(1.),
                            legend: criteria
                                .iter()
                                .enumerate()
                                .map(|(i, v)| (i.to_string(), v.clone()))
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
                    (key, answer)
                })
                .collect(),
        }
    }
    fn proof(source: &AuthoredPage, text: &AuthoredPage) -> TranslationProof {
        TranslationProof {
            level_id: source.page_id.clone(),
            locale: Locale::Fr,
            source_hash: fingerprint(source).unwrap(),
            text_hash: fingerprint(text).unwrap(),
            task_hash: task_hash().unwrap(),
            glossary_hash: fingerprint(&BTreeMap::<String, String>::new()).unwrap(),
            decisions: decisions(),
        }
    }
    #[test]
    fn current_proof_binds_every_authored_page_field() {
        let source = page();
        let translated = page();
        let p = proof(&source, &translated);
        let terms = BTreeMap::new();
        assert!(proof_matches(&source, Locale::Fr, &terms, &translated, &p).unwrap());
        for field in ["ui", "seo", "stage", "prerequisite", "list"] {
            let mut changed = translated.clone();
            match field {
                "ui" => {
                    changed
                        .ui
                        .insert("start".into(), "Start again {count}".into());
                }
                "seo" => changed.seo.title.push_str(" again"),
                "prerequisite" => {
                    changed
                        .prerequisites
                        .insert("queue-02".into(), "Claim a job".into());
                }
                "stage" => changed
                    .challenges
                    .get_mut("work-queue")
                    .unwrap()
                    .stages
                    .get_mut("s1")
                    .unwrap()
                    .brief
                    .push(' '),
                _ => {
                    let words = changed.challenges["work-queue"].clone();
                    changed.challenges.insert("other".into(), words);
                }
            }
            assert!(!proof_matches(&source, Locale::Fr, &terms, &changed, &p).unwrap());
        }
        assert!(!proof_matches(&source, Locale::De, &terms, &translated, &p).unwrap());
        assert!(
            !proof_matches(
                &source,
                Locale::Fr,
                &[("queue".into(), "file".into())].into(),
                &translated,
                &p
            )
            .unwrap()
        );
    }
    #[test]
    fn page_qa_uses_the_existing_policy_and_rejects_missing_confidence() {
        let source = page();
        let terms = BTreeMap::new();
        let mut p = proof(&source, &source);
        p.decisions
            .answers
            .insert("meaning".into(), Answer::Noul { noul: 0.79 });
        assert!(!proof_matches(&source, Locale::Fr, &terms, &source, &p).unwrap());
        p = proof(&source, &source);
        if let Answer::Score { confidence, .. } = p.decisions.answers.get_mut("fluency").unwrap() {
            *confidence = None;
        }
        assert!(!proof_matches(&source, Locale::Fr, &terms, &source, &p).unwrap());
    }
    #[test]
    fn incomplete_translations_and_invalid_page_ids_cannot_be_approved() {
        let source = page();
        for id in [
            "../queue",
            "challenge:",
            "challenge:../queue",
            "challenge:WORK",
            "challenge:-queue",
        ] {
            let mut value = source.clone();
            value.page_id = id.into();
            assert!(!valid_source(&value).unwrap());
        }
        let mut value = source.clone();
        value.ui.clear();
        assert!(!valid_text(&source, &value).unwrap());
        value = source.clone();
        value.ui.insert("start".into(), "Start {other}".into());
        assert!(!valid_text(&source, &value).unwrap());
        value = source.clone();
        value.seo.description = "Short".into();
        assert!(!valid_source(&value).unwrap());
    }
    #[test]
    fn default_verified_translation_keeps_the_level_wire_shape() {
        let text: cogore_content::LevelText = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/content/text/en/levels/signal/signal-01.json"
        )))
        .unwrap();
        let page = page();
        let proof = proof(&page, &page);
        let verified: VerifiedTranslation = VerifiedTranslation {
            text: text.clone(),
            proof: proof.clone(),
        };
        assert_eq!(
            serde_json::to_value(&verified).unwrap(),
            json!({"text":text,"proof":proof})
        );
        assert!(
            serde_json::from_value::<VerifiedTranslation>(
                json!({"text":verified.text,"proof":verified.proof})
            )
            .is_ok()
        );
    }
    #[test]
    fn index_accepts_all_planned_challenges_plus_work_queue_with_the_same_byte_limit() {
        let mut index = page();
        index.page_id = "challenge-index".into();
        // Small authored fixtures test the count independently from the byte limit.
        fn short_text(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::String(text) => *text = "Test text.".into(),
                serde_json::Value::Object(map) => map.values_mut().for_each(short_text),
                serde_json::Value::Array(list) => list.iter_mut().for_each(short_text),
                _ => {}
            }
        }
        let mut value = serde_json::to_value(&index.challenges["work-queue"]).unwrap();
        short_text(&mut value);
        let words: ChallengeText = serde_json::from_value(value).unwrap();
        index.challenges.clear();
        for id in [
            "spotify-playback",
            "spotify-wrapped",
            "whatsapp-delivery",
            "discord-voice",
            "discord-giant-servers",
            "youtube-upload",
            "netflix-edge",
            "twitch-live",
            "x-timeline",
            "instagram-photos",
            "uber-dispatch",
            "doordash-eta",
            "ticketmaster-drop",
            "shop-flash-sale",
            "stripe-payments",
            "stock-exchange",
            "crypto-exchange",
            "stablecoin-processor",
            "google-docs",
            "dropbox-sync",
            "search-engine",
            "typeahead",
            "url-shortener",
            "rate-limiter",
            "ad-clicks",
            "trading-link",
            "metrics-platform",
            "notifications",
            "code-judge",
            "chat-assistant",
            "rag-support",
            "coding-agent",
            "voice-agent",
            "card-fraud",
            "music-recs",
            "video-meetings",
            "training-cluster",
            "game-server",
            "e2e-chat",
            "ship-cogore",
            "work-queue",
        ] {
            index.challenges.insert(id.into(), words.clone());
        }
        assert_eq!(index.challenges.len(), 41);
        assert!(valid_source(&index).unwrap());
        let mut too_many = index.clone();
        too_many.challenges.insert("excess-challenge".into(), words);
        assert!(!valid_source(&too_many).unwrap());
        index
            .ui
            .insert("oversized".into(), "x".repeat(MAX_PAGE_BYTES));
        assert!(!valid_source(&index).unwrap());
    }
}
