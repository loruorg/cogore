use super::{db, update::apply};
use crate::{AppState, handlers::privacy};
use cogore_auth::crypto;
use cogore_common::config::Config;
use serde_json::json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

async fn check_webhook_boundary(pool: &sqlx::PgPool) {
    let secret = "k".repeat(48);
    let config = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        ("TELEGRAM_WEBHOOK_SECRET".into(), secret.clone()),
    ])
    .unwrap();
    let mut state = AppState::without_storage(config);
    state.pool = Some(pool.clone());
    let app = crate::app_with_state(state).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .unwrap();
    for (route, signed, status) in [
        ("telegram/webhook", false, 403),
        ("telegram/webhook", true, 200),
        ("me/telegram", true, 403),
    ] {
        let mut request = client.post(format!("http://{address}/v1/{route}"));
        if signed {
            request = request.header("X-Telegram-Bot-Api-Secret-Token", &secret);
        }
        let response = request.json(&json!({"update_id":1})).send().await.unwrap();
        assert_eq!(response.status(), status, "{route}");
    }
    server.abort();
}

async fn export(pool: &sqlx::PgPool, user: Uuid, name: &str) -> Option<serde_json::Value> {
    let section = privacy::SECTIONS.iter().find(|s| s.name == name).unwrap();
    sqlx::query_scalar(sqlx::AssertSqlSafe(privacy::section_query(section)))
        .bind(user)
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn telegram_delivery_link_vote_and_deletion() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let admin = cogore_db::connect(&url).await.unwrap();
    let name = format!("cogore_telegram_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let prefix = url.rsplit_once('/').unwrap().0;
    let pool = cogore_db::connect(&format!("{prefix}/{name}"))
        .await
        .unwrap();
    cogore_db::migrate(&pool).await.unwrap();
    check_webhook_boundary(&pool).await;
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,'quiztest',now())")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    let message = |chat: i64, text: &str| json!({"message":{"chat":{"id":chat,"type":"private"},"from":{"id":chat},"text":text}});
    let token = crypto::token().unwrap();
    assert!(
        db::create_link(&pool, user, &crypto::digest(token.as_bytes()))
            .await
            .unwrap()
    );
    let start = format!("/start link_{token}");
    let first = message(41, &start);
    let (a, b) = tokio::join!(apply(&pool, 10, &first), apply(&pool, 10, &first));
    a.unwrap();
    b.unwrap();
    assert_eq!(db::settings(&pool, user).await.unwrap(), Some(None));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM telegram_queue")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    apply(&pool, 11, &message(42, &start)).await.unwrap();
    sqlx::query("UPDATE telegram_chats SET touched_at=now()-interval '11 minutes' WHERE chat_id>0")
        .execute(&pool)
        .await
        .unwrap();
    db::purge(&pool).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM telegram_chats WHERE chat_id>0")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT chat_id FROM telegram_chats WHERE user_id=$1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap(),
        41
    );
    let set = json!({"callback_query":{"id":"a","message":{"chat":{"type":"private","id":41}},"from":{"id":41},"data":"at:systems:10"}});
    let ack = apply(&pool, 12, &set).await.unwrap();
    assert_eq!(ack["method"], "answerCallbackQuery");
    assert_eq!(db::settings(&pool, user).await.unwrap(), Some(Some(10)));
    let settings = export(&pool, user, "telegram").await.unwrap();
    assert_eq!(settings["chat_id"], 41);
    assert_eq!(settings["hour_utc"], 10);
    assert_eq!(settings["subject"], "systems");
    assert!(export(&pool, Uuid::now_v7(), "telegram").await.is_none());
    sqlx::query("DELETE FROM telegram_queue")
        .execute(&pool)
        .await
        .unwrap();
    let tomorrow = (OffsetDateTime::now_utc() + Duration::DAY)
        .replace_hour(10)
        .unwrap();
    db::tick(&pool, tomorrow).await.unwrap();
    db::tick(&pool, tomorrow).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM telegram_queue")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    let claimed = db::claim(&pool).await.unwrap().unwrap();
    db::retry(&pool, &claimed, 15, true).await.unwrap();
    assert!(db::claim(&pool).await.unwrap().is_none());
    sqlx::query("UPDATE telegram_rate SET next_send=now()")
        .execute(&pool)
        .await
        .unwrap();
    let other = db::claim(&pool).await.unwrap().unwrap();
    assert_ne!(other.chat, claimed.chat);
    let private = if other.chat == 41 { other } else { claimed };
    let q = cogore_common::outreach::for_subject(
        tomorrow.date(),
        Some(cogore_common::outreach::Subject::Systems),
    );
    let vote = |voter: i64| json!({"poll_answer":{"poll_id":"one","user":{"id":voter},"option_ids":[q.correct]}});
    db::remember_poll(&pool, &private, "one", q.id)
        .await
        .unwrap();
    apply(&pool, 13, &vote(42)).await.unwrap();
    let poll = export(&pool, user, "telegramQuizzes").await.unwrap();
    assert_eq!(poll["question_id"], q.id);
    assert!(poll.get("poll_id").is_none());
    assert!(
        export(&pool, Uuid::now_v7(), "telegramQuizzes")
            .await
            .is_none()
    );
    apply(&pool, 14, &vote(41)).await.unwrap();
    assert!(export(&pool, user, "telegramQuizzes").await.is_none());
    db::remember_poll(&pool, &private, "one", q.id)
        .await
        .unwrap();
    apply(&pool, 15, &vote(41)).await.unwrap();
    let state: (i64, i32, i32) =
        sqlx::query_as("SELECT rev,live,bytes FROM study_state WHERE user_id=$1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
    let result: serde_json::Value =
        sqlx::query_scalar("SELECT value FROM study_items WHERE user_id=$1 AND kind='day'")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(result["xp"], 10);
    assert_eq!(state, (1, 1, result.to_string().len() as i32));
    apply(&pool, 16, &message(41, "/stop")).await.unwrap();
    assert_eq!(db::settings(&pool, user).await.unwrap(), Some(None));
    db::remember_poll(&pool, &private, "two", q.id)
        .await
        .unwrap();
    db::unlink(&pool, user).await.unwrap();
    assert_eq!(db::settings(&pool, user).await.unwrap(), None);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM telegram_polls")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    apply(&pool, 17, &set).await.unwrap();
    apply(
        &pool,
        18,
        &json!({"my_chat_member":{"chat":{"id":41},"new_chat_member":{"status":"kicked"}}}),
    )
    .await
    .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM telegram_queue WHERE chat_id=41")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    assert!(
        db::create_link(&pool, user, &crypto::digest(token.as_bytes()))
            .await
            .unwrap()
    );
    apply(&pool, 19, &first).await.unwrap();
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db::settings(&pool, user).await.unwrap(), None);
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
}
