use super::*;
use redis::AsyncCommands;

async fn redis() -> redis::aio::MultiplexedConnection {
    redis::Client::open(
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
    )
    .unwrap()
    .get_multiplexed_async_connection()
    .await
    .unwrap()
}
fn key(level: &str) -> Path {
    Path::from(format!(
        "hist/{}.json",
        blake3::hash(level.as_bytes()).to_hex()
    ))
}
async fn clear(f: &Fixture, level: &str) {
    let mut redis = redis().await;
    for metric in ["cost", "p99", "parts", "json", "generation"] {
        let _: i64 = redis
            .del(format!("{}:hist:{level}:{metric}", f.database))
            .await
            .unwrap();
    }
    f.public_store.delete(&key(level)).await.unwrap();
}
#[tokio::test]
async fn histograms_rebuild_redis_and_public_json_from_only_durable_aggregate_buckets() {
    let f = Fixture::new().await;
    let level = format!("level-{}", Uuid::now_v7().simple());
    sqlx::query("INSERT INTO level_stats(level_ref,metric,bucket,count) VALUES($1,'cost',3,2),($1,'cost',-100,1),($1,'p99',6,3),($1,'parts',7,3),($1,'p99',7,0)").bind(&level).execute(&f.worker.pool).await.unwrap();
    let mut redis = redis().await;
    let hash = format!("{}:hist:{level}:cost", f.database);
    let _: i64 = redis.hset(&hash, 99, 12345).await.unwrap();
    f.worker.schedule_histograms().await.unwrap();
    f.worker.schedule_histograms().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='stats.histograms'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    assert!(f.worker.run_once().await.unwrap());
    let values: std::collections::BTreeMap<String, i64> = redis.hgetall(&hash).await.unwrap();
    assert_eq!(values, [("-100".into(), 1), ("3".into(), 2)].into());
    let cached: Vec<u8> = redis
        .get(format!("{}:hist:{level}:json", f.database))
        .await
        .unwrap();
    let object = f.public_store.get(&key(&level)).await.unwrap();
    assert_eq!(
        object
            .attributes
            .get(&object_store::Attribute::CacheControl)
            .unwrap()
            .as_ref(),
        "public, max-age=600"
    );
    let stored = object.bytes().await.unwrap();
    assert_eq!(cached.as_slice(), stored.as_ref());
    let value: serde_json::Value = serde_json::from_slice(&cached).unwrap();
    assert_eq!(value["levelRef"], level);
    assert_eq!(
        value["cost"],
        json!([{"lower":0.,"upper":0.,"count":1},{"lower":8.,"upper":16.,"count":2}])
    );
    assert_eq!(value["parts"], json!([{"lower":7.,"upper":8.,"count":3}]));
    assert_eq!(value["p99"], json!([{"lower":64.,"upper":128.,"count":3}]));
    // A lost cache does not erase the source or need another player submission.
    clear(&f, &level).await;
    f.clock.advance(600);
    f.worker.schedule_histograms().await.unwrap();
    assert!(f.worker.run_once().await.unwrap());
    assert_eq!(redis.hget::<_, _, i64>(&hash, "3").await.unwrap(), 2);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM jobs WHERE kind='stats.histograms' AND status='done'"
        )
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        2
    );
    sqlx::query("UPDATE level_stats SET count=0 WHERE level_ref=$1 AND metric='cost'")
        .bind(&level)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("stats.histograms", json!({})).await;
    assert!(f.worker.run_once().await.unwrap());
    assert!(!redis.exists::<_, bool>(&hash).await.unwrap());
    let cached: Vec<u8> = redis
        .get(format!("{}:hist:{level}:json", f.database))
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&cached).unwrap()["cost"],
        json!([])
    );
    clear(&f, &level).await;
    f.close().await;
}

#[tokio::test]
async fn histogram_pages_are_bounded_and_a_retry_does_not_duplicate_the_continuation() {
    let f = Fixture::new().await;
    let prefix = format!("page-{}-", Uuid::now_v7().simple());
    sqlx::query("INSERT INTO level_stats(level_ref,metric,bucket,count) SELECT $1 || lpad(value::text,2,'0'),'parts',1,1 FROM generate_series(1,65) AS value")
        .bind(&prefix).execute(&f.worker.pool).await.unwrap();
    f.enqueue("stats.histograms", json!({})).await;
    let first = f.worker.claim().await.unwrap().unwrap();
    f.worker.dispatch(&first).await.unwrap();
    assert!(matches!(
        f.public_store.head(&key(&format!("{prefix}65"))).await,
        Err(object_store::Error::NotFound { .. })
    ));
    f.worker.dispatch(&first).await.unwrap();
    let children: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='stats.histograms' AND id<>$1")
            .bind(first.id)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(children, 1);
    f.worker.finish(&first, Ok(())).await.unwrap();
    assert!(f.worker.run_once().await.unwrap());
    let mut redis = redis().await;
    for number in 1..=65 {
        let level = format!("{prefix}{number:02}");
        let count: i64 = redis
            .hget(format!("{}:hist:{level}:parts", f.database), 1)
            .await
            .unwrap();
        assert_eq!(count, 1);
        clear(&f, &level).await;
    }
    assert!(!f.worker.run_once().await.unwrap());
    f.close().await;
}

#[tokio::test]
async fn histogram_lease_fence_keeps_an_old_worker_from_overwriting_a_new_cache() {
    let f = Fixture::new().await;
    let level = format!("level-{}", Uuid::now_v7().simple());
    sqlx::query("INSERT INTO level_stats(level_ref,metric,bucket,count) VALUES($1,'parts',2,1)")
        .bind(&level)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("stats.histograms", json!({})).await;
    let old = f.worker.claim().await.unwrap().unwrap();
    f.clock.advance(61);
    let current = f.worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        f.worker.dispatch(&old).await,
        Err(JobError::LeaseLost)
    ));
    assert!(matches!(
        f.public_store.head(&key(&level)).await,
        Err(object_store::Error::NotFound { .. })
    ));
    f.worker.dispatch(&current).await.unwrap();
    f.worker.finish(&current, Ok(())).await.unwrap();
    clear(&f, &level).await;
    f.close().await;
}

#[tokio::test]
async fn heartbeat_keeps_polling_dispatch_while_renewal_waits_for_its_job_row() {
    let mut f = Fixture::new().await;
    f.worker = f
        .worker
        .clone()
        .with_heartbeat_for_test(std::time::Duration::from_millis(50));
    let level = format!("level-{}", Uuid::now_v7().simple());
    sqlx::query("INSERT INTO level_stats(level_ref,metric,bucket,count) VALUES($1,'parts',2,1)")
        .bind(&level)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    // Dispatch takes its job-row lock, then waits for this real advisory lock.
    // The heartbeat must keep polling dispatch while renewal waits on that row.
    let job_id = f.enqueue("stats.histograms", json!({})).await;
    let mut lock = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,72041))")
        .bind(&level)
        .execute(&mut *lock)
        .await
        .unwrap();
    let worker = f.worker.clone();
    let task = tokio::spawn(async move { worker.run_once().await });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT granted AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))").fetch_one(&f.worker.pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Dispatch never reached the held lock"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    lock.commit().await.unwrap();
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), task)
            .await
            .expect("Renewal must not stop dispatch from releasing its row lock")
            .unwrap()
            .unwrap()
    );
    assert_eq!(f.status(job_id).await, "done");
    clear(&f, &level).await;
    f.close().await;
}

#[tokio::test]
async fn cancelled_in_flight_put_cannot_replace_a_new_generation_after_create_update_or_delete() {
    for initial in [false, true] {
        for delete in [false, true] {
            let f = Fixture::new().await;
            let level = format!("race-{}", Uuid::now_v7().simple());
            sqlx::query(
                "INSERT INTO level_stats(level_ref,metric,bucket,count) VALUES($1,'parts',2,1)",
            )
            .bind(&level)
            .execute(&f.worker.pool)
            .await
            .unwrap();
            if initial {
                f.enqueue("stats.histograms", json!({})).await;
                assert!(f.worker.run_once().await.unwrap());
            }
            let mut proxy = super::delayed_store::DelayedStore::start().await;
            let mut config = f.config.clone();
            config.r2_endpoint = Some(proxy.endpoint.clone());
            let worker = Worker::new(f.worker.pool.clone(), f.clock.clone(), &config).unwrap();
            f.enqueue("stats.histograms", json!({})).await;
            let old = worker.claim().await.unwrap().unwrap();
            let task = tokio::spawn(async move { worker.dispatch(&old).await });
            proxy.wait_for_put().await;
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
            if delete && initial {
                clear(&f, &level).await;
            }
            sqlx::query("UPDATE level_stats SET count=9 WHERE level_ref=$1")
                .bind(&level)
                .execute(&f.worker.pool)
                .await
                .unwrap();
            f.clock.advance(61);
            assert!(f.worker.run_once().await.unwrap());
            let current = f
                .public_store
                .get(&key(&level))
                .await
                .unwrap()
                .bytes()
                .await
                .unwrap();
            let value: serde_json::Value = serde_json::from_slice(&current).unwrap();
            assert_eq!(value["parts"][0]["count"], 9);
            assert_eq!(
                proxy.finish_put().await,
                412,
                "A delayed create/update must fail after a newer object exists"
            );
            assert_eq!(
                f.public_store
                    .get(&key(&level))
                    .await
                    .unwrap()
                    .bytes()
                    .await
                    .unwrap(),
                current
            );
            let cached: Vec<u8> = redis()
                .await
                .get(format!("{}:hist:{level}:json", f.database))
                .await
                .unwrap();
            assert_eq!(cached.as_slice(), current.as_ref());
            drop(proxy);
            clear(&f, &level).await;
            f.close().await;
        }
    }
}

#[tokio::test]
async fn same_counts_and_time_have_different_etags_after_cache_deletion() {
    let f = Fixture::new().await;
    let level = format!("aba-{}", Uuid::now_v7().simple());
    sqlx::query("INSERT INTO level_stats(level_ref,metric,bucket,count) VALUES($1,'parts',2,1)")
        .bind(&level)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("stats.histograms", json!({})).await;
    f.worker.run_once().await.unwrap();
    let old = f.public_store.head(&key(&level)).await.unwrap();
    let old_bytes = f
        .public_store
        .get(&key(&level))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    clear(&f, &level).await;
    f.enqueue("stats.histograms", json!({})).await;
    f.worker.run_once().await.unwrap();
    let new = f.public_store.head(&key(&level)).await.unwrap();
    assert_ne!(old.e_tag, new.e_tag);
    let new_bytes = f
        .public_store
        .get(&key(&level))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let mut before: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut after: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_ne!(before["cacheGeneration"], after["cacheGeneration"]);
    before.as_object_mut().unwrap().remove("cacheGeneration");
    after.as_object_mut().unwrap().remove("cacheGeneration");
    assert_eq!(before, after);
    clear(&f, &level).await;
    f.close().await;
}
