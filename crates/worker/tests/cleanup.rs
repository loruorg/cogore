use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_worker::{JobError, Worker};
use object_store::{ObjectStoreExt, path::Path};
use serde_json::json;
use sqlx::Row;
use std::sync::Arc;
use time::Duration;
use uuid::Uuid;
#[path = "support/delayed_store.rs"]
mod delayed_store;
#[path = "support/duel_rewards.rs"]
mod duel_rewards;
#[path = "support/friend_digest.rs"]
mod friend_digest;
#[path = "support/friend_digest_bounds.rs"]
mod friend_digest_bounds;
#[path = "support/friend_digest_send.rs"]
mod friend_digest_send;
#[path = "support/leaderboards.rs"]
mod leaderboards;
#[path = "support/marks.rs"]
mod marks;
#[path = "support/notice_batches.rs"]
mod notice_batches;
#[path = "support/notice_current.rs"]
mod notice_current;
#[path = "support/notice_delivery.rs"]
mod notice_delivery;
#[path = "support/notice_history.rs"]
mod notice_history;
#[path = "support/notice_idle.rs"]
mod notice_idle;
#[path = "support/notice_retention.rs"]
mod notice_retention;
#[path = "support/notice_retention_bounds.rs"]
mod notice_retention_bounds;
#[path = "support/notice_retention_identity.rs"]
mod notice_retention_identity;
#[path = "support/notice_retention_lifecycle.rs"]
mod notice_retention_lifecycle;
#[path = "support/notice_retention_races.rs"]
mod notice_retention_races;
#[path = "support/notice_retention_resume.rs"]
mod notice_retention_resume;
#[path = "support/notice_reverify_fence.rs"]
mod notice_reverify_fence;
#[path = "support/notice_seal.rs"]
mod notice_seal;
#[path = "support/notice_visible.rs"]
mod notice_visible;
#[path = "support/notify.rs"]
mod notify;
#[path = "support/record_notices.rs"]
mod record_notices;
#[path = "support/reverify.rs"]
mod reverify;
#[path = "support/smtp.rs"]
mod smtp;
#[path = "support/stats.rs"]
mod stats;
struct Fixture {
    worker: Worker,
    config: Config,
    admin: sqlx::PgPool,
    database: String,
    clock: Arc<ManualClock>,
    store: object_store::aws::AmazonS3,
    public_store: object_store::aws::AmazonS3,
}
impl Fixture {
    async fn new() -> Self {
        Self::at_version(None).await
    }
    async fn at_version(version: Option<i64>) -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let admin = cogore_db::connect(&url)
            .await
            .expect("Postgres is required");
        let database = format!("cogore_worker_test_{}", Uuid::now_v7().simple());
        // Print the owned name before migration, so a failed setup can be
        // cleaned without selecting any shared or unrelated database.
        eprintln!("Isolated worker database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let prefix = url.rsplit_once('/').unwrap().0;
        let pool = cogore_db::connect(&format!("{prefix}/{database}"))
            .await
            .unwrap();
        if let Some(version) = version {
            let migrator = sqlx::migrate::Migrator {
                migrations: std::borrow::Cow::Owned(
                    cogore_db::MIGRATOR
                        .iter()
                        .filter(|m| m.version <= version)
                        .cloned()
                        .collect(),
                ),
                ..sqlx::migrate::Migrator::DEFAULT
            };
            migrator.run(&pool).await.unwrap();
        } else {
            cogore_db::migrate(&pool).await.unwrap();
        }
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            (
                "REDIS_URL".into(),
                std::env::var("TEST_REDIS_URL")
                    .unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
            ),
            ("REDIS_NAMESPACE".into(), database.clone()),
            (
                "R2_ENDPOINT".into(),
                std::env::var("TEST_S3_ENDPOINT").expect("TEST_S3_ENDPOINT is required"),
            ),
            (
                "R2_ACCESS_KEY_ID".into(),
                std::env::var("TEST_S3_ACCESS_KEY_ID").expect("TEST_S3_ACCESS_KEY_ID is required"),
            ),
            (
                "R2_SECRET_ACCESS_KEY".into(),
                std::env::var("TEST_S3_SECRET_ACCESS_KEY")
                    .expect("TEST_S3_SECRET_ACCESS_KEY is required"),
            ),
        ])
        .unwrap();
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let worker = Worker::new(pool, clock.clone(), &config).unwrap();
        let store = cogore_common::storage::private(&config).unwrap().unwrap();
        let public_store = cogore_common::storage::public(&config).unwrap().unwrap();
        Self {
            config,
            public_store,
            worker,
            admin,
            database,
            clock,
            store,
        }
    }
    async fn enqueue(&self, kind: &str, payload: serde_json::Value) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,$2,$3,$4)")
            .bind(id)
            .bind(kind)
            .bind(payload)
            .bind(self.clock.now())
            .execute(&self.worker.pool)
            .await
            .unwrap();
        id
    }
    async fn status(&self, id: Uuid) -> String {
        sqlx::query_scalar("SELECT status FROM jobs WHERE id=$1")
            .bind(id)
            .fetch_one(&self.worker.pool)
            .await
            .unwrap()
    }
    async fn close(self) {
        self.worker.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.database
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
    }
}
#[tokio::test]
async fn jobs_claim_once_recover_leases_retry_and_reject_old_workers() {
    let f = Fixture::new().await;
    let one = f.enqueue("cleanup", json!({})).await;
    let two = f.enqueue("cleanup", json!({})).await;
    let (a, b) = tokio::join!(f.worker.claim(), f.worker.claim());
    let a = a.unwrap().unwrap();
    let b = b.unwrap().unwrap();
    assert_ne!(a.id, b.id);
    assert!([one, two].contains(&a.id));
    assert!(f.worker.claim().await.unwrap().is_none());
    f.worker.finish(&b, Ok(())).await.unwrap();
    f.clock.advance(61);
    let recovered = f.worker.claim().await.unwrap().unwrap();
    assert_eq!(recovered.id, a.id);
    assert_eq!(recovered.attempt, 2);
    assert_ne!(recovered.lease, a.lease);
    assert!(matches!(
        f.worker.finish(&a, Ok(())).await,
        Err(JobError::LeaseLost)
    ));
    f.worker
        .finish(&recovered, Err(JobError::NotConfigured))
        .await
        .unwrap();
    assert_eq!(f.status(a.id).await, "pending");
    assert!(f.worker.claim().await.unwrap().is_none());
    f.clock.advance(60);
    let third = f.worker.claim().await.unwrap().unwrap();
    assert_eq!(third.attempt, 3);
    f.worker
        .finish(&third, Err(JobError::NotConfigured))
        .await
        .unwrap();
    f.clock.advance(120);
    let last = f.worker.claim().await.unwrap().unwrap();
    assert_eq!(last.attempt, 4);
    f.clock.advance(61);
    assert!(f.worker.claim().await.unwrap().is_none());
    assert_eq!(f.status(last.id).await, "failed");
    let unsupported = f.enqueue("not.a.real.job", json!({})).await;
    assert!(f.worker.run_once().await.unwrap());
    assert_eq!(f.status(unsupported).await, "failed");
    f.worker.schedule_cleanup().await.unwrap();
    f.worker.schedule_cleanup().await.unwrap();
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key LIKE 'cleanup:%'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    f.close().await;
}

#[tokio::test]
async fn cleanup_applies_exact_audit_and_ip_retention_without_removing_recent_events() {
    let f = Fixture::new().await;
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,'retention-test',$2)")
        .bind(user)
        .bind(f.clock.now() - Duration::days(500))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    for age in [401, 400, 399, 91, 90, 89, 0] {
        sqlx::query("INSERT INTO audit_log(id,user_id,kind,meta,ip_hash,created_at) VALUES($1,$2,$3,$4,$5,$6)")
            .bind(Uuid::now_v7()).bind(user).bind(format!("age-{age}")).bind(json!({"retained":"event evidence"})).bind(vec![7_u8;32]).bind(f.clock.now()-Duration::days(age)).execute(&f.worker.pool).await.unwrap();
    }
    f.worker.schedule_cleanup().await.unwrap();
    assert!(f.worker.run_once().await.unwrap());
    let rows = sqlx::query("SELECT kind,meta,ip_hash FROM audit_log ORDER BY created_at")
        .fetch_all(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(rows.len(), 5);
    for (row, age) in rows.iter().zip([399, 91, 90, 89, 0]) {
        assert_eq!(row.get::<String, _>("kind"), format!("age-{age}"));
        assert_eq!(
            row.get::<serde_json::Value, _>("meta"),
            json!({"retained":"event evidence"})
        );
        assert_eq!(
            row.get::<Option<Vec<u8>>, _>("ip_hash"),
            if age >= 90 { None } else { Some(vec![7; 32]) }
        );
    }
    // Repeating the body is safe after an uncertain job response.
    f.worker.cleanup().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_log")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        5
    );
    f.close().await;
}
#[tokio::test]
async fn cleanup_deletes_only_due_exports_accounts_and_expired_credentials() {
    let f = Fixture::new().await;
    let now = f.clock.now();
    let expired = Uuid::now_v7();
    let active = Uuid::now_v7();
    for (user, deleted) in [(expired, Some(now - Duration::days(8))), (active, None)] {
        sqlx::query("INSERT INTO users(id,handle,created_at,deleted_at) VALUES($1,$2,$3,$4)")
            .bind(user)
            .bind(format!("test{}", &user.simple().to_string()[20..]))
            .bind(now - Duration::days(10))
            .bind(deleted)
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    for user in [expired, active] {
        sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,details,created_at) VALUES($1,'profile_text',$2,'private_profile_review',$3,$4)").bind(Uuid::now_v7()).bind(user.to_string()).bind(json!({"proposed":{"displayName":"Private test name"}})).bind(now).execute(&f.worker.pool).await.unwrap();
        sqlx::query("INSERT INTO feedback(id,user_id,kind,text,created_at) VALUES($1,$2,'bug','Private feedback.',$3)").bind(Uuid::now_v7()).bind(user).bind(now).execute(&f.worker.pool).await.unwrap();
    }
    let old_key = format!("exports/{expired}/{}.json", Uuid::now_v7());
    let due_key = format!("exports/{active}/{}.json", Uuid::now_v7());
    let fresh_key = format!("exports/{active}/{}.json", Uuid::now_v7());
    for (user, key, expires) in [
        (expired, &old_key, now + Duration::hours(1)),
        (active, &due_key, now - Duration::seconds(1)),
        (active, &fresh_key, now + Duration::hours(1)),
    ] {
        f.store
            .put(
                &Path::from(key.clone()),
                b"private test data".to_vec().into(),
            )
            .await
            .unwrap();
        sqlx::query("INSERT INTO account_exports(id,user_id,object_key,created_at,expires_at) VALUES($1,$2,$3,$4,$5)").bind(Uuid::now_v7()).bind(user).bind(key).bind(now-Duration::hours(24)).bind(expires).execute(&f.worker.pool).await.unwrap();
    }
    for (id, expires) in [
        (Uuid::now_v7(), now - Duration::seconds(1)),
        (Uuid::now_v7(), now + Duration::hours(1)),
    ] {
        sqlx::query("INSERT INTO sessions(id,user_id,token_hash,created_at,last_seen_at,expires_at,idle_expires_at) VALUES($1,$2,$3,$4,$4,$5,$5)").bind(id).bind(active).bind(id.as_bytes().to_vec()).bind(now-Duration::days(2)).bind(expires).execute(&f.worker.pool).await.unwrap();
    }
    let cancelled = f
        .enqueue(
            "account.delete",
            json!({"userId":active,"requestedAt":(now-Duration::days(8)).unix_timestamp()}),
        )
        .await;
    f.worker.run_once().await.unwrap();
    assert_eq!(f.status(cancelled).await, "done");
    f.worker.schedule_cleanup().await.unwrap();
    assert!(f.worker.run_once().await.unwrap());
    while f.worker.run_once().await.unwrap() {}
    let users: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM users")
        .fetch_all(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(users, [active]);
    assert_eq!(
        sqlx::query_scalar::<_, Vec<String>>(
            "SELECT ARRAY(SELECT subject_id FROM moderation_flags)"
        )
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        vec![active.to_string()]
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM feedback")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );

    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 1);
    assert!(matches!(
        f.store.get(&Path::from(old_key)).await,
        Err(object_store::Error::NotFound { .. })
    ));
    assert!(matches!(
        f.store.get(&Path::from(due_key)).await,
        Err(object_store::Error::NotFound { .. })
    ));
    assert!(f.store.get(&Path::from(fresh_key.clone())).await.is_ok());
    let exports: i64 = sqlx::query_scalar("SELECT count(*) FROM account_exports")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(exports, 1);
    // The deletion queues privacy.erase_cache to run 5 minutes later.
    f.clock.advance(300);
    while f.worker.run_once().await.unwrap() {}
    let jobs = sqlx::query("SELECT status,last_error FROM jobs")
        .fetch_all(&f.worker.pool)
        .await
        .unwrap();
    assert!(
        jobs.iter()
            .all(|job| job.get::<String, _>("status") == "done")
    );
    f.store.delete(&Path::from(fresh_key)).await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn upload_guards_remove_orphans_and_preserve_committed_run_boards() {
    let f = Fixture::new().await;
    let orphan = format!("runs/test/{}.json.zst", Uuid::now_v7());
    let claimed = format!("runs/test/{}.json.zst", Uuid::now_v7());
    let public = format!("shares/test/{}.png", Uuid::now_v7());
    for key in [&orphan, &claimed] {
        f.store
            .put(
                &Path::from(key.clone()),
                b"local upload fixture".to_vec().into(),
            )
            .await
            .unwrap();
    }
    f.public_store
        .put(
            &Path::from(public.clone()),
            b"local public fixture".to_vec().into(),
        )
        .await
        .unwrap();
    sqlx::query("INSERT INTO runs(id,level_ref,mode,board_hash,board_key,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,'signal-01','practice','test',$2,'1','test','{}','{}',0,false,0,$3)").bind(Uuid::now_v7()).bind(&claimed).bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    f.enqueue(
        "storage.delete_unclaimed",
        json!({"bucket":"private","key":orphan}),
    )
    .await;
    f.enqueue(
        "storage.delete_unclaimed",
        json!({"bucket":"private","key":claimed}),
    )
    .await;
    f.enqueue("storage.delete", json!({"bucket":"public","key":public}))
        .await;
    while f.worker.run_once().await.unwrap() {}
    assert!(matches!(
        f.store.get(&Path::from(orphan)).await,
        Err(object_store::Error::NotFound { .. })
    ));
    assert!(f.store.get(&Path::from(claimed.clone())).await.is_ok());
    assert!(matches!(
        f.public_store.get(&Path::from(public)).await,
        Err(object_store::Error::NotFound { .. })
    ));
    let invalid = f
        .enqueue(
            "storage.delete",
            json!({"bucket":"private","key":"../escape"}),
        )
        .await;
    f.worker.run_once().await.unwrap();
    assert_eq!(f.status(invalid).await, "failed");
    f.store.delete(&Path::from(claimed)).await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn sync_cleanup_removes_private_stream_and_blocks_late_appends() {
    let f = Fixture::new().await;
    let mut redis = redis::Client::open(
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
    )
    .unwrap()
    .get_multiplexed_async_connection()
    .await
    .unwrap();
    let doc = "DeletedDoc01";
    let stream = format!("{}:ydoc:log:{doc}", f.database);
    let tombstone = format!("{}:ydoc:deleted:{doc}", f.database);
    let _: String = redis::cmd("XADD")
        .arg(&stream)
        .arg("*")
        .arg("update")
        .arg(vec![0u8, 0])
        .query_async(&mut redis)
        .await
        .unwrap();
    let job = f.enqueue("sync.delete", json!({"docId":doc})).await;
    assert!(f.worker.run_once().await.unwrap());
    let state: String = sqlx::query_scalar("SELECT status FROM jobs WHERE id=$1")
        .bind(job)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(state, "done");
    let exists: i64 = redis::cmd("EXISTS")
        .arg(&stream)
        .query_async(&mut redis)
        .await
        .unwrap();
    assert_eq!(exists, 0);
    let stopped:Option<String>=redis::Script::new("if redis.call('EXISTS',KEYS[1])==1 then return false end; return redis.call('XADD',KEYS[2],'*','update',ARGV[1])").key(&tombstone).key(&stream).arg(vec![0u8,0]).invoke_async(&mut redis).await.unwrap();
    assert!(stopped.is_none());
    let _: i64 = redis::cmd("DEL")
        .arg(&tombstone)
        .query_async(&mut redis)
        .await
        .unwrap();
    f.close().await;
}

#[tokio::test]
async fn og_render_retries_use_immutable_objects_and_reject_an_old_lease() {
    use cogore_content::{BoardSnapshot, Locale, PartCatalog};
    use cogore_render::card::CardInput;
    use object_store::Attribute;
    let f = Fixture::new().await;
    let card = CardInput {
        kind: "board".into(),
        board: BoardSnapshot::default(),
        catalog: PartCatalog::default(),
        title: format!("Board {}", &Uuid::now_v7().simple().to_string()[20..]),
        result_line: "Sandbox".into(),
        theme: "oxblood".into(),
        locale: Locale::En,
        part_labels: None,
    };
    let share = "CardTest0001";
    sqlx::query("INSERT INTO shares(id,kind,ref_id,snapshot,theme,og_key,created_at) VALUES($1,'board',$1,$2,'oxblood','fallback.png',now())")
        .bind(share).bind(json!({"card":card})).execute(&f.worker.pool).await.unwrap();
    let job_id = f.enqueue("og.render", json!({"shareId":share})).await;
    assert!(f.worker.run_once().await.unwrap());
    assert_eq!(f.status(job_id).await, "done");
    let key: String = sqlx::query_scalar("SELECT og_key FROM shares WHERE id=$1")
        .bind(share)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(key, card.key().unwrap());
    let image = f.public_store.get(&Path::from(key.clone())).await.unwrap();
    assert_eq!(
        image
            .attributes
            .get(&Attribute::ContentType)
            .unwrap()
            .as_ref(),
        "image/png"
    );
    assert_eq!(
        image
            .attributes
            .get(&Attribute::CacheControl)
            .unwrap()
            .as_ref(),
        "public, max-age=31536000, immutable"
    );
    let meta = image.meta.clone();
    assert!(
        image
            .bytes()
            .await
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n")
    );
    f.enqueue("og.render", json!({"shareId":share})).await;
    assert!(f.worker.run_once().await.unwrap());
    let repeated = f.public_store.head(&Path::from(key.clone())).await.unwrap();
    assert_eq!(meta.e_tag, repeated.e_tag);
    assert_eq!(meta.last_modified, repeated.last_modified);
    sqlx::query("UPDATE shares SET og_key='unchanged.png' WHERE id=$1")
        .bind(share)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("og.render", json!({"shareId":share})).await;
    let stale = f.worker.claim().await.unwrap().unwrap();
    f.clock.advance(61);
    let current = f.worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        f.worker.dispatch(&stale).await,
        Err(JobError::LeaseLost)
    ));
    let stale_key: String = sqlx::query_scalar("SELECT og_key FROM shares WHERE id=$1")
        .bind(share)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(stale_key, "unchanged.png");
    f.worker.dispatch(&current).await.unwrap();
    f.worker.finish(&current, Ok(())).await.unwrap();
    let mut changed = card.clone();
    changed.title.push('!');
    let other = f.worker.store_card(changed).await.unwrap();
    assert_ne!(key, other);
    f.public_store.delete(&Path::from(key)).await.unwrap();
    f.public_store.delete(&Path::from(other)).await.unwrap();
    f.close().await;
}
