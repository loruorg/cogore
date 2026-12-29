//! Rebuild public aggregate caches from Postgres. No player identity leaves this job.
use crate::{Job, JobError, Worker};
use object_store::{
    Attribute, Attributes, ObjectStore, ObjectStoreExt, PutMode, PutOptions, UpdateVersion,
    path::Path,
};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    #[serde(default)]
    after: String,
}
impl Worker {
    pub async fn schedule_histograms(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'stats.histograms','{}',$2,$3) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7()).bind(now).bind(format!("stats.histograms:{}",now.unix_timestamp().div_euclid(600))).execute(&self.pool).await?;
        Ok(())
    }
    pub(crate) async fn refresh_histograms(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        if input.after.len() > 512 {
            return Err(JobError::Invalid);
        }
        let levels: Vec<String> = sqlx::query_scalar("SELECT DISTINCT level_ref FROM level_stats WHERE level_ref>$1 ORDER BY level_ref LIMIT 65")
            .bind(&input.after).fetch_all(&self.pool).await?;
        for level in levels.iter().take(64) {
            self.refresh_histogram(job, level).await?;
        }
        if levels.len() > 64 {
            let mut tx = self.pool.begin().await?;
            self.lock_stats_lease(job, &mut tx).await?;
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'stats.histograms',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"after":levels[63]})).bind(self.clock.now())
                .bind(format!("stats.histograms:continue:{}",job.id)).execute(&mut *tx).await?;
            tx.commit().await?;
        }
        Ok(())
    }
    pub(crate) async fn lock_stats_lease(
        &self,
        job: &Job,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<(), JobError> {
        let active: Option<bool> = sqlx::query_scalar("SELECT true FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 FOR UPDATE")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).fetch_optional(&mut **tx).await?;
        if active != Some(true) {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
    async fn refresh_histogram(&self, job: &Job, level: &str) -> Result<(), JobError> {
        if level.is_empty() || level.len() > 512 {
            return Err(JobError::Invalid);
        }
        let store = self.public.as_ref().ok_or(JobError::NotConfigured)?;
        let mut redis = self
            .redis
            .as_ref()
            .ok_or(JobError::NotConfigured)?
            .get_multiplexed_async_connection()
            .await?;
        let mut tx = self.pool.begin().await?;
        self.lock_stats_lease(job, &mut tx).await?;
        // Serialize writers for a level, including two different cron windows.
        // External writes also need their own fences: cancellation releases a
        // database lock but cannot withdraw an already-sent remote request.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,72041))")
            .bind(level)
            .execute(&mut *tx)
            .await?;
        let generation = crate::cache::next_generation(&mut tx).await?;
        let key = Path::from(format!(
            "hist/{}.json",
            blake3::hash(level.as_bytes()).to_hex()
        ));
        let mode = match store.head(&key).await {
            Ok(meta) => PutMode::Update(UpdateVersion {
                e_tag: Some(meta.e_tag.ok_or(JobError::Invalid)?),
                version: meta.version,
            }),
            Err(object_store::Error::NotFound { .. }) => PutMode::Create,
            Err(error) => return Err(error.into()),
        };
        let rows=sqlx::query("SELECT metric,bucket,count FROM level_stats WHERE level_ref=$1 AND count>0 ORDER BY metric,bucket LIMIT 1025")
            .bind(level).fetch_all(&mut *tx).await?;
        if rows.len() > 1024 {
            return Err(JobError::Invalid);
        }
        let mut buckets = [Vec::new(), Vec::new(), Vec::new()];
        let mut cache_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let metric: String = row.get("metric");
            let bucket: i32 = row.get("bucket");
            let count: i64 = row.get("count");
            let index = match metric.as_str() {
                "cost" => 0,
                "p99" => 1,
                "parts" => 2,
                _ => return Err(JobError::Invalid),
            };
            let (lower, upper) = if metric == "parts" {
                if !(0..=500).contains(&bucket) {
                    return Err(JobError::Invalid);
                }
                (f64::from(bucket), f64::from(bucket + 1))
            } else {
                if !(-100..=100).contains(&bucket) {
                    return Err(JobError::Invalid);
                }
                if bucket == -100 {
                    (0., 0.)
                } else {
                    (2_f64.powi(bucket), 2_f64.powi(bucket + 1))
                }
            };
            buckets[index].push(serde_json::json!({"lower":lower,"upper":upper,"count":count}));
            cache_rows.push((index + 3, bucket, count));
        }
        let updated_at = self
            .clock
            .now()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| JobError::Invalid)?;
        // This CDN-only field makes each body unique, even if aggregate values
        // and the clock time did not change. It prevents an ETag ABA match.
        let bytes=serde_json::to_vec(&serde_json::json!({"levelRef":level,"cost":buckets[0],"p99":buckets[1],"parts":buckets[2],"updatedAt":updated_at,"cacheGeneration":generation})).map_err(|_|JobError::Invalid)?;
        let mut attributes = Attributes::new();
        attributes.insert(Attribute::ContentType, "application/json".into());
        attributes.insert(Attribute::CacheControl, "public, max-age=600".into());
        store
            .put_opts(
                &key,
                bytes.clone().into(),
                PutOptions {
                    mode,
                    attributes,
                    ..Default::default()
                },
            )
            .await?;
        let script = redis::Script::new(crate::cache::HISTOGRAM_REPLACE);
        let mut invocation = script.prepare_invoke();
        for suffix in ["generation", "json", "cost", "p99", "parts"] {
            invocation.key(format!("{}:hist:{level}:{suffix}", self.namespace));
        }
        invocation.arg(&generation).arg(bytes);
        for (index, bucket, count) in cache_rows {
            invocation.arg(index).arg(bucket).arg(count);
        }
        if invocation.invoke_async::<i64>(&mut redis).await? != 1 {
            return Err(JobError::LeaseLost);
        }
        tx.commit().await?;
        Ok(())
    }
}
