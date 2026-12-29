use super::{db, interaction::reply};
use cogore_common::{discord as server, outreach};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

const ANA: i64 = 100_000_000_000_000_001;
const BEN: i64 = 100_000_000_000_000_002;

async fn database() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let admin = cogore_db::connect(&url).await.unwrap();
    let name = format!("cogore_discord_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let prefix = url.rsplit_once('/').unwrap().0;
    let pool = cogore_db::connect(&format!("{prefix}/{name}"))
        .await
        .unwrap();
    cogore_db::migrate(&pool).await.unwrap();
    pool
}

async fn user(pool: &PgPool, handle: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,$2,now())")
        .bind(id)
        .bind(handle)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn count(pool: &PgPool, table: &'static str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

struct Room<'a> {
    pool: &'a PgPool,
    day: Date,
}

impl Room<'_> {
    async fn send(&self, id: i64, member: i64, kind: u8, data: Value) -> Value {
        let call = json!({"id": id.to_string(), "type": kind, "data": data,
            "member": {"user": {"id": member.to_string()}}});
        reply(self.pool, &call, self.day).await.unwrap()
    }
    async fn press(&self, member: i64, action: &str) -> Value {
        self.send(9, member, 3, json!({"custom_id": action})).await
    }
}

fn text(value: &Value) -> &str {
    value["data"]["content"].as_str().unwrap()
}

#[tokio::test]
async fn links_points_quiz_and_deletion() {
    let pool = database().await;
    let day = OffsetDateTime::now_utc().date();
    let room = Room { pool: &pool, day };
    let (ana, ben) = (user(&pool, "anatest").await, user(&pool, "bentest").await);

    // A flow works once and only for its own account.
    let state = [1_u8; 32];
    db::begin_link(&pool, ana, &state, "verifier")
        .await
        .unwrap();
    assert_eq!(db::take_flow(&pool, ben, &state).await.unwrap(), None);
    assert_eq!(
        db::take_flow(&pool, ana, &state).await.unwrap().as_deref(),
        Some("verifier")
    );
    assert_eq!(db::take_flow(&pool, ana, &state).await.unwrap(), None);

    assert!(text(&room.send(1, ANA, 2, json!({"name": "streak"})).await).contains("/settings"));
    assert!(db::link(&pool, ana, ANA).await.unwrap());
    assert!(!db::link(&pool, ben, ANA).await.unwrap());
    assert_eq!(db::settings(&pool, ben).await.unwrap(), None);
    assert!(db::link(&pool, ben, BEN).await.unwrap());

    // The first answer counts. A repeat does not.
    let question = outreach::daily(day);
    let right = format!("q:{}:{}", question.id, question.correct);
    let wrong = format!("q:{}:{}", question.id, (question.correct + 1) % 3);
    assert!(text(&room.press(ANA, &right).await).contains("10 XP"));
    assert!(!text(&room.press(ANA, &right).await).contains("10 XP"));
    assert!(text(&room.press(BEN, &wrong).await).starts_with("Not this time."));
    assert!(!text(&room.press(BEN, &right).await).contains("10 XP"));
    assert!(!text(&room.press(77, &right).await).contains("10 XP"));

    let answer = server::estimate(day).unwrap().answer;
    let guess = |value: f64| {
        json!({"custom_id": format!("e:{day}"),
            "components": [{"components": [{"value": value.to_string()}]}]})
    };
    let hit = room.send(2, ANA, 5, guess(answer)).await;
    assert!(text(&hit).starts_with("Within 5%. You get 10 XP."));
    let miss = room.send(3, BEN, 5, guess(answer * 3.0)).await;
    assert!(text(&miss).contains("too high, by a factor of 5 at most"));
    assert_eq!(
        miss["data"]["components"][0]["components"][1]["label"],
        "Show the answer"
    );
    let streak = room.send(4, ANA, 2, json!({"name": "streak"})).await;
    assert!(text(&streak).starts_with("**1 day** in your streak."));
    assert!(text(&streak).contains("20 XP, level 1."));

    // Two people play. A repeated request starts one quiz and closes a question once.
    let quiz = json!({"name": "quiz", "options": [{"name": "questions", "value": 3}]});
    let first = room.send(500, ANA, 2, quiz.clone()).await;
    assert_eq!(first, room.send(500, ANA, 2, quiz).await);
    assert_eq!(count(&pool, "discord_quizzes").await, 1);
    for position in 0..3 {
        let stored = db::quiz(&pool, 500).await.unwrap().unwrap();
        let question = outreach::question(stored.questions[position] as u16).unwrap();
        let z = |action: &str| format!("z:500:{position}:{action}");
        room.press(ANA, &z(&((question.correct + 1) % 3).to_string()))
            .await;
        let changed = room.press(ANA, &z(&question.correct.to_string())).await;
        assert!(text(&changed).starts_with("You chose"));
        room.press(BEN, &z(&((question.correct + 1) % 3).to_string()))
            .await;
        assert!(text(&room.press(BEN, &z("show")).await).contains("moves it on"));
        let show = z("show");
        let (shown, again) = tokio::join!(room.press(ANA, &show), room.press(ANA, &show));
        assert_eq!(shown, again);
        assert!(text(&shown).contains(&format!("1. <@{ANA}> {}", position + 1)));
        assert!(text(&shown).contains(&format!("2. <@{BEN}> 0")));
        assert_eq!(
            text(&room.press(BEN, &z("0")).await),
            "This question is closed."
        );
        if position < 2 {
            let next = room.press(ANA, &z("next")).await;
            assert!(text(&next).starts_with(&format!("Question {} of 3", position + 2)));
            assert_eq!(next, room.press(ANA, &z("next")).await);
        } else {
            assert!(text(&shown).contains("**Final score**"));
            assert_eq!(shown["data"]["components"], json!([]));
        }
    }
    let days = db::study_days(&pool, ana).await.unwrap();
    assert_eq!(days.iter().map(|(_, xp)| *xp).sum::<f64>(), 50.0);

    // Disconnect on Discord, then delete the other account.
    room.press(ANA, "unlink").await;
    assert_eq!(db::settings(&pool, ana).await.unwrap(), None);
    assert_eq!(count(&pool, "discord_quiz_answers").await, 3);
    sqlx::query("UPDATE users SET deleted_at=now() WHERE id=$1")
        .bind(ben)
        .execute(&pool)
        .await
        .unwrap();
    assert!(text(&room.send(5, BEN, 2, json!({"name": "streak"})).await).contains("/settings"));
    db::cleanup(&pool).await.unwrap();
    assert_eq!(count(&pool, "discord_links").await, 0);
    assert_eq!(count(&pool, "discord_quiz_answers").await, 0);
}
