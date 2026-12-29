//! Exact new Daily cohorts and bounded historical award delivery.
use crate::{Job, JobError, Worker};
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Payload {
    Close {
        n: i32,
    },
    Award {
        n: i32,
        #[serde(default)]
        after: i64,
        /// Rule 2 ranks can repeat. The page key is (rank, user id).
        #[serde(default, rename = "afterUser")]
        after_user: Option<Uuid>,
    },
}

/// Rule 2 (RET-08): candidates use rank(), so ties at the cutoff all earn the mark.
const RULE: i32 = 2;

// No public-identity filter is part of an earned competition result.
const VALID: &str = "FROM daily_results dr JOIN runs r ON r.id=dr.run_id JOIN daily_levels d ON d.n=dr.n WHERE dr.n=$1 AND r.user_id=dr.user_id AND r.mode='daily' AND r.verified AND r.report->>'pass'='true' AND r.level_ref='daily:'||dr.n::text AND r.score=dr.score AND r.seed=d.level_spec->>'seed' AND dr.created_at=r.created_at AND dr.created_at>=(d.date::timestamp AT TIME ZONE 'UTC') AND dr.created_at<((d.date+1)::timestamp AT TIME ZONE 'UTC')";

impl Worker {
    pub async fn schedule_daily_marks(&self) -> Result<(), JobError> {
        let cutoff = self.mark_cutoff().await?;
        let now = self.clock.now();
        let rows:Vec<i32> = sqlx::query_scalar("SELECT n FROM daily_levels d WHERE date>=$1 AND date<$2 AND status='published' AND NOT EXISTS(SELECT 1 FROM daily_mark_cohorts c WHERE c.n=d.n) ORDER BY date,n LIMIT 32")
            .bind(cutoff).bind(now.date()).fetch_all(&self.pool).await?;
        for n in rows {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'marks.daily',$2,$3,$4) ON CONFLICT(dedupe_key) DO UPDATE SET status='pending',attempts=0,locked_until=NULL,lease_id=NULL,last_error=NULL,run_at=EXCLUDED.run_at WHERE jobs.status='failed'")
                .bind(Uuid::now_v7()).bind(json!({"type":"close","n":n})).bind(now)
                .bind(format!("marks.daily.close:{n}")).execute(&self.pool).await?;
        }
        Ok(())
    }
    async fn mark_cutoff(&self) -> Result<Date, JobError> {
        let value: serde_json::Value =
            sqlx::query_scalar("SELECT value FROM feature_flags WHERE key='marks.daily.starts_on'")
                .fetch_one(&self.pool)
                .await?;
        let text = value
            .as_str()
            .filter(|v| v.len() == 10)
            .ok_or(JobError::Invalid)?;
        Date::parse(
            text,
            &time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
                .map_err(|_| JobError::Invalid)?,
        )
        .map_err(|_| JobError::Invalid)
    }
    pub(crate) async fn daily_marks(&self, job: &Job) -> Result<(), JobError> {
        match serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)? {
            Payload::Close { n } if n > 0 => self.close_mark_cohort(job, n).await,
            Payload::Award {
                n,
                after,
                after_user,
            } if n > 0 && after >= 0 => self.award_daily_page(job, n, after, after_user).await,
            _ => Err(JobError::Invalid),
        }
    }
    async fn close_mark_cohort(&self, job: &Job, n: i32) -> Result<(), JobError> {
        let cutoff = self.mark_cutoff().await?;
        let mut tx = self.pool.begin().await?;
        // work_mem applies to each SQL operation, not the whole process.
        sqlx::query("SET LOCAL work_mem='4MB'")
            .execute(&mut *tx)
            .await?;
        sqlx::query("SET LOCAL temp_file_limit='256MB'")
            .execute(&mut *tx)
            .await?;
        sqlx::query("SET LOCAL max_parallel_workers_per_gather=0")
            .execute(&mut *tx)
            .await?;
        sqlx::query("SET LOCAL statement_timeout='10s'")
            .execute(&mut *tx)
            .await?;
        sqlx::query("SET LOCAL lock_timeout='5s'")
            .execute(&mut *tx)
            .await?;
        let day = sqlx::query("SELECT date,status FROM daily_levels WHERE n=$1 FOR UPDATE")
            .bind(n)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(JobError::Invalid)?;
        let date: Date = day.get("date");
        let now = self.clock.now();
        if date < cutoff || date >= now.date() || day.get::<&str, _>("status") != "published" {
            return Err(JobError::Invalid);
        }
        self.lock_mark_lease(job, &mut tx).await?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM daily_mark_cohorts WHERE n=$1)")
                .bind(n)
                .fetch_one(&mut *tx)
                .await?;
        if !exists {
            let count: i64 =
                sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {VALID}")))
                    .bind(n)
                    .fetch_one(&mut *tx)
                    .await?;
            let close = date
                .next_day()
                .ok_or(JobError::Invalid)?
                .midnight()
                .assume_utc();
            sqlx::query("INSERT INTO daily_mark_cohorts(n,closed_at,participant_count,finalized_at,rule_version) VALUES($1,$2,$3,$4,$5)")
                .bind(n).bind(close).bind(count).bind(now).bind(RULE).execute(&mut *tx).await?;
            // The exclusive day lock blocks ranked commits. The delete guard
            // cannot see this uncommitted marker and preserves all source rows.
            // RET-08: equal scores share a rank, so every player at the cutoff score earns the mark.
            sqlx::query(sqlx::AssertSqlSafe(format!("INSERT INTO daily_mark_candidates(n,user_id,rank,run_id,score,submitted_at) SELECT $1,user_id,rank,run_id,score,created_at FROM (SELECT dr.user_id,dr.run_id,dr.score,dr.created_at,rank() OVER(ORDER BY dr.score DESC) AS rank {VALID}) ranked WHERE rank<=$2/100")))
                .bind(n).bind(count).execute(&mut *tx).await?;
        }
        self.enqueue_mark_page(&mut tx, n, 0, None, now).await?;
        self.lock_mark_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
    async fn enqueue_mark_page(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        n: i32,
        after: i64,
        after_user: Option<Uuid>,
        now: OffsetDateTime,
    ) -> Result<(), JobError> {
        let (payload, key) = match after_user {
            None => (
                json!({"type":"award","n":n,"after":after}),
                format!("marks.daily.award:{n}:{after}"),
            ),
            Some(user) => (
                json!({"type":"award","n":n,"after":after,"afterUser":user}),
                format!("marks.daily.award:{n}:{after}:{user}"),
            ),
        };
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'marks.daily',$2,$3,$4) ON CONFLICT(dedupe_key) DO UPDATE SET status='pending',attempts=0,locked_until=NULL,lease_id=NULL,last_error=NULL,run_at=EXCLUDED.run_at WHERE jobs.status='failed'")
            .bind(Uuid::now_v7()).bind(payload).bind(now)
            .bind(key).execute(&mut **tx).await?;
        Ok(())
    }
    async fn award_daily_page(
        &self,
        job: &Job,
        n: i32,
        after: i64,
        after_user: Option<Uuid>,
    ) -> Result<(), JobError> {
        // A page without a user key starts after a whole rank (rule 1 and the first page).
        let rows=sqlx::query("SELECT user_id,rank FROM daily_mark_candidates WHERE n=$1 AND (rank>$2 OR (rank=$2 AND $3::uuid IS NOT NULL AND user_id>$3)) ORDER BY rank,user_id LIMIT 65")
            .bind(n).bind(after).bind(after_user).fetch_all(&self.pool).await?;
        for row in rows.iter().take(64) {
            let user: Uuid = row.get("user_id");
            let mut tx = self.pool.begin().await?;
            sqlx::query("SET LOCAL lock_timeout='5s'")
                .execute(&mut *tx)
                .await?;
            let present: Option<bool> =
                sqlx::query_scalar("SELECT true FROM users WHERE id=$1 FOR UPDATE")
                    .bind(user)
                    .fetch_optional(&mut *tx)
                    .await?;
            self.lock_mark_lease(job, &mut tx).await?;
            if present == Some(true) {
                let candidate=sqlx::query("SELECT a.rank,a.run_id,a.score,c.closed_at,c.participant_count,c.rule_version FROM daily_mark_candidates a JOIN daily_mark_cohorts c ON c.n=a.n WHERE a.n=$1 AND a.user_id=$2")
                    .bind(n).bind(user).fetch_optional(&mut *tx).await?;
                if let Some(value) = candidate {
                    let rank: i64 = value.get("rank");
                    let count: i64 = value.get("participant_count");
                    let rule = value.get::<i32, _>("rule_version");
                    if rank > count / 100 || !(1..=RULE).contains(&rule) {
                        return Err(JobError::Invalid);
                    }
                    cogore_db::marks::award(&mut tx,user,cogore_db::marks::Kind::Daily,value.get("closed_at"),json!({
                        "rule":rule,"n":n,"rank":rank,"participants":count,
                        "runId":value.get::<Uuid,_>("run_id"),"score":value.get::<i32,_>("score")
                    })).await?;
                }
            }
            self.lock_mark_lease(job, &mut tx).await?;
            tx.commit().await?;
        }
        let mut tx = self.pool.begin().await?;
        self.lock_mark_lease(job, &mut tx).await?;
        if rows.len() > 64 {
            self.enqueue_mark_page(
                &mut tx,
                n,
                rows[63].get("rank"),
                Some(rows[63].get("user_id")),
                self.clock.now(),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn lock_mark_lease(
        &self,
        job: &Job,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<(), JobError> {
        self.lock_stats_lease(job, tx).await?;
        let live: bool = sqlx::query_scalar(
            "SELECT locked_until>$3 FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running'",
        )
        .bind(job.id)
        .bind(job.lease)
        .bind(self.clock.now())
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or(false);
        if !live {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
}
