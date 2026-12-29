use cogore_auth::crypto;
use cogore_common::outreach::question;
use cogore_db::{
    outreach::{Source, record_answer},
    telegram as db,
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

#[derive(PartialEq, Eq)]
enum Action<'a> {
    Start,
    Link(&'a str),
    Quiz,
    Topics,
    Hours(&'a str),
    Daily(&'a str, i16),
    Stop,
    Unlink,
    Block,
    Vote(&'a str, usize),
}

fn command(text: &str, private: bool) -> Option<Action<'_>> {
    let mut parts = text.split_ascii_whitespace();
    let name = parts.next()?;
    let name = match name.split_once('@') {
        Some((cmd, bot)) if bot.eq_ignore_ascii_case("cogore_bot") => cmd,
        Some(_) => return None,
        None => name,
    };
    match name {
        "/quiz" => Some(Action::Quiz),
        _ if !private => None,
        "/start" => match parts.next() {
            Some("quiz") => Some(Action::Quiz),
            Some(arg) => arg.strip_prefix("link_").map(Action::Link),
            None => Some(Action::Start),
        },
        "/daily" => Some(Action::Topics),
        "/stop" => Some(Action::Stop),
        "/unlink" => Some(Action::Unlink),
        _ => None,
    }
}

fn callback(text: &str) -> Option<Action<'_>> {
    let mut parts = text.split(':');
    match (parts.next()?, parts.next(), parts.next(), parts.next()) {
        ("stop", None, None, None) => Some(Action::Stop),
        ("daily", None, None, None) => Some(Action::Topics),
        ("quiz", None, None, None) => Some(Action::Quiz),
        ("topic", Some(topic @ ("ai" | "systems" | "all")), None, None) => {
            Some(Action::Hours(topic))
        }
        ("at", Some(topic @ ("ai" | "systems" | "all")), Some(raw), None) => {
            let hour = raw.parse::<u8>().ok()?;
            (hour < 24).then_some(Action::Daily(topic, i16::from(hour)))
        }
        _ => None,
    }
}

fn parse(update: &Value) -> Option<(i64, Action<'_>)> {
    if let Some(answer) = update.get("poll_answer") {
        let voter = answer["user"]["id"].as_i64().filter(|v| *v > 0)?;
        let poll = answer["poll_id"]
            .as_str()
            .filter(|v| v.len() <= 128 && !v.contains('\0'))?;
        let [index] = answer["option_ids"].as_array()?.as_slice() else {
            return None;
        };
        let option = index.as_u64().filter(|i| *i < 3)?;
        return Some((voter, Action::Vote(poll, option as usize)));
    }
    if let Some(member) = update.get("my_chat_member") {
        let chat = member["chat"]["id"].as_i64().filter(|v| *v != 0)?;
        return matches!(
            member["new_chat_member"]["status"].as_str()?,
            "kicked" | "left"
        )
        .then_some((chat, Action::Block));
    }
    let query = update.get("callback_query");
    let message = &query.unwrap_or(update)["message"];
    let chat = message["chat"]["id"].as_i64()?;
    let sender = &query.unwrap_or(message)["from"];
    if sender["is_bot"] == true {
        return None;
    }
    let private = match message["chat"]["type"].as_str()? {
        "private" if chat > 0 && sender["id"].as_i64() == Some(chat) => true,
        "group" | "supergroup" if chat < 0 && query.is_none() => false,
        _ => return None,
    };
    let action = match query {
        Some(query) => callback(query["data"].as_str()?)?,
        None => command(message["text"].as_str()?, private)?,
    };
    Some((chat, action))
}

pub(super) async fn apply(pool: &PgPool, number: i64, update: &Value) -> db::Result<Value> {
    let Some((chat, action)) = parse(update) else {
        return Ok(json!({}));
    };
    let mut tx = pool.begin().await?;
    if db::begin_update(&mut tx, number).await? {
        handle(&mut tx, chat, action).await?;
    }
    tx.commit().await?;
    if let Some(id) = update["callback_query"]["id"].as_str() {
        return Ok(json!({"method":"answerCallbackQuery","callback_query_id":id}));
    }
    Ok(json!({}))
}

async fn handle(db: &mut PgConnection, chat: i64, action: Action<'_>) -> db::Result<()> {
    if let Action::Vote(poll, selected) = action {
        if let Some((user, id, day)) = db::answer(db, poll, chat).await?
            && let Ok(id) = u16::try_from(id)
            && let Some(q) = question(id)
        {
            record_answer(db, user, day, Source::Telegram, id, selected == q.correct).await?;
        }
        return Ok(());
    }
    if action == Action::Block || action == Action::Unlink {
        db::forget(db, chat).await?;
        if action == Action::Block {
            return Ok(());
        }
    }
    db::touch(db, chat).await?;
    let reply = match action {
        Action::Start => "welcome",
        Action::Quiz => "quiz",
        Action::Topics => "topics",
        Action::Hours(topic) => return db::reply(db, chat, "hours", Some(topic)).await,
        Action::Daily(topic, hour) => {
            db::schedule(db, chat, Some((topic, hour))).await?;
            "confirmed"
        }
        Action::Stop => {
            db::schedule(db, chat, None).await?;
            "stopped"
        }
        Action::Unlink => "unlinked",
        Action::Link(token) => {
            if token.len() == 43 && db::connect(db, chat, &crypto::digest(token.as_bytes())).await?
            {
                "linked"
            } else {
                "invalid"
            }
        }
        Action::Vote(..) | Action::Block => unreachable!(),
    };
    db::reply(db, chat, reply, None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_can_only_request_an_anonymous_quiz() {
        assert!(command("/quiz@cogore_bot", false) == Some(Action::Quiz));
        for text in [
            "/daily",
            "/start link_fake",
            "/stop",
            "/unlink",
            "/quiz@someone_else",
        ] {
            assert!(command(text, false).is_none());
        }
        assert!(parse(&json!({"message":{"chat":{"id":7,"type":"private"},"from":{"id":8},"text":"/start link_fake"}})).is_none());
    }

    #[test]
    fn only_an_explicit_hour_enables_messages() {
        assert!(command("/start", true) == Some(Action::Start));
        assert!(callback("topic:ai") == Some(Action::Hours("ai")));
        assert!(callback("at:systems:0") == Some(Action::Daily("systems", 0)));
        assert!(callback("at:all:23") == Some(Action::Daily("all", 23)));
        for forged in [
            "at:systems:24",
            "at:ai:-1",
            "at:unknown:1",
            "at:ai:0:x",
            "stop:x",
        ] {
            assert!(callback(forged).is_none());
        }
    }

    #[test]
    fn ignores_retractions_and_votes_without_a_person() {
        for options in [json!([]), json!([0, 1]), json!([4])] {
            assert!(
                parse(&json!({"poll_answer":{"poll_id":"p","user":{"id":1},"option_ids":options}}))
                    .is_none()
            );
        }
        assert!(
            parse(&json!({"poll_answer":{"poll_id":"p","voter_chat":{"id":1},"option_ids":[0]}}))
                .is_none()
        );
        assert!(
            parse(
                &json!({"my_chat_member":{"chat":{"id":1},"new_chat_member":{"status":"kicked"}}})
            ) == Some((1, Action::Block))
        );
    }
}
