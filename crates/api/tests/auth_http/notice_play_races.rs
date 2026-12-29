//! Both real HTTP account-lock orders for idle refresh and verified failed play.
use super::*;
use futures_util::FutureExt;
use std::panic::AssertUnwindSafe;

async fn waiting(f: &Fixture, count: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let found:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'SELECT%FROM users WHERE id=$1 FOR NO KEY UPDATE'")
                .fetch_one(&f.pool).await.unwrap();
            if found >= count {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("The two actual HTTP writers must wait on the owned account");
}

async fn scenario(f: &Fixture, idle_first: bool) {
    let now: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    f.clock
        .advance(now.unix_timestamp() + 1 - f.clock.unix_seconds());
    let email = "idle-native-order@example.com";
    let cookie = f.signin(email).await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let owner = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    assert_status(
        f.request("POST", "/v1/me/notices/dailyReminder/enable", Some(&cookie))
            .json(&json!({"expectedGeneration":"0"}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let before = settings(f, &cookie).await;
    assert_eq!(before["items"][0]["idlePaused"], false);
    f.clock.advance(13 * 86400);
    let cookie = f.signin(email).await;
    f.clock.advance(86400);
    let boundary = f.clock.now();
    let body = failing_request();
    let mut guard = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(owner)
        .execute(&mut *guard)
        .await
        .unwrap();
    let idle_request = f.request("GET", "/v1/me/notice-settings", Some(&cookie));
    let play_request = f
        .request("POST", "/v1/runs", Some(&cookie))
        .header("Idempotency-Key", "native-idle-lock-order")
        .json(&body);
    let (idle, play) = if idle_first {
        let idle = tokio::spawn(async move { idle_request.send().await.unwrap() });
        waiting(f, 1).await;
        let play = tokio::spawn(async move { play_request.send().await.unwrap() });
        waiting(f, 2).await;
        (idle, play)
    } else {
        let play = tokio::spawn(async move { play_request.send().await.unwrap() });
        waiting(f, 1).await;
        let idle = tokio::spawn(async move { idle_request.send().await.unwrap() });
        waiting(f, 2).await;
        (idle, play)
    };
    assert_eq!(f.clock.now(), boundary);
    guard.commit().await.unwrap();
    let refreshed = assert_status(idle.await.unwrap(), 200).await;
    let accepted = assert_status(play.await.unwrap(), 201).await;
    assert_eq!(refreshed["items"][0]["idlePaused"], idle_first);
    assert_eq!(accepted["verified"], true);
    assert_eq!(accepted["report"], body["clientReport"]);
    assert_eq!(accepted["report"]["pass"], false);
    let run = Uuid::parse_str(accepted["id"].as_str().unwrap()).unwrap();
    for _ in 0..2 {
        let live = settings(f, &cookie).await;
        assert_eq!(live["items"][0]["idlePaused"], false);
        assert_eq!(live["items"][0]["enabled"], true);
        assert_eq!(
            live["items"][0]["generation"],
            before["items"][0]["generation"]
        );
    }
    let stored:(Option<Uuid>,Option<time::OffsetDateTime>,Option<time::OffsetDateTime>,i64,i64)=sqlx::query_as("SELECT last_verified_run_id,last_verified_run_at,idle_paused_at,idle_epoch,(SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused') FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&f.pool).await.unwrap();
    assert_eq!(
        stored,
        (
            Some(run),
            Some(boundary),
            None,
            i64::from(idle_first),
            i64::from(idle_first)
        )
    );
    let mut connection = f.pool.acquire().await.unwrap();
    let activity = cogore_auth::notice_delivery::activity(&mut connection, owner)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(activity.run, Some(run));
    assert_eq!(activity.at, boundary);
    drop(connection);
    f.clock.advance(60);
    let replay = assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", "native-idle-lock-order")
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(replay, accepted);
    let after:(Option<Uuid>,Option<time::OffsetDateTime>,i64)=sqlx::query_as("SELECT last_verified_run_id,last_verified_run_at,(SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused') FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&f.pool).await.unwrap();
    assert_eq!(after, (Some(run), Some(boundary), i64::from(idle_first)));
    // Claim and replay one actual stale idle job after the newer accepted play.
    let job_id = Uuid::now_v7();
    let lease = Uuid::now_v7();
    let payload = json!({"owner":owner});
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,'notice.idle.refresh',$2,$3)")
        .bind(job_id)
        .bind(&payload)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    let changed = sqlx::query("UPDATE jobs SET status='running',attempts=1,lease_id=$2,locked_until=$3 WHERE id=$1 AND status='pending' AND run_at<=$4")
        .bind(job_id).bind(lease).bind(f.clock.now()+time::Duration::seconds(60)).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    assert_eq!(changed.rows_affected(), 1);
    let job = cogore_worker::Job {
        id: job_id,
        kind: "notice.idle.refresh".into(),
        payload,
        lease,
        attempt: 1,
        max_attempts: 4,
    };
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    let after_job:(Option<Uuid>,Option<time::OffsetDateTime>,i64)=sqlx::query_as("SELECT last_verified_run_id,last_verified_run_at,(SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused') FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&f.pool).await.unwrap();
    assert_eq!(after_job, after);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM notice_record_sources WHERE source_run_id=$1"
        )
        .bind(run)
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        0
    );
}

async fn check(idle_first: bool) {
    let f = Fixture::new().await;
    let result = AssertUnwindSafe(scenario(&f, idle_first))
        .catch_unwind()
        .await;
    f.close().await;
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

#[tokio::test]
async fn actual_idle_refresh_before_native_failed_play_keeps_one_old_pause() {
    check(true).await;
}

#[tokio::test]
async fn actual_native_failed_play_before_idle_refresh_does_not_add_a_pause() {
    check(false).await;
}
