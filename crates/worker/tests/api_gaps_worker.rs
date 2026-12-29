//! RET-08: equal Daily scores share a rank, and the top 1 percent mark goes to
//! everyone at the cutoff score, also across award pages.
//! RET-16: season standings from Daily percentiles.
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_worker::{Job, Worker};
use serde_json::json;
use std::sync::Arc;
use time::{Date, Duration, OffsetDateTime};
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
        let database = format!("cogore_worker_test_{}", Uuid::now_v7().simple());
        eprintln!("Isolated worker database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let prefix = url.rsplit_once('/').unwrap().0;
        let pool = cogore_db::connect(&format!("{prefix}/{database}"))
            .await
            .unwrap();
        cogore_db::migrate(&pool).await.unwrap();
        let env = |key: &str, local: &str| std::env::var(key).unwrap_or_else(|_| local.into());
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            (
                "REDIS_URL".into(),
                env("TEST_REDIS_URL", "redis://127.0.0.1:56379"),
            ),
            ("REDIS_NAMESPACE".into(), database.clone()),
            (
                "R2_ENDPOINT".into(),
                env("TEST_S3_ENDPOINT", "http://127.0.0.1:59000"),
            ),
            (
                "R2_ACCESS_KEY_ID".into(),
                env("TEST_S3_ACCESS_KEY_ID", "cogore-local"),
            ),
            (
                "R2_SECRET_ACCESS_KEY".into(),
                env("TEST_S3_SECRET_ACCESS_KEY", "local-development-only"),
            ),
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
    async fn cutoff(&self) -> Date {
        sqlx::query_scalar(
            "SELECT (value #>> '{}')::date FROM feature_flags WHERE key='marks.daily.starts_on'",
        )
        .fetch_one(&self.worker.pool)
        .await
        .unwrap()
    }
    async fn set_now(&self, now: OffsetDateTime) {
        self.clock
            .advance(now.unix_timestamp() - self.clock.unix_seconds());
    }
    /// `participants` verified passes. The first `tied` share the best score; the
    /// rest have lower, distinct scores.
    async fn day(&self, n: i32, date: Date, participants: i32, tied: i32) {
        let at = date.midnight().assume_utc() + Duration::hours(1);
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published','{\"seed\":17}','manual')")
            .bind(n).bind(date).execute(&self.worker.pool).await.unwrap();
        sqlx::query("INSERT INTO users(id,handle,created_at,public_profile,show_on_leaderboards) SELECT md5('tie-user-'||$1::text||'-'||i)::uuid,'tie-'||$1::text||'-'||i,$3,false,false FROM generate_series(1,$2) i")
            .bind(n).bind(participants).bind(at).execute(&self.worker.pool).await.unwrap();
        // Run writes need the notice history in the same transaction, at most 64 per group.
        for first in (1..=participants).step_by(64) {
            let last = (first + 63).min(participants);
            let mut tx = self.worker.pool.begin().await.unwrap();
            sqlx::query("SELECT id FROM users WHERE id IN (SELECT md5('tie-user-'||$1::text||'-'||i)::uuid FROM generate_series($2::int,$3::int) i) ORDER BY id FOR NO KEY UPDATE")
                .bind(n).bind(first).bind(last).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) SELECT md5('tie-run-'||$1::text||'-'||i)::uuid,md5('tie-user-'||$1::text||'-'||i)::uuid,'daily:'||$1::text,'daily','fixture','{}','17','fixture','{\"pass\":true}','{\"pass\":true}',CASE WHEN i<=$4 THEN 900000 ELSE 800000-i END,true,1,$3+(i||' seconds')::interval FROM generate_series($5::int,$2::int) i")
                .bind(n).bind(last).bind(at).bind(tied).bind(first).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO daily_results(n,user_id,run_id,score,created_at) SELECT $1,user_id,id,score,created_at FROM runs WHERE level_ref='daily:'||$1::text AND id IN (SELECT md5('tie-run-'||$1::text||'-'||i)::uuid FROM generate_series($2::int,$3::int) i)")
                .bind(n).bind(first).bind(last).execute(&mut *tx).await.unwrap();
            cogore_db::notice_history::finalize(&mut tx, self.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
    }
    async fn claim_kind(&self, payload: serde_json::Value, kind: &str) -> Job {
        let id = Uuid::now_v7();
        let lease = Uuid::now_v7();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,status,attempts,lease_id,locked_until) VALUES($1,$2,$3,$4,'running',1,$5,$6)")
            .bind(id).bind(kind).bind(&payload).bind(self.clock.now()).bind(lease).bind(self.clock.now() + Duration::seconds(60))
            .execute(&self.worker.pool).await.unwrap();
        Job {
            id,
            kind: kind.into(),
            payload,
            attempt: 1,
            max_attempts: 4,
            lease,
        }
    }
    async fn run(&self, payload: serde_json::Value, kind: &str) {
        let job = self.claim_kind(payload, kind).await;
        self.worker.dispatch(&job).await.unwrap();
        self.worker.finish(&job, Ok(())).await.unwrap();
    }
    /// Run every queued award page, like the job loop does.
    async fn award_all(&self) {
        for _ in 0..10 {
            let next: Option<(Uuid, serde_json::Value)> = sqlx::query_as("SELECT id,payload FROM jobs WHERE kind='marks.daily' AND status='pending' AND payload->>'type'='award' ORDER BY run_at,id LIMIT 1")
                .fetch_optional(&self.worker.pool).await.unwrap();
            let Some((id, payload)) = next else { return };
            sqlx::query("DELETE FROM jobs WHERE id=$1")
                .bind(id)
                .execute(&self.worker.pool)
                .await
                .unwrap();
            self.run(payload, "marks.daily").await;
        }
        panic!("award pages did not finish");
    }
    async fn count(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
            .fetch_one(&self.worker.pool)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn everyone_at_the_cutoff_score_shares_the_rank_and_the_mark() {
    let f = Fixture::new().await;
    let starts = f.cutoff().await;
    // 200 players: the cutoff is rank 2. Three share the best score.
    f.day(1, starts, 200, 3).await;
    f.set_now(starts.next_day().unwrap().midnight().assume_utc() + Duration::seconds(1))
        .await;
    f.run(json!({"type":"close","n":1}), "marks.daily").await;
    assert_eq!(
        f.count("SELECT count(*) FROM daily_mark_candidates WHERE n=1 AND rank=1")
            .await,
        3,
        "equal scores share rank 1"
    );
    assert_eq!(
        f.count("SELECT count(*) FROM daily_mark_candidates").await,
        3
    );
    assert_eq!(
        f.count("SELECT rule_version::bigint FROM daily_mark_cohorts WHERE n=1")
            .await,
        2
    );
    f.award_all().await;
    assert_eq!(
        f.count("SELECT count(*) FROM user_marks WHERE mark_id='daily-top-one-percent' AND evidence->>'rank'='1' AND evidence->>'rule'='2'").await,
        3
    );
    f.close().await;
}

#[tokio::test]
async fn tied_candidates_across_award_pages_all_earn_the_mark() {
    let f = Fixture::new().await;
    let starts = f.cutoff().await;
    // 6,600 players: the cutoff is rank 66. Seventy share the best score, so all 70
    // earn the mark and the second award page starts inside the tie.
    f.day(1, starts, 6600, 70).await;
    f.set_now(starts.next_day().unwrap().midnight().assume_utc() + Duration::seconds(1))
        .await;
    f.run(json!({"type":"close","n":1}), "marks.daily").await;
    assert_eq!(
        f.count("SELECT count(*) FROM daily_mark_candidates").await,
        70
    );
    f.award_all().await;
    assert_eq!(
        f.count("SELECT count(*) FROM user_marks WHERE mark_id='daily-top-one-percent'")
            .await,
        70
    );
    // The continuation page uses the (rank, user) key.
    assert_eq!(
        f.count("SELECT count(*) FROM jobs WHERE payload ? 'afterUser'")
            .await,
        1
    );
    f.close().await;
}

/// Stored Daily results: each row is (user, n, score). Runs need notice history.
async fn seed_results(f: &Fixture, rows: &[(Uuid, i32, i32)]) {
    for group in rows.chunks(64) {
        seed_group(f, group).await;
    }
}
async fn seed_group(f: &Fixture, rows: &[(Uuid, i32, i32)]) {
    let mut tx = f.worker.pool.begin().await.unwrap();
    let users: Vec<Uuid> = rows.iter().map(|row| row.0).collect();
    sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
        .bind(&users)
        .execute(&mut *tx)
        .await
        .unwrap();
    for (user, n, score) in rows {
        let run = Uuid::now_v7();
        let at: OffsetDateTime =
            sqlx::query_scalar("SELECT (date::timestamp AT TIME ZONE 'UTC')+interval '2 hours' FROM daily_levels WHERE n=$1")
                .bind(n).fetch_one(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'daily:'||$3::text,'daily','fixture','{}','17','fixture','{\"pass\":true}','{\"pass\":true}',$4,true,1,$5)")
            .bind(run).bind(user).bind(n).bind(score).bind(at).execute(&mut *tx).await.unwrap();
        sqlx::query(
            "INSERT INTO daily_results(n,user_id,run_id,score,created_at) VALUES($1,$2,$3,$4,$5)",
        )
        .bind(n)
        .bind(user)
        .bind(run)
        .bind(score)
        .bind(at)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn season_score_ignores_grinding_and_missing_ten_days_costs_little() {
    use cogore_common::progression::season_of;
    let f = Fixture::new().await;
    let epoch = cogore_common::progression::season_epoch();
    let (season, start, end) = season_of(epoch).unwrap();
    assert_eq!((season, start), (1, epoch));
    // 30 Daily levels in season 1 and one in season 2.
    for n in 1..=31 {
        let date = if n == 31 {
            end.next_day().unwrap()
        } else {
            start + Duration::days(i64::from(n - 1))
        };
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published','{\"seed\":17}','manual')")
            .bind(n).bind(date).execute(&f.worker.pool).await.unwrap();
    }
    let (steady, grinder, misser, leader, last) = (
        Uuid::from_u128(0x5ea5_0001),
        Uuid::from_u128(0x5ea5_0002),
        Uuid::from_u128(0x5ea5_0003),
        Uuid::from_u128(0x5ea5_0004),
        Uuid::from_u128(0x5ea5_0005),
    );
    for (id, handle) in [
        (steady, "season-steady"),
        (grinder, "season-grinder"),
        (misser, "season-misser"),
        (leader, "season-leader"),
        (last, "season-last"),
    ] {
        sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,$2,$3)")
            .bind(id)
            .bind(handle)
            .bind(f.clock.now())
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    let mut rows = Vec::new();
    for n in 1..=30 {
        // Each day: leader first, steady and grinder share second, misser plays 20 of
        // the 30 days at the same place, last is last.
        rows.push((leader, n, 900));
        rows.push((steady, n, 800));
        rows.push((grinder, n, 800));
        if n > 10 {
            rows.push((misser, n, 800));
        }
        rows.push((last, n, 100));
    }
    // A Daily in the next season never counts in season 1.
    rows.push((last, 31, 999));
    seed_results(&f, &rows).await;
    // Grinding: many extra verified passes on other levels.
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(grinder)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) SELECT gen_random_uuid(),$1,'signal-01','ranked','grind-'||i,'{}','17','fixture','{\"pass\":true}','{\"pass\":true}',999999,true,1,$2 FROM generate_series(1,50) i")
        .bind(grinder).bind(start.midnight().assume_utc() + Duration::hours(5)).execute(&mut *tx).await.unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    // Standings through day 30, inside the season.
    let through = start + Duration::days(29);
    f.set_now(through.next_day().unwrap().midnight().assume_utc() + Duration::minutes(30))
        .await;
    f.run(json!({"through":through.to_string()}), "season.standings")
        .await;
    let standing = |user: Uuid| {
        let pool = f.worker.pool.clone();
        async move {
            sqlx::query_as::<_, (f64, i32, i32, i32, bool)>("SELECT score,days,rank,players,final FROM season_standings WHERE season=1 AND user_id=$1")
                .bind(user).fetch_one(&pool).await.unwrap()
        }
    };
    let s = standing(steady).await;
    let g = standing(grinder).await;
    let m = standing(misser).await;
    // 5 players a day except 10 days with 4: second place is 25 or 33.3 percent.
    assert_eq!(s, g, "extra levels do not change the season score");
    assert_eq!((s.1, s.2, s.3, s.4), (30, 2, 5, false));
    assert!(
        (s.0 - 25.0).abs() < 1e-9,
        "best 20 days at 25 percent: {}",
        s.0
    );
    assert_eq!(m.1, 20);
    assert!(
        (m.0 - s.0).abs() < 1e-9,
        "missing 10 of 30 days costs nothing with 20 good days"
    );
    assert_eq!(m.2, 2, "equal scores share a rank");
    assert_eq!(standing(leader).await.2, 1);
    let l = standing(last).await;
    assert_eq!((l.0, l.2), (100.0, 5));
    // The job after the last season day makes the table final; later runs keep it.
    f.set_now(end.next_day().unwrap().midnight().assume_utc() + Duration::minutes(30))
        .await;
    f.run(json!({"through":end.to_string()}), "season.standings")
        .await;
    assert!(standing(steady).await.4);
    f.run(json!({"through":through.to_string()}), "season.standings")
        .await;
    assert!(
        standing(steady).await.4,
        "an older day cannot reopen a final season"
    );
    // A day in the future is invalid.
    let job = f
        .claim_kind(
            json!({"through":end.next_day().unwrap().to_string()}),
            "season.standings",
        )
        .await;
    assert!(f.worker.dispatch(&job).await.is_err());
    f.close().await;
}
