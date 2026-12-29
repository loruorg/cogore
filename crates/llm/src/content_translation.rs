//! Bounded content translation and the shared translation quality gate.
//! Provider input contains authored text, never player labels or private boards.
use crate::{ChatClient, ChatRequest, Decisions, Error, JevClient, jev};
use cogore_content::{LevelSpec, LevelText, Locale};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub mod authored_page;

pub const MAX_BATCH: usize = 20;
pub const QA_TASK: &str = "translation_qa";

pub struct TranslationInput<'a> {
    pub level: &'a LevelSpec,
    pub english: &'a LevelText,
}

#[derive(Debug, thiserror::Error)]
pub enum TranslationError {
    #[error("Translation input is invalid: {0}")]
    Input(&'static str),
    #[error(transparent)]
    Provider(#[from] Error),
    #[error("Translation data could not be encoded.")]
    Encoding(#[from] serde_json::Error),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslationProof {
    pub level_id: String,
    pub locale: Locale,
    pub source_hash: String,
    pub text_hash: String,
    pub task_hash: String,
    pub glossary_hash: String,
    pub decisions: Decisions,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifiedTranslation<T = LevelText> {
    pub text: T,
    pub proof: TranslationProof,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslationReview {
    pub source_hash: String,
    pub attempts: u8,
    pub reason: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationBatch {
    pub accepted: BTreeMap<String, VerifiedTranslation>,
    pub review: BTreeMap<String, TranslationReview>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ProviderBatch {
    texts: BTreeMap<String, LevelText>,
}

fn fingerprint(value: &impl Serialize) -> Result<String, TranslationError> {
    Ok(cogore_content::sha256(&serde_json::to_vec(value)?))
}

pub fn task_hash() -> Result<String, TranslationError> {
    let task = jev::task(QA_TASK)?;
    fingerprint(&json!({"questions": task.questions, "policy": task.policy}))
}

fn placeholders(value: &str) -> BTreeMap<&str, usize> {
    let mut found = BTreeMap::new();
    let mut tail = value;
    while let Some((_, rest)) = tail.split_once('{') {
        let Some((key, rest)) = rest.split_once('}') else {
            break;
        };
        *found.entry(key).or_default() += 1;
        tail = rest;
    }
    found
}

/// The same token counter used by the exact per-field structure check.
/// Empty fields are omitted; two empty maps explicitly mean no placeholders.
fn placeholder_counts(value: &Value) -> BTreeMap<String, BTreeMap<String, usize>> {
    fn visit(value: &Value, path: &str, output: &mut BTreeMap<String, BTreeMap<String, usize>>) {
        match value {
            Value::String(text) => {
                let counts = placeholders(text);
                if !counts.is_empty() {
                    output.insert(
                        path.to_owned(),
                        counts
                            .into_iter()
                            .map(|(key, count)| (key.to_owned(), count))
                            .collect(),
                    );
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    visit(item, &format!("{path}/{index}"), output);
                }
            }
            Value::Object(fields) => {
                for (key, item) in fields {
                    let key = key.replace('~', "~0").replace('/', "~1");
                    visit(item, &format!("{path}/{key}"), output);
                }
            }
            _ => {}
        }
    }
    let mut output = BTreeMap::new();
    visit(value, "", &mut output);
    output
}

fn qa_input(
    english: &LevelText,
    translated: &LevelText,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
) -> Result<Value, TranslationError> {
    let source = serde_json::to_value(english)?;
    let translation = serde_json::to_value(translated)?;
    Ok(json!({
        "source_en":source,
        "translation":translation,
        "locale":locale,
        "glossary_terms":glossary,
        "placeholder_counts": {
            "source":placeholder_counts(&source),
            "translation":placeholder_counts(&translation),
        }
    }))
}

/// Exact keys, array sizes, fixed values, and per-field placeholder multiplicity.
pub fn same_structure(source: &Value, translated: &Value) -> bool {
    match (source, translated) {
        (Value::String(a), Value::String(b)) => {
            placeholders(a) == placeholders(b) && !b.contains('\u{2014}')
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_structure(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.get(key).is_some_and(|other| same_structure(value, other))
                })
        }
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        _ => false,
    }
}

pub fn valid_text(
    level: &LevelSpec,
    source: &LevelText,
    translated: &LevelText,
) -> Result<bool, TranslationError> {
    Ok(
        cogore_content::validate::validate_level_text(level, translated).is_ok()
            && same_structure(
                &serde_json::to_value(source)?,
                &serde_json::to_value(translated)?,
            ),
    )
}

/// A build must recheck these hashes and the current policy before publishing a locale.
pub fn proof_matches(
    level: &LevelSpec,
    english: &LevelText,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
    text: &LevelText,
    proof: &TranslationProof,
) -> Result<bool, TranslationError> {
    Ok(locale != Locale::En
        && proof.level_id == level.id
        && proof.locale == locale
        && proof.source_hash == fingerprint(english)?
        && proof.text_hash == fingerprint(text)?
        && proof.task_hash == task_hash()?
        && proof.glossary_hash == fingerprint(glossary)?
        && valid_text(level, english, text)?
        && jev::gate(QA_TASK, &proof.decisions) == jev::Gate::Pass)
}

/// Invalid reply data can consume an attempt and enter review. Transport and
/// payment failures stop the command after the transport's own bounded handling.
fn retryable(error: &Error) -> bool {
    matches!(error, Error::Response)
}

#[derive(Default)]
pub struct Generation {
    pub candidates: BTreeMap<String, LevelText>,
    pub review: BTreeMap<String, String>,
}

pub enum Judged {
    Accepted(Box<VerifiedTranslation>),
    Review(String),
}

pub fn source_hash(english: &LevelText) -> Result<String, TranslationError> {
    fingerprint(english)
}

/// Exactly one generation. The CLI consumes its durable attempt before calling.
pub async fn generate(
    chat: &ChatClient,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
    items: &[TranslationInput<'_>],
    failures: &BTreeMap<String, String>,
) -> Result<Generation, TranslationError> {
    if !(1..=MAX_BATCH).contains(&items.len()) || locale == Locale::En {
        return Err(TranslationError::Input(
            "select 1 to 20 texts and a non-English locale",
        ));
    }
    if glossary.is_empty()
        || glossary.len() > 1_000
        || glossary.iter().any(|(key, value)| {
            key.is_empty() || key.len() > 256 || value.trim().is_empty() || value.len() > 512
        })
    {
        return Err(TranslationError::Input("a bounded glossary is required"));
    }
    let mut ids = BTreeSet::new();
    for item in items {
        if !ids.insert(&item.level.id)
            || cogore_content::validate::validate_level_text(item.level, item.english).is_err()
        {
            return Err(TranslationError::Input(
                "use distinct levels with valid English text",
            ));
        }
    }
    let source: BTreeMap<_, _> = items
        .iter()
        .map(|item| (&item.level.id, item.english))
        .collect();
    let provider_schema = serde_json::to_value(schemars::schema_for!(ProviderBatch))?;
    let wire_schema = crate::schema::StrictSchema::new(provider_schema.clone())?;
    let example = wire_schema.prepare(json!({
        "texts": BTreeMap::from([(&items[0].level.id, items[0].english)])
    }))?;
    let request = ChatRequest {
        purpose: "content.translate",
        schema_name: "ContentTranslationBatch",
        schema: provider_schema,
        instructions: "Translate every supplied English level text to the requested locale. Return the exact same level IDs and text keys. Follow output_shape_example: texts is an array with one entry per level. Each entry key is the complete level ID, and its value is the full nested LevelText object. Never flatten field names into keys such as signal-01.title. Nested maps use key/value entry arrays as shown by the schema and example. The example contains English only to show the output structure; translate its strings too. Use the supplied glossary and a plain, calm voice. Keep part names, units, numbers, brace placeholders and all hint tiers unchanged. Do not add facts, names or links. Keep the source meaning. Limits: title 40 characters; brief 280 characters; each hint 140 characters; explanation 400 characters; pager 140 characters; concept card 80 words. Return no extra level. Previous failures identify what the corrected text must fix.",
        input: json!({"source_en":source,"output_shape_example":example,"locale":locale,"glossary_terms":glossary,"previousFailures":failures}),
        max_output_tokens: (items.len() as u32 * 2_048).min(32_768),
    };
    let mut result = Generation::default();
    let invalid = |reason: &str| Generation {
        candidates: BTreeMap::new(),
        review: items
            .iter()
            .map(|item| (item.level.id.clone(), reason.into()))
            .collect(),
    };
    let output: ProviderBatch = match chat.complete(request).await {
        Ok(value) => value,
        Err(error) if retryable(&error) => {
            return Ok(invalid(
                "The provider output did not match the requested text schema.",
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if output.texts.keys().collect::<BTreeSet<_>>()
        != source.keys().copied().collect::<BTreeSet<_>>()
    {
        return Ok(invalid(
            "The returned level IDs did not match the requested batch.",
        ));
    }
    for item in items {
        let text = &output.texts[&item.level.id];
        if valid_text(item.level, item.english, text)? {
            result
                .candidates
                .insert(item.level.id.clone(), text.clone());
        } else {
            result.review.insert(
                item.level.id.clone(),
                "Text keys, length limits, fixed values, or placeholders changed.".into(),
            );
        }
    }
    Ok(result)
}

/// Exactly one QA request. A saved unknown QA must not call this again.
pub async fn judge(
    jev: &JevClient,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
    item: &TranslationInput<'_>,
    text: &LevelText,
) -> Result<Judged, TranslationError> {
    if !valid_text(item.level, item.english, text)? {
        return Err(TranslationError::Input(
            "QA requires a locally valid candidate",
        ));
    }
    let decision = jev
        .decide_for(
            "content.translation_qa",
            qa_input(item.english, text, locale, glossary)?,
            jev::task(QA_TASK)?.questions,
        )
        .await;
    let decision = match decision {
        Ok(value) => value,
        Err(error) if retryable(&error) => {
            return Ok(Judged::Review(
                "The translation quality check did not return a valid decision.".into(),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if jev::gate(QA_TASK, &decision) != jev::Gate::Pass {
        return Ok(Judged::Review(format!(
            "The translation quality gate did not pass: {}",
            serde_json::to_string(&decision)?
        )));
    }
    Ok(Judged::Accepted(Box::new(VerifiedTranslation {
        text: text.clone(),
        proof: TranslationProof {
            level_id: item.level.id.clone(),
            locale,
            source_hash: fingerprint(item.english)?,
            text_hash: fingerprint(text)?,
            task_hash: task_hash()?,
            glossary_hash: fingerprint(glossary)?,
            decisions: decision,
        },
    })))
}

/// In-memory adapter for callers that own result storage. It does not persist
/// attempts. The CLI uses the one-request operations with its durable store.
pub async fn translate_batch(
    chat: &ChatClient,
    jev: &JevClient,
    locale: Locale,
    glossary: &BTreeMap<String, String>,
    items: &[TranslationInput<'_>],
) -> Result<TranslationBatch, TranslationError> {
    let mut result = TranslationBatch::default();
    let mut failures = BTreeMap::new();
    let first = generate(chat, locale, glossary, items, &failures).await?;
    for (id, reason) in first.review {
        failures.insert(id, reason);
    }
    for item in items {
        if let Some(text) = first.candidates.get(&item.level.id) {
            match judge(jev, locale, glossary, item, text).await? {
                Judged::Accepted(value) => {
                    result.accepted.insert(item.level.id.clone(), *value);
                }
                Judged::Review(reason) => {
                    failures.insert(item.level.id.clone(), reason);
                }
            }
        }
    }
    for item in items {
        if result.accepted.contains_key(&item.level.id) {
            continue;
        }
        let previous = BTreeMap::from([(item.level.id.clone(), failures[&item.level.id].clone())]);
        let second = generate(
            chat,
            locale,
            glossary,
            &[TranslationInput {
                level: item.level,
                english: item.english,
            }],
            &previous,
        )
        .await?;
        if let Some(text) = second.candidates.get(&item.level.id) {
            match judge(jev, locale, glossary, item, text).await? {
                Judged::Accepted(value) => {
                    result.accepted.insert(item.level.id.clone(), *value);
                    continue;
                }
                Judged::Review(reason) => {
                    failures.insert(item.level.id.clone(), reason);
                }
            }
        } else {
            failures.insert(item.level.id.clone(), second.review[&item.level.id].clone());
        }
        result.review.insert(
            item.level.id.clone(),
            TranslationReview {
                source_hash: fingerprint(item.english)?,
                attempts: 2,
                reason: failures[&item.level.id].clone(),
            },
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placeholder_maps_keep_fields_counts_and_json_pointer_paths() {
        let source = json!({"hints":["Keep {count} of {count}.", "Use {zone}."],"worked":{"a~/b":"Read {value}."}});
        assert_eq!(
            serde_json::to_value(placeholder_counts(&source)).unwrap(),
            json!({
                "/hints/0":{"count":2},
                "/hints/1":{"zone":1},
                "/worked/a~0~1b":{"value":1},
            })
        );
        let translated = json!({"hints":["Garder {count} sur {count}.", "Utiliser {zone}."],"worked":{"a~/b":"Lire {value}."}});
        assert_eq!(placeholder_counts(&source), placeholder_counts(&translated));
        assert!(same_structure(&source, &translated));
        for hints in [
            json!(["Keep {count}.", "Use {zone}."]),
            json!(["Keep {count} of {count} of {count}.", "Use {zone}."]),
            json!(["Keep {count} of {count} and {zone}.", "Use the zone."]),
            json!(["Keep two copies.", "Use {zone}."]),
        ] {
            let mut bad = translated.clone();
            bad["hints"] = hints;
            assert_ne!(placeholder_counts(&source), placeholder_counts(&bad));
            assert!(!same_structure(&source, &bad));
        }
    }
    #[test]
    fn empty_placeholder_input_and_qa_policy_are_explicit() {
        let english: LevelText = serde_json::from_str(include_str!(
            "../../../packages/content/text/en/levels/signal/signal-01.json"
        ))
        .unwrap();
        let input = qa_input(&english, &english, Locale::Fr, &BTreeMap::new()).unwrap();
        assert_eq!(
            input["placeholder_counts"],
            json!({"source":{},"translation":{}})
        );
        assert!(placeholder_counts(&json!({"json":{"object":"No tokens."}})).is_empty());
        let task = jev::task(QA_TASK).unwrap();
        assert_eq!(
            task.policy,
            json!({"minimum":{"meaning":0.8,"terms":0.8,"placeholders":0.8,"fluency":2,"no_additions":0.8,"voice":0.6},"unknown":"review"})
        );
        let jev::Question::Noul { instructions, .. } = &task.questions["placeholders"] else {
            panic!("placeholder question must stay noul")
        };
        assert!(instructions.contains("JSON object braces are not placeholders"));
        assert!(instructions.contains("If both count maps are empty"));
    }
    #[test]
    fn provider_example_keeps_full_level_values_and_rejects_flattened_field_keys() {
        let english: LevelText = serde_json::from_str(include_str!(
            "../../../packages/content/text/en/levels/signal/signal-01.json"
        ))
        .unwrap();
        let original = serde_json::to_value(schemars::schema_for!(ProviderBatch)).unwrap();
        let schema = crate::schema::StrictSchema::new(original).unwrap();
        let source = json!({"texts":{"signal-01":english}});
        let example = schema.prepare(source.clone()).unwrap();
        assert_eq!(example["texts"].as_array().unwrap().len(), 1);
        assert_eq!(example["texts"][0]["key"], "signal-01");
        assert!(example["texts"][0]["value"].is_object());
        let restored = schema.restore(example).unwrap();
        assert_eq!(restored, source);
        let typed: ProviderBatch = serde_json::from_value(restored).unwrap();
        assert_eq!(
            typed.texts.keys().map(String::as_str).collect::<Vec<_>>(),
            ["signal-01"]
        );
        let flattened =
            serde_json::from_str(include_str!("../tests/fixtures/translation-flattened.json"))
                .unwrap();
        assert!(matches!(schema.restore(flattened), Err(Error::Response)));
    }
    #[test]
    fn provider_errors_keep_payment_stops_separate_from_temporary_failures() {
        assert!(retryable(&Error::Response));
        for error in [
            Error::InFlightBudget,
            Error::Network,
            Error::Provider(429),
            Error::Provider(503),
            Error::Budget,
            Error::RetryLater(181),
            Error::Provider(402),
            Error::Config,
            Error::Storage,
            Error::Request,
        ] {
            assert!(!retryable(&error));
        }
    }
    #[test]
    fn structure_keeps_nested_keys_fixed_values_and_placeholder_counts() {
        let source =
            json!({"a":["Read {count} of {count}", {"step": 2}], "active": true, "unused": null});
        let valid =
            json!({"a":["Lire {count} sur {count}", {"step": 2}], "active": true, "unused": null});
        assert!(same_structure(&source, &valid));
        for bad in [
            json!({"a":["Lire {count}", {"step": 2}], "active": true, "unused": null}),
            json!({"a":["Lire {count} sur {count}", {"step": 3}], "active": true, "unused": null}),
            json!({"a":["Lire {count} sur {count}", {"step": 2}], "active": false, "unused": null}),
            json!({"a":["Lire {count} sur {count}", {"step": 2}], "active": true}),
            json!({"a":["Lire {count} \u{2014} {count}", {"step": 2}], "active": true, "unused": null}),
        ] {
            assert!(!same_structure(&source, &bad), "{bad}");
        }
        assert!(!same_structure(&json!([1]), &json!([1, 2])));
    }
}
