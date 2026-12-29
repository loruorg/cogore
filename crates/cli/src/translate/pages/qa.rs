//! Durable QA for authored page candidates. No paid request is made during build.
use super::*;
use cogore_llm::{JevClient, content_translation::TranslationReview};

pub async fn with_client(
    source: &Source,
    inputs: &Inputs,
    ids: &[String],
    locale: &str,
    jev: &JevClient,
) -> Result<(usize, usize)> {
    let locale_value = locale_value(locale)?;
    let terms = glossary(source, locale)?;
    let english = inputs.pages(Locale::En, ids)?;
    let local = inputs.pages(locale_value, ids)?;
    let mut store = attempts::PageStore::open(&inputs.root)?;
    // A saved page payload is a full immutable candidate. Recheck it before replay.
    for binding in store.bindings() {
        let saved_locale = locale_value_from(&binding.locale)?;
        let saved_ids = binding
            .page_challenges
            .as_ref()
            .ok_or("Saved page challenge scope is absent")?;
        let source_page = inputs
            .pages(Locale::En, saved_ids)?
            .remove(&binding.text_id)
            .ok_or("Saved page source is absent")?;
        let saved_terms = glossary(source, &binding.locale)?;
        if inputs.binding(&source_page, saved_locale, &saved_terms)? != binding {
            return Err("Saved page source or policy changed; its attempts were kept".into());
        }
        match &store.record(&binding)?.phase {
            attempts::Phase::Candidate { text } | attempts::Phase::QaUnknown { text }
                if !authored_page::valid_text(&source_page, text)? =>
            {
                return Err("Saved page candidate is invalid".into());
            }
            attempts::Phase::Accepted { result }
                if !authored_page::proof_matches(
                    &source_page,
                    saved_locale,
                    &saved_terms,
                    &result.text,
                    &result.proof,
                )? =>
            {
                return Err("Saved page approval is invalid".into());
            }
            _ => {}
        }
    }
    store.finish_publications()?;
    let reviews: BTreeMap<String, TranslationReview> = read_or_empty(
        &inputs
            .root
            .join("packages/content/text")
            .join(locale)
            .join("_review.json"),
    )?;
    let mut accepted = 0;
    let mut review = 0;
    for (id, source_page) in &english {
        let text = &local[id];
        if inputs
            .proof(locale_value, source_page, text, &terms)
            .is_ok()
        {
            accepted += 1;
            continue;
        }
        if !authored_page::valid_text(source_page, text)? {
            return Err("Page translation is incomplete or its placeholders changed".into());
        }
        let binding = inputs.binding(source_page, locale_value, &terms)?;
        store.ensure(binding.clone(), reviews.get(id))?;
        store.recover(&binding)?;
        if matches!(
            store.record(&binding)?.phase,
            attempts::Phase::Accepted { .. }
        ) {
            return Err("A published page approval changed outside its attempt store".into());
        }
        {
            let record = store.record(&binding)?;
            if matches!(
                record.phase,
                attempts::Phase::Ready | attempts::Phase::Review { .. }
            ) {
                if record.consumed >= 2 {
                    review += 1;
                    continue;
                }
                store.consume(std::slice::from_ref(&binding))?;
                store.generated(
                    &[(id.clone(), text.clone())].into(),
                    &BTreeMap::new(),
                    std::slice::from_ref(&binding),
                )?;
            }
            let candidate = store.judging(&binding)?;
            match authored_page::judge(jev, locale_value, &terms, source_page, &candidate).await? {
                authored_page::Judged::Accepted(result) => {
                    store.accepted(&binding, *result)?;
                    accepted += 1;
                }
                authored_page::Judged::Review(reason) => {
                    store.reviewed(&binding, reason)?;
                    review += 1;
                }
            }
        }
    }
    Ok((accepted, review))
}
fn locale_value_from(value: &str) -> Result<Locale> {
    super::locale_value(value)
}

/// Check current hand-authored candidates. A review leaves one retry for a corrected
/// candidate on a later explicit command. It does not spend that retry at once.
pub async fn configured(
    source: &Source,
    inputs: &Inputs,
    ids: &[String],
    locales: &[&str],
) -> Result<()> {
    use cogore_common::{clock::SystemClock, config::Config};
    use cogore_llm::configured::Clients;
    use std::sync::Arc;
    // Local validation precedes provider setup and any request.
    let english = inputs.pages(Locale::En, ids)?;
    for locale in locales {
        let local = inputs.pages(super::locale_value(locale)?, ids)?;
        for (id, text) in &local {
            if !authored_page::valid_text(&english[id], text)? {
                return Err("Page QA needs complete current authored translations".into());
            }
        }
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
        .map_err(|_| "The page QA cost database is not available")?;
    let redis = cogore_common::redis_conn::Redis::connect(
        redis::Client::open(
            config
                .redis_url
                .as_ref()
                .ok_or("REDIS_URL is required")?
                .expose(),
        )
        .map_err(|_| "The page QA cost cache address is not valid")?,
    )
    .await
    .map_err(|_| "The page QA cost cache is not available")?;
    let clients = Clients::new(&config, pool.clone(), redis, Arc::new(SystemClock))?
        .ok_or("Page QA providers are not configured")?;
    let jev = clients
        .jev
        .as_ref()
        .ok_or("The page QA provider is not configured")?;
    let mut reviews = 0;
    for locale in locales {
        let (accepted, review) = with_client(source, inputs, ids, locale, jev).await?;
        println!("{locale}: {accepted} page texts passed QA; {review} need review.");
        reviews += review;
    }
    pool.close().await;
    if reviews > 0 {
        return Err("Some page texts need review. Their previous proofs were kept.".into());
    }
    Ok(())
}
