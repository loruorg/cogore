//! One immutable study day fragment per first answer, independent of browser devices.
use sqlx::{PgConnection, Row};
use time::Date;
use uuid::Uuid;

pub enum Source {
    Telegram,
    Discord,
}

/// The caller owns the transaction that consumes the answer. Lock the same revision
/// counter as study sync so a device cannot skip this change with its next cursor.
pub async fn record_answer(
    db: &mut PgConnection,
    user: Uuid,
    day: Date,
    source: Source,
    id: u16,
    correct: bool,
) -> Result<bool, sqlx::Error> {
    let source = match source {
        Source::Telegram => "telegram",
        Source::Discord => "discord",
    };
    let key = format!("{day}/{source}-{id}");
    let value = if correct {
        serde_json::json!({"answers": 1, "combo": 1, "right": 1, "xp": 10})
    } else {
        serde_json::json!({"answers": 1})
    };
    let text = value.to_string();
    let bytes = text.len() as i32;
    sqlx::query("INSERT INTO study_state(user_id) SELECT id FROM users WHERE id=$1 AND deleted_at IS NULL ON CONFLICT DO NOTHING")
        .bind(user).execute(&mut *db).await?;
    let row = sqlx::query(
        "SELECT s.rev FROM study_state s JOIN users u ON u.id=s.user_id
         WHERE s.user_id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=now())
           AND s.live<50000 AND s.bytes+$2<=20971520
         FOR UPDATE OF s",
    ).bind(user).bind(bytes).fetch_optional(&mut *db).await?;
    let Some(row) = row else { return Ok(false) };
    let rev = row.get::<i64, _>("rev") + 1;
    let inserted = sqlx::query(
        "INSERT INTO study_items(user_id,kind,key,value,value_bytes,updated_at,value_hash,rev,changed_at)
         VALUES ($1,'day',$2,$3::text::jsonb,$4,date_trunc('milliseconds',now()),
                 sha256(convert_to($3,'UTF8')),$5,now())
         ON CONFLICT(user_id,kind,key) DO NOTHING",
    ).bind(user).bind(key).bind(text).bind(bytes).bind(rev).execute(&mut *db).await?;
    if inserted.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query("UPDATE study_state SET rev=$2, live=live+1, bytes=bytes+$3 WHERE user_id=$1")
        .bind(user)
        .bind(rev)
        .bind(bytes)
        .execute(db)
        .await?;
    Ok(true)
}
