//! A chat holds a subscription, a link, or the destination of a command reply.
use sqlx::{PgConnection, PgPool, Row};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

pub async fn create_link(pool: &PgPool, user: Uuid, hash: &[u8]) -> Result<bool> {
    let result = sqlx::query(
        "INSERT INTO telegram_links(user_id,token_hash,expires_at)
         SELECT id,$2,now()+interval '10 minutes' FROM users WHERE id=$1 AND deleted_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM telegram_chats WHERE user_id=$1)
         ON CONFLICT(user_id) DO UPDATE SET token_hash=$2, expires_at=excluded.expires_at",
    )
    .bind(user)
    .bind(hash)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn unlink(pool: &PgPool, user: Uuid) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM telegram_links WHERE user_id=$1")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM telegram_chats WHERE user_id=$1")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

pub async fn settings(pool: &PgPool, user: Uuid) -> Result<Option<Option<i16>>> {
    sqlx::query_scalar("SELECT hour_utc FROM telegram_chats WHERE user_id=$1")
        .bind(user)
        .fetch_optional(pool)
        .await
}

pub async fn begin_update(db: &mut PgConnection, update: i64) -> Result<bool> {
    let row =
        sqlx::query("INSERT INTO telegram_updates(update_id) VALUES($1) ON CONFLICT DO NOTHING")
            .bind(update)
            .execute(db)
            .await?;
    Ok(row.rows_affected() == 1)
}

pub async fn touch(db: &mut PgConnection, chat: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO telegram_chats(chat_id) VALUES($1)
        ON CONFLICT(chat_id) DO UPDATE SET touched_at=now()",
    )
    .bind(chat)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn connect(db: &mut PgConnection, chat: i64, hash: &[u8]) -> Result<bool> {
    let result = sqlx::query(
        "WITH used AS (DELETE FROM telegram_links WHERE token_hash=$1 AND expires_at>now() RETURNING user_id)
         UPDATE telegram_chats c SET user_id=u.id FROM used JOIN users u ON u.id=used.user_id
         WHERE c.chat_id=$2 AND c.user_id IS NULL AND u.deleted_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM telegram_chats WHERE user_id=u.id)",
    ).bind(hash).bind(chat).execute(db).await?;
    Ok(result.rows_affected() == 1)
}

pub async fn forget(db: &mut PgConnection, chat: i64) -> Result<()> {
    sqlx::query("DELETE FROM telegram_chats WHERE chat_id=$1 AND chat_id<>0")
        .bind(chat)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn schedule(db: &mut PgConnection, chat: i64, choice: Option<(&str, i16)>) -> Result<()> {
    sqlx::query("DELETE FROM telegram_queue WHERE chat_id=$1 AND action IN ('daily','topics','hours','confirmed')")
        .bind(chat).execute(&mut *db).await?;
    sqlx::query("UPDATE telegram_chats SET subject=$2,hour_utc=$3 WHERE chat_id=$1")
        .bind(chat)
        .bind(choice.map(|c| c.0))
        .bind(choice.map(|c| c.1))
        .execute(db)
        .await?;
    Ok(())
}

pub async fn reply(
    db: &mut PgConnection,
    chat: i64,
    action: &str,
    subject: Option<&str>,
) -> Result<()> {
    // A chat row lock serializes the cap, even for concurrent webhook deliveries.
    sqlx::query("INSERT INTO telegram_queue(id,chat_id,action,subject,expires_at)
                 SELECT $1,$2,$3,$4,now()+interval '5 minutes'
                 WHERE (SELECT count(*) FROM telegram_queue WHERE chat_id=$2 AND ready_at IS NOT NULL)<6")
        .bind(Uuid::now_v7()).bind(chat).bind(action).bind(subject).execute(db).await?;
    Ok(())
}

pub async fn answer(
    db: &mut PgConnection,
    poll: &str,
    voter: i64,
) -> Result<Option<(Uuid, i32, Date)>> {
    sqlx::query_as(
        "DELETE FROM telegram_polls WHERE poll_id=$1 AND chat_id=$2 AND expires_at>now()
                    RETURNING user_id,question_id,day",
    )
    .bind(poll)
    .bind(voter)
    .fetch_optional(db)
    .await
}

/// Expiry must still run if the bot token is removed.
pub async fn purge(pool: &PgPool) -> Result<()> {
    let mut tx = pool.begin().await?;
    for statement in [
        "DELETE FROM telegram_updates WHERE received_at<now()-interval '48 hours'",
        "DELETE FROM telegram_links WHERE expires_at<=now()",
        "DELETE FROM telegram_polls WHERE expires_at<=now()",
        "DELETE FROM telegram_queue WHERE expires_at<=now()",
        "DELETE FROM telegram_chats WHERE chat_id<>0 AND user_id IS NULL AND hour_utc IS NULL
         AND touched_at<now()-interval '10 minutes'",
        "DELETE FROM telegram_chats c USING users u WHERE c.user_id=u.id AND u.deleted_at IS NOT NULL",
    ] {
        sqlx::query(statement).execute(&mut *tx).await?;
    }
    tx.commit().await
}

/// Reserve each day before delivery. A second worker cannot queue it again.
pub async fn tick(pool: &PgPool, now: OffsetDateTime) -> Result<()> {
    let mut tx = pool.begin().await?;
    let rows = sqlx::query(
        "WITH due AS (
            SELECT chat_id FROM telegram_chats WHERE (last_day IS NULL OR last_day<$1)
              AND ((chat_id=0 AND $2>=9) OR hour_utc=$2)
            ORDER BY chat_id LIMIT 500 FOR UPDATE SKIP LOCKED
         ) UPDATE telegram_chats c SET last_day=$1 FROM due WHERE c.chat_id=due.chat_id
           RETURNING c.chat_id,c.subject",
    )
    .bind(now.date())
    .bind(i16::from(now.hour()))
    .fetch_all(&mut *tx)
    .await?;
    for row in rows {
        let chat: i64 = row.get("chat_id");
        let expiry = if chat == 0 {
            now.date().midnight().assume_utc() + time::Duration::DAY
        } else {
            now.replace_minute(0)
                .unwrap()
                .replace_second(0)
                .unwrap()
                .replace_nanosecond(0)
                .unwrap()
                + time::Duration::HOUR
        };
        sqlx::query(
            "INSERT INTO telegram_queue(id,chat_id,action,subject,day,expires_at)
            VALUES($1,$2,'daily',$3,$4,$5) ON CONFLICT(chat_id,day) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(chat)
        .bind(row.get::<Option<String>, _>("subject"))
        .bind(now.date())
        .bind(expiry)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

pub struct Delivery {
    pub id: Uuid,
    pub chat: i64,
    pub user: Option<Uuid>,
    pub action: String,
    pub subject: Option<String>,
    pub hour: Option<i16>,
    pub day: Date,
    pub attempts: i16,
}

/// NULL ready_at means a request may already have reached Telegram. Do not
/// repeat an ambiguous send after a crash. Only known rejections can retry.
pub async fn claim(pool: &PgPool) -> Result<Option<Delivery>> {
    let mut tx = pool.begin().await?;
    let allowed: Option<bool> = sqlx::query_scalar(
        "SELECT singleton FROM telegram_rate
        WHERE next_send<=clock_timestamp() FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(&mut *tx)
    .await?;
    if allowed.is_none() {
        return Ok(None);
    }
    let Some(row)=sqlx::query(
        "SELECT q.id,q.chat_id,q.action,coalesce(q.subject,c.subject) AS subject,
            coalesce(q.day,(now() AT TIME ZONE 'UTC')::date) AS day,q.attempts,c.user_id,c.hour_utc
         FROM telegram_queue q JOIN telegram_chats c USING(chat_id)
         WHERE q.ready_at<=now() AND q.expires_at>now() AND c.next_send<=now()
           AND (c.user_id IS NULL OR EXISTS(SELECT 1 FROM users WHERE id=c.user_id AND deleted_at IS NULL))
         ORDER BY q.ready_at,q.id LIMIT 1 FOR UPDATE OF c,q SKIP LOCKED",
    ).fetch_optional(&mut *tx).await? else {return Ok(None)};
    let delivery = Delivery {
        id: row.get("id"),
        chat: row.get("chat_id"),
        user: row.get("user_id"),
        action: row.get("action"),
        subject: row.get("subject"),
        hour: row.get("hour_utc"),
        day: row.get("day"),
        attempts: row.get("attempts"),
    };
    sqlx::query("UPDATE telegram_queue SET ready_at=NULL,attempts=attempts+1 WHERE id=$1")
        .bind(delivery.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE telegram_rate SET next_send=clock_timestamp()+interval '50 milliseconds'")
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE telegram_chats SET next_send=clock_timestamp()+
        CASE WHEN chat_id<0 THEN interval '3200 milliseconds' ELSE interval '1100 milliseconds' END WHERE chat_id=$1")
        .bind(delivery.chat).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(delivery))
}

pub async fn retry(pool: &PgPool, delivery: &Delivery, seconds: i32, global: bool) -> Result<()> {
    let mut tx = pool.begin().await?;
    if global {
        sqlx::query("UPDATE telegram_rate SET next_send=greatest(next_send,clock_timestamp()+$1*interval '1 second')")
            .bind(seconds).execute(&mut *tx).await?;
    }
    sqlx::query(
        "UPDATE telegram_queue SET ready_at=clock_timestamp()+$2*interval '1 second'
                 WHERE id=$1 AND attempts<5",
    )
    .bind(delivery.id)
    .bind(seconds)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

pub async fn remember_poll(
    pool: &PgPool,
    delivery: &Delivery,
    poll: &str,
    question: u16,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO telegram_polls(poll_id,chat_id,user_id,question_id,day,expires_at)
        SELECT $1,chat_id,user_id,$4,$5,now()+interval '24 hours' FROM telegram_chats
        WHERE chat_id=$2 AND user_id=$3 ON CONFLICT DO NOTHING",
    )
    .bind(poll)
    .bind(delivery.chat)
    .bind(delivery.user)
    .bind(i32::from(question))
    .bind(delivery.day)
    .execute(pool)
    .await?;
    Ok(())
}
