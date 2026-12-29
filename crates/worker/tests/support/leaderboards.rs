use super::*;
use redis::AsyncCommands;
use std::path::PathBuf;

pub(super) struct PackFile {
    pub(super) path: PathBuf,
    pub(super) pack: cogore_content::CorePack,
}
impl PackFile {
    pub(super) fn new(version: &str) -> Self {
        let path = std::env::var("TEST_CONTENT_MANIFEST")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../apps/web/public/packs/manifest.json")
            });
        let mut pack =
            (*cogore_common::content::load(&path, cogore_sim::SIM_VERSION).unwrap()).clone();
        pack.content_version = version.into();
        pack.levels.retain(|id, _| id == "signal-01");
        let path = std::env::temp_dir().join(format!("cogore-lb-{}.json", Uuid::now_v7()));
        std::fs::write(&path, serde_json::to_vec(&pack).unwrap()).unwrap();
        Self { path, pack }
    }
    pub(super) fn worker(&self, f: &Fixture) -> Worker {
        let mut config = f.config.clone();
        config.content_pack_path = Some(self.path.to_string_lossy().into());
        Worker::new(f.worker.pool.clone(), f.clock.clone(), &config).unwrap()
    }
}
impl Drop for PackFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
pub(super) async fn user(f: &Fixture, id: u128) -> Uuid {
    let user = Uuid::from_u128(id);
    sqlx::query("INSERT INTO users(id,handle,created_at,country,display_name) VALUES($1,$2,$3,'AM','Private name')").bind(user).bind(format!("rank-{id}")).bind(f.clock.now()-Duration::days(2)).execute(&f.worker.pool).await.unwrap();
    user
}
pub(super) async fn run(
    f: &Fixture,
    pack: &cogore_content::CorePack,
    user: Uuid,
    version: Option<&str>,
    created: time::OffsetDateTime,
) -> Uuid {
    let built = &pack.levels["signal-01"];
    let board: cogore_content::BoardSnapshot = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let input = cogore_sim::SimInput {
        level: built.spec.clone(),
        board: board.clone(),
        seed: built.spec.seed,
        options: cogore_sim::SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(built.par.clone()),
    };
    let report = simulator.run(&input).unwrap().report;
    assert!(report.pass);
    assert!(simulator.verify(&input, &report).unwrap().accepted);
    let id = Uuid::now_v7();
    let mut tx = super::notice_history::locked(f, &[user]).await;
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at,content_version) VALUES($1,$2,'signal-01','ranked','test-board',$3,$4,$5,$6,$6,$7,true,1000,$8,$9)")
        .bind(id).bind(user).bind(json!(board)).bind(built.spec.seed.to_string()).bind(&pack.sim_version).bind(json!(report)).bind(report.composite_score as i32).bind(created).bind(version).execute(&mut *tx).await.unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    id
}
async fn redis() -> redis::aio::MultiplexedConnection {
    redis::Client::open(
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
    )
    .unwrap()
    .get_multiplexed_async_connection()
    .await
    .unwrap()
}
async fn clear(f: &Fixture) {
    let mut redis = redis().await;
    let mut scan: redis::AsyncIter<'_, String> = redis
        .scan_match(format!("{}:lb:*", f.database))
        .await
        .unwrap();
    let mut keys = Vec::new();
    while let Some(key) = scan.next_item().await {
        keys.push(key.unwrap());
    }
    drop(scan);
    if !keys.is_empty() {
        let _: i64 = redis.del(keys).await.unwrap();
    }
}
async fn refresh(f: &Fixture, worker: &Worker, version: &str) {
    let job = f
        .enqueue("lb.snapshot", json!({"sourceVersion":version}))
        .await;
    finish_snapshot(f, worker, job).await;
}
async fn finish_snapshot(f: &Fixture, worker: &Worker, job: Uuid) {
    // Finalized native runs can enqueue notice work before this snapshot.
    // Use real claims, but bound the fixture and wait for the exact job.
    for _ in 0..16 {
        assert!(worker.run_once().await.unwrap());
        let status: String = sqlx::query_scalar("SELECT status FROM jobs WHERE id=$1")
            .bind(job)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        if status == "done" {
            return;
        }
        assert_eq!(status, "pending");
    }
    panic!("The exact leaderboard snapshot exceeded 16 real claims");
}
async fn entries(f: &Fixture, scope: &str) -> Vec<(Uuid, f64, Option<Uuid>)> {
    sqlx::query_as("SELECT user_id,score,run_id FROM leaderboard_snapshot_entries WHERE scope=$1 ORDER BY rank").bind(scope).fetch_all(&f.worker.pool).await.unwrap()
}

#[tokio::test]
async fn snapshots_match_native_source_ties_filter_versions_and_rebuild_real_redis_loss() {
    let f = Fixture::new().await;
    let pack = PackFile::new("cache-test-v1");
    let worker = pack.worker(&f);
    let early = user(&f, 30).await;
    let a = user(&f, 10).await;
    let b = user(&f, 20).await;
    let old = user(&f, 40).await;
    let unknown = user(&f, 50).await;
    let first = run(
        &f,
        &pack.pack,
        early,
        Some("cache-test-v1"),
        f.clock.now() - Duration::seconds(1),
    )
    .await;
    let arun = run(&f, &pack.pack, a, Some("cache-test-v1"), f.clock.now()).await;
    let brun = run(&f, &pack.pack, b, Some("cache-test-v1"), f.clock.now()).await;
    run(&f, &pack.pack, a, Some("cache-test-v1"), f.clock.now()).await;
    run(
        &f,
        &pack.pack,
        old,
        Some("old-content"),
        f.clock.now() - Duration::seconds(100),
    )
    .await;
    run(
        &f,
        &pack.pack,
        unknown,
        None,
        f.clock.now() - Duration::seconds(100),
    )
    .await;
    for (id, rating) in [(a, 1500.), (b, 1600.), (early, 1500.)] {
        sqlx::query("INSERT INTO ratings(user_id,rating,games,updated_at) VALUES($1,$2,1,$3)")
            .bind(id)
            .bind(rating)
            .bind(f.clock.now())
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    let mut tx = super::notice_history::locked(&f, &[a, b]).await;
    cogore_db::notice_history::accept_friendship(&mut tx, a, b, f.clock.now())
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut redis = redis().await;
    let key = format!("{}:lb:level:signal-01:cost", f.database);
    let _: i64 = redis
        .zadd(&key, "injected-private-member", -999)
        .await
        .unwrap();
    worker.schedule_leaderboards().await.unwrap();
    worker.schedule_leaderboards().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='lb.snapshot'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    let job: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE kind='lb.snapshot' LIMIT 1")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    finish_snapshot(&f, &worker, job).await;
    for metric in ["cost", "p99", "parts"] {
        let rows = entries(&f, &format!("level:signal-01:{metric}")).await;
        assert_eq!(
            rows.iter().map(|row| row.0).collect::<Vec<_>>(),
            [early, a, b]
        );
        assert_eq!(
            rows.iter().map(|row| row.2.unwrap()).collect::<Vec<_>>(),
            [first, arun, brun]
        );
    }
    assert_eq!(
        entries(&f, "duel")
            .await
            .iter()
            .map(|row| row.0)
            .collect::<Vec<_>>(),
        [b, a, early]
    );
    let cache: Vec<(String, f64)> = redis.zrange_withscores(&key, 0, -1).await.unwrap();
    assert_eq!(cache.len(), 3);
    assert!(cache.iter().all(|(id, _)| Uuid::parse_str(id).is_ok()));
    assert_eq!(redis.ttl::<_, i64>(&key).await.unwrap(), -1);
    let expected = entries(&f, "level:signal-01:cost").await;
    clear(&f).await;
    refresh(&f, &worker, "cache-test-v1").await;
    assert_eq!(entries(&f, "level:signal-01:cost").await, expected);
    assert_eq!(redis.zcard::<_, i64>(&key).await.unwrap(), 3);
    clear(&f).await;
    f.close().await;
}

#[tokio::test]
async fn hidden_banned_deleted_accounts_and_privacy_changes_during_rebuild_never_enter_snapshot() {
    let f = Fixture::new().await;
    let pack = PackFile::new("privacy-v1");
    let worker = pack.worker(&f);
    worker.set_leaderboard_source_version().await.unwrap();
    let visible = user(&f, 10).await;
    let target = user(&f, 20).await;
    for id in [visible, target] {
        sqlx::query("INSERT INTO ratings(user_id,rating,games,updated_at) VALUES($1,1600,1,$2)")
            .bind(id)
            .bind(f.clock.now())
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    for change in [
        "show_on_leaderboards=false",
        "deleted_at=now()",
        "banned_until='2099-01-01'::timestamptz",
    ] {
        sqlx::query("UPDATE users SET show_on_leaderboards=true,deleted_at=NULL,banned_until=NULL WHERE id=$1").bind(target).execute(&f.worker.pool).await.unwrap();
        let mut tx = f.worker.pool.begin().await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET {change} WHERE id=$1"
        )))
        .bind(target)
        .execute(&mut *tx)
        .await
        .unwrap();
        f.enqueue("lb.snapshot", json!({"sourceVersion":"privacy-v1"}))
            .await;
        let task = {
            let worker = worker.clone();
            tokio::spawn(async move { worker.run_once().await })
        };
        tokio::time::timeout(std::time::Duration::from_secs(5),async{
            loop{
                let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'WITH entries AS (%')").fetch_one(&f.worker.pool).await.unwrap();
                if waiting{break;}
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("Snapshot must wait for the real in-flight account update");
        tx.commit().await.unwrap();
        assert!(task.await.unwrap().unwrap());
        assert_eq!(
            entries(&f, "duel")
                .await
                .iter()
                .map(|row| row.0)
                .collect::<Vec<_>>(),
            [visible]
        );
        let members: Vec<String> = redis()
            .await
            .zrange(format!("{}:lb:duel", f.database), 0, -1)
            .await
            .unwrap();
        assert_eq!(members, [visible.to_string()]);
    }
    clear(&f).await;
    f.close().await;
}

#[tokio::test]
async fn explicit_version_switch_rejects_old_replicas_and_stale_jobs_under_the_shared_lock() {
    let f = Fixture::new().await;
    let a = PackFile::new("old-source");
    let b = PackFile::new("new-source");
    let old = a.worker(&f);
    let new = b.worker(&f);
    old.schedule_leaderboards().await.unwrap();
    assert!(matches!(
        new.schedule_leaderboards().await,
        Err(JobError::SourceChanged)
    ));
    let job = old.claim().await.unwrap().unwrap();
    let mut lock = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock_shared(72042)")
        .execute(&mut *lock)
        .await
        .unwrap();
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let database_url = format!("{}/{}", url.rsplit_once('/').unwrap().0, f.database);
    let pack_path = b.path.clone();
    let switch = tokio::spawn(async move {
        tokio::process::Command::new(env!("CARGO_BIN_EXE_cogore-worker"))
            .arg("--set-leaderboard-source-version")
            .env_clear()
            .env("APP_ENV", "dev")
            .env("DATABASE_URL", database_url)
            .env("CONTENT_PACK_PATH", pack_path)
            .output()
            .await
            .unwrap()
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(
        !switch.is_finished(),
        "The explicit switch must wait for active readers"
    );
    lock.commit().await.unwrap();
    let output = switch.await.unwrap();
    assert!(
        output.status.success(),
        "Version command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(matches!(
        old.dispatch(&job).await,
        Err(JobError::SourceChanged)
    ));
    assert!(matches!(
        new.dispatch(&job).await,
        Err(JobError::SourceChanged)
    ));
    assert!(matches!(
        old.schedule_leaderboards().await,
        Err(JobError::SourceChanged)
    ));
    old.finish(&job, Err(JobError::SourceChanged))
        .await
        .unwrap();
    assert_eq!(f.status(job.id).await, "failed");
    new.schedule_leaderboards().await.unwrap();
    assert!(new.run_once().await.unwrap());
    let versions: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT source_version FROM leaderboard_snapshot_sets")
            .fetch_all(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(versions, ["new-source"]);
    clear(&f).await;
    f.close().await;
}

#[tokio::test]
async fn snapshots_bound_members_and_scope_pages_and_reject_nonfinite_sql_scores() {
    let f = Fixture::new().await;
    let mut pack = PackFile::new("bounds-v1");
    let built = pack.pack.levels["signal-01"].clone();
    for n in 1..=10 {
        let mut built = built.clone();
        built.spec.id = format!("empty-{n:02}");
        pack.pack.levels.insert(built.spec.id.clone(), built);
    }
    std::fs::write(&pack.path, serde_json::to_vec(&pack.pack).unwrap()).unwrap();
    let worker = pack.worker(&f);
    sqlx::query("INSERT INTO users(id,handle,created_at) SELECT md5(value::text)::uuid,'bounded-'||value::text,$1 FROM generate_series(1,1005) AS value")
        .bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    sqlx::query("INSERT INTO ratings(user_id,rating,games,updated_at) SELECT id,1500,1,created_at FROM users").execute(&f.worker.pool).await.unwrap();
    worker.schedule_leaderboards().await.unwrap();
    let first = worker.claim().await.unwrap().unwrap();
    worker.dispatch(&first).await.unwrap();
    worker.dispatch(&first).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM leaderboard_snapshot_sets")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        32
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='lb.snapshot'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        2
    );
    worker.finish(&first, Ok(())).await.unwrap();
    assert!(worker.run_once().await.unwrap());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM leaderboard_snapshot_sets")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        34
    );
    let rows = entries(&f, "duel").await;
    assert_eq!(rows.len(), 1000);
    assert!(rows.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(
        redis()
            .await
            .zcard::<_, i64>(format!("{}:lb:duel", f.database))
            .await
            .unwrap(),
        1000
    );
    for score in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            sqlx::query(
                "UPDATE leaderboard_snapshot_entries SET score=$1 WHERE scope='duel' AND rank=1"
            )
            .bind(score)
            .execute(&f.worker.pool)
            .await
            .is_err()
        );
    }
    // Bad source scores fail before either mirror is replaced.
    sqlx::query("UPDATE ratings SET rating='NaN'::float8 WHERE user_id=$1")
        .bind(rows[0].0)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("lb.snapshot", json!({"sourceVersion":"bounds-v1"}))
        .await;
    let bad = worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        worker.dispatch(&bad).await,
        Err(JobError::Invalid)
    ));
    assert_eq!(entries(&f, "duel").await, rows);
    clear(&f).await;
    f.close().await;
}

#[tokio::test]
async fn daily_snapshots_expire_in_thirty_days_and_lost_job_leases_cannot_write() {
    let f = Fixture::new().await;
    let pack = PackFile::new("daily-v1");
    let worker = pack.worker(&f);
    let a = user(&f, 10).await;
    let b = user(&f, 20).await;
    for (n, date, status) in [
        (1, f.clock.now().date(), "published"),
        (2, f.clock.now().date() - Duration::days(30), "published"),
        (3, f.clock.now().date(), "ready"),
    ] {
        // Each daily date is unique; the unpublished case uses tomorrow.
        let date = if n == 3 {
            date + Duration::days(1)
        } else {
            date
        };
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,$3,$4,'manual')").bind(n).bind(date).bind(status).bind(json!(pack.pack.levels["signal-01"].spec)).execute(&f.worker.pool).await.unwrap();
    }
    for (user, age) in [(a, 0), (b, 1)] {
        let created = f.clock.now() - Duration::seconds(age);
        let id = run(&f, &pack.pack, user, Some("daily-v1"), created).await;
        let mut tx = super::notice_history::locked(&f, &[user]).await;
        sqlx::query("UPDATE runs SET mode='daily',level_ref='daily:1' WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO daily_results(n,user_id,run_id,score,created_at) SELECT 1,user_id,id,score,created_at FROM runs WHERE id=$1").bind(id).execute(&mut *tx).await.unwrap();
        cogore_db::notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    worker.schedule_leaderboards().await.unwrap();
    let old = worker.claim().await.unwrap().unwrap();
    f.clock.advance(61);
    let current = worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        worker.dispatch(&old).await,
        Err(JobError::LeaseLost)
    ));
    worker.dispatch(&current).await.unwrap();
    worker.finish(&current, Ok(())).await.unwrap();
    assert_eq!(
        entries(&f, "daily:1")
            .await
            .iter()
            .map(|row| row.0)
            .collect::<Vec<_>>(),
        [b, a]
    );
    let mut redis = redis().await;
    let ttl: i64 = redis
        .ttl(format!("{}:lb:daily:1", f.database))
        .await
        .unwrap();
    assert!((30 * 86400 - 5..=30 * 86400).contains(&ttl));
    let absent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM leaderboard_snapshot_sets WHERE scope IN ('daily:2','daily:3')",
    )
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(absent, 0);
    clear(&f).await;
    f.close().await;
}

#[tokio::test]
async fn generation_sequence_reaches_positive_bigint_max_and_never_wraps() {
    let f = Fixture::new().await;
    let first: i64 = sqlx::query_scalar("SELECT nextval('worker_cache_generation')")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(first, 1);
    sqlx::query("SELECT setval('worker_cache_generation',9223372036854775806)")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let last: i64 = sqlx::query_scalar("SELECT nextval('worker_cache_generation')")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(last, i64::MAX);
    assert!(
        sqlx::query("SELECT nextval('worker_cache_generation')")
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    f.close().await;
}
