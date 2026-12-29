use cogore_common::{discord as server, outreach};
use serde_json::{Value, json};
use time::Date;

pub(super) fn commands() -> Value {
    let subject = json!({
        "type": 3, "name": "subject", "description": "Leave this empty for both",
        "choices": [
            {"name": "Training and serving models", "value": "ai"},
            {"name": "System design", "value": "systems"},
        ],
    });
    let search = |what: &str| {
        json!([{
            "type": 3, "name": "name", "description": format!("Type a word from the title of the {what}"),
            "required": true, "autocomplete": true, "max_length": 100,
        }])
    };
    json!([
        {"name": "question", "description": "Get one question and see the reason for the answer", "options": [subject]},
        {"name": "estimate", "description": "Work out today's number. Only you see your answer"},
        {"name": "lab", "description": "Find an interactive lab and share it here", "options": search("lab")},
        {"name": "lesson", "description": "Find a lesson and share it here", "options": search("lesson")},
        {"name": "streak", "description": "See your streak and XP. Only you see it"},
        {"name": "quiz", "description": "Run a quiz for this channel and keep score", "options": [
            {"type": 4, "name": "questions", "description": "From 3 to 10. The default is 5", "min_value": 3, "max_value": 10},
            subject,
        ]},
    ])
}

pub(super) fn thread(day: Date) -> String {
    format!("{} {}", day.month(), day.day())
}

pub(super) fn daily(day: Date) -> String {
    let question = outreach::daily(day);
    let mut body = server::question(&question);
    let text = body["content"].as_str().unwrap_or_default();
    body["content"] = json!(format!("<@&{}>\n{text}", server::DAILY_ROLE));
    body["allowed_mentions"] = json!({"roles": [server::DAILY_ROLE]});
    body.to_string()
}

/// `kind/id` of everything that the server can announce.
pub(super) fn items() -> Vec<String> {
    let catalog = server::catalog();
    let lessons = catalog.lessons.iter().map(|p| format!("lessons/{}", p.id));
    let labs = catalog.labs.iter().map(|p| format!("labs/{}", p.id));
    lessons
        .chain(labs)
        .chain([format!("release/{}", env!("CARGO_PKG_VERSION"))])
        .collect()
}

const SHOWN: usize = 10;

pub(super) fn news(new: &[String]) -> String {
    let catalog = server::catalog();
    let mut text = Vec::new();
    if let Some(version) = new.iter().find_map(|item| item.strip_prefix("release/")) {
        text.push(format!(
            "Cogore {version} is out. Read what changed: https://github.com/loruorg/cogore/releases/tag/v{version}"
        ));
    }
    for (pages, folder, one, many) in [
        (&catalog.lessons, "lessons", "New lesson", "New lessons"),
        (&catalog.labs, "labs", "New lab", "New labs"),
    ] {
        let found: Vec<_> = pages
            .iter()
            .filter(|page| new.contains(&format!("{folder}/{}", page.id)))
            .collect();
        if found.is_empty() {
            continue;
        }
        let mut lines = vec![format!("**{}**", if found.len() == 1 { one } else { many })];
        lines.extend(found.iter().take(SHOWN).map(|page| {
            format!(
                "- [{}](<https://cogore.com/{folder}/{}>)",
                server::plain(&page.title),
                page.id
            )
        }));
        if found.len() > SHOWN {
            lines.push(format!(
                "- {} more at <https://cogore.com/{folder}>",
                found.len() - SHOWN
            ));
        }
        text.push(lines.join("\n"));
    }
    json!({"content": text.join("\n\n"), "allowed_mentions": {"parse": []}}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn content(body: &str) -> String {
        let body: Value = serde_json::from_str(body).unwrap();
        body["content"].as_str().unwrap().to_owned()
    }

    #[test]
    fn a_year_of_daily_posts_fits_the_limits_of_discord() {
        for offset in 0..366 {
            let body = daily(date!(2027 - 01 - 01) + time::Duration::days(offset));
            assert!(content(&body).chars().count() <= 2000);
        }
    }

    #[test]
    fn many_new_pages_fit_in_one_post() {
        let text = content(&news(&items()));
        assert!(text.chars().count() <= 2000, "{}", text.chars().count());
        assert!(text.contains("New lessons") && text.contains("New labs"));
        assert!(text.contains(" more at <https://cogore.com/lessons>"));
    }

    #[test]
    fn command_descriptions_fit() {
        for command in commands().as_array().unwrap() {
            assert!(command["description"].as_str().unwrap().len() <= 100);
        }
    }
}
