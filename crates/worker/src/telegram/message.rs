use cogore_common::outreach::{Subject, for_subject};
use cogore_db::telegram::Delivery;
use serde_json::{Value, json};

pub(super) struct Request {
    pub method: &'static str,
    pub body: Value,
    pub question: Option<u16>,
}

fn button(text: &str, action: &str) -> Value {
    json!({"text":text,"callback_data":action})
}

fn stop() -> Vec<Value> {
    vec![button("Stop daily questions", "stop")]
}

fn practice() -> Vec<Value> {
    vec![
        json!({"text":"Practice","web_app":{"url":"https://cogore.com/practice"}}),
        json!({"text":"Review cards","url":"https://cogore.com/review"}),
    ]
}

fn quiz(job: &Delivery, target: Value) -> Request {
    let subject = match job.subject.as_deref() {
        Some("ai") => Some(Subject::Ai),
        Some("systems") => Some(Subject::Systems),
        _ => None,
    };
    let q = for_subject(job.day, subject);
    let linked = job.chat > 0 && job.user.is_some();
    let mut keys = vec![vec![json!({"text":"Read the lesson","url":q.url})]];
    if job.chat > 0 && job.hour.is_some() {
        keys.push(stop());
    }
    // No parse mode. All text is plain JSON and never includes chat input.
    let mut body = json!({
        "chat_id":target,"type":"quiz","question":q.prompt,
        "options":q.choices.map(|text|json!({"text":text})),
        "correct_option_ids":[q.correct],"explanation":q.reason,
        "is_anonymous":!linked,"reply_markup":{"inline_keyboard":keys},
    });
    if linked {
        body["protect_content"] = json!(true);
        body["open_period"] = json!(86400);
    }
    Request {
        method: "sendPoll",
        body,
        question: Some(q.id),
    }
}

pub(super) fn render(job: &Delivery) -> Option<Request> {
    let target = if job.chat == 0 {
        json!("@cogore")
    } else {
        json!(job.chat)
    };
    let start_keys = || {
        vec![
            vec![button("Try a question", "quiz")],
            vec![button("Daily questions", "daily")],
            practice(),
        ]
    };
    let (text, keys) = match job.action.as_str() {
        "quiz" | "daily" => return Some(quiz(job, target)),
        "welcome" => (
            "Pick an answer, then tap the lamp to see why. To get a question each day, choose a subject and time.".to_owned(),
            start_keys(),
        ),
        "topics" => (
            "What do you want to practice?".to_owned(),
            vec![
                vec![button("AI engineering", "topic:ai")],
                vec![button("System design", "topic:systems")],
                vec![button("Both", "topic:all")],
            ],
        ),
        "hours" => {
            let subject = job.subject.as_deref()?;
            let keys = (0..6)
                .map(|row| {
                    (row * 4..row * 4 + 4)
                        .map(|h| button(&format!("{h:02}:00"), &format!("at:{subject}:{h}")))
                        .collect()
                })
                .collect();
            let text = "Choose a time in UTC for your daily quiz. Cogore saves your chat ID, subject and time. Use /stop to cancel.";
            (text.to_owned(), keys)
        }
        "confirmed" => (
            format!("You will get one question each day at {:02}:00 UTC.", job.hour?),
            vec![vec![button("Change time", "daily")], stop()],
        ),
        "stopped" => ("Daily questions are off.".to_owned(), vec![]),
        "linked" => (
            "Your private quiz answers now count toward your Cogore progress. Use /unlink to disconnect.".to_owned(),
            start_keys(),
        ),
        "unlinked" => ("Cogore is disconnected. Daily questions are off.".to_owned(), vec![]),
        "invalid" => (
            "This link did not work. If this chat is linked to another account, use /unlink first. Get a new link in Cogore settings.".to_owned(),
            vec![],
        ),
        _ => return None,
    };
    let mut body = json!({"chat_id":target,"text":text});
    if !keys.is_empty() {
        body["reply_markup"] = json!({"inline_keyboard":keys});
    }
    Some(Request {
        method: "sendMessage",
        body,
        question: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;
    use uuid::Uuid;

    fn job(chat: i64) -> Delivery {
        Delivery {
            id: Uuid::now_v7(),
            chat,
            user: None,
            action: "quiz".to_owned(),
            subject: None,
            hour: None,
            day: date!(2027 - 01 - 01),
            attempts: 0,
        }
    }

    #[test]
    fn only_a_linked_private_quiz_tracks_answers() {
        for chat in [0, -234, 123] {
            let payload = render(&job(chat)).unwrap().body;
            assert_eq!(payload["is_anonymous"], true);
            assert_eq!(payload["correct_option_ids"].as_array().unwrap().len(), 1);
            assert!(payload.get("parse_mode").is_none());
            assert_eq!(
                payload["reply_markup"]["inline_keyboard"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        }
        let mut private = job(123);
        private.user = Some(Uuid::now_v7());
        private.hour = Some(9);
        let payload = render(&private).unwrap().body;
        assert_eq!(payload["is_anonymous"], false);
        assert_eq!(payload["protect_content"], true);
        assert_eq!(
            payload["reply_markup"]["inline_keyboard"][1][0]["callback_data"],
            "stop"
        );
    }

    #[test]
    fn every_utc_hour_is_one_tap() {
        let mut private = job(123);
        private.action = "hours".into();
        private.subject = Some("systems".into());
        let body = render(&private).unwrap().body;
        let keys = body["reply_markup"]["inline_keyboard"].as_array().unwrap();
        for h in 0..24 {
            assert_eq!(
                keys[h / 4][h % 4]["callback_data"],
                format!("at:systems:{h}")
            );
        }
    }
}
