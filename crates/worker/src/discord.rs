//! The daily question, the news post and the path roles of the Discord server.
mod message;

use cogore_common::{config::Secret, discord as server};
use cogore_db::discord as db;
use reqwest::{Client, Method, StatusCode, header, redirect::Policy};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;
use time::OffsetDateTime;
use tokio::sync::watch;

const DAILY_HOUR: u8 = 9;
/// Late in the day, so the site of the same release is online.
const NEWS_HOUR: u8 = 15;
const ATTEMPTS: i16 = 5;

#[derive(Debug)]
enum Fault {
    Limited(f64),
    Down,
    Refused(StatusCode),
}

struct Bot {
    client: Client,
    token: Secret,
}

impl Bot {
    async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value, Fault> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", server::API))
            .header(
                header::AUTHORIZATION,
                format!("Bot {}", self.token.expose()),
            );
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|_| Fault::Down)?;
        let status = response.status();
        let reply: Value = response.json().await.unwrap_or_default();
        fault(status, &reply).map_or(Ok(reply), Err)
    }
}

fn fault(status: StatusCode, reply: &Value) -> Option<Fault> {
    if status.is_success() {
        None
    } else if status == StatusCode::TOO_MANY_REQUESTS {
        Some(Fault::Limited(
            reply["retry_after"]
                .as_f64()
                .unwrap_or(5.0)
                .clamp(1.0, 3600.0),
        ))
    } else if status.is_server_error() {
        Some(Fault::Down)
    } else {
        Some(Fault::Refused(status))
    }
}

/// The commands and the address of the API follow each release.
async fn register(bot: &Bot, api_url: &str) -> Result<(), Fault> {
    let path = format!(
        "/applications/{}/guilds/{}/commands",
        server::APP,
        server::GUILD
    );
    bot.call(Method::PUT, &path, Some(&message::commands()))
        .await?;
    // Discord calls the address before it accepts it, so the API must be online.
    let address =
        json!({"interactions_endpoint_url": format!("{api_url}/v1/discord/interactions")});
    bot.call(Method::PATCH, "/applications/@me", Some(&address))
        .await?;
    Ok(())
}

async fn plan(pool: &PgPool, now: OffsetDateTime) -> db::Result<()> {
    db::cleanup(pool).await?;
    if now.hour() >= DAILY_HOUR {
        db::plan_daily(pool, now.date(), &message::daily(now.date())).await?;
    }
    if now.hour() >= NEWS_HOUR {
        db::plan_news(pool, now.date(), &message::items(), message::news).await?;
    }
    Ok(())
}

async fn publish(bot: &Bot, pool: &PgPool) -> db::Result<bool> {
    let Some(post) = db::claim_post(pool).await? else {
        return Ok(false);
    };
    let channel = if post.kind == "daily" {
        server::DAILY_CHANNEL
    } else {
        server::NEWS_CHANNEL
    };
    let Ok(mut body) = serde_json::from_str::<Value>(&post.body) else {
        tracing::error!(kind=%post.kind,"Invalid Discord post. Check the message format.");
        db::finish_post(pool, &post, None).await?;
        return Ok(true);
    };
    body["nonce"] = json!(format!("{}-{}", post.kind, post.day));
    body["enforce_nonce"] = json!(true);
    let sent = bot
        .call(
            Method::POST,
            &format!("/channels/{channel}/messages"),
            Some(&body),
        )
        .await;
    let retry = match sent {
        Ok(message) => {
            if post.kind == "daily"
                && let Some(id) = message["id"].as_str()
            {
                let thread =
                    json!({"name": message::thread(post.day), "auto_archive_duration": 1440});
                let path = format!("/channels/{channel}/messages/{id}/threads");
                if bot.call(Method::POST, &path, Some(&thread)).await.is_err() {
                    tracing::warn!("Cannot open the thread of the daily question.");
                }
            }
            None
        }
        Err(Fault::Limited(seconds)) => Some(seconds),
        Err(Fault::Down) if post.attempts < ATTEMPTS => Some(f64::from(post.attempts) * 10.0),
        Err(error) => {
            tracing::warn!(kind=%post.kind,?error,"Cannot send the Discord post. Check the bot and its channel permissions.");
            None
        }
    };
    db::finish_post(pool, &post, retry).await?;
    Ok(true)
}

async fn change_role(bot: &Bot, pool: &PgPool) -> db::Result<bool> {
    let Some(change) = db::claim_role(pool).await? else {
        return Ok(false);
    };
    let steps = [
        (Method::DELETE, change.old.as_deref()),
        (Method::PUT, change.path.as_deref()),
    ];
    for (method, path) in steps {
        let Some(role) = path.and_then(server::role) else {
            continue;
        };
        let address = format!(
            "/guilds/{}/members/{}/roles/{role}",
            server::GUILD,
            change.discord
        );
        match bot.call(method, &address, None).await {
            Ok(_) => {}
            Err(Fault::Refused(status)) => {
                if status != StatusCode::NOT_FOUND {
                    tracing::warn!(user=%change.user,%status,"Cannot change a Discord role. Check the bot permissions.");
                }
                db::role_later(pool, &change).await?;
                return Ok(true);
            }
            // The claim expires in 5 minutes, then the change runs again.
            Err(Fault::Limited(_) | Fault::Down) => return Ok(false),
        }
    }
    db::role_changed(pool, &change).await?;
    Ok(true)
}

pub async fn run(
    pool: PgPool,
    token: Option<Secret>,
    api_url: String,
    mut stop: watch::Receiver<bool>,
) {
    let Some(token) = token else { return };
    let Ok(client) = Client::builder()
        .user_agent("DiscordBot (https://cogore.com, 1.0)")
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .build()
    else {
        tracing::error!("Cannot start Discord. Check the TLS configuration.");
        return;
    };
    let bot = Bot { client, token };
    let mut registered = false;
    while !*stop.borrow() {
        if !registered {
            match register(&bot, &api_url).await {
                Ok(()) => registered = true,
                Err(error) => {
                    tracing::warn!(
                        ?error,
                        "Cannot register the Discord commands. Check that the API is online."
                    )
                }
            }
        }
        let work = async {
            plan(&pool, OffsetDateTime::now_utc()).await?;
            Ok::<bool, sqlx::Error>(publish(&bot, &pool).await? | change_role(&bot, &pool).await?)
        };
        let pause = match work.await {
            Ok(true) => Duration::from_secs(1),
            Ok(false) => Duration::from_secs(20),
            Err(_) => {
                tracing::warn!("Cannot read the Discord work. Check Postgres.");
                Duration::from_secs(20)
            }
        };
        tokio::select! {
            () = tokio::time::sleep(pause) => {},
            _ = stop.changed() => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_decide_what_happens_next() {
        assert!(fault(StatusCode::NO_CONTENT, &Value::Null).is_none());
        assert!(matches!(
            fault(StatusCode::TOO_MANY_REQUESTS, &json!({"retry_after": 2.5})),
            Some(Fault::Limited(seconds)) if seconds == 2.5
        ));
        assert!(matches!(
            fault(StatusCode::BAD_GATEWAY, &Value::Null),
            Some(Fault::Down)
        ));
        assert!(matches!(
            fault(StatusCode::NOT_FOUND, &Value::Null),
            Some(Fault::Refused(_))
        ));
    }
}

#[cfg(all(test, feature = "integration-tests"))]
mod integration;
