use super::{db, estimate, quiz, streak};
use cogore_common::{
    discord::{self as server, LETTERS, Page, plain},
    outreach::{self, Question, Subject},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration};

/// Only the person who acted sees it, and links show no preview.
const PRIVATE: u8 = 64 | 4;

pub(super) fn private(content: impl Into<String>) -> Value {
    private_with(content, json!([]))
}

pub(super) fn private_with(content: impl Into<String>, components: Value) -> Value {
    json!({"type": 4, "data": {
        "content": content.into(), "components": components, "flags": PRIVATE,
        "allowed_mentions": {"parse": []},
    }})
}

pub(super) fn button(label: &str, action: &str) -> Value {
    json!({"type": 2, "style": 2, "label": label, "custom_id": action})
}

pub(super) fn row(buttons: Vec<Value>) -> Value {
    json!({"type": 1, "components": buttons})
}

pub(super) struct Call<'a> {
    pub pool: &'a PgPool,
    pub id: i64,
    pub member: i64,
    pub day: Date,
}

pub(super) async fn reply(pool: &PgPool, body: &Value, day: Date) -> db::Result<Value> {
    let number = |value: &Value| value.as_str().and_then(|id| id.parse::<i64>().ok());
    let user = number(&body["member"]["user"]["id"]).or_else(|| number(&body["user"]["id"]));
    let (Some(id), Some(member)) = (number(&body["id"]), user) else {
        return Ok(old());
    };
    let call = Call {
        pool,
        id,
        member,
        day,
    };
    let data = &body["data"];
    match body["type"].as_u64() {
        Some(2) => command(&call, data).await,
        Some(3) => press(&call, data["custom_id"].as_str().unwrap_or_default()).await,
        Some(4) => Ok(suggest(data)),
        Some(5) => estimate::submit(&call, data).await,
        _ => Ok(old()),
    }
}

fn old() -> Value {
    private("This button no longer works. Run the command again.")
}

fn option<'a>(data: &'a Value, name: &str) -> &'a Value {
    data["options"]
        .as_array()
        .and_then(|options| options.iter().find(|option| option["name"] == name))
        .map_or(&Value::Null, |option| &option["value"])
}

fn subject(data: &Value) -> Option<Subject> {
    match option(data, "subject").as_str() {
        Some("ai") => Some(Subject::Ai),
        Some("systems") => Some(Subject::Systems),
        _ => None,
    }
}

/// Questions of past days, so a command does not show the next daily question.
fn past(call: &Call<'_>, subject: Option<&Subject>, count: i64) -> Vec<Question> {
    // The low bits of a Discord ID count requests, the bits above 22 are the time.
    let start = 1 + ((call.id >> 22) ^ call.id).rem_euclid(300);
    (0..count)
        .map(|i| outreach::for_subject(call.day - Duration::days(start + i), subject.cloned()))
        .collect()
}

async fn command(call: &Call<'_>, data: &Value) -> db::Result<Value> {
    Ok(match data["name"].as_str() {
        Some("question") => {
            let question = past(call, subject(data).as_ref(), 1).remove(0);
            json!({"type": 4, "data": server::question(&question)})
        }
        Some("estimate") => estimate::ask(call.day),
        Some("lab") => share("labs", &server::catalog().labs, data),
        Some("lesson") => share("lessons", &server::catalog().lessons, data),
        Some("streak") => streak::show(call).await?,
        Some("quiz") => {
            let count = option(data, "questions").as_i64().unwrap_or(5).clamp(3, 10);
            quiz::start(call, &past(call, subject(data).as_ref(), count)).await?
        }
        _ => private("This command does not exist any more."),
    })
}

async fn press(call: &Call<'_>, action: &str) -> db::Result<Value> {
    let parts: Vec<&str> = action.split(':').collect();
    match parts[..] {
        ["q", question, choice] => {
            let found = question.parse().ok().and_then(outreach::question);
            match (found, choice.parse::<usize>()) {
                (Some(question), Ok(choice)) if choice < LETTERS.len() => {
                    answer(call, &question, choice).await
                }
                _ => Ok(old()),
            }
        }
        ["e", day] => Ok(estimate::form(day).unwrap_or_else(old)),
        ["s", day] => Ok(estimate::solution(day).unwrap_or_else(old)),
        ["z", id, position, action] => match (id.parse(), position.parse()) {
            (Ok(id), Ok(position)) => quiz::press(call, id, position, action).await,
            _ => Ok(old()),
        },
        ["unlink"] => streak::disconnect(call).await,
        _ => Ok(old()),
    }
}

async fn answer(call: &Call<'_>, question: &Question, choice: usize) -> db::Result<Value> {
    let right = choice == question.correct;
    let earned = db::credit(call.pool, call.member, call.day, question.id, right).await?;
    let result = match (right, earned) {
        (true, true) => "Right, and 10 XP for your account.".to_owned(),
        (true, false) => "Right.".to_owned(),
        _ => format!("Not this time. The answer is {}.", solution(question)),
    };
    Ok(private(format!(
        "{result}\n\n{}\n\nRead more: {}",
        plain(&question.reason),
        question.url
    )))
}

pub(super) fn solution(question: &Question) -> String {
    format!(
        "**{}: {}**",
        LETTERS[question.correct],
        plain(&question.choices[question.correct])
    )
}

/// Best matches first: an exact ID, the start of the title, the title, then the summary.
fn search<'a>(pages: &'a [Page], text: &str) -> Vec<&'a Page> {
    let text = text.trim().to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut found: Vec<(u8, &Page)> = pages
        .iter()
        .filter_map(|page| {
            let title = page.title.to_lowercase();
            let all = |source: &str| words.iter().all(|word| source.contains(word));
            let rank = if page.id == text {
                0
            } else if title.starts_with(&text) {
                1
            } else if all(&title) {
                2
            } else if all(&format!("{title} {}", page.summary.to_lowercase())) {
                3
            } else {
                return None;
            };
            Some((rank, page))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, page)| page).collect()
}

fn suggest(data: &Value) -> Value {
    let pages = match data["name"].as_str() {
        Some("lab") => &server::catalog().labs,
        _ => &server::catalog().lessons,
    };
    let text = option(data, "name").as_str().unwrap_or_default();
    let choices: Vec<_> = search(pages, text)
        .into_iter()
        .take(25)
        .map(|page| {
            let name: String = page.title.chars().take(100).collect();
            json!({"name": name, "value": page.id})
        })
        .collect();
    json!({"type": 8, "data": {"choices": choices}})
}

/// Discord adds the title and the picture of the page to its address.
fn share(folder: &str, pages: &[Page], data: &Value) -> Value {
    let text = option(data, "name").as_str().unwrap_or_default();
    match search(pages, text).first() {
        Some(page) => json!({"type": 4, "data": {
            "content": format!("https://cogore.com/{folder}/{}", page.id),
            "allowed_mentions": {"parse": []},
        }}),
        None => private(format!(
            "Nothing matches that. Browse them all at https://cogore.com/{folder}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_puts_the_closest_title_first() {
        let lessons = &server::catalog().lessons;
        assert_eq!(search(lessons, "scaling-laws")[0].id, "scaling-laws");
        let first = &lessons[5];
        assert_eq!(search(lessons, &first.title.to_uppercase())[0].id, first.id);
        assert!(search(lessons, "zzzz").is_empty());
        let all = suggest(&json!({"name": "lab", "options": [{"name": "name", "value": ""}]}));
        assert_eq!(all["data"]["choices"].as_array().unwrap().len(), 25);
    }
}
