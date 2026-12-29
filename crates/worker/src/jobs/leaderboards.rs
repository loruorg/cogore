//! Internal bounded mirrors. Public reads retain their live SQL privacy checks.
use crate::{Job, JobError, Worker};
use cogore_content::CorePack;
use serde::Deserialize;
use sqlx::Row;
use std::{collections::BTreeMap, sync::Arc};
use uuid::Uuid;

const SOURCE_KEY: &str = "leaderboard.source_version";
pub(crate) const VERSION_LOCK: i64 = 72042;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    source_version: String,
    #[serde(default)]
    after: String,
}
#[derive(Debug)]
struct Entry {
    user: Uuid,
    run: Option<Uuid>,
    score: f64,
}

impl Worker {
    pub(crate) async fn leaderboard_pack(&self) -> Result<Arc<CorePack>, JobError> {
        self.leaderboard_content
            .get_or_try_init(|| async {
                let path = self
                    .config
                    .content_pack_path
                    .clone()
                    .ok_or(JobError::NotConfigured)?;
                tokio::task::spawn_blocking(move || {
                    cogore_common::content::load(
                        std::path::Path::new(&path),
                        cogore_sim::SIM_VERSION,
                    )
                    .map_err(|_| JobError::Invalid)
                })
                .await
                .map_err(|_| JobError::Invalid)?
            })
            .await
            .cloned()
    }
    /// Explicit deployment action. Normal scheduling never advances this value.
    pub async fn set_leaderboard_source_version(&self) -> Result<(), JobError> {
        let pack = self.leaderboard_pack().await?;
        valid_version(&pack.content_version)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        self.set_reverify_version(&mut tx, &pack).await?;
        sqlx::query("INSERT INTO feature_flags(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
            .bind(SOURCE_KEY).bind(serde_json::json!(pack.content_version)).execute(&mut *tx).await?;
        // Retain source runs; discard only internal snapshots from an old pack.
        sqlx::query("DELETE FROM leaderboard_snapshot_sets WHERE source_version<>$1")
            .bind(&pack.content_version)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn schedule_leaderboards(&self) -> Result<(), JobError> {
        let pack = self.leaderboard_pack().await?;
        valid_version(&pack.content_version)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO feature_flags(key,value) VALUES($1,$2) ON CONFLICT(key) DO NOTHING",
        )
        .bind(SOURCE_KEY)
        .bind(serde_json::json!(pack.content_version))
        .execute(&mut *tx)
        .await?;
        check_version(&mut tx, &pack.content_version).await?;
        self.check_or_init_sim_version(&mut tx, &pack.sim_version)
            .await?;
        let now = self.clock.now();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'lb.snapshot',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7()).bind(serde_json::json!({"sourceVersion":pack.content_version})).bind(now)
            .bind(format!("lb.snapshot:{}:{}",pack.content_version,now.unix_timestamp().div_euclid(3600))).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn snapshot_leaderboards(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        valid_version(&input.source_version)?;
        if input.after.len() > 512 {
            return Err(JobError::Invalid);
        }
        let pack = self.leaderboard_pack().await?;
        if pack.content_version != input.source_version {
            return Err(JobError::SourceChanged);
        }
        let mut scopes = vec!["duel".to_owned()];
        for id in pack.levels.keys() {
            for metric in ["cost", "p99", "parts"] {
                scopes.push(format!("level:{id}:{metric}"));
            }
        }
        let today = self.clock.now().date();
        let dailies:Vec<i32>=sqlx::query_scalar("SELECT n FROM daily_levels WHERE status='published' AND date<=$1 AND date>$1-30 ORDER BY n LIMIT 30")
            .bind(today).fetch_all(&self.pool).await?;
        scopes.extend(dailies.into_iter().map(|n| format!("daily:{n}")));
        scopes.sort_unstable();
        let page: Vec<_> = scopes
            .into_iter()
            .filter(|scope| scope > &input.after)
            .take(33)
            .collect();
        // Also reject stale jobs when this continuation has no remaining scopes.
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        check_version(&mut tx, &input.source_version).await?;
        self.check_reverify_sim(&mut tx, &pack.sim_version).await?;
        self.lock_stats_lease(job, &mut tx).await?;
        tx.commit().await?;
        for scope in page.iter().take(32) {
            self.snapshot_scope(job, &pack, scope).await?;
        }
        if page.len() > 32 {
            let mut tx = self.pool.begin().await?;
            sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
                .bind(VERSION_LOCK)
                .execute(&mut *tx)
                .await?;
            check_version(&mut tx, &input.source_version).await?;
            self.check_reverify_sim(&mut tx, &pack.sim_version).await?;
            self.lock_stats_lease(job, &mut tx).await?;
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'lb.snapshot',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"sourceVersion":input.source_version,"after":page[31]})).bind(self.clock.now())
                .bind(format!("lb.snapshot:continue:{}",job.id)).execute(&mut *tx).await?;
            tx.commit().await?;
        }
        Ok(())
    }
    async fn snapshot_scope(
        &self,
        job: &Job,
        pack: &CorePack,
        scope: &str,
    ) -> Result<(), JobError> {
        if scope.len() > 512 {
            return Err(JobError::Invalid);
        }
        let mut redis = self
            .redis
            .as_ref()
            .ok_or(JobError::NotConfigured)?
            .get_multiplexed_async_connection()
            .await?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        check_version(&mut tx, &pack.content_version).await?;
        self.check_reverify_sim(&mut tx, &pack.sim_version).await?;
        self.lock_stats_lease(job, &mut tx).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,72043))")
            .bind(scope)
            .execute(&mut *tx)
            .await?;
        let generation = crate::cache::next_generation(&mut tx).await?;
        let entries = self.leaderboard_entries(&mut tx, pack, scope).await?;
        let key = format!("{}:lb:{scope}", self.namespace);
        let keys = [
            key.clone(),
            format!("{key}:generation"),
            format!("{key}:source"),
        ];
        let script = redis::Script::new(REPLACE);
        let mut invocation = script.prepare_invoke();
        invocation
            .key(&keys)
            .arg(&generation)
            .arg(&pack.content_version)
            .arg(if scope.starts_with("daily:") {
                30 * 86400
            } else {
                0
            });
        for entry in &entries {
            invocation.arg(entry.score).arg(entry.user.to_string());
        }
        if invocation.invoke_async::<i64>(&mut redis).await? != 1 {
            return Err(JobError::LeaseLost);
        }
        // The source owns ranks. Redis's UUID tie ordering is never a rank.
        let (cached_generation, cached_source, cached): (String, String, Vec<(String, f64)>) =
            redis::pipe()
                .atomic()
                .get(&keys[1])
                .get(&keys[2])
                .zrange_withscores(&key, 0, 1000)
                .query_async(&mut redis)
                .await?;
        if cached_generation != generation
            || cached_source != pack.content_version
            || !same_entries(&entries, &cached)
        {
            return Err(JobError::Invalid);
        }
        let changed=sqlx::query("INSERT INTO leaderboard_snapshot_sets(scope,captured_at,source_version,generation,entry_count) VALUES($1,$2,$3,$4,$5) ON CONFLICT(scope) DO UPDATE SET captured_at=EXCLUDED.captured_at,source_version=EXCLUDED.source_version,generation=EXCLUDED.generation,entry_count=EXCLUDED.entry_count WHERE leaderboard_snapshot_sets.generation<EXCLUDED.generation")
            .bind(scope).bind(self.clock.now()).bind(&pack.content_version).bind(generation.parse::<i64>().map_err(|_|JobError::Invalid)?).bind(entries.len() as i32).execute(&mut *tx).await?;
        if changed.rows_affected() != 1 {
            return Err(JobError::LeaseLost);
        }
        sqlx::query("DELETE FROM leaderboard_snapshot_entries WHERE scope=$1")
            .bind(scope)
            .execute(&mut *tx)
            .await?;
        if !entries.is_empty() {
            let mut insert = sqlx::QueryBuilder::new(
                "INSERT INTO leaderboard_snapshot_entries(scope,rank,user_id,score,run_id) ",
            );
            insert.push_values(entries.iter().enumerate(), |mut row, (rank, entry)| {
                row.push_bind(scope)
                    .push_bind((rank + 1) as i32)
                    .push_bind(entry.user)
                    .push_bind(entry.score)
                    .push_bind(entry.run);
            });
            insert.build().execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn leaderboard_entries(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        pack: &CorePack,
        scope: &str,
    ) -> Result<Vec<Entry>, JobError> {
        let mut sql = sqlx::QueryBuilder::<sqlx::Postgres>::new("WITH entries AS (");
        let ascending;
        if scope == "duel" {
            sql.push("SELECT user_id,rating AS score,updated_at AS submitted_at,NULL::uuid AS run_id FROM ratings WHERE games>0");
            ascending = false;
        } else if let Some(n) = scope.strip_prefix("daily:") {
            let n = n.parse::<i32>().map_err(|_| JobError::Invalid)?;
            sql.push("SELECT d.user_id,d.score::float8 AS score,d.created_at AS submitted_at,d.run_id FROM daily_results d JOIN runs r ON r.id=d.run_id JOIN daily_levels l ON l.n=d.n WHERE r.user_id=d.user_id AND r.verified AND r.report->>'pass'='true' AND l.status='published' AND l.date<=").push_bind(self.clock.now().date()).push(" AND d.n=").push_bind(n);
            ascending = false;
        } else if let Some(level_metric) = scope.strip_prefix("level:") {
            let (level, metric) = level_metric.rsplit_once(':').ok_or(JobError::Invalid)?;
            let built = pack.levels.get(level).ok_or(JobError::Invalid)?;
            let field = match metric {
                "cost" => "costUsdMonth",
                "p99" => "p99Ms",
                "parts" => "parts",
                _ => return Err(JobError::Invalid),
            };
            sql.push("SELECT DISTINCT ON(r.user_id) r.user_id,(c.report->>").push_bind(field).push(")::float8 AS score,r.created_at AS submitted_at,r.id AS run_id FROM campaign_run_results(").push_bind(level).push(",").push_bind(built.spec.seed.to_string()).push(",").push_bind(&pack.sim_version).push(",").push_bind(&pack.content_version).push(") c JOIN runs r ON r.id=c.run_id WHERE r.user_id IS NOT NULL ORDER BY r.user_id,score,r.created_at,r.id");
            ascending = true;
        } else {
            return Err(JobError::Invalid);
        }
        // Lock each selected account through both cache and snapshot writes.
        // PostgreSQL rechecks an account changed while this query waits.
        sql.push(") SELECT e.user_id,e.score,e.run_id FROM entries e JOIN users u ON u.id=e.user_id WHERE u.show_on_leaderboards AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=").push_bind(self.clock.now()).push(") ORDER BY e.score ").push(if ascending{"ASC"}else{"DESC"}).push(",e.submitted_at,e.user_id LIMIT 1000 FOR SHARE OF u");
        let rows = sql.build().fetch_all(&mut **tx).await?;
        rows.into_iter()
            .map(|row| {
                let score: f64 = row.try_get("score")?;
                if !score.is_finite() {
                    return Err(JobError::Invalid);
                }
                Ok(Entry {
                    user: row.try_get("user_id")?,
                    score,
                    run: row.try_get("run_id")?,
                })
            })
            .collect()
    }
}
fn valid_version(value: &str) -> Result<(), JobError> {
    if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
        Err(JobError::Invalid)
    } else {
        Ok(())
    }
}
pub(crate) async fn check_version(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    expected: &str,
) -> Result<(), JobError> {
    let actual: Option<serde_json::Value> =
        sqlx::query_scalar("SELECT value FROM feature_flags WHERE key=$1")
            .bind(SOURCE_KEY)
            .fetch_optional(&mut **tx)
            .await?;
    if actual.as_ref().and_then(serde_json::Value::as_str) != Some(expected) {
        Err(JobError::SourceChanged)
    } else {
        Ok(())
    }
}
fn same_entries(expected: &[Entry], actual: &[(String, f64)]) -> bool {
    if expected.len() != actual.len() || actual.len() > 1000 {
        return false;
    }
    let parsed: Option<BTreeMap<Uuid, f64>> = actual
        .iter()
        .map(|(user, score)| {
            if !score.is_finite() {
                return None;
            }
            Some((Uuid::parse_str(user).ok()?, *score))
        })
        .collect();
    parsed.is_some_and(|map| {
        map.len() == expected.len()
            && expected
                .iter()
                .all(|entry| map.get(&entry.user) == Some(&entry.score))
    })
}
const REPLACE: &str = r#"
local generation = ARGV[1]
if #generation ~= 19 or not string.match(generation, '^%d+$') or generation == '0000000000000000000' or generation > '9223372036854775807' then return redis.error_reply('Invalid generation') end
local current = redis.call('GET',KEYS[2])
if current then
  if #current ~= 19 or not string.match(current, '^%d+$') then return redis.error_reply('Invalid stored generation') end
  if current >= generation then return 0 end
end
redis.call('DEL',KEYS[1])
for i=4,#ARGV,2 do redis.call('ZADD',KEYS[1],ARGV[i],ARGV[i+1]) end
redis.call('SET',KEYS[2],generation)
redis.call('SET',KEYS[3],ARGV[2])
if tonumber(ARGV[3])>0 then for i=1,3 do redis.call('EXPIRE',KEYS[i],ARGV[3]) end end
return 1
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_and_cache_checks_reject_unbounded_or_changed_values() {
        assert!(valid_version("").is_err());
        assert!(valid_version(&"a".repeat(129)).is_err());
        assert!(valid_version("version\n").is_err());
        assert!(valid_version(&"a".repeat(128)).is_ok());
        let id = Uuid::now_v7();
        let expected = [Entry {
            user: id,
            run: None,
            score: 12.5,
        }];
        assert!(same_entries(&expected, &[(id.to_string(), 12.5)]));
        assert!(!same_entries(&expected, &[(id.to_string(), 12.6)]));
        assert!(!same_entries(&expected, &[(id.to_string(), f64::NAN)]));
        assert!(!same_entries(
            &expected,
            &[(Uuid::now_v7().to_string(), 12.5)]
        ));
        assert!(!same_entries(&expected, &[("invalid-id".into(), 12.5)]));
        assert!(!same_entries(
            &expected,
            &[(id.to_string(), 12.5), (id.to_string(), 12.5)]
        ));
    }

    #[cfg(feature = "integration-tests")]
    #[tokio::test]
    async fn real_redis_rejects_delayed_rank_replacement_and_detects_injected_members() {
        use redis::AsyncCommands;
        let mut redis = redis::Client::open(
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
        )
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
        let key = format!("lb-unit:{}", Uuid::now_v7());
        let keys = [
            key.clone(),
            format!("{key}:generation"),
            format!("{key}:source"),
        ];
        let user = Uuid::now_v7();
        let script = redis::Script::new(REPLACE);
        assert_eq!(
            script
                .key(&keys)
                .arg(crate::cache::generation_text(2).unwrap())
                .arg("new-version")
                .arg(0)
                .arg(20)
                .arg(user.to_string())
                .invoke_async::<i64>(&mut redis)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            script
                .key(&keys)
                .arg(crate::cache::generation_text(1).unwrap())
                .arg("old-version")
                .arg(0)
                .arg(999)
                .arg(user.to_string())
                .invoke_async::<i64>(&mut redis)
                .await
                .unwrap(),
            0
        );
        let expected = [Entry {
            user,
            run: None,
            score: 20.,
        }];
        let cached: Vec<(String, f64)> = redis.zrange_withscores(&key, 0, 1000).await.unwrap();
        assert!(same_entries(&expected, &cached));
        let _: i64 = redis
            .zadd(&key, Uuid::now_v7().to_string(), 1.)
            .await
            .unwrap();
        let changed: Vec<(String, f64)> = redis.zrange_withscores(&key, 0, 1000).await.unwrap();
        assert!(!same_entries(&expected, &changed));
        let _: i64 = redis.del(&keys).await.unwrap();
    }
}
