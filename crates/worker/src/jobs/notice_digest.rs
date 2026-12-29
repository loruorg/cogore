//! One immutable closed-week selection and at most one SMTP start.
use crate::{Job, JobError, Worker};
use cogore_db::notice_history::{self, Target, current, digest, visible};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Postgres, Row, Transaction};
use time::{Date, OffsetDateTime};
use uuid::Uuid;
#[path = "notice_digest_message.rs"]
mod message;
#[path = "notice_digest_prepare.rs"]
mod prepare;
#[path = "notice_digest_send.rs"]
mod send;

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Payload {
    Scan { week: String, after: Option<Uuid> },
    Send { owner: Uuid, week: String },
}
struct Authority {
    pack: std::sync::Arc<cogore_content::CorePack>,
    hash: [u8; 32],
}
impl Authority {
    fn new(pack: std::sync::Arc<cogore_content::CorePack>) -> Result<Self, JobError> {
        let mut value = serde_json::to_value(&*pack).map_err(|_| JobError::Invalid)?;
        value.sort_all_objects();
        let hash =
            *blake3::hash(&serde_json::to_vec(&value).map_err(|_| JobError::Invalid)?).as_bytes();
        Ok(Self { pack, hash })
    }
    fn target(&self, member: &digest::Member) -> Result<Option<current::CurrentTarget>, JobError> {
        let level = &member.reference().candidate.level;
        let Some(built) = self.pack.levels.get(level) else {
            return Ok(None);
        };
        Ok(Some(current::CurrentTarget::from_trusted(
            Target {
                level,
                seed: &built.spec.seed.to_string(),
                sim: &self.pack.sim_version,
                content: &self.pack.content_version,
            },
            self.hash,
        )?))
    }
}
fn week(value: &str) -> Result<digest::Week, JobError> {
    if value.len() != 10 {
        return Err(JobError::Invalid);
    }
    let date = Date::parse(
        value,
        &time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
            .map_err(|_| JobError::Invalid)?,
    )
    .map_err(|_| JobError::Invalid)?;
    if date.to_string() != value {
        return Err(JobError::Invalid);
    }
    digest::Week::checked(date).map_err(|_| JobError::Invalid)
}
fn lease(job: &Job) -> digest::Lease {
    digest::Lease {
        id: job.id,
        token: job.lease,
    }
}
fn active(week: digest::Week, now: OffsetDateTime) -> bool {
    digest::Window::at(now).is_some_and(|window| window.week() == week)
}
async fn enqueue(
    connection: &mut PgConnection,
    payload: &Payload,
    at: OffsetDateTime,
    key: &str,
) -> Result<(), JobError> {
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'email.friend_digest',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
        .bind(Uuid::now_v7()).bind(serde_json::to_value(payload).map_err(|_|JobError::Invalid)?).bind(at).bind(key).execute(connection).await?;
    Ok(())
}
impl Worker {
    pub async fn schedule_friend_digests(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let Some(window) = digest::Window::at(now) else {
            return Ok(());
        };
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        enqueue(
            &mut tx,
            &Payload::Scan {
                week: window.week().date().to_string(),
                after: None,
            },
            now,
            &format!("email.friend_digest:scan:{}", window.week().date()),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn friend_digest(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        match input {
            Payload::Scan { week: value, after } => {
                self.scan_friend_digests(job, week(&value)?, after).await
            }
            Payload::Send { owner, week: value } => {
                self.send_friend_digest(job, owner, week(&value)?).await
            }
        }
    }
    async fn scan_friend_digests(
        &self,
        job: &Job,
        week: digest::Week,
        after: Option<Uuid>,
    ) -> Result<(), JobError> {
        if !active(week, self.clock.now()) {
            return Ok(());
        }
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        let page = digest::scan_users(&mut tx, after).await?;
        let mut owners = vec![];
        // Each raw owner has one indexed seven-date lookup. Consent and email
        // are checked by the send job; no filtered global scan is used here.
        for owner in &page.owners {
            let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest' AND bucket>=$2 AND bucket<$2+7)")
                .bind(owner).bind(week.date()).fetch_one(&mut *tx).await?;
            if exists {
                owners.push(*owner);
            }
        }
        self.digest_lease(job, &mut tx).await?;
        if !active(week, self.clock.now()) {
            return Ok(());
        }
        for owner in owners {
            enqueue(
                &mut tx,
                &Payload::Send {
                    owner,
                    week: week.date().to_string(),
                },
                self.clock.now(),
                &format!("email.friend_digest:send:{owner}:{}", week.date()),
            )
            .await?;
        }
        if let Some(after) = page.after {
            enqueue(
                &mut tx,
                &Payload::Scan {
                    week: week.date().to_string(),
                    after: Some(after),
                },
                self.clock.now(),
                &format!("email.friend_digest:scan-page:{}:{after}", week.date()),
            )
            .await?;
        }
        self.digest_lease(job, &mut tx).await?;
        if !active(week, self.clock.now()) {
            return Ok(());
        }
        tx.commit().await?;
        Ok(())
    }
    async fn digest_lease(
        &self,
        job: &Job,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<(), JobError> {
        let until:Option<OffsetDateTime>=sqlx::query_scalar("SELECT locked_until FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' FOR UPDATE")
            .bind(job.id).bind(job.lease).fetch_optional(&mut **tx).await?;
        if until.is_none_or(|until| until <= self.clock.now()) {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
    async fn digest_defer(
        &self,
        job: &Job,
        owner: Uuid,
        week: digest::Week,
    ) -> Result<(), JobError> {
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        // Owner-only closure can skip a missed slot without a new peer hint.
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(owner)
            .fetch_optional(&mut *tx)
            .await?;
        self.digest_continue(job, owner, week, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
    async fn digest_continue(
        &self,
        job: &Job,
        owner: Uuid,
        week: digest::Week,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<(), JobError> {
        // Lock the attempt before the lease, even for a pure continuation.
        sqlx::query("SELECT user_id FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 FOR UPDATE").bind(owner).bind(week.date()).fetch_optional(&mut **tx).await?;
        self.digest_lease(job, tx).await?;
        let now = self.clock.now();
        let next = digest::Window::at(now)
            .filter(|window| window.week() == week)
            .and_then(|window| window.next(now));
        if let Some(at) = next {
            enqueue(
                tx,
                &Payload::Send {
                    owner,
                    week: week.date().to_string(),
                },
                at,
                &format!("email.friend_digest:continue:{}", job.id),
            )
            .await?;
        } else {
            digest::skip(tx, owner, week, lease(job), &|| self.clock.now()).await?;
        }
        Ok(())
    }
    async fn digest_version(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        authority: &Authority,
    ) -> Result<(), JobError> {
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(crate::leaderboards::VERSION_LOCK)
            .execute(&mut **tx)
            .await?;
        crate::leaderboards::check_version(tx, &authority.pack.content_version).await?;
        self.check_reverify_sim(tx, &authority.pack.sim_version)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_payloads_reject_unknown_fields_and_noncanonical_weeks() {
        let owner = Uuid::nil();
        for value in [
            serde_json::json!({"type":"send","owner":owner,"week":"2026-10-05","skipPrivacy":true}),
            serde_json::json!({"type":"scan","week":"2026-10-05","after":null,"generation":0}),
            serde_json::json!({"type":"retry","owner":owner,"week":"2026-10-05"}),
        ] {
            assert!(serde_json::from_value::<Payload>(value).is_err());
        }
        for value in [
            "2026-10-06",
            "2026-1-05",
            "2026-10-05Z",
            " 2026-10-05",
            "2026-02-30",
        ] {
            assert!(week(value).is_err());
        }
        assert_eq!(week("2026-10-05").unwrap().date().to_string(), "2026-10-05");
    }
}
