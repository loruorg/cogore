//! Test-clock tests for the privacy retention job. The periods come from
//! `docs/privacy/retention.md`. Run with the CI api-integration services:
//! `cargo test -p cogore-worker --features integration-tests --test privacy_retention`.
#![cfg(feature = "integration-tests")]
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_worker::Worker;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

struct Fixture {
    worker: Worker,
    admin: sqlx::PgPool,
    database: String,
    clock: Arc<ManualClock>,
}

impl Fixture {
    async fn new() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let admin = cogore_db::connect(&url)
            .await
            .expect("Postgres is required");
        let database = format!("cogore_retention_test_{}", Uuid::now_v7().simple());
        eprintln!("Isolated retention database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let prefix = url.rsplit_once('/').unwrap().0;
        let pool = cogore_db::connect(&format!("{prefix}/{database}"))
            .await
            .unwrap();
        cogore_db::migrate(&pool).await.unwrap();
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("REDIS_NAMESPACE".into(), database.clone()),
        ])
        .unwrap();
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let worker = Worker::new(pool, clock.clone(), &config).unwrap();
        Self {
            worker,
            admin,
            database,
            clock,
        }
    }

    fn now(&self) -> OffsetDateTime {
        self.clock.now()
    }

    /// Queue the hourly job, then run jobs until none is due. Returns the runs.
    async fn retain(&self) -> usize {
        self.worker.schedule_privacy_retention().await.unwrap();
        let mut runs = 0;
        while self.worker.run_once().await.unwrap() {
            runs += 1;
            assert!(runs < 50, "the retention job did not finish");
        }
        runs
    }

    async fn count(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&self.worker.pool)
            .await
            .unwrap()
    }

    async fn user(&self, handle: &str) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,$2,$3)")
            .bind(id)
            .bind(handle)
            .bind(self.now() - Duration::days(1000))
            .execute(&self.worker.pool)
            .await
            .unwrap();
        id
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

fn bytes(seed: u8) -> Vec<u8> {
    vec![seed; 32]
}

#[tokio::test]
async fn each_rule_removes_only_rows_past_their_period() {
    let f = Fixture::new().await;
    let user = f.user("retention-owner").await;
    let now = f.now();
    let pool = &f.worker.pool;
    // Short-lived sign-in rows: one past expiry (at the exact time) and one live.
    for (seed, expires) in [(1_u8, now), (2, now + Duration::minutes(1))] {
        sqlx::query("INSERT INTO email_codes(id,email_hash,email_cipher,code_hmac,purpose,created_at,expires_at,ip_hash) VALUES($1,$2,$2,$2,'signin',$3,$4,$2)")
            .bind(Uuid::now_v7()).bind(bytes(seed)).bind(now - Duration::minutes(10)).bind(expires).execute(pool).await.unwrap();
        sqlx::query("INSERT INTO pending_mfa(token_hash,user_id,expires_at,device_label,ip_hash) VALUES($1,$2,$3,'Browser',$1)")
            .bind(bytes(seed)).bind(user).bind(expires).execute(pool).await.unwrap();
        sqlx::query(
            "INSERT INTO auth_flows(token_hash,kind,state,expires_at) VALUES($1,'github','{}',$2)",
        )
        .bind(bytes(seed))
        .bind(expires)
        .execute(pool)
        .await
        .unwrap();
    }
    // Sessions: past the absolute limit, past the idle limit, and live.
    for (seed, absolute, idle) in [
        (1_u8, now, now + Duration::days(1)),
        (2, now + Duration::days(1), now - Duration::seconds(1)),
        (3, now + Duration::days(1), now + Duration::days(1)),
    ] {
        sqlx::query("INSERT INTO sessions(id,user_id,token_hash,created_at,last_seen_at,expires_at,idle_expires_at) VALUES($1,$2,$3,$4,$4,$5,$6)")
            .bind(Uuid::now_v7()).bind(user).bind(bytes(seed)).bind(now - Duration::days(30)).bind(absolute).bind(idle).execute(pool).await.unwrap();
    }
    // Account recovery: one old and closed, one open and live.
    for (seed, expires, cancelled) in [
        (1_u8, now - Duration::days(1), Some(now - Duration::days(9))),
        (3, now + Duration::days(5), None),
    ] {
        sqlx::query("INSERT INTO account_recovery(id,user_id,token_hash,cancel_token_hash,started_at,eligible_at,expires_at,cancelled_at) VALUES($1,$2,$3,$4,$5,$5,$6,$7)")
            .bind(Uuid::now_v7()).bind(user).bind(bytes(seed)).bind(bytes(seed + 1)).bind(now - Duration::days(10)).bind(expires).bind(cancelled).execute(pool).await.unwrap();
    }
    // A room with an old and a recent message and two invites.
    sqlx::query("INSERT INTO boards(id,owner_id,title,kind,updated_at) VALUES('retainboard1',$1,'Board','room',$2)")
        .bind(user).bind(now).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO rooms(id,owner_id,board_id,title,invite_code,created_at) VALUES('retainroom01',$1,'retainboard1','Room','invite-code',$2)")
        .bind(user).bind(now - Duration::days(400)).execute(pool).await.unwrap();
    for (text, age) in [
        ("old message", 366),
        ("edge message", 365),
        ("new message", 364),
    ] {
        sqlx::query("INSERT INTO room_messages(id,room_id,user_id,text,status,created_at) VALUES($1,'retainroom01',$2,$3,'ok',$4)")
            .bind(Uuid::now_v7()).bind(user).bind(text).bind(now - Duration::days(age)).execute(pool).await.unwrap();
    }
    for (seed, expires) in [(1_u8, now), (2, now + Duration::hours(1))] {
        sqlx::query("INSERT INTO room_invites(token_hash,room_id,role,created_by,expires_at,created_at) VALUES($1,'retainroom01','viewer',$2,$3,$4)")
            .bind(bytes(seed)).bind(user).bind(expires).bind(now - Duration::days(1)).execute(pool).await.unwrap();
    }
    // Security log: 400 days, and the IP hash 90 days.
    for age in [401, 400, 399, 91, 90, 89] {
        sqlx::query(
            "INSERT INTO audit_log(id,user_id,kind,ip_hash,created_at) VALUES($1,$2,$3,$4,$5)",
        )
        .bind(Uuid::now_v7())
        .bind(user)
        .bind(format!("age-{age}"))
        .bind(bytes(7))
        .bind(now - Duration::days(age))
        .execute(pool)
        .await
        .unwrap();
    }
    // Upload receipts 90 days, feedback 365 days, resolved reports 400 days.
    for age in [91, 90, 89] {
        sqlx::query("INSERT INTO run_idempotency(user_id,request_key,body_hash,response_status,response_body,created_at) VALUES($1,$2,$3,201,'{}',$4)")
            .bind(user).bind(format!("key-{age}")).bind(bytes(1)).bind(now - Duration::days(age)).execute(pool).await.unwrap();
    }
    for age in [366, 365, 364] {
        sqlx::query(
            "INSERT INTO feedback(id,user_id,kind,text,created_at) VALUES($1,$2,'idea',$3,$4)",
        )
        .bind(Uuid::now_v7())
        .bind(user)
        .bind(format!("feedback-{age}"))
        .bind(now - Duration::days(age))
        .execute(pool)
        .await
        .unwrap();
    }
    for (reason, resolved) in [
        ("resolved-401", Some(now - Duration::days(401))),
        ("resolved-399", Some(now - Duration::days(399))),
        ("open", None),
    ] {
        sqlx::query("INSERT INTO moderation_flags(id,reporter_id,subject_kind,subject_id,reason,created_at,resolved_at) VALUES($1,$2,'profile','x',$3,$4,$5)")
            .bind(Uuid::now_v7()).bind(user).bind(reason).bind(now - Duration::days(1000)).bind(resolved).execute(pool).await.unwrap();
    }
    // Finished jobs live 30 days. Pending work is never removed by age.
    for (status, age) in [("done", 31), ("failed", 31), ("done", 29)] {
        sqlx::query(
            "INSERT INTO jobs(id,kind,payload,run_at,status) VALUES($1,'cleanup','{}',$2,$3)",
        )
        .bind(Uuid::now_v7())
        .bind(now - Duration::days(age))
        .bind(status)
        .execute(pool)
        .await
        .unwrap();
    }

    assert_eq!(f.retain().await, 1);

    assert_eq!(f.count("SELECT count(*) FROM email_codes").await, 1);
    assert_eq!(f.count("SELECT count(*) FROM pending_mfa").await, 1);
    assert_eq!(f.count("SELECT count(*) FROM auth_flows").await, 1);
    assert_eq!(f.count("SELECT count(*) FROM sessions").await, 1);
    assert_eq!(
        f.count("SELECT count(*) FROM account_recovery WHERE cancelled_at IS NULL")
            .await,
        1
    );
    assert_eq!(f.count("SELECT count(*) FROM account_recovery").await, 1);
    assert_eq!(f.count("SELECT count(*) FROM room_invites").await, 1);
    let messages: Vec<String> =
        sqlx::query_scalar("SELECT text FROM room_messages ORDER BY created_at")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(messages, ["new message"]);
    let audit: Vec<(String, bool)> =
        sqlx::query_as("SELECT kind,ip_hash IS NOT NULL FROM audit_log ORDER BY created_at")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(
        audit,
        [
            ("age-399".to_owned(), false),
            ("age-91".to_owned(), false),
            ("age-90".to_owned(), false),
            ("age-89".to_owned(), true),
        ]
    );
    let receipts: Vec<String> = sqlx::query_scalar("SELECT request_key FROM run_idempotency")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(receipts, ["key-89"]);
    let feedback: Vec<String> = sqlx::query_scalar("SELECT text FROM feedback")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(feedback, ["feedback-364"]);
    let mut reports: Vec<String> = sqlx::query_scalar("SELECT reason FROM moderation_flags")
        .fetch_all(pool)
        .await
        .unwrap();
    reports.sort();
    assert_eq!(reports, ["open", "resolved-399"]);
    // The kept job and the retention job itself.
    assert_eq!(
        f.count("SELECT count(*) FROM jobs WHERE kind='cleanup'")
            .await,
        1
    );
    assert_eq!(
        f.count("SELECT count(*) FROM jobs WHERE kind='privacy.retention' AND status='done'")
            .await,
        1
    );

    // One day later the edge rows of today are due.
    f.clock.advance(86400 + 3600);
    f.retain().await;
    let audit: i64 = f
        .count("SELECT count(*) FROM audit_log WHERE ip_hash IS NOT NULL")
        .await;
    assert_eq!(audit, 0, "the 89-day IP hash is cleared after day 90");
    assert_eq!(f.count("SELECT count(*) FROM run_idempotency").await, 0);
    assert_eq!(f.count("SELECT count(*) FROM feedback").await, 0);
    f.close().await;
}

#[tokio::test]
async fn a_full_page_runs_again_until_no_row_is_due() {
    let f = Fixture::new().await;
    let now = f.now();
    let rows = cogore_worker::privacy_retention::PAGE + 5;
    sqlx::query("INSERT INTO email_codes(id,email_hash,email_cipher,code_hmac,purpose,created_at,expires_at,ip_hash) SELECT gen_random_uuid(),decode(md5(i::text),'hex'),'\\x00','\\x00','signin',$1,$1,'\\x00' FROM generate_series(1,$2) i")
        .bind(now - Duration::hours(1))
        .bind(rows)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    // The first run removes one page and asks for another run.
    assert_eq!(f.retain().await, 2);
    assert_eq!(f.count("SELECT count(*) FROM email_codes").await, 0);
    assert_eq!(
        f.count("SELECT count(*) FROM jobs WHERE kind='privacy.retention' AND status='done'")
            .await,
        1
    );
    f.close().await;
}

#[tokio::test]
async fn the_schedule_queues_one_job_per_hour_with_no_personal_key() {
    let f = Fixture::new().await;
    f.worker.schedule_cleanup().await.unwrap();
    f.worker.schedule_privacy_retention().await.unwrap();
    f.clock.advance(60);
    f.worker.schedule_privacy_retention().await.unwrap();
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT dedupe_key FROM jobs WHERE kind='privacy.retention' ORDER BY dedupe_key",
    )
    .fetch_all(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(keys.len(), 1, "one job in the same hour");
    assert!(keys[0].starts_with("privacy.retention:"));
    assert!(
        keys[0]["privacy.retention:".len()..]
            .bytes()
            .all(|b| b.is_ascii_digit())
    );
    f.clock.advance(3600);
    f.worker.schedule_privacy_retention().await.unwrap();
    assert_eq!(
        f.count("SELECT count(*) FROM jobs WHERE kind='privacy.retention'")
            .await,
        2
    );
    f.close().await;
}

#[tokio::test]
async fn old_notices_go_after_90_days_for_accounts_with_no_new_notice() {
    let f = Fixture::new().await;
    let user = f.user("retention-notices").await;
    let now = f.now();
    for (epoch, age) in [(1_i64, 91), (2, 89)] {
        let created = now - Duration::days(age);
        sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,idle_epoch,created_at) VALUES($1,$2,'reminderPaused',$3,0,$4,$5)")
            .bind(Uuid::now_v7()).bind(user).bind(created.date()).bind(epoch).bind(created)
            .execute(&f.worker.pool).await.unwrap();
    }
    f.retain().await;
    let left: Vec<i64> = sqlx::query_scalar("SELECT idle_epoch FROM retention_notices")
        .fetch_all(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(left, [2]);
    f.close().await;
}

#[tokio::test]
async fn deleted_study_items_go_after_90_days_and_live_items_stay() {
    let f = Fixture::new().await;
    let user = f.user("retention-study").await;
    let other = f.user("retention-wiped").await;
    let now = f.now();
    let pool = &f.worker.pool;
    for (owner, wiped) in [(user, 89), (other, 90)] {
        sqlx::query(
            "INSERT INTO study_state(user_id,rev,live,wiped_rev,wiped_at) VALUES($1,9,2,1,$2)",
        )
        .bind(owner)
        .bind(now - Duration::days(wiped))
        .execute(pool)
        .await
        .unwrap();
    }
    // The server time counts. The device time of each change is much older.
    for (rev, (key, value, age)) in [
        ("deleted-91", None, 91),
        ("deleted-90", None, 90),
        ("deleted-89", None, 89),
        ("live-400", Some("{}"), 400),
        ("live-1", Some("{}"), 1),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query("INSERT INTO study_items(user_id,kind,key,value,value_bytes,updated_at,value_hash,rev,changed_at) VALUES($1,'note',$2,$3::text::jsonb,coalesce(length($3::text),0),$4,$5,$6,$7)")
            .bind(user).bind(key).bind(value).bind(now - Duration::days(500)).bind(bytes(1))
            .bind(rev as i64 + 1).bind(now - Duration::days(age)).execute(pool).await.unwrap();
    }
    assert_eq!(f.retain().await, 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT key FROM study_items ORDER BY key")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(left, ["deleted-89", "live-1", "live-400"]);
    let wiped: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM study_state WHERE wiped_at IS NOT NULL")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(wiped, [user]);
    // The state row itself stays: old cursors still end.
    assert_eq!(f.count("SELECT min(wiped_rev) FROM study_state").await, 1);
    f.close().await;
}
