//! Bounded daily record sealing. Pending current evidence never seals a batch.
use crate::{Job, JobError, Worker};
use cogore_db::notice_history::{self, batch, display, visible};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Row};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Purpose {
    #[serde(rename = "friendRecordNotices")]
    Record,
    #[serde(rename = "friendDigest")]
    Digest,
}
impl Purpose {
    fn name(self) -> &'static str {
        match self {
            Self::Record => "friendRecordNotices",
            Self::Digest => "friendDigest",
        }
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    bucket: String,
    owner: Uuid,
    purpose: Purpose,
}
#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Payload {
    Scan { hour: i64, after: Option<Cursor> },
    Batch { owner: Uuid, bucket: String },
    Digest { owner: Uuid, bucket: String },
}

impl Worker {
    pub async fn schedule_record_seals(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let hour = now.unix_timestamp().div_euclid(3600);
        let payload = Payload::Scan { hour, after: None };
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        enqueue(
            &mut tx,
            &payload,
            now,
            &format!("notice.record.seal:scan:{hour}"),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn seal_record_notice(&self, job: &Job) -> Result<(), JobError> {
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        match payload {
            Payload::Scan { hour, after } => self.scan_record_seals(job, hour, after).await,
            Payload::Batch { owner, bucket } => {
                self.seal_record_batch(job, owner, date(&bucket)?, batch::Purpose::Record)
                    .await
            }
            Payload::Digest { owner, bucket } => {
                self.seal_record_batch(job, owner, date(&bucket)?, batch::Purpose::Digest)
                    .await
            }
        }
    }

    async fn scan_record_seals(
        &self,
        job: &Job,
        hour: i64,
        after: Option<Cursor>,
    ) -> Result<(), JobError> {
        let now = self.clock.now();
        if now.unix_timestamp().div_euclid(3600) != hour {
            return Ok(());
        }
        let after_date = after.as_ref().map(|key| date(&key.bucket)).transpose()?;
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        let rows = sqlx::query("SELECT bucket,user_id,purpose FROM notice_record_batches WHERE state='open' AND (bucket,user_id,purpose)>(COALESCE($1::date,'-infinity'::date),$2::uuid,$3::text) AND bucket<$4 ORDER BY bucket,user_id,purpose LIMIT 33")
            .bind(after_date).bind(after.as_ref().map_or(Uuid::nil(), |key| key.owner))
            .bind(after.as_ref().map_or("", |key| key.purpose.name())).bind(now.date())
            .fetch_all(&mut *tx).await?;
        self.lock_stats_lease(job, &mut tx).await?;
        if self.clock.now().unix_timestamp().div_euclid(3600) != hour {
            return Ok(());
        }
        for row in rows.iter().take(32) {
            let owner: Uuid = row.try_get("user_id")?;
            let bucket: Date = row.try_get("bucket")?;
            let payload = match row.try_get::<String, _>("purpose")?.as_str() {
                "friendRecordNotices" => Payload::Batch {
                    owner,
                    bucket: bucket.to_string(),
                },
                "friendDigest" => Payload::Digest {
                    owner,
                    bucket: bucket.to_string(),
                },
                _ => return Err(JobError::Invalid),
            };
            let key = if row.try_get::<String, _>("purpose")? == Purpose::Record.name() {
                format!("notice.record.seal:batch:{owner}:{bucket}:{hour}")
            } else {
                format!("notice.record.seal:digest:{owner}:{bucket}:{hour}")
            };
            enqueue(&mut tx, &payload, self.clock.now(), &key).await?;
        }
        if rows.len() > 32 {
            let last = &rows[31];
            let purpose = match last.try_get::<String, _>("purpose")?.as_str() {
                "friendRecordNotices" => Purpose::Record,
                "friendDigest" => Purpose::Digest,
                _ => return Err(JobError::Invalid),
            };
            let next = Payload::Scan {
                hour,
                after: Some(Cursor {
                    bucket: last.try_get::<Date, _>("bucket")?.to_string(),
                    owner: last.try_get("user_id")?,
                    purpose,
                }),
            };
            enqueue(&mut tx, &next, self.clock.now(), &continuation(job)).await?;
        }
        self.lock_stats_lease(job, &mut tx).await?;
        if self.clock.now().unix_timestamp().div_euclid(3600) != hour {
            return Err(JobError::Continue);
        }
        tx.commit().await?;
        Ok(())
    }

    async fn seal_record_batch(
        &self,
        job: &Job,
        owner: Uuid,
        bucket: Date,
        purpose: batch::Purpose,
    ) -> Result<(), JobError> {
        let pack = self.leaderboard_pack().await?;
        let mut read = self.pool.acquire().await?;
        let Some(generation) = sqlx::query_scalar("SELECT generation FROM notice_record_batches WHERE user_id=$1 AND purpose=$3 AND bucket=$2 AND state='open'")
            .bind(owner).bind(bucket).bind(purpose.name()).fetch_optional(&mut *read).await? else { return Ok(()); };
        let key = batch::Batch {
            owner,
            purpose,
            generation,
            date: bucket,
        };
        let hint = visible::references(&mut read, key).await?;
        drop(read);
        // Content loading, full pack hashing and target construction precede locks.
        let targets = hint
            .iter()
            .map(|reference| {
                if pack.levels.contains_key(&reference.candidate.level) {
                    crate::notice_current::trusted_target(&pack, &reference.candidate.level)
                        .map(Some)
                } else {
                    Ok(None)
                }
            })
            .collect::<Result<Vec<_>, JobError>>()?;
        let mut accounts = vec![owner];
        accounts.extend(hint.iter().map(|reference| reference.candidate.peer));
        accounts.sort_unstable();
        accounts.dedup();
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        sqlx::query("SELECT notice_before_write()")
            .execute(&mut *tx)
            .await?;
        let present: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE",
        )
        .bind(&accounts)
        .fetch_all(&mut *tx)
        .await?;
        if !present.contains(&owner) {
            return Ok(());
        }
        sqlx::query("SELECT user_id FROM retention_notice_state WHERE user_id=$1 FOR UPDATE")
            .bind(owner)
            .fetch_optional(&mut *tx)
            .await?;
        let row = sqlx::query("SELECT state,generation FROM notice_record_batches WHERE user_id=$1 AND purpose=$3 AND bucket=$2 FOR UPDATE")
            .bind(owner).bind(bucket).bind(purpose.name()).fetch_optional(&mut *tx).await?;
        let Some(row) = row else {
            return Ok(());
        };
        if row.try_get::<String, _>("state")? != "open" {
            return Ok(());
        }
        if row.try_get::<i64, _>("generation")? != generation {
            return Err(JobError::Continue);
        }
        let references = visible::references(&mut tx, key).await?;
        if !same_references(&hint, &references) {
            return Err(JobError::Continue);
        }
        if sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM jobs WHERE dedupe_key=$1)")
            .bind(continuation(job))
            .fetch_one(&mut *tx)
            .await?
        {
            return Ok(());
        }
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(crate::leaderboards::VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        crate::leaderboards::check_version(&mut tx, &pack.content_version).await?;
        self.check_reverify_sim(&mut tx, &pack.sim_version).await?;
        let now = self.clock.now();
        if bucket >= now.date() {
            return Ok(());
        }
        let eligible = now.date() - bucket <= Duration::days(90)
            && visible::consent_current(&mut tx, key, now).await?;
        let mut kept = Vec::new();
        let mut pending = false;
        if eligible {
            for (reference, target) in references.iter().zip(&targets) {
                let Some(target) = target else {
                    continue;
                };
                match visible::check(&mut tx, owner, reference, target, now).await? {
                    visible::CurrentStatus::Visible(_) => kept.push(reference.candidate.source),
                    visible::CurrentStatus::Hidden => {}
                    visible::CurrentStatus::Pending => pending = true,
                }
            }
        }
        let mut again = pending;
        if !pending && !kept.is_empty() && purpose == batch::Purpose::Record {
            // At most64 obsolete display keys leave in one transaction. If more
            // remain, finish pruning on a fresh job before publishing this item.
            again = display::prune(&mut tx, owner, now, 99).await? == display::Pruned::More;
        }
        if again {
            enqueue(
                &mut tx,
                &match purpose {
                    batch::Purpose::Record => Payload::Batch {
                        owner,
                        bucket: bucket.to_string(),
                    },
                    batch::Purpose::Digest => Payload::Digest {
                        owner,
                        bucket: bucket.to_string(),
                    },
                },
                now + Duration::seconds(5),
                &continuation(job),
            )
            .await?;
        } else {
            sqlx::query("DELETE FROM notice_record_refs WHERE user_id=$1 AND purpose=$4 AND bucket=$2 AND NOT(source_run_id=ANY($3::uuid[]))")
                .bind(owner).bind(bucket).bind(&kept).bind(purpose.name()).execute(&mut *tx).await?;
            sqlx::query("UPDATE notice_record_batches SET state=$3 WHERE user_id=$1 AND purpose=$4 AND bucket=$2")
                .bind(owner).bind(bucket).bind(if kept.is_empty() { "skipped" } else { "sealed" }).bind(purpose.name())
                .execute(&mut *tx).await?;
            if !kept.is_empty() && purpose == batch::Purpose::Record {
                sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,created_at,batch_purpose) VALUES($1,$2,'friendRecordBeaten',$3,$4,$5,'friendRecordNotices') ON CONFLICT(user_id,kind,bucket) DO NOTHING")
                    .bind(Uuid::now_v7()).bind(owner).bind(bucket).bind(generation).bind(now)
                    .execute(&mut *tx).await?;
            }
        }
        self.lock_stats_lease(job, &mut tx).await?;
        if self.clock.now().date() != now.date() {
            return Err(JobError::Continue);
        }
        self.lock_stats_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

fn same_references(first: &[batch::Reference], second: &[batch::Reference]) -> bool {
    first.len() == second.len()
        && first.iter().zip(second).all(|(a, b)| {
            a.candidate == b.candidate
                && a.visibility_epoch == b.visibility_epoch
                && a.incarnation == b.incarnation
                && a.sim == b.sim
                && a.content == b.content
                && a.seed == b.seed
                && a.accepted == b.accepted
                && a.source == b.source
                && a.previous == b.previous
                && a.target == b.target
        })
}
fn continuation(job: &Job) -> String {
    format!("notice.record.seal:continue:{}", job.id)
}
fn date(raw: &str) -> Result<Date, JobError> {
    if raw.len() != 10 {
        return Err(JobError::Invalid);
    }
    let parsed = Date::parse(
        raw,
        &time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
            .map_err(|_| JobError::Invalid)?,
    )
    .map_err(|_| JobError::Invalid)?;
    if parsed.to_string() != raw {
        return Err(JobError::Invalid);
    }
    Ok(parsed)
}
async fn enqueue(
    connection: &mut PgConnection,
    payload: &Payload,
    at: OffsetDateTime,
    key: &str,
) -> Result<(), JobError> {
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.record.seal',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
        .bind(Uuid::now_v7()).bind(serde_json::to_value(payload).map_err(|_|JobError::Invalid)?)
        .bind(at).bind(key).execute(connection).await?;
    Ok(())
}
