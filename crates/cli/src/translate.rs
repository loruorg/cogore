//! Local content translation. Only accepted, current QA proofs can enter a locale pack.
use crate::{
    Result, expected,
    source::{LoadedLevel, Source, read_json, write_json},
};
use cogore_common::{clock::SystemClock, config::Config};
use cogore_content::{LevelText, Locale};
use cogore_llm::{
    ChatClient, JevClient,
    configured::Clients,
    content_translation::{
        self, TranslationBatch, TranslationInput, TranslationProof, TranslationReview,
    },
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub type Glossary = BTreeMap<String, BTreeMap<String, String>>;
type Proofs = BTreeMap<String, TranslationProof>;
type Reviews = BTreeMap<String, TranslationReview>;
pub mod attempts;
pub mod pages;

pub fn glossary(source: &Source, locale: &str) -> Result<BTreeMap<String, String>> {
    let all: Glossary = read_json(&source.root.join("packages/i18n/glossary.json"))?;
    all.get(locale)
        .filter(|terms| !terms.is_empty())
        .cloned()
        .ok_or_else(|| format!("No glossary exists for {locale}").into())
}
fn locale_value(locale: &str) -> Result<Locale> {
    let value: Locale = serde_json::from_value(serde_json::json!(locale))?;
    if value == Locale::En {
        return Err("Translation requires a non-English locale".into());
    }
    Ok(value)
}
fn read_or_empty<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T> {
    if path.exists() {
        read_json(path)
    } else {
        Ok(T::default())
    }
}
/// An omitted translation selector means existing authored sources only.
/// Explicit `all` keeps the complete current campaign source rule.
pub fn selected(source: &Source, selector: Option<&str>) -> Result<Vec<LoadedLevel>> {
    if selector.is_some() {
        return source.selected_translation_levels(selector);
    }
    let mut levels = Vec::new();
    for row in expected::LEVELS {
        if source
            .content
            .join("levels")
            .join(row.world)
            .join(format!("{}.json", row.id))
            .is_file()
        {
            levels.push(source.load_translation_level(row.id)?);
        }
    }
    for n in 1..=30 {
        let id = format!("reserve-{n:02}");
        if source
            .content
            .join("daily-reserve")
            .join(format!("{id}.json"))
            .is_file()
        {
            levels.push(source.load_reserve(&id)?);
        }
    }
    if levels.is_empty() {
        return Err("No authored English source exists".into());
    }
    Ok(levels)
}
pub fn require_publication_proof(
    source: &Source,
    levels: &[LoadedLevel],
    locale: &str,
) -> Result<()> {
    if locale == "en" {
        return Ok(());
    }
    let value = locale_value(locale)?;
    let terms = glossary(source, locale)?;
    let proofs: Proofs = read_or_empty(&source.content.join("text").join(locale).join("_qa.json"))?;
    for level in levels {
        let english = source.text(level, "en")?;
        let text = source.text(level, locale)?;
        let valid = proofs
            .get(&level.spec.id)
            .map(|proof| {
                content_translation::proof_matches(
                    &level.spec,
                    &english,
                    value,
                    &terms,
                    &text,
                    proof,
                )
            })
            .transpose()?
            .unwrap_or(false);
        if !valid {
            return Err(format!("{} ({locale}): a current passing translation_qa proof is required. No locale pack was written.", level.spec.id).into());
        }
    }
    Ok(())
}
/// Write only QA-accepted text. A failed item keeps its previous text and proof.
pub fn store_batch(
    source: &Source,
    levels: &[LoadedLevel],
    locale: &str,
    batch: TranslationBatch,
) -> Result<()> {
    let value = locale_value(locale)?;
    let terms = glossary(source, locale)?;
    let base = source.content.join("text").join(locale);
    let mut proofs: Proofs = read_or_empty(&base.join("_qa.json"))?;
    let mut reviews: Reviews = read_or_empty(&base.join("_review.json"))?;
    // Check all accepted data before the first write.
    for (id, accepted) in &batch.accepted {
        let level = levels
            .iter()
            .find(|level| &level.spec.id == id)
            .ok_or("Translation returned an unknown level")?;
        if !content_translation::proof_matches(
            &level.spec,
            &source.text(level, "en")?,
            value,
            &terms,
            &accepted.text,
            &accepted.proof,
        )? {
            return Err(format!("{id}: translation proof is not current").into());
        }
    }
    for (id, accepted) in batch.accepted {
        let level = levels
            .iter()
            .find(|level| level.spec.id == id)
            .ok_or("Translation returned an unknown level")?;
        write_json(&source.text_path(level, locale)?, &accepted.text)?;
        proofs.insert(id.clone(), accepted.proof);
        reviews.remove(&id);
    }
    reviews.extend(batch.review);
    write_json(&base.join("_qa.json"), &proofs)?;
    write_json(&base.join("_review.json"), &reviews)?;
    Ok(())
}

fn attempt_binding(
    source: &Source,
    level: &LoadedLevel,
    english: &LevelText,
    locale: &str,
) -> Result<attempts::Binding> {
    Ok(attempts::Binding {
        text_id: level.spec.id.clone(),
        page_challenges: None,
        locale: locale.into(),
        source_hash: content_translation::source_hash(english)?,
        level_hash: attempts::hash(&level.spec)?,
        task_hash: content_translation::task_hash()?,
        glossary_hash: attempts::hash(&glossary(source, locale)?)?,
    })
}

/// Validate saved payloads against current authored data before replaying writes.
fn validate_attempts(source: &Source, store: &attempts::Store) -> Result<()> {
    for binding in store.bindings() {
        let level = if binding.text_id.starts_with("reserve-") {
            source.load_reserve(&binding.text_id)?
        } else {
            source.load_translation_level(&binding.text_id)?
        };
        let english = source.text(&level, "en")?;
        if attempt_binding(source, &level, &english, &binding.locale)? != binding {
            return Err(format!(
                "Translation source or policy version changed for {}; its attempts were kept",
                binding.text_id
            )
            .into());
        }
        match &store.record(&binding)?.phase {
            attempts::Phase::Candidate { text } | attempts::Phase::QaUnknown { text } => {
                if !content_translation::valid_text(&level.spec, &english, text)? {
                    return Err("Saved translation candidate is invalid".into());
                }
            }
            attempts::Phase::Accepted { result }
                if !content_translation::proof_matches(
                    &level.spec,
                    &english,
                    locale_value(&binding.locale)?,
                    &glossary(source, &binding.locale)?,
                    &result.text,
                    &result.proof,
                )? =>
            {
                return Err("Saved translation approval is not current".into());
            }
            _ => {}
        }
    }
    Ok(())
}

pub async fn with_clients(
    source: &Source,
    levels: &[LoadedLevel],
    locale: &str,
    chat: &ChatClient,
    jev: &JevClient,
) -> Result<(usize, usize)> {
    let mut store = attempts::Store::open(&source.root)?;
    with_store(source, levels, locale, chat, jev, &mut store).await
}

async fn judge_saved(
    store: &mut attempts::Store,
    binding: &attempts::Binding,
    item: &TranslationInput<'_>,
    locale: Locale,
    terms: &BTreeMap<String, String>,
    jev: &JevClient,
) -> Result<()> {
    if matches!(
        store.record(binding)?.phase,
        attempts::Phase::Candidate { .. }
    ) {
        let text = store.judging(binding)?;
        match content_translation::judge(jev, locale, terms, item, &text).await? {
            content_translation::Judged::Accepted(result) => store.accepted(binding, *result)?,
            content_translation::Judged::Review(reason) => store.reviewed(binding, reason)?,
        }
    }
    Ok(())
}

async fn generate_saved(
    store: &mut attempts::Store,
    bindings: &[attempts::Binding],
    items: &[TranslationInput<'_>],
    locale: Locale,
    terms: &BTreeMap<String, String>,
    chat: &ChatClient,
) -> Result<()> {
    let failures = bindings
        .iter()
        .filter_map(|b| match &store.record(b).ok()?.phase {
            attempts::Phase::Review { reason } => Some((b.text_id.clone(), reason.clone())),
            _ => None,
        })
        .collect();
    store.consume(bindings)?;
    let output = content_translation::generate(chat, locale, terms, items, &failures).await?;
    store.generated(&output.candidates, &output.review, bindings)
}

async fn with_store(
    source: &Source,
    levels: &[LoadedLevel],
    locale: &str,
    chat: &ChatClient,
    jev: &JevClient,
    store: &mut attempts::Store,
) -> Result<(usize, usize)> {
    let value = locale_value(locale)?;
    let terms = glossary(source, locale)?;
    validate_attempts(source, store)?;
    store.finish_publications()?;
    let base = source.content.join("text").join(locale);
    let proofs: Proofs = read_or_empty(&base.join("_qa.json"))?;
    let reviews: Reviews = read_or_empty(&base.join("_review.json"))?;
    let mut pending = Vec::new();
    for level in levels {
        let english = source.text(level, "en")?;
        let current = match (proofs.get(&level.spec.id), source.text(level, locale)) {
            (Some(proof), Ok(text)) => content_translation::proof_matches(
                &level.spec,
                &english,
                value,
                &terms,
                &text,
                proof,
            )?,
            _ => false,
        };
        if current {
            continue;
        }
        let binding = attempt_binding(source, level, &english, locale)?;
        store.ensure(binding.clone(), reviews.get(&level.spec.id))?;
        store.recover(&binding)?;
        if matches!(
            store.record(&binding)?.phase,
            attempts::Phase::Accepted { .. }
        ) {
            return Err("A previously published approval changed outside the attempt store".into());
        }
        pending.push((level, english, binding));
    }
    // A saved candidate has not used a QA dispatch. Finish it before new work.
    for (level, english, binding) in &pending {
        judge_saved(
            store,
            binding,
            &TranslationInput {
                level: &level.spec,
                english,
            },
            value,
            &terms,
            jev,
        )
        .await?;
    }
    let first: Vec<_> = pending
        .iter()
        .filter(|(_, _, b)| {
            matches!(
                store.record(b).map(|r| &r.phase),
                Ok(attempts::Phase::Ready)
            )
        })
        .collect();
    for group in first.chunks(content_translation::MAX_BATCH) {
        let bindings: Vec<_> = group.iter().map(|(_, _, b)| b.clone()).collect();
        let items: Vec<_> = group
            .iter()
            .map(|(level, english, _)| TranslationInput {
                level: &level.spec,
                english,
            })
            .collect();
        generate_saved(store, &bindings, &items, value, &terms, chat).await?;
        for (binding, item) in bindings.iter().zip(&items) {
            judge_saved(store, binding, item, value, &terms, jev).await?;
        }
    }
    for (level, english, binding) in &pending {
        let record = store.record(binding)?;
        if record.consumed == 1 && matches!(record.phase, attempts::Phase::Review { .. }) {
            let item = TranslationInput {
                level: &level.spec,
                english,
            };
            generate_saved(
                store,
                std::slice::from_ref(binding),
                std::slice::from_ref(&item),
                value,
                &terms,
                chat,
            )
            .await?;
            judge_saved(store, binding, &item, value, &terms, jev).await?;
        }
    }
    let accepted = pending
        .iter()
        .filter(|(_, _, b)| {
            matches!(
                store.record(b).map(|r| &r.phase),
                Ok(attempts::Phase::Accepted { .. })
            )
        })
        .count();
    Ok((accepted, pending.len() - accepted))
}

pub async fn configured(source: &Source, levels: &[LoadedLevel], locales: &[&str]) -> Result<()> {
    for locale in locales {
        locale_value(locale)?;
        glossary(source, locale)?;
    }
    let config = Config::from_env()?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(
            config
                .database_url
                .as_ref()
                .ok_or("DATABASE_URL is required")?
                .expose(),
        )
        .await
        .map_err(|_| "The translation cost database is not available")?;
    let redis = cogore_common::redis_conn::Redis::connect(
        redis::Client::open(
            config
                .redis_url
                .as_ref()
                .ok_or("REDIS_URL is required")?
                .expose(),
        )
        .map_err(|_| "The translation cost cache address is not valid")?,
    )
    .await
    .map_err(|_| "The translation cost cache is not available")?;
    let clients = Clients::new(&config, pool.clone(), redis, Arc::new(SystemClock))?
        .ok_or("Translation providers are not configured")?;
    let chat = clients
        .translate
        .as_ref()
        .ok_or("The translate model is not configured")?;
    let jev = clients
        .jev
        .as_ref()
        .ok_or("The translation quality provider is not configured")?;
    let mut review_count = 0;
    let mut store = attempts::Store::open(&source.root)?;
    for locale in locales {
        let (accepted, review) = with_store(source, levels, locale, chat, jev, &mut store).await?;
        println!("{locale}: {accepted} texts passed translation QA; {review} need review.");
        review_count += review;
    }
    pool.close().await;
    if review_count > 0 {
        return Err("Some translations need review. See each locale's _review.json. Their previous text was kept.".into());
    }
    Ok(())
}
