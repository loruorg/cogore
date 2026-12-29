//! Bounded record-notice jobs. History and open-batch storage use the private
//! database helpers. No email or display row is made by source fan-out.
use crate::{Job, JobError, Worker};
use cogore_db::notice_history::{self, Best, Candidate, Metrics, Target, batch};
use serde::Deserialize;
use sqlx::{PgConnection, Row, postgres::PgRow};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

#[path = "record_notices/state.rs"]
mod state;
use state::{Pin, Source};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    run_id: Uuid,
}

impl Worker {
    pub(crate) async fn record_notice_source(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let pack = self.leaderboard_pack().await?;
        let mut read = self.pool.acquire().await?;
        let Some(hint) = Source::load(&mut read, input.run_id, false).await? else {
            return Ok(());
        };
        let recipient = if let Some(pin) = &hint.recipient {
            Some(pin.user)
        } else if hint.phase == "friends" {
            next_friend(&mut read, &hint).await?
        } else {
            None
        };
        drop(read);
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        let mut accounts = vec![hint.user];
        accounts.extend(recipient);
        accounts.sort_unstable();
        accounts.dedup();
        sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
            .bind(&accounts)
            .fetch_all(&mut *tx)
            .await?;
        for user in &accounts {
            sqlx::query("INSERT INTO retention_notice_state(user_id) SELECT id FROM users WHERE id=$1 ON CONFLICT DO NOTHING")
                .bind(user).execute(&mut *tx).await?;
        }
        sqlx::query("SELECT user_id FROM retention_notice_state WHERE user_id=ANY($1) ORDER BY user_id FOR UPDATE")
            .bind(&accounts).fetch_all(&mut *tx).await?;
        // A missing account/source is a completed deletion, not new work.
        let Some(mut source) = Source::load(&mut tx, input.run_id, true).await? else {
            return Ok(());
        };
        if !source.same_cursor(&hint) {
            return Err(JobError::Continue);
        }
        if matches!(source.phase.as_str(), "done" | "skipped") {
            return Ok(());
        }
        // Page progress and its continuation commit together. A retry after
        // that commit must not process another page under the old job ID.
        let page_committed: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE dedupe_key=$1)")
                .bind(format!("notice.record.source:continue:{}", job.id))
                .fetch_one(&mut *tx)
                .await?;
        if page_committed {
            return Ok(());
        }
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(crate::leaderboards::VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        let content_current = version_is_current(
            crate::leaderboards::check_version(&mut tx, &pack.content_version).await,
        )?;
        let sim_current =
            version_is_current(self.check_reverify_sim(&mut tx, &pack.sim_version).await)?;
        let now = self.clock.now();
        let trusted = content_current
            && sim_current
            && pack.levels.get(&source.level).is_some_and(|built| {
                built.spec.seed.to_string() == source.seed
                    && source.sim == pack.sim_version
                    && source.content == pack.content_version
            });
        if !trusted
            || !source.valid_time(now)
            || !source.eligible
            || !source.current_peer(&mut tx, now).await?
            || current_metrics(&mut tx, &source, source.user, source.run).await? != Some(source.new)
        {
            source.skip(&mut tx).await?;
        } else if source.phase == "source" {
            let page = notice_history::scan_page(
                &mut tx,
                source.user,
                source.before,
                source.cursor,
                source.target(),
                source.previous,
            )
            .await?;
            source.save_source_page(&mut tx, page).await?;
        } else {
            if source.recipient.is_none() {
                let live = next_friend(&mut tx, &source).await?;
                if live != recipient {
                    return Err(JobError::Continue);
                }
                if let Some(user) = recipient {
                    if let Some(pin) = pin_friend(&mut tx, &source, user, self.clock.now()).await? {
                        source.set_recipient(&mut tx, pin).await?;
                    } else {
                        source.advance_friend(&mut tx, user).await?;
                    }
                } else {
                    source.finish(&mut tx).await?;
                }
            }
            if let Some(pin) = source.recipient.clone() {
                if pin.date != self.clock.now().date()
                    || !pin_current(&mut tx, &source, &pin, self.clock.now()).await?
                {
                    decide(&mut tx, &source, &pin, None, "changed", self.clock.now()).await?;
                    source.advance_friend(&mut tx, pin.user).await?;
                } else {
                    let page = notice_history::scan_page(
                        &mut tx,
                        pin.user,
                        source.before,
                        pin.cursor,
                        source.target(),
                        pin.best,
                    )
                    .await?;
                    if page.done {
                        let mask = notice_history::crossing(
                            Metrics(source.previous.values()),
                            source.new,
                            Metrics(page.best.values()),
                        )?;
                        let valid = mask != 0
                            && selected_evidence_current(
                                &mut tx, &source, pin.user, page.best, mask,
                            )
                            .await?;
                        let mut completed = pin;
                        completed.best = page.best;
                        decide(
                            &mut tx,
                            &source,
                            &completed,
                            valid.then_some(mask),
                            if mask == 0 { "no_crossing" } else { "invalid" },
                            self.clock.now(),
                        )
                        .await?;
                        source.advance_friend(&mut tx, completed.user).await?;
                    } else {
                        source.save_recipient_page(&mut tx, page).await?;
                    }
                }
            }
        }
        self.lock_stats_lease(job, &mut tx).await?;
        // A waited-for lease cannot commit a page or placement for the old day.
        // An already expired source may still commit its terminal skipped state.
        let final_now = self.clock.now();
        if final_now.date() != now.date()
            || (source.valid_time(now) && !source.valid_time(final_now))
        {
            return Err(JobError::Continue);
        }
        self.lock_stats_lease(job, &mut tx).await?;
        if matches!(source.phase.as_str(), "source" | "friends") {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.record.source',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"runId":source.run})).bind(self.clock.now())
                .bind(format!("notice.record.source:continue:{}",job.id)).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

async fn next_friend(
    connection: &mut PgConnection,
    source: &Source,
) -> Result<Option<Uuid>, JobError> {
    // Read one raw candidate. Filtering before the limit could scan every late
    // friendship. Check eligibility only after the complete pair is locked.
    Ok(sqlx::query_scalar("SELECT f.friend_id FROM friends f WHERE (f.user_id,f.friend_id)>=($1::uuid,COALESCE($2::uuid,'00000000-0000-0000-0000-000000000000'::uuid)) AND f.user_id<=$1 AND ($2::uuid IS NULL OR f.friend_id>$2) ORDER BY f.user_id,f.friend_id LIMIT 1")
        .bind(source.user).bind(source.friend_cursor).fetch_optional(connection).await?)
}
async fn pin_friend(
    connection: &mut PgConnection,
    source: &Source,
    user: Uuid,
    now: OffsetDateTime,
) -> Result<Option<Pin>, JobError> {
    let row=sqlx::query("SELECT i.id,s.friend_record_generation,s.friend_digest_generation,u.prefs->'friendRecordNotices'='true'::jsonb AS record_on,u.prefs->'friendRecordDigest'='true'::jsonb AS digest_on FROM users u JOIN retention_notice_state s ON s.user_id=u.id JOIN friends f ON f.user_id=$1 AND f.friend_id=u.id JOIN friends back ON back.user_id=u.id AND back.friend_id=$1 AND back.notice_incarnation=f.notice_incarnation JOIN friendship_incarnations i ON i.id=f.notice_incarnation WHERE u.id=$2 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$3) AND i.creation_revision<=$4")
        .bind(source.user).bind(user).bind(now).bind(source.before).fetch_optional(connection).await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let record = row
        .try_get::<Option<bool>, _>("record_on")?
        .unwrap_or(false)
        .then(|| row.get("friend_record_generation"));
    let digest = row
        .try_get::<Option<bool>, _>("digest_on")?
        .unwrap_or(false)
        .then(|| row.get("friend_digest_generation"));
    Ok((record.is_some() || digest.is_some()).then_some(Pin {
        user,
        incarnation: row.try_get("id")?,
        record,
        digest,
        date: now.date(),
        cursor: None,
        best: Best::default(),
    }))
}
async fn pin_current(
    connection: &mut PgConnection,
    source: &Source,
    pin: &Pin,
    now: OffsetDateTime,
) -> Result<bool, JobError> {
    Ok(pin_friend(connection, source, pin.user, now)
        .await?
        .is_some_and(|current| current.incarnation == pin.incarnation))
}
fn version_is_current(result: Result<(), JobError>) -> Result<bool, JobError> {
    match result {
        Ok(()) => Ok(true),
        Err(JobError::SourceChanged) => Ok(false),
        Err(error) => Err(error),
    }
}
async fn current_metrics(
    connection: &mut PgConnection,
    source: &Source,
    user: Uuid,
    run: Uuid,
) -> Result<Option<Metrics>, JobError> {
    let row = sqlx::query("SELECT notice_metric_value(c.report,'costUsdMonth')::float8 AS cost,notice_metric_value(c.report,'p99Ms')::float8 AS p99,notice_parts_value(c.report)::bigint AS parts FROM campaign_run_results($1,$2,$3,$4) c JOIN runs r ON r.id=c.run_id WHERE c.run_id=$5 AND r.user_id=$6")
        .bind(&source.level).bind(&source.seed).bind(&source.sim).bind(&source.content).bind(run).bind(user)
        .fetch_optional(connection).await?;
    row.map(|row| {
        Ok(Metrics([
            row.try_get("cost")?,
            row.try_get("p99")?,
            row.try_get::<Option<i64>, _>("parts")?.map(|n| n as f64),
        ]))
    })
    .transpose()
}
async fn selected_evidence_current(
    connection: &mut PgConnection,
    source: &Source,
    user: Uuid,
    target: Best,
    mask: u8,
) -> Result<bool, JobError> {
    for (owner, evidence) in [(source.user, source.previous), (user, target)] {
        for index in 0..3 {
            if mask & (1 << index) != 0 {
                let saved = evidence.0[index].ok_or(JobError::Invalid)?;
                if current_metrics(connection, source, owner, saved.run)
                    .await?
                    .is_none_or(|current| current.0[index] != Some(saved.value))
                {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}
async fn decide(
    connection: &mut PgConnection,
    source: &Source,
    pin: &Pin,
    metrics: Option<u8>,
    reason: &str,
    now: OffsetDateTime,
) -> Result<(), JobError> {
    let current = pin_friend(connection, source, pin.user, now).await?;
    for (purpose, generation) in [
        (batch::Purpose::Record, pin.record),
        (batch::Purpose::Digest, pin.digest),
    ] {
        let Some(generation) = generation else {
            continue;
        };
        let seen:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_decisions WHERE source_run_id=$1 AND recipient_id=$2 AND purpose=$3)")
            .bind(source.run).bind(pin.user).bind(purpose.name()).fetch_one(&mut *connection).await?;
        if seen {
            continue;
        }
        let consent_current = current.as_ref().is_some_and(|current| {
            current.incarnation == pin.incarnation
                && match purpose {
                    batch::Purpose::Record => current.record == Some(generation),
                    batch::Purpose::Digest => current.digest == Some(generation),
                }
        });
        let (result, reason) = if !consent_current {
            ("skipped", "no_consent")
        } else if let Some(metrics) = metrics {
            let reference = batch::Reference {
                candidate: Candidate {
                    revision: source.revision,
                    source: source.run,
                    peer: source.user,
                    level: source.level.clone(),
                    metrics,
                },
                visibility_epoch: source.epoch,
                incarnation: pin.incarnation,
                sim: source.sim.clone(),
                content: source.content.clone(),
                seed: source.seed.clone(),
                accepted: source.accepted,
                source: source.new,
                previous: source.previous,
                target: pin.best,
            };
            match batch::place(
                connection,
                batch::Batch {
                    owner: pin.user,
                    purpose,
                    generation,
                    date: pin.date,
                },
                now,
                &reference,
            )
            .await?
            {
                batch::Placement::Selected => ("selected", "crossed"),
                batch::Placement::Discarded => ("discarded", "outside_first_three"),
                batch::Placement::Sealed => ("skipped", "sealed"),
                batch::Placement::Changed => ("skipped", "changed"),
            }
        } else {
            ("skipped", reason)
        };
        sqlx::query("INSERT INTO notice_record_decisions(source_run_id,recipient_id,purpose,generation,bucket,before_revision,result,reason) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
            .bind(source.run).bind(pin.user).bind(purpose.name()).bind(generation).bind(pin.date).bind(source.before)
            .bind(result).bind(reason).execute(&mut *connection).await?;
    }
    Ok(())
}
