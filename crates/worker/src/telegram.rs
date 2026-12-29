//! Telegram accepts no client idempotency key for sendPoll. Reserve before sending
//! and retry only if the service rejected the request or the connection failed.
mod message;

use cogore_common::config::Secret;
use cogore_db::telegram::{self as db, Delivery};
use reqwest::{Client, redirect::Policy};
use serde::Deserialize;
use sqlx::PgPool;
use std::time::{Duration, Instant};
use time::OffsetDateTime;
use tokio::sync::watch;

#[derive(Deserialize)]
struct Reply {
    ok: bool,
    error_code: Option<u16>,
    parameters: Option<Parameters>,
    result: Option<Sent>,
}
#[derive(Deserialize)]
struct Parameters {
    retry_after: Option<i32>,
}
#[derive(Deserialize)]
struct Sent {
    poll: Option<Poll>,
}
#[derive(Deserialize)]
struct Poll {
    id: String,
}

enum Outcome {
    Sent(Option<String>),
    Blocked,
    Retry(i32, bool),
    Unknown,
    Rejected,
}

fn outcome(reply: Reply, backoff: i32) -> Outcome {
    if reply.ok {
        return Outcome::Sent(reply.result.and_then(|r| r.poll).map(|poll| poll.id));
    }
    match reply.error_code {
        Some(403) => Outcome::Blocked,
        Some(429) => Outcome::Retry(
            reply
                .parameters
                .and_then(|p| p.retry_after)
                .unwrap_or(backoff)
                .max(1),
            true,
        ),
        Some(500..=599) => Outcome::Retry(backoff, false),
        _ => Outcome::Rejected,
    }
}

async fn send(client: &Client, pool: &PgPool, token: &Secret, job: &Delivery) -> db::Result<()> {
    let Some(request) = message::render(job) else {
        tracing::warn!(id=%job.id, "Invalid Telegram action. Check the queue schema.");
        return Ok(());
    };
    let backoff = 2_i32.pow(job.attempts as u32 + 1);
    let url = format!(
        "https://api.telegram.org/bot{}/{}",
        token.expose(),
        request.method
    );
    // reqwest errors contain the full request URL. Never pass one to tracing.
    let result = match client.post(url).json(&request.body).send().await {
        Err(e) if e.is_connect() => Outcome::Retry(backoff, false),
        Err(_) => Outcome::Unknown,
        Ok(response) => match response.json::<Reply>().await {
            Ok(reply) => outcome(reply, backoff),
            Err(_) => Outcome::Unknown,
        },
    };
    match result {
        Outcome::Sent(Some(id)) if job.user.is_some() => {
            if let Some(question) = request.question {
                db::remember_poll(pool, job, &id, question).await?;
            }
        }
        Outcome::Sent(_) => {}
        Outcome::Retry(seconds, global) => db::retry(pool, job, seconds, global).await?,
        Outcome::Blocked if job.chat != 0 => {
            db::forget(&mut *pool.acquire().await?, job.chat).await?
        }
        Outcome::Blocked | Outcome::Rejected => {
            tracing::warn!(id=%job.id,"Telegram refused a message. Check the bot and channel permissions.")
        }
        Outcome::Unknown => {
            tracing::warn!(id=%job.id,"Telegram delivery is unconfirmed. Check the service before sending again.")
        }
    }
    Ok(())
}

pub async fn run(pool: PgPool, token: Option<Secret>, mut stop: watch::Receiver<bool>) {
    let Ok(client) = Client::builder()
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .build()
    else {
        tracing::error!("Cannot start Telegram. Check the TLS configuration.");
        return;
    };
    let mut next = Instant::now();
    while !*stop.borrow() {
        if Instant::now() >= next {
            if db::purge(&pool).await.is_err() {
                tracing::warn!("Cannot clear expired Telegram data. Check Postgres.");
            }
            if token.is_some() && db::tick(&pool, OffsetDateTime::now_utc()).await.is_err() {
                tracing::warn!("Cannot schedule Telegram messages. Check Postgres.");
            }
            next = Instant::now() + Duration::from_secs(30);
        }
        let Some(token) = token.as_ref() else {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(30)) => continue,
                _ = stop.changed() => break,
            }
        };
        let pause = match db::claim(&pool).await {
            Ok(Some(job)) => {
                if send(&client, &pool, token, &job).await.is_err() {
                    tracing::warn!(id=%job.id,"Cannot save Telegram delivery. Check Postgres.");
                }
                Duration::from_millis(50)
            }
            Ok(None) => Duration::from_millis(500),
            Err(_) => {
                tracing::warn!("Cannot read the Telegram queue. Check Postgres.");
                Duration::from_secs(5)
            }
        };
        tokio::select! {
            _=tokio::time::sleep(pause)=>{},
            _=stop.changed()=>break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn honors_flood_control_and_removes_blocked_chats() {
        let result = |data| outcome(serde_json::from_value(data).unwrap(), 4);
        assert!(matches!(
            result(json!({"ok":false,"error_code":429,"parameters":{"retry_after":81}})),
            Outcome::Retry(81, true)
        ));
        assert!(matches!(
            result(json!({"ok":false,"error_code":503})),
            Outcome::Retry(4, false)
        ));
        assert!(matches!(
            result(json!({"ok":false,"error_code":403})),
            Outcome::Blocked
        ));
        assert!(
            matches!(result(json!({"ok":true,"result":{"poll":{"id":"123"}}})),Outcome::Sent(Some(id)) if id=="123")
        );
    }
}
