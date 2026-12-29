use super::*;
use cogore_worker::Job;
use time::{Date, OffsetDateTime};

async fn cutoff(f: &Fixture) -> Date {
    sqlx::query_scalar(
        "SELECT (value #>> '{}')::date FROM feature_flags WHERE key='marks.daily.starts_on'",
    )
    .fetch_one(&f.worker.pool)
    .await
    .unwrap()
}
async fn set_now(f: &Fixture, now: OffsetDateTime) {
    f.clock
        .advance(now.unix_timestamp() - f.clock.unix_seconds());
}
async fn day(f: &Fixture, n: i32, date: Date, participants: i32) {
    let at = date.midnight().assume_utc() + Duration::hours(1);
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published','{\"seed\":17}','manual')")
        .bind(n).bind(date).execute(&f.worker.pool).await.unwrap();
    // Stored service-result fixtures. Invalid rows below test the finalizer's
    // independent source checks; the API tests exercise real native runs.
    sqlx::query("INSERT INTO users(id,handle,created_at,public_profile,show_on_leaderboards) SELECT md5('mark-user-'||$1::text||'-'||i)::uuid,'mark-'||$1::text||'-'||i,$3,false,false FROM generate_series(1,$2) i")
        .bind(n).bind(participants).bind(at).execute(&f.worker.pool).await.unwrap();
    // Run writes need the notice history in the same transaction, at most 64
    // per group. Scores stay distinct across all groups (user ID order).
    for first in (1..=participants).step_by(64) {
        let last = (first + 63).min(participants);
        let mut tx = f.worker.pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id IN (SELECT md5('mark-user-'||$1::text||'-'||i)::uuid FROM generate_series($2::int,$3::int) i) ORDER BY id FOR NO KEY UPDATE")
            .bind(n).bind(first).bind(last).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) SELECT md5('mark-run-'||$1::text||'-'||i)::uuid,md5('mark-user-'||$1::text||'-'||i)::uuid,'daily:'||$1::text,'daily','fixture','{}','17','fixture','{\"pass\":true}','{\"pass\":true}',score,true,1,$3 FROM (SELECT i,(1000000-row_number() OVER(ORDER BY md5('mark-user-'||$1::text||'-'||i)::uuid))::int AS score FROM generate_series(1,$2) i) ranked WHERE i BETWEEN $4 AND $5")
            .bind(n).bind(participants).bind(at).bind(first).bind(last).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO daily_results(n,user_id,run_id,score,created_at) SELECT $1,user_id,id,score,created_at FROM runs WHERE id IN (SELECT md5('mark-run-'||$1::text||'-'||i)::uuid FROM generate_series($2::int,$3::int) i)")
            .bind(n).bind(first).bind(last).execute(&mut *tx).await.unwrap();
        cogore_db::notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
}
async fn claim(f: &Fixture, kind: &str, payload: serde_json::Value) -> Job {
    let id = f.enqueue(kind, payload).await;
    // Other scheduled jobs stay in place. Claim this exact isolated job so
    // each race controls only its stated action.
    let lease = Uuid::now_v7();
    sqlx::query(
        "UPDATE jobs SET status='running',attempts=1,lease_id=$2,locked_until=$3 WHERE id=$1",
    )
    .bind(id)
    .bind(lease)
    .bind(f.clock.now() + Duration::seconds(60))
    .execute(&f.worker.pool)
    .await
    .unwrap();
    Job {
        id,
        kind: kind.into(),
        payload: sqlx::query_scalar("SELECT payload FROM jobs WHERE id=$1")
            .bind(id)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        attempt: 1,
        max_attempts: 4,
        lease,
    }
}
async fn close(f: &Fixture, n: i32) {
    let job = claim(f, "marks.daily", json!({"type":"close","n":n})).await;
    f.worker.dispatch(&job).await.unwrap();
    f.worker.finish(&job, Ok(())).await.unwrap();
}
async fn award(f: &Fixture, n: i32, after: i64) {
    let job = claim(
        f,
        "marks.daily",
        json!({"type":"award","n":n,"after":after}),
    )
    .await;
    f.worker.dispatch(&job).await.unwrap();
    f.worker.finish(&job, Ok(())).await.unwrap();
}
async fn count(f: &Fixture, table: &str) -> i64 {
    assert!(["user_marks", "daily_mark_cohorts", "daily_mark_candidates"].contains(&table));
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
}
async fn first_user(f: &Fixture, n: i32, offset: i64) -> Uuid {
    sqlx::query_scalar("SELECT user_id FROM daily_results WHERE n=$1 ORDER BY score DESC,created_at,user_id OFFSET $2 LIMIT 1")
        .bind(n).bind(offset).fetch_one(&f.worker.pool).await.unwrap()
}

#[tokio::test]
async fn daily_mark_cutoff_is_next_database_utc_date_and_old_or_open_days_cannot_close() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    let db_date: Date = sqlx::query_scalar("SELECT (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(starts, db_date.next_day().unwrap());
    for sql in [
        "UPDATE feature_flags SET value='\"2000-01-01\"' WHERE key='marks.daily.starts_on'",
        "UPDATE feature_flags SET key='moved-cutoff' WHERE key='marks.daily.starts_on'",
        "DELETE FROM feature_flags WHERE key='marks.daily.starts_on'",
    ] {
        assert!(sqlx::query(sql).execute(&f.worker.pool).await.is_err());
    }
    assert_eq!(cutoff(&f).await, starts);
    day(&f, 1, starts.previous_day().unwrap(), 1).await;
    day(&f, 2, starts, 99).await;
    set_now(&f, starts.midnight().assume_utc() + Duration::hours(2)).await;
    for n in [1, 2] {
        let job = claim(&f, "marks.daily", json!({"type":"close","n":n})).await;
        assert!(matches!(
            f.worker.dispatch(&job).await,
            Err(JobError::Invalid)
        ));
    }
    assert_eq!(count(&f, "daily_mark_cohorts").await, 0);
    let legacy = first_user(&f, 1, 0).await;
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(legacy)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let current = first_user(&f, 2, 0).await;
    assert!(
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(current)
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    set_now(&f, starts.next_day().unwrap().midnight().assume_utc()).await;
    close(&f, 2).await;
    award(&f, 2, 0).await;
    assert_eq!(count(&f, "daily_mark_cohorts").await, 1);
    assert_eq!(
        count(&f, "user_marks").await,
        0,
        "99 participants cannot earn rank one inside one percent"
    );
    f.close().await;
}

#[tokio::test]
async fn daily_mark_closed_cohort_checks_sources_ties_privacy_and_retries() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    day(&f, 1, starts, 108).await;
    // Each invalid source must be absent from the denominator and candidates.
    let changes = [
        "mode='practice'",
        "verified=false",
        "report='{\"pass\":false}'",
        "seed='18'",
        "score=99",
        "level_ref='signal-01'",
        "created_at=created_at+interval '1 second'",
        "user_id=NULL",
    ];
    for (i, change) in changes.iter().enumerate() {
        let run: Uuid = sqlx::query_scalar(
            "SELECT run_id FROM daily_results WHERE n=1 ORDER BY user_id DESC OFFSET $1 LIMIT 1",
        )
        .bind(i as i64)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
        let mut tx = f.worker.pool.begin().await.unwrap();
        // A run with no owner is legacy data only: the notice guard lets only
        // an account deletion clear the owner, and an open day blocks that.
        let orphan = *change == "user_id=NULL";
        if orphan {
            sqlx::query("ALTER TABLE runs DISABLE TRIGGER notice_run_guard")
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE runs SET {change} WHERE id=$1"
        )))
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
        if orphan {
            sqlx::query("ALTER TABLE runs ENABLE TRIGGER notice_run_guard")
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        cogore_db::notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    set_now(
        &f,
        starts.next_day().unwrap().midnight().assume_utc() + Duration::seconds(1),
    )
    .await;
    let expected = first_user(&f, 1, 0).await;
    let a = claim(&f, "marks.daily", json!({"type":"close","n":1})).await;
    let b = claim(&f, "marks.daily", json!({"type":"close","n":1})).await;
    let (a, b) = tokio::join!(f.worker.dispatch(&a), f.worker.dispatch(&b));
    a.unwrap();
    b.unwrap();
    let total: i64 =
        sqlx::query_scalar("SELECT participant_count FROM daily_mark_cohorts WHERE n=1")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(total, 100);
    assert_eq!(count(&f, "daily_mark_candidates").await, 1);
    let winner: Uuid = sqlx::query_scalar("SELECT user_id FROM daily_mark_candidates WHERE n=1")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(
        winner, expected,
        "The best score wins, even for private accounts (ties: api_gaps_marks)"
    );
    award(&f, 1, 0).await;
    let original: (OffsetDateTime, serde_json::Value) =
        sqlx::query_as("SELECT earned_at,evidence FROM user_marks WHERE user_id=$1")
            .bind(winner)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(
        original.0,
        starts.next_day().unwrap().midnight().assume_utc()
    );
    assert_eq!(original.1["participants"], 100);
    f.clock.advance(120);
    close(&f, 1).await;
    award(&f, 1, 0).await;
    let repeated: (OffsetDateTime, serde_json::Value) =
        sqlx::query_as("SELECT earned_at,evidence FROM user_marks WHERE user_id=$1")
            .bind(winner)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(original, repeated);
    assert!(
        sqlx::query("UPDATE daily_mark_cohorts SET participant_count=1 WHERE n=1")
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE daily_mark_candidates SET score=0 WHERE n=1")
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    assert_eq!(count(&f, "user_marks").await, 1);
    f.close().await;
}

#[tokio::test]
async fn daily_mark_delete_before_first_finalizer_keeps_request_and_never_waits_on_its_job() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    day(&f, 1, starts, 100).await;
    let target = first_user(&f, 1, 1).await;
    let now = starts.next_day().unwrap().midnight().assume_utc() + Duration::seconds(1);
    set_now(&f, now).await;
    let requested = now - Duration::days(7);
    sqlx::query("UPDATE users SET deleted_at=$2 WHERE id=$1")
        .bind(target)
        .bind(requested)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    assert!(
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(target)
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    assert!(
        !cogore_db::delete_account_if_due(&f.worker.pool, target, requested.unix_timestamp(), now)
            .await
            .unwrap()
    );
    let saved: OffsetDateTime = sqlx::query_scalar("SELECT deleted_at FROM users WHERE id=$1")
        .bind(target)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(saved, requested);
    let continuation: (serde_json::Value, OffsetDateTime) =
        sqlx::query_as("SELECT payload,run_at FROM jobs WHERE kind='account.delete'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(continuation.0["requestedAt"], requested.unix_timestamp());
    assert_eq!(continuation.1, now + Duration::seconds(60));
    let mut blocker = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE dedupe_key='marks.daily.close:1' FOR UPDATE")
        .execute(&mut *blocker)
        .await
        .unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        cogore_db::delete_account_if_due(&f.worker.pool, target, requested.unix_timestamp(), now),
    )
    .await
    .expect("Deletion must not wait on the close job while it holds the account")
    .unwrap();
    blocker.rollback().await.unwrap();
    close(&f, 1).await;
    assert!(
        cogore_db::delete_account_if_due(&f.worker.pool, target, requested.unix_timestamp(), now)
            .await
            .unwrap()
    );
    let total: i64 =
        sqlx::query_scalar("SELECT participant_count FROM daily_mark_cohorts WHERE n=1")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(total, 100);
    award(&f, 1, 0).await;
    assert_eq!(
        count(&f, "user_marks").await,
        1,
        "Deletion cannot turn 100 into 99 before the first capture"
    );
    f.close().await;
}

#[tokio::test]
async fn daily_mark_pages_keep_saved_rank_after_deletion_and_restart() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    day(&f, 1, starts, 6600).await;
    set_now(
        &f,
        starts.next_day().unwrap().midnight().assume_utc() + Duration::seconds(1),
    )
    .await;
    close(&f, 1).await;
    assert_eq!(count(&f, "daily_mark_candidates").await, 66);
    award(&f, 1, 0).await;
    assert_eq!(count(&f, "user_marks").await, 64);
    let removed: Uuid =
        sqlx::query_scalar("SELECT user_id FROM daily_mark_candidates WHERE n=1 AND rank=65")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(removed)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let resumed = Worker::new(f.worker.pool.clone(), f.clock.clone(), &f.config).unwrap();
    let job = claim(&f, "marks.daily", json!({"type":"award","n":1,"after":64})).await;
    resumed.dispatch(&job).await.unwrap();
    assert_eq!(count(&f, "user_marks").await, 65);
    let rank:i64=sqlx::query_scalar("SELECT (evidence->>'rank')::bigint FROM user_marks ORDER BY (evidence->>'rank')::bigint DESC LIMIT 1").fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(rank, 66);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT participant_count FROM daily_mark_cohorts WHERE n=1")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        6600
    );
    award(&f, 1, 0).await;
    award(&f, 1, 64).await;
    assert_eq!(count(&f, "user_marks").await, 65);
    f.close().await;
}

#[tokio::test]
async fn daily_mark_lease_is_rechecked_after_day_wait_and_failed_close_rolls_back() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    day(&f, 1, starts, 100).await;
    set_now(&f, starts.next_day().unwrap().midnight().assume_utc()).await;
    let job = claim(&f, "marks.daily", json!({"type":"close","n":1})).await;
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT n FROM daily_levels WHERE n=1 FOR SHARE")
        .execute(&mut *tx)
        .await
        .unwrap();
    let mut work = Box::pin(f.worker.dispatch(&job));
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), &mut work)
            .await
            .is_err()
    );
    f.clock.advance(61);
    tx.commit().await.unwrap();
    assert!(matches!(work.await, Err(JobError::LeaseLost)));
    assert_eq!(count(&f, "daily_mark_cohorts").await, 0);
    // Fail after the marker INSERT. The complete transaction must roll back.
    sqlx::query(
        "ALTER TABLE daily_mark_candidates ADD CONSTRAINT injected_mark_failure CHECK (rank<0)",
    )
    .execute(&f.worker.pool)
    .await
    .unwrap();
    let failed = claim(&f, "marks.daily", json!({"type":"close","n":1})).await;
    assert!(matches!(
        f.worker.dispatch(&failed).await,
        Err(JobError::Database(_))
    ));
    assert_eq!(count(&f, "daily_mark_cohorts").await, 0);
    assert_eq!(count(&f, "daily_mark_candidates").await, 0);
    let user = first_user(&f, 1, 0).await;
    assert!(
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(user)
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    sqlx::query("ALTER TABLE daily_mark_candidates DROP CONSTRAINT injected_mark_failure")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    close(&f, 1).await;
    let award_job = claim(&f, "marks.daily", json!({"type":"award","n":1})).await;
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    let mut work = Box::pin(f.worker.dispatch(&award_job));
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), &mut work)
            .await
            .is_err()
    );
    f.clock.advance(61);
    tx.rollback().await.unwrap();
    assert!(matches!(work.await, Err(JobError::LeaseLost)));
    assert_eq!(count(&f, "user_marks").await, 0);
    f.close().await;
}

#[tokio::test]
async fn daily_mark_cron_has_bounded_restart_and_preserves_live_jobs() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    for n in 1..=33 {
        day(&f, n, starts + Duration::days(i64::from(n) - 1), 0).await;
    }
    set_now(&f, (starts + Duration::days(33)).midnight().assume_utc()).await;
    let (a, b) = tokio::join!(
        f.worker.schedule_daily_marks(),
        f.worker.schedule_daily_marks()
    );
    a.unwrap();
    b.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='marks.daily'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        32
    );
    let job = f.worker.claim().await.unwrap().unwrap();
    f.worker.schedule_daily_marks().await.unwrap();
    assert_eq!(f.status(job.id).await, "running");
    f.worker.dispatch(&job).await.unwrap();
    f.worker.finish(&job, Ok(())).await.unwrap();
    let restarted = Worker::new(f.worker.pool.clone(), f.clock.clone(), &f.config).unwrap();
    restarted.schedule_daily_marks().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM jobs WHERE dedupe_key LIKE 'marks.daily.close:%'"
        )
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        33
    );
    f.close().await;
}

#[tokio::test]
async fn daily_mark_close_uses_sql_resource_limits_and_rolls_back_on_lock_timeout() {
    let f = Fixture::new().await;
    let starts = cutoff(&f).await;
    day(&f, 1, starts, 100).await;
    set_now(&f, starts.next_day().unwrap().midnight().assume_utc()).await;
    let job = claim(&f, "marks.daily", json!({"type":"close","n":1})).await;
    let mut locked = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT n FROM daily_levels WHERE n=1 FOR SHARE")
        .execute(&mut *locked)
        .await
        .unwrap();
    let failed = tokio::time::timeout(std::time::Duration::from_secs(7), f.worker.dispatch(&job))
        .await
        .unwrap();
    let Err(JobError::Database(sqlx::Error::Database(error))) = failed else {
        panic!("The real five-second row lock limit must fail the close");
    };
    assert_eq!(error.code().as_deref(), Some("55P03"));
    locked.rollback().await.unwrap();
    assert_eq!(count(&f, "daily_mark_cohorts").await, 0);
    assert_eq!(count(&f, "daily_mark_candidates").await, 0);
    // These checks run in the actual job transaction. They prove the settings
    // are present, not a total database process-memory or source-size limit.
    sqlx::query("ALTER TABLE daily_mark_cohorts ADD CONSTRAINT check_mark_resource_bounds CHECK (current_setting('work_mem')='4MB' AND current_setting('temp_file_limit')='256MB' AND current_setting('statement_timeout')='10s' AND current_setting('lock_timeout')='5s' AND current_setting('max_parallel_workers_per_gather')='0')")
        .execute(&f.worker.pool).await.unwrap();
    close(&f, 1).await;
    assert_eq!(count(&f, "daily_mark_cohorts").await, 1);
    f.close().await;
}
