use crate::{JobError, Worker};
use sqlx::Row;
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

pub(super) struct Guard {
    activated: OffsetDateTime,
    players: Vec<(Uuid, bool)>,
}

impl Worker {
    pub(super) async fn lock_duel_accounts(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        duel: Uuid,
    ) -> Result<Guard, JobError> {
        sqlx::query("SET LOCAL statement_timeout='10s'")
            .execute(&mut **tx)
            .await?;
        sqlx::query("SET LOCAL lock_timeout='5s'")
            .execute(&mut **tx)
            .await?;
        sqlx::query("SET LOCAL work_mem='4MB'")
            .execute(&mut **tx)
            .await?;
        sqlx::query("SET LOCAL temp_file_limit='256MB'")
            .execute(&mut **tx)
            .await?;
        let activated: OffsetDateTime = sqlx::query_scalar(
            "SELECT activated_at FROM duel_reward_policy WHERE singleton AND rule_version=1 FOR SHARE",
        )
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(JobError::NotConfigured)?;
        if self.clock.now() < activated {
            return Err(JobError::NotConfigured);
        }
        let players: Vec<(Uuid, bool)> = sqlx::query_as(
            "SELECT user_id,is_ghost FROM duel_players WHERE duel_id=$1 ORDER BY user_id LIMIT 3",
        )
        .bind(duel)
        .fetch_all(&mut **tx)
        .await?;
        if players.len() != 2 || players.iter().all(|(_, ghost)| *ghost) {
            return Err(JobError::Invalid);
        }
        // Account deletion changes these source rows. Take accounts first.
        // NO KEY UPDATE still permits match creation's foreign-key checks.
        for (user, _) in &players {
            let found: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
                    .bind(user)
                    .fetch_optional(&mut **tx)
                    .await?;
            if found.is_none() {
                return Err(JobError::Invalid);
            }
        }
        Ok(Guard { activated, players })
    }

    /// Call after the duel lock. An account/duel race cannot change the set.
    pub(super) async fn prepare_duel_rewards(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        duel: Uuid,
        guard: &Guard,
    ) -> Result<bool, JobError> {
        let current: Vec<(Uuid, bool)> = sqlx::query_as(
            "SELECT user_id,is_ghost FROM duel_players WHERE duel_id=$1 ORDER BY user_id LIMIT 3",
        )
        .bind(duel)
        .fetch_all(&mut **tx)
        .await?;
        if current != guard.players {
            return Err(JobError::Invalid);
        }
        let mut complete = true;
        for (user, ghost) in &guard.players {
            if !ghost {
                complete &= prepare_account(tx, *user, guard.activated).await?;
            }
        }
        Ok(complete)
    }
}

async fn prepare_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    activated: OffsetDateTime,
) -> Result<bool, JobError> {
    sqlx::query("INSERT INTO duel_reward_activation(user_id,rule_version,unknown_time) SELECT $1,1,EXISTS(SELECT 1 FROM duel_players p JOIN duels d ON d.id=p.duel_id WHERE p.user_id=$1 AND NOT p.is_ghost AND d.rating_status='rated' AND d.settled_at IS NULL) ON CONFLICT(user_id) DO NOTHING")
        .bind(user).execute(&mut **tx).await?;
    let progress = sqlx::query("SELECT * FROM duel_reward_activation WHERE user_id=$1 FOR UPDATE")
        .bind(user)
        .fetch_one(&mut **tx)
        .await?;
    if progress.get::<bool, _>("complete") {
        return Ok(true);
    }
    let date = activated.to_offset(UtcOffset::UTC).date();
    let start = date.midnight().assume_utc();
    let rows = sqlx::query("SELECT d.id,d.settled_at,d.is_ghost,d.winner_id,(SELECT user_id FROM duel_players WHERE duel_id=d.id AND user_id<>$1 LIMIT 1) AS opponent FROM duel_players p JOIN duels d ON d.id=p.duel_id WHERE p.user_id=$1 AND NOT p.is_ghost AND d.status='finished' AND d.rating_status='rated' AND d.settled_at>=$2 AND d.settled_at<=$3 AND ($4::timestamptz IS NULL OR (d.settled_at,d.id)>($4,$5)) ORDER BY d.settled_at,d.id LIMIT 65")
        .bind(user).bind(start).bind(activated)
        .bind(progress.get::<Option<OffsetDateTime>, _>("cursor_time"))
        .bind(progress.get::<Option<Uuid>, _>("cursor_id"))
        .fetch_all(&mut **tx).await?;
    let done = rows.len() <= 64;
    let mut count: i64 = progress.get("imported");
    let mut ghosts: i16 = progress.get("paid_ghosts");
    let mut cursor_time: Option<OffsetDateTime> = progress.get("cursor_time");
    let mut cursor_id: Option<Uuid> = progress.get("cursor_id");
    for row in rows.iter().take(64) {
        count = count.checked_add(1).ok_or(JobError::Invalid)?;
        let ghost: bool = row.get("is_ghost");
        let paid_ghost = if ghost && ghosts < 2 {
            ghosts += 1;
            Some(ghosts)
        } else {
            None
        };
        let winner: Option<Uuid> = row.get("winner_id");
        let outcome = result(user, winner);
        cursor_time = Some(row.get("settled_at"));
        cursor_id = Some(row.get("id"));
        sqlx::query("INSERT INTO duel_reward_events(duel_id,user_id,rule_version,settled_at,utc_date,opponent_id,ghost_match,result,daily_ordinal,paid_ghost_ordinal,xp_delta,counted_win,reason) VALUES($1,$2,1,$3,$4,$5,$6,$7,$8,$9,0,$10,'historicalCountOnly')")
            .bind(cursor_id).bind(user).bind(cursor_time).bind(date)
            .bind(row.get::<Option<Uuid>, _>("opponent")).bind(ghost).bind(outcome)
            .bind(count).bind(paid_ghost).bind(!ghost && winner == Some(user))
            .execute(&mut **tx).await?;
    }
    sqlx::query("UPDATE duel_reward_activation SET cursor_time=$2,cursor_id=$3,imported=$4,paid_ghosts=$5,complete=$6 WHERE user_id=$1")
        .bind(user).bind(cursor_time).bind(cursor_id).bind(count).bind(ghosts).bind(done)
        .execute(&mut **tx).await?;
    Ok(done)
}

fn result(user: Uuid, winner: Option<Uuid>) -> &'static str {
    match winner {
        Some(id) if id == user => "win",
        Some(_) => "loss",
        None => "draw",
    }
}

pub(super) async fn decide(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    duel: Uuid,
    user: Uuid,
    opponent: Uuid,
    ghost: bool,
    winner: Option<Uuid>,
    settled: OffsetDateTime,
) -> Result<i64, JobError> {
    let policy: OffsetDateTime = sqlx::query_scalar(
        "SELECT activated_at FROM duel_reward_policy WHERE singleton AND rule_version=1",
    )
    .fetch_one(&mut **tx)
    .await?;
    if settled < policy {
        return Err(JobError::NotConfigured);
    }
    let date = settled.to_offset(UtcOffset::UTC).date();
    let unknown: bool = sqlx::query_scalar(
        "SELECT unknown_time FROM duel_reward_activation WHERE user_id=$1 AND complete AND rule_version=1",
    )
    .bind(user)
    .fetch_one(&mut **tx)
    .await?;
    let prior = sqlx::query("SELECT count(*) AS total,count(paid_ghost_ordinal) AS ghosts FROM duel_reward_events WHERE user_id=$1 AND utc_date=$2")
        .bind(user).bind(date).fetch_one(&mut **tx).await?;
    let ordinal = prior
        .get::<i64, _>("total")
        .checked_add(1)
        .ok_or(JobError::Invalid)?;
    let paid_ghosts: i64 = prior.get("ghosts");
    let missing = unknown && date == policy.to_offset(UtcOffset::UTC).date();
    let reason = if missing {
        "evidenceMissing"
    } else if ordinal > 5 {
        "dayCap"
    } else if ghost && paid_ghosts >= 2 {
        "ghostCap"
    } else {
        "eligible"
    };
    let xp = if reason == "eligible" {
        if winner == Some(user) { 40_i16 } else { 10_i16 }
    } else {
        0
    };
    let ghost_ordinal = (ghost && xp > 0).then_some((paid_ghosts + 1) as i16);
    sqlx::query("INSERT INTO duel_reward_events(duel_id,user_id,rule_version,settled_at,utc_date,opponent_id,ghost_match,result,daily_ordinal,paid_ghost_ordinal,xp_delta,counted_win,reason) VALUES($1,$2,1,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)")
        .bind(duel).bind(user).bind(settled).bind(date).bind(opponent).bind(ghost)
        .bind(result(user,winner)).bind((!missing).then_some(ordinal)).bind(ghost_ordinal)
        .bind(xp).bind(!ghost && winner == Some(user)).bind(reason)
        .execute(&mut **tx).await?;
    Ok(i64::from(xp))
}
