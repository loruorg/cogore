use super::*;
use cogore_llm::jev::{Gate, assess_share, task};

pub async fn moderate(
    state: &AppState,
    proposed: Option<&str>,
    fallback: &str,
    id: &RequestId,
) -> Result<(String, ShareTitleStatus, Option<Value>), Failure> {
    let Some(title) = proposed else {
        return Ok((fallback.into(), ShareTitleStatus::Approved, None));
    };
    if title.trim().is_empty()
        || title.trim() != title
        || title.chars().count() > 60
        || title.chars().any(cogore_render::card::forbidden_text_char)
    {
        return Err(invalid(
            "A share title must have 1 to 60 characters and no control characters.",
            id,
        ));
    }
    if title == fallback {
        return Ok((fallback.into(), ShareTitleStatus::Approved, None));
    }
    // The local filter runs first. A title with personal data or an
    // account name stays in this service and waits for a local review.
    let subject = crate::handlers::moderation::jev_subject(pool(state, id)?, title)
        .await
        .map_err(|_| unavailable(id))?;
    let private = subject.is_none();
    let assessed = if let Some(text) = subject
        && let Some(jev) = state.llm.as_ref().and_then(|clients| clients.jev.as_ref())
    {
        match jev
            .decide_for(
                "share.title",
                json!({"title":text,"caption":"","labels":[]}),
                task("share_text_moderation")
                    .expect("embedded task")
                    .questions,
            )
            .await
        {
            Ok(decisions) => assess_share(&decisions).ok(),
            Err(_) => None,
        }
    } else {
        None
    };
    let gate = assessed
        .as_ref()
        .map(|value| value.gate)
        .unwrap_or(Gate::Review);
    if gate == Gate::Pass {
        return Ok((title.into(), ShareTitleStatus::Approved, None));
    }
    let status = if gate == Gate::Reject {
        ShareTitleStatus::Blocked
    } else {
        ShareTitleStatus::Held
    };
    Ok((
        fallback.into(),
        status,
        Some(json!({"proposed":{"title":title},"assessment":assessed,"private":private})),
    ))
}
