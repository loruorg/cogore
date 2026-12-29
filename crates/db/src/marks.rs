//! Four fixed historical awards. Callers must hold the affected account lock.
use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    World,
    Streak,
    Duel,
    Daily,
}
impl Kind {
    pub const fn id(self) -> &'static str {
        match self {
            Self::World => "first-three-star-world",
            Self::Streak => "thirty-day-streak",
            Self::Duel => "hundred-duel-wins",
            Self::Daily => "daily-top-one-percent",
        }
    }
}

/// A repeated trusted write cannot move an award or replace its private evidence.
/// Pending deletion can be cancelled. Keep its earned history until the actual
/// account deletion cascades these records; public reads keep their privacy gate.
pub async fn award(
    connection: &mut PgConnection,
    user: Uuid,
    kind: Kind,
    earned: OffsetDateTime,
    evidence: Value,
) -> Result<bool, sqlx::Error> {
    let inserted = sqlx::query("INSERT INTO user_marks(user_id,mark_id,earned_at,evidence) SELECT id,$2,$3,$4 FROM users WHERE id=$1 ON CONFLICT(user_id,mark_id) DO NOTHING")
        .bind(user).bind(kind.id()).bind(earned).bind(evidence)
        .execute(connection).await?;
    Ok(inserted.rows_affected() == 1)
}

/// Protect post-cutoff Daily rows before the normal seven-day deletion cascade.
/// The caller holds only this account lock and never waits on a Daily row lock.
pub(crate) async fn defer_daily_delete(
    connection: &mut PgConnection,
    user: Uuid,
    requested_at: i64,
    now: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    use sqlx::Row;
    let rows = sqlx::query("SELECT d.n,d.date FROM daily_results r JOIN daily_levels d ON d.n=r.n WHERE r.user_id=$1 AND d.date>=(SELECT (value #>> '{}')::date FROM feature_flags WHERE key='marks.daily.starts_on') AND NOT EXISTS(SELECT 1 FROM daily_mark_cohorts c WHERE c.n=d.n) ORDER BY d.date,d.n LIMIT 32")
        .bind(user).fetch_all(&mut *connection).await?;
    if rows.is_empty() {
        return Ok(false);
    }
    // Do not update an existing close job while holding the account row.
    // A running close can hold its lease row while checking candidate accounts.
    // The account-free cron scan retries a failed close job.
    for row in rows {
        let n: i32 = row.get("n");
        let date: time::Date = row.get("date");
        let close = date
            .next_day()
            .ok_or_else(|| sqlx::Error::Protocol("Daily date is out of range".into()))?
            .midnight()
            .assume_utc();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'marks.daily',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7()).bind(serde_json::json!({"type":"close","n":n})).bind(close.max(now))
            .bind(format!("marks.daily.close:{n}")).execute(&mut *connection).await?;
    }
    let next = now + time::Duration::seconds(60);
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'account.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
        .bind(Uuid::now_v7()).bind(serde_json::json!({"userId":user,"requestedAt":requested_at})).bind(next)
        .bind(format!("account.delete:cohort:{user}:{requested_at}:{}",next.unix_timestamp()))
        .execute(connection).await?;
    Ok(true)
}
