//! Discord connections, group quizzes and the posts of the server.
use crate::outreach::{Source, record_answer};
use sqlx::{PgConnection, PgPool, Row};
use time::Date;
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

const ACTIVE: &str = "u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=now())";

/// The outer option is the connection, the inner one the path of its role.
pub async fn settings(pool: &PgPool, user: Uuid) -> Result<Option<Option<String>>> {
    sqlx::query_scalar("SELECT path FROM discord_links WHERE user_id=$1")
        .bind(user)
        .fetch_optional(pool)
        .await
}

pub async fn begin_link(pool: &PgPool, user: Uuid, state: &[u8], verifier: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO discord_flows(user_id,state_hash,verifier,expires_at)
         VALUES($1,$2,$3,now()+interval '10 minutes')
         ON CONFLICT(user_id) DO UPDATE SET state_hash=$2,verifier=$3,expires_at=excluded.expires_at",
    )
    .bind(user)
    .bind(state)
    .bind(verifier)
    .execute(pool)
    .await?;
    Ok(())
}

/// Each flow works once, and only for the account that started it.
pub async fn take_flow(pool: &PgPool, user: Uuid, state: &[u8]) -> Result<Option<String>> {
    sqlx::query_scalar(
        "DELETE FROM discord_flows WHERE user_id=$1 AND state_hash=$2 AND expires_at>now()
         RETURNING verifier",
    )
    .bind(user)
    .bind(state)
    .fetch_optional(pool)
    .await
}

/// False when another account has this Discord user.
pub async fn link(pool: &PgPool, user: Uuid, discord: i64) -> Result<bool> {
    let done = sqlx::query(
        "INSERT INTO discord_links(user_id,discord_id)
         SELECT id,$2 FROM users WHERE id=$1 AND deleted_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM discord_links WHERE discord_id=$2 AND user_id<>$1)
         ON CONFLICT(user_id) DO UPDATE SET role_path=CASE
           WHEN discord_links.discord_id=$2 THEN discord_links.role_path END,
           discord_id=$2,role_due=now()",
    )
    .bind(user)
    .bind(discord)
    .execute(pool)
    .await;
    match done {
        Ok(done) => Ok(done.rows_affected() == 1),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(false),
        Err(e) => Err(e),
    }
}

/// False when the account has no connection.
pub async fn set_path(pool: &PgPool, user: Uuid, path: Option<&str>) -> Result<bool> {
    let done = sqlx::query("UPDATE discord_links SET path=$2,role_due=now() WHERE user_id=$1")
        .bind(user)
        .bind(path)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn unlink(pool: &PgPool, user: Uuid) -> Result<()> {
    let mut tx = pool.begin().await?;
    for statement in [
        "DELETE FROM discord_flows WHERE user_id=$1",
        "DELETE FROM discord_quiz_answers a USING discord_links l
         WHERE l.user_id=$1 AND a.member=l.discord_id",
        "DELETE FROM discord_links WHERE user_id=$1",
    ] {
        sqlx::query(statement).bind(user).execute(&mut *tx).await?;
    }
    tx.commit().await
}

/// The active account of a Discord user.
pub async fn account(db: &mut PgConnection, discord: i64) -> Result<Option<Uuid>> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT l.user_id FROM discord_links l JOIN users u ON u.id=l.user_id
         WHERE l.discord_id=$1 AND {ACTIVE}"
    )))
    .bind(discord)
    .fetch_optional(db)
    .await
}

/// True when this answer gave points: a connected account, right, and the first one today.
pub async fn credit(
    pool: &PgPool,
    discord: i64,
    day: Date,
    question: u16,
    correct: bool,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let Some(user) = account(&mut tx, discord).await? else {
        return Ok(false);
    };
    let counted = record_answer(&mut tx, user, day, Source::Discord, question, correct).await?;
    tx.commit().await?;
    Ok(counted && correct)
}

/// XP of each study day of the account.
pub async fn study_days(pool: &PgPool, user: Uuid) -> Result<Vec<(String, f64)>> {
    sqlx::query_as(
        "SELECT left(key,10),sum(CASE WHEN jsonb_typeof(value->'xp')='number'
            THEN greatest(0,least(1000000,(value->>'xp')::numeric)) ELSE 0 END)::float8
         FROM study_items WHERE user_id=$1 AND kind='day' AND value IS NOT NULL
         GROUP BY 1 ORDER BY 1",
    )
    .bind(user)
    .fetch_all(pool)
    .await
}

pub struct Quiz {
    pub id: i64,
    pub host: i64,
    pub questions: Vec<i32>,
    pub position: i16,
    pub revealed: bool,
}

const QUIZ: &str = "SELECT id,host,questions,position,revealed FROM discord_quizzes
    WHERE id=$1 AND expires_at>now()";

fn read(row: &sqlx::postgres::PgRow) -> Quiz {
    Quiz {
        id: row.get("id"),
        host: row.get("host"),
        questions: row.get("questions"),
        position: row.get("position"),
        revealed: row.get("revealed"),
    }
}

pub async fn quiz(pool: &PgPool, id: i64) -> Result<Option<Quiz>> {
    let row = sqlx::query(QUIZ).bind(id).fetch_optional(pool).await?;
    Ok(row.as_ref().map(read))
}

pub async fn start_quiz(pool: &PgPool, id: i64, host: i64, questions: &[i32]) -> Result<()> {
    sqlx::query(
        "INSERT INTO discord_quizzes(id,host,questions,expires_at)
         VALUES($1,$2,$3,now()+interval '3 hours') ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(host)
    .bind(questions)
    .execute(pool)
    .await?;
    Ok(())
}

/// A member can change the choice until the host shows the answer. False: too late or full.
pub async fn answer_quiz(
    pool: &PgPool,
    id: i64,
    position: i16,
    member: i64,
    choice: i16,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let open: Option<bool> = sqlx::query_scalar(
        "SELECT true FROM discord_quizzes WHERE id=$1 AND position=$2 AND NOT revealed
           AND expires_at>now() FOR SHARE",
    )
    .bind(id)
    .bind(position)
    .fetch_optional(&mut *tx)
    .await?;
    if open.is_none() {
        return Ok(false);
    }
    let done = sqlx::query(
        "INSERT INTO discord_quiz_answers(quiz_id,position,member,choice)
         SELECT $1,$2,$3,$4 WHERE EXISTS (SELECT 1 FROM discord_quiz_answers
               WHERE quiz_id=$1 AND position=$2 AND member=$3)
           OR (SELECT count(*) FROM discord_quiz_answers WHERE quiz_id=$1 AND position=$2)<50
         ON CONFLICT(quiz_id,position,member) DO UPDATE SET choice=excluded.choice",
    )
    .bind(id)
    .bind(position)
    .bind(member)
    .bind(choice)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(done.rows_affected() == 1)
}

/// Closes the question once and gives points to connected accounts.
pub async fn reveal(pool: &PgPool, quiz: &Quiz, correct: i16, day: Date) -> Result<()> {
    let mut tx = pool.begin().await?;
    let closed = sqlx::query(
        "UPDATE discord_quizzes SET revealed=true WHERE id=$1 AND position=$2 AND NOT revealed",
    )
    .bind(quiz.id)
    .bind(quiz.position)
    .execute(&mut *tx)
    .await?;
    if closed.rows_affected() == 0 {
        return Ok(());
    }
    // One order for all quizzes, so two of them cannot wait for each other.
    let answers: Vec<(Uuid, i16)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.user_id,a.choice FROM discord_quiz_answers a
         JOIN discord_links l ON l.discord_id=a.member JOIN users u ON u.id=l.user_id
         WHERE a.quiz_id=$1 AND a.position=$2 AND {ACTIVE} ORDER BY l.user_id"
    )))
    .bind(quiz.id)
    .bind(quiz.position)
    .fetch_all(&mut *tx)
    .await?;
    let question = quiz.questions[quiz.position as usize] as u16;
    for (user, choice) in answers {
        record_answer(
            &mut tx,
            user,
            day,
            Source::Discord,
            question,
            choice == correct,
        )
        .await?;
    }
    tx.commit().await
}

pub async fn next_question(pool: &PgPool, quiz: &Quiz) -> Result<()> {
    sqlx::query(
        "UPDATE discord_quizzes SET position=position+1,revealed=false
         WHERE id=$1 AND position=$2 AND revealed AND position+1<cardinality(questions)",
    )
    .bind(quiz.id)
    .bind(quiz.position)
    .execute(pool)
    .await?;
    Ok(())
}

/// Every answer up to the present question: member, position, choice.
pub async fn quiz_answers(pool: &PgPool, id: i64) -> Result<Vec<(i64, i16, i16)>> {
    sqlx::query_as("SELECT member,position,choice FROM discord_quiz_answers WHERE quiz_id=$1")
        .bind(id)
        .fetch_all(pool)
        .await
}

pub async fn cleanup(pool: &PgPool) -> Result<()> {
    for statement in [
        "DELETE FROM discord_flows WHERE expires_at<=now()",
        "DELETE FROM discord_quizzes WHERE expires_at<=now()",
        "DELETE FROM discord_posts WHERE day<current_date-7",
        "DELETE FROM discord_quiz_answers a USING discord_links l,users u
         WHERE a.member=l.discord_id AND u.id=l.user_id AND u.deleted_at IS NOT NULL",
        "DELETE FROM discord_links l USING users u WHERE u.id=l.user_id AND u.deleted_at IS NOT NULL",
    ] {
        sqlx::query(statement).execute(pool).await?;
    }
    Ok(())
}

pub async fn plan_daily(pool: &PgPool, day: Date, body: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO discord_posts(kind,day,body) VALUES('daily',$1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(day)
    .bind(body)
    .execute(pool)
    .await?;
    Ok(())
}

/// Saves the items as known and plans one post for the new ones. The first run only
/// fills the list, so the server does not announce the whole site.
pub async fn plan_news(
    pool: &PgPool,
    day: Date,
    items: &[String],
    write: impl Fn(&[String]) -> String,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("LOCK TABLE discord_known IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let posted: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM discord_posts WHERE kind='news' AND day=$1)",
    )
    .bind(day)
    .fetch_one(&mut *tx)
    .await?;
    if posted {
        return Ok(());
    }
    let first: bool = sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM discord_known)")
        .fetch_one(&mut *tx)
        .await?;
    let new: Vec<String> = sqlx::query_scalar(
        "INSERT INTO discord_known(item) SELECT unnest($1::text[]) ON CONFLICT DO NOTHING
         RETURNING item",
    )
    .bind(items)
    .fetch_all(&mut *tx)
    .await?;
    if !first && !new.is_empty() {
        sqlx::query("INSERT INTO discord_posts(kind,day,body) VALUES('news',$1,$2)")
            .bind(day)
            .bind(write(&new))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

pub struct Post {
    pub kind: String,
    pub day: Date,
    pub body: String,
    pub attempts: i16,
}

/// The lease ends after a minute. Discord drops a repeated post with the same nonce.
pub async fn claim_post(pool: &PgPool) -> Result<Option<Post>> {
    let row = sqlx::query(
        "UPDATE discord_posts p SET attempts=attempts+1,ready_at=now()+interval '1 minute'
         FROM (SELECT kind,day FROM discord_posts WHERE ready_at<=now() AND day=(now() AT TIME ZONE 'UTC')::date
               ORDER BY kind LIMIT 1 FOR UPDATE SKIP LOCKED) due
         WHERE p.kind=due.kind AND p.day=due.day RETURNING p.kind,p.day,p.body,p.attempts",
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| Post {
        kind: row.get("kind"),
        day: row.get("day"),
        body: row.get("body"),
        attempts: row.get("attempts"),
    }))
}

/// `None` ends the work on this post.
pub async fn finish_post(pool: &PgPool, post: &Post, retry: Option<f64>) -> Result<()> {
    sqlx::query(
        "UPDATE discord_posts SET ready_at=now()+$3*interval '1 second' WHERE kind=$1 AND day=$2",
    )
    .bind(&post.kind)
    .bind(post.day)
    .bind(retry)
    .execute(pool)
    .await?;
    Ok(())
}

pub struct RoleChange {
    pub user: Uuid,
    pub discord: i64,
    pub path: Option<String>,
    pub old: Option<String>,
}

pub async fn claim_role(pool: &PgPool) -> Result<Option<RoleChange>> {
    let row = sqlx::query(
        "UPDATE discord_links l SET role_due=now()+interval '5 minutes'
         FROM (SELECT user_id FROM discord_links WHERE role_due<=now() AND path IS DISTINCT FROM role_path
               ORDER BY role_due LIMIT 1 FOR UPDATE SKIP LOCKED) due
         WHERE l.user_id=due.user_id RETURNING l.user_id,l.discord_id,l.path,l.role_path",
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| RoleChange {
        user: row.get("user_id"),
        discord: row.get("discord_id"),
        path: row.get("path"),
        old: row.get("role_path"),
    }))
}

pub async fn role_changed(pool: &PgPool, change: &RoleChange) -> Result<()> {
    sqlx::query("UPDATE discord_links SET role_path=$3 WHERE user_id=$1 AND discord_id=$2")
        .bind(change.user)
        .bind(change.discord)
        .bind(&change.path)
        .execute(pool)
        .await?;
    Ok(())
}

/// The person can join the server later.
pub async fn role_later(pool: &PgPool, change: &RoleChange) -> Result<()> {
    sqlx::query("UPDATE discord_links SET role_due=now()+interval '6 hours' WHERE user_id=$1 AND path IS NOT DISTINCT FROM $2")
        .bind(change.user)
        .bind(&change.path)
        .execute(pool)
        .await?;
    Ok(())
}
