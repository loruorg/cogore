//! A new evaluation never changes a source run or a competition result.
use crate::{Job, JobError, Worker, leaderboards};
use cogore_content::{BoardSnapshot, CorePack};
use cogore_sim::{SimInput, SimOptions, Simulator};
use object_store::{ObjectStoreExt, path::Path};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

const SIM_KEY: &str = "leaderboard.sim_version";
const RUN_PAGE: usize = 8;
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Payload {
    #[serde(rename_all = "camelCase")]
    Scan {
        source_version: String,
        sim_version: String,
        #[serde(default)]
        after: String,
    },
    #[serde(rename_all = "camelCase")]
    Runs {
        source_version: String,
        sim_version: String,
        level: String,
        runs: Vec<Uuid>,
    },
}
struct Evaluation {
    status: &'static str,
    report: Option<Value>,
    hash: Option<Vec<u8>>,
    reason: Option<&'static str>,
}
impl Evaluation {
    fn invalid(reason: &'static str) -> Self {
        Self {
            status: "invalid",
            report: None,
            hash: None,
            reason: Some(reason),
        }
    }
}
fn version(value: &str) -> Result<[u32; 3], JobError> {
    if value.len() > 128 {
        return Err(JobError::Invalid);
    }
    let mut fields = value.split('.');
    let mut result = [0; 3];
    for target in &mut result {
        let field = fields.next().ok_or(JobError::Invalid)?;
        if field.is_empty()
            || (field.len() > 1 && field.starts_with('0'))
            || !field.bytes().all(|c| c.is_ascii_digit())
        {
            return Err(JobError::Invalid);
        }
        *target = field.parse().map_err(|_| JobError::Invalid)?;
    }
    if fields.next().is_some() {
        return Err(JobError::Invalid);
    }
    Ok(result)
}
fn major_upgrade(source: &str, target: &str) -> Result<bool, JobError> {
    let source = version(source)?;
    let target = version(target)?;
    if target < source {
        return Err(JobError::SourceChanged);
    }
    Ok(target[0] > source[0])
}
impl Worker {
    #[cfg(feature = "integration-tests")]
    pub fn with_reverify_write_gate(
        mut self,
        ready: std::sync::Arc<tokio::sync::Notify>,
        release: std::sync::Arc<tokio::sync::Semaphore>,
    ) -> Self {
        self.reverify_write_gate = Some((ready, release));
        self
    }
    pub(crate) async fn check_or_init_sim_version(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        expected: &str,
    ) -> Result<(), JobError> {
        version(expected)?;
        sqlx::query(
            "INSERT INTO feature_flags(key,value) VALUES($1,$2) ON CONFLICT(key) DO NOTHING",
        )
        .bind(SIM_KEY)
        .bind(json!(expected))
        .execute(&mut **tx)
        .await?;
        self.check_reverify_sim(tx, expected).await
    }
    pub(crate) async fn check_reverify_sim(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        expected: &str,
    ) -> Result<(), JobError> {
        let actual: Option<Value> =
            sqlx::query_scalar("SELECT value FROM feature_flags WHERE key=$1")
                .bind(SIM_KEY)
                .fetch_optional(&mut **tx)
                .await?;
        if actual.as_ref().and_then(Value::as_str) == Some(expected) {
            Ok(())
        } else {
            Err(JobError::SourceChanged)
        }
    }
    /// Caller holds the exclusive deployment lock. First deployment registers a baseline.
    pub(crate) async fn set_reverify_version(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        pack: &CorePack,
    ) -> Result<(), JobError> {
        version(&pack.sim_version)?;
        let old: Option<Value> = sqlx::query_scalar("SELECT value FROM feature_flags WHERE key=$1")
            .bind(SIM_KEY)
            .fetch_optional(&mut **tx)
            .await?;
        if let Some(old) = old
            && major_upgrade(old.as_str().ok_or(JobError::Invalid)?, &pack.sim_version)?
        {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'runs.reverify',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                    .bind(Uuid::now_v7()).bind(json!({"type":"scan","sourceVersion":pack.content_version,"simVersion":pack.sim_version}))
                    .bind(self.clock.now()).bind(format!("runs.reverify:{}:{}",pack.sim_version,pack.content_version)).execute(&mut **tx).await?;
        }
        sqlx::query("INSERT INTO feature_flags(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
            .bind(SIM_KEY).bind(json!(pack.sim_version)).execute(&mut **tx).await?;
        Ok(())
    }
    async fn reverify_lock(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        job: &Job,
        pack: &CorePack,
    ) -> Result<(), JobError> {
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(leaderboards::VERSION_LOCK)
            .execute(&mut **tx)
            .await?;
        leaderboards::check_version(tx, &pack.content_version).await?;
        self.check_reverify_sim(tx, &pack.sim_version).await?;
        self.lock_stats_lease(job, tx).await?;
        // A row lock can wait. Check time again after that wait has ended.
        self.lock_stats_lease(job, tx).await
    }
    pub(crate) async fn reverify_runs(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let pack = self.leaderboard_pack().await?;
        let (source, sim) = match &input {
            Payload::Scan {
                source_version,
                sim_version,
                ..
            }
            | Payload::Runs {
                source_version,
                sim_version,
                ..
            } => (source_version.clone(), sim_version.clone()),
        };
        if source != pack.content_version || sim != pack.sim_version {
            return Err(JobError::SourceChanged);
        }
        match input {
            Payload::Scan { after, .. } => {
                if after.len() > 128 {
                    return Err(JobError::Invalid);
                }
                let levels: Vec<_> = pack
                    .levels
                    .keys()
                    .filter(|id| *id > &after)
                    .take(9)
                    .collect();
                let mut tx = self.pool.begin().await?;
                self.reverify_lock(&mut tx, job, &pack).await?;
                for level in levels.iter().take(8) {
                    // One best source run per account, then at most 1,000 accounts.
                    let runs:Vec<Uuid> = sqlx::query_scalar("SELECT id FROM (SELECT DISTINCT ON(user_id) id,user_id,score,created_at FROM runs WHERE level_ref=$1 AND mode IN ('practice','ranked') AND user_id IS NOT NULL AND verified AND report->>'pass'='true' ORDER BY user_id,score DESC,created_at,id) best ORDER BY score DESC,created_at,user_id LIMIT 1000")
                        .bind(level.as_str()).fetch_all(&mut *tx).await?;
                    for (page, runs) in runs.chunks(RUN_PAGE).enumerate() {
                        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'runs.reverify',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                            .bind(Uuid::now_v7()).bind(json!({"type":"runs","sourceVersion":source,"simVersion":sim,"level":level,"runs":runs})).bind(self.clock.now())
                            .bind(format!("runs.reverify:page:{}:{}:{level}:{page}",pack.sim_version,pack.content_version)).execute(&mut *tx).await?;
                    }
                }
                if levels.len() > 8 {
                    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'runs.reverify',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                        .bind(Uuid::now_v7()).bind(json!({"type":"scan","sourceVersion":source,"simVersion":sim,"after":levels[7]})).bind(self.clock.now())
                        .bind(format!("runs.reverify:continue:{}",job.id)).execute(&mut *tx).await?;
                }
                tx.commit().await?;
            }
            Payload::Runs { level, runs, .. } => {
                if runs.is_empty()
                    || runs.len() > RUN_PAGE
                    || !pack.levels.contains_key(&level)
                    || runs.iter().collect::<std::collections::BTreeSet<_>>().len() != runs.len()
                {
                    return Err(JobError::Invalid);
                }
                for run in runs {
                    let mut tx = self.pool.begin().await?;
                    self.reverify_lock(&mut tx, job, &pack).await?;
                    let row = sqlx::query("SELECT r.* FROM runs r WHERE r.id=$1 AND r.level_ref=$2 AND r.mode IN ('practice','ranked') AND r.verified AND r.report->>'pass'='true' AND NOT EXISTS(SELECT 1 FROM run_evaluations e WHERE e.run_id=r.id AND e.sim_version=$3 AND e.content_version=$4)")
                        .bind(run).bind(&level).bind(&pack.sim_version).bind(&pack.content_version).fetch_optional(&mut *tx).await?;
                    tx.commit().await?;
                    let Some(row) = row else {
                        continue;
                    };
                    let evaluation = self.evaluate_run(&pack, &level, &row).await?;
                    #[cfg(feature = "integration-tests")]
                    if let Some((ready, release)) = &self.reverify_write_gate {
                        ready.notify_one();
                        release
                            .acquire()
                            .await
                            .map_err(|_| JobError::Invalid)?
                            .forget();
                    }
                    let mut tx = self.pool.begin().await?;
                    let owner = row.get::<Option<Uuid>, _>("user_id");
                    if let Some(owner) = owner {
                        let locked: Option<Uuid> = sqlx::query_scalar(
                            "SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE",
                        )
                        .bind(owner)
                        .fetch_optional(&mut *tx)
                        .await?;
                        if locked.is_none() {
                            continue;
                        }
                    }
                    // Account first, then repeat version/lease checks. A late
                    // result receives its revision only at the final write.
                    self.reverify_lock(&mut tx, job, &pack).await?;
                    let current: Option<Uuid> = sqlx::query_scalar("SELECT id FROM runs WHERE id=$1 AND user_id IS NOT DISTINCT FROM $2 AND board_hash=$3 AND level_ref=$4 AND mode IN ('practice','ranked') AND verified AND report->>'pass'='true' FOR UPDATE")
                        .bind(run).bind(owner).bind(row.get::<String,_>("board_hash")).bind(&level)
                        .fetch_optional(&mut *tx).await?;
                    if current.is_none() {
                        continue;
                    }
                    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(run_id,sim_version,content_version) DO NOTHING")
                        .bind(run).bind(&pack.sim_version).bind(&pack.content_version).bind(evaluation.status).bind(evaluation.report).bind(evaluation.hash).bind(evaluation.reason).bind(self.clock.now()).execute(&mut *tx).await?;
                    self.lock_stats_lease(job, &mut tx).await?;
                    cogore_db::notice_history::finalize(&mut tx, self.clock.now()).await?;
                    let live: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3)")
                        .bind(job.id).bind(job.lease).bind(self.clock.now()).fetch_one(&mut *tx).await?;
                    if !live {
                        return Err(JobError::LeaseLost);
                    }
                    tx.commit().await?;
                }
            }
        }
        Ok(())
    }
    async fn evaluate_run(
        &self,
        pack: &CorePack,
        level: &str,
        row: &sqlx::postgres::PgRow,
    ) -> Result<Evaluation, JobError> {
        let bytes = if let Some(board) = row.get::<Option<Value>, _>("board") {
            let bytes = serde_json::to_vec(&board).map_err(|_| JobError::Invalid)?;
            if bytes.len() > 256 * 1024 {
                return Ok(Evaluation::invalid("invalid_board"));
            }
            bytes
        } else {
            let Some(key) = row.get::<Option<String>, _>("board_key") else {
                return Ok(Evaluation::invalid("invalid_board"));
            };
            let object = self
                .private
                .as_ref()
                .ok_or(JobError::NotConfigured)?
                .get(&Path::from(key))
                .await?;
            if object.meta.size > 512 * 1024 {
                return Ok(Evaluation::invalid("invalid_board"));
            }
            let bytes = object.bytes().await?;
            let decoded = tokio::task::spawn_blocking(move || {
                use std::io::Read;
                let mut out = Vec::new();
                zstd::stream::read::Decoder::new(bytes.as_ref())
                    .map_err(|_| ())?
                    .take(256 * 1024 + 1)
                    .read_to_end(&mut out)
                    .map_err(|_| ())?;
                if out.len() > 256 * 1024 {
                    Err(())
                } else {
                    Ok(out)
                }
            })
            .await
            .map_err(|_| JobError::Invalid)?;
            let Ok(bytes) = decoded else {
                return Ok(Evaluation::invalid("invalid_board"));
            };
            bytes
        };
        let Ok(board): Result<BoardSnapshot, _> = serde_json::from_slice(&bytes) else {
            return Ok(Evaluation::invalid("invalid_board"));
        };
        let built = &pack.levels[level];
        let saved = (|| {
            let report: cogore_sim::TestReport = serde_json::from_value(row.get("report")).ok()?;
            Some(SimInput {
                board,
                level: built.spec.clone(),
                seed: built.spec.seed,
                par: Some(built.par.clone()),
                answer: row
                    .get::<Option<Value>, _>("answer")
                    .filter(|value| !value.is_null())
                    .map(serde_json::from_value)
                    .transpose()
                    .ok()?,
                checkpoints: serde_json::from_value(row.get("checkpoints")).ok()?,
                lab: row
                    .get::<Option<Value>, _>("lab")
                    .filter(|value| !value.is_null())
                    .map(serde_json::from_value)
                    .transpose()
                    .ok()?,
                options: SimOptions {
                    sandbox: false,
                    timeline: false,
                    visual: false,
                    edits: report.edits,
                    hint_tier: u8::try_from(row.get::<i16, _>("hint_tier")).ok()?,
                    ..Default::default()
                },
            })
        })();
        let Some(input) = saved else {
            return Ok(Evaluation::invalid("invalid_saved_input"));
        };
        let simulator = Simulator::new(
            pack.catalog.clone(),
            pack.protocols.clone(),
            pack.network.clone(),
            pack.prices
                .get(&built.spec.price_table)
                .ok_or(JobError::Invalid)?
                .clone(),
        );
        tokio::task::spawn_blocking(move || match simulator.run(&input) {
            Ok(output) => Ok(Evaluation {
                status: if output.report.pass { "pass" } else { "fail" },
                report: Some(serde_json::to_value(output.report).map_err(|_| JobError::Invalid)?),
                hash: Some(output.hash.to_vec()),
                reason: None,
            }),
            Err(cogore_sim::SimError::Invalid(_)) => Ok(Evaluation::invalid("invalid_input")),
            Err(cogore_sim::SimError::Unsupported(_)) => {
                Ok(Evaluation::invalid("unsupported_input"))
            }
        })
        .await
        .map_err(|_| JobError::Invalid)?
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simulator_major_is_an_explicit_numeric_boundary() {
        assert_eq!(version("1.20.300").unwrap(), [1, 20, 300]);
        assert!(major_upgrade("1.99.99", "2.0.0").unwrap());
        assert!(!major_upgrade("1.9.9", "1.10.0").unwrap());
        assert!(!major_upgrade("1.9.9", "1.9.10").unwrap());
        assert!(!major_upgrade("1.9.9", "1.9.9").unwrap());
        assert!(matches!(
            major_upgrade("2.0.0", "1.99.99"),
            Err(JobError::SourceChanged)
        ));
        assert!(matches!(
            major_upgrade("1.10.0", "1.9.9"),
            Err(JobError::SourceChanged)
        ));
        assert!(version("2.0.0").unwrap()[0] > version("1.99.99").unwrap()[0]);
        assert_eq!(version("1.9.0").unwrap()[0], version("1.8.9").unwrap()[0]);
        for value in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.3-beta",
            "1.2.3\n",
            "4294967296.0.0",
        ] {
            assert!(version(value).is_err(), "{value}");
        }
    }
}
