//! Private notice activity. Callers hold the user's account lock first.
//! Never call `refresh` while another connection needs this state before SMTP.
use crate::{AuthError, notices};
use cogore_db::notice_history::display::{self, Pruned};
use sqlx::{PgConnection, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub const IDLE_AFTER: Duration = Duration::hours(336);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activity {
    pub at: OffsetDateTime,
    pub run: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleState {
    pub idle: bool,
    pub epoch: i64,
    pub activity: Activity,
}

pub fn is_idle(activity: OffsetDateTime, now: OffsetDateTime) -> Result<bool, AuthError> {
    if activity > now {
        return Err(AuthError::Unavailable);
    }
    Ok(now - activity >= IDLE_AFTER)
}

/// Read authoritative play, including old writers. This does not acquire an
/// account lock or write state, so it is safe inside the final SMTP guard.
pub async fn activity(
    connection: &mut PgConnection,
    user: Uuid,
) -> Result<Option<Activity>, AuthError> {
    // Row limits do not bound the scan or sort. These limits apply only in the
    // caller's short transaction and also cover legacy-history fallback work.
    sqlx::query("SELECT set_config('statement_timeout','5s',true),set_config('lock_timeout','2s',true),set_config('work_mem','4MB',true),set_config('temp_file_limit','64MB',true)")
        .execute(&mut *connection).await?;
    let created: Option<OffsetDateTime> =
        sqlx::query_scalar("SELECT created_at FROM users WHERE id=$1")
            .bind(user)
            .fetch_optional(&mut *connection)
            .await?;
    let Some(created) = created else {
        return Ok(None);
    };
    let row = sqlx::query("SELECT id,notice_activity_time(r) AS played_at FROM runs r WHERE user_id=$1 AND verified AND notice_activity_time(r) IS NOT NULL ORDER BY played_at DESC,id DESC LIMIT 1")
        .bind(user).fetch_optional(connection).await?;
    Ok(Some(match row {
        Some(row) => Activity {
            at: row.get("played_at"),
            run: Some(row.get("id")),
        },
        None => Activity {
            at: created,
            run: None,
        },
    }))
}

/// Refresh in one short transaction under the account lock. The caller must
/// read its clock after that lock wait. Enabling or sign-in does not alter time.
pub async fn refresh(
    connection: &mut PgConnection,
    user: Uuid,
    now: OffsetDateTime,
) -> Result<Option<IdleState>, AuthError> {
    sqlx::query("SELECT notice_before_write()")
        .execute(&mut *connection)
        .await?;
    let active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id=$1 AND deleted_at IS NULL AND (banned_until IS NULL OR banned_until<=$2))")
        .bind(user).bind(now).fetch_one(&mut *connection).await?;
    if !active {
        return Ok(None);
    }
    let Some(activity) = activity(connection, user).await? else {
        return Ok(None);
    };
    let idle = is_idle(activity.at, now)?;
    notices::ensure(connection, user).await?;
    let row = sqlx::query("SELECT s.idle_epoch,s.pause_notice_epoch,s.idle_anchor_at,s.daily_reminder_generation,u.prefs->'dailyReminder'='true'::jsonb AS enabled FROM retention_notice_state s JOIN users u ON u.id=s.user_id WHERE s.user_id=$1")
        .bind(user).fetch_one(&mut *connection).await?;
    let enabled = row.get::<Option<bool>, _>("enabled").unwrap_or(false);
    let previous: Option<OffsetDateTime> = row.get("idle_anchor_at");
    let mut epoch: i64 = row.get("idle_epoch");
    if idle && previous.is_none() {
        epoch = epoch.checked_add(1).ok_or(AuthError::Unavailable)?;
        sqlx::query("UPDATE retention_notice_state SET idle_paused_at=$2,idle_anchor_at=$3,idle_epoch=$4 WHERE user_id=$1")
            .bind(user).bind(now).bind(activity.at).bind(epoch).execute(&mut *connection).await?;
    } else if idle && previous != Some(activity.at) {
        // A late old result can improve the anchor without ending this pause.
        // Keep its epoch and first notice until verified play is recent again.
        sqlx::query("UPDATE retention_notice_state SET idle_anchor_at=$2 WHERE user_id=$1")
            .bind(user)
            .bind(activity.at)
            .execute(&mut *connection)
            .await?;
    } else if !idle && previous.is_some() {
        // Clearing idle state never changes consent, including while it is off.
        sqlx::query("UPDATE retention_notice_state SET idle_paused_at=NULL,idle_anchor_at=NULL WHERE user_id=$1")
            .bind(user).execute(&mut *connection).await?;
    }
    sqlx::query("UPDATE retention_notice_state SET last_verified_run_at=$2,last_verified_run_id=$3 WHERE user_id=$1")
        .bind(user).bind(activity.run.map(|_| activity.at)).bind(activity.run).execute(&mut *connection).await?;
    if idle && enabled && row.get::<i64, _>("pause_notice_epoch") < epoch {
        if prune(connection, user, now).await? == Pruned::More {
            // Only trusted current state starts this work. An old job cannot
            // supply consent, activity or a delivered pause epoch.
            let hour = now.unix_timestamp().div_euclid(3600);
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.idle.refresh',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"owner":user})).bind(now)
                .bind(format!("notice.idle.refresh:{user}:{epoch}:{hour}")).execute(connection).await?;
        } else {
            sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,idle_epoch,created_at) VALUES($1,$2,'reminderPaused',$3,$4,$5,$6) ON CONFLICT(user_id,idle_epoch) DO NOTHING")
                .bind(Uuid::now_v7()).bind(user).bind(now.date()).bind(row.get::<i64, _>("daily_reminder_generation"))
                .bind(epoch).bind(now).execute(&mut *connection).await?;
            sqlx::query("UPDATE retention_notice_state SET pause_notice_epoch=$2 WHERE user_id=$1")
                .bind(user)
                .bind(epoch)
                .execute(connection)
                .await?;
        }
    }
    Ok(Some(IdleState {
        idle,
        epoch,
        activity,
    }))
}

/// Reserve one display slot with at most64 deletes. More must commit before a
/// continuation; the caller must not insert or advance its pause marker yet.
pub async fn prune(
    connection: &mut PgConnection,
    user: Uuid,
    now: OffsetDateTime,
) -> Result<Pruned, AuthError> {
    Ok(display::prune(connection, user, now, 99).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_336_hour_boundary_has_microsecond_precision() {
        let start = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        assert!(!is_idle(start, start + IDLE_AFTER - Duration::microseconds(1)).unwrap());
        assert!(is_idle(start, start + IDLE_AFTER).unwrap());
        assert!(is_idle(start, start + IDLE_AFTER + Duration::microseconds(1)).unwrap());
    }
    #[test]
    fn activity_in_the_future_is_an_error() {
        let now = OffsetDateTime::UNIX_EPOCH;
        assert!(is_idle(now + Duration::microseconds(1), now).is_err());
    }
    #[test]
    fn offsets_do_not_change_elapsed_time() {
        let start = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        let local = start.to_offset(time::UtcOffset::from_hms(5, 45, 0).unwrap());
        assert!(is_idle(local, start + IDLE_AFTER).unwrap());
        assert!(!is_idle(local, start + IDLE_AFTER - Duration::microseconds(1)).unwrap());
    }
}
