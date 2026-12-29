//! Isolated SQL laws for private idle state. These rows are prior-state fixtures,
//! not proof of native gameplay. The HTTP and browser groups prove that path.
use super::*;
use cogore_auth::notice_delivery;
use cogore_db::notice_history;
use time::OffsetDateTime;
#[path = "notice_idle_boundaries.rs"]
mod boundaries;

async fn account(f: &Fixture, created: OffsetDateTime, enabled: bool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at,prefs) VALUES($1,$2,$3,$4)")
        .bind(id)
        .bind(format!("idle-{}", &id.simple().to_string()[20..]))
        .bind(created)
        .bind(json!({"dailyReminder":enabled}))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    id
}

async fn run(
    f: &Fixture,
    user: Uuid,
    at: OffsetDateTime,
    verified: bool,
    pass: Option<bool>,
    duel: Option<Uuid>,
) -> Uuid {
    let id = Uuid::now_v7();
    let mut tx = super::notice_history::locked(f, &[user]).await;
    let report = pass.map_or(serde_json::Value::Null, |pass| json!({"pass":pass}));
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at,duel_id) VALUES($1,$2,'signal-01',$3,'idle-prior','{}','1','prior-fixture',$4,'null',0,$5,1,$6,$7)")
        .bind(id).bind(user).bind(if duel.is_some() {"duel"} else {"practice"})
        .bind(report).bind(verified).bind(at).bind(duel).execute(&mut *tx).await.unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    id
}

async fn refresh(f: &Fixture, user: Uuid, at: OffsetDateTime) -> notice_delivery::IdleState {
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    let state = notice_delivery::refresh(&mut tx, user, at)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    state
}
async fn count(f: &Fixture, user: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn exact_idle_boundary_and_cleanup_do_not_repeat_the_pause_item() {
    let f = Fixture::new().await;
    let start = f.clock.now();
    let user = account(&f, start, true).await;
    let boundary = start + Duration::hours(336);
    assert!(
        !refresh(&f, user, boundary - Duration::microseconds(1))
            .await
            .idle
    );
    assert_eq!(count(&f, user).await, 0);
    let paused = refresh(&f, user, boundary).await;
    assert!(paused.idle);
    assert_eq!(paused.epoch, 1);
    assert_eq!(paused.activity.at, start);
    assert_eq!(paused.activity.run, None);
    assert_eq!(count(&f, user).await, 1);
    assert_eq!(
        refresh(&f, user, boundary + Duration::microseconds(1))
            .await
            .epoch,
        1
    );
    sqlx::query("DELETE FROM retention_notices WHERE user_id=$1")
        .bind(user)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(
        refresh(&f, user, boundary + Duration::days(1)).await.epoch,
        1
    );
    assert_eq!(count(&f, user).await, 0);
    f.close().await;
}

#[tokio::test]
async fn enable_has_no_grace_and_verified_failure_resumes_without_opt_in() {
    let f = Fixture::new().await;
    let start = f.clock.now();
    let user = account(&f, start, false).await;
    let now = start + Duration::days(15);
    assert!(refresh(&f, user, now).await.idle);
    assert_eq!(count(&f, user).await, 0);
    sqlx::query("UPDATE users SET prefs=$2 WHERE id=$1")
        .bind(user)
        .bind(json!({"dailyReminder":true}))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    assert!(refresh(&f, user, now).await.idle);
    assert_eq!(count(&f, user).await, 1);
    let failed = run(&f, user, now, true, Some(false), None).await;
    let resumed = refresh(&f, user, now).await;
    assert!(!resumed.idle);
    assert_eq!(resumed.activity.run, Some(failed));
    assert!(refresh(&f, user, now + Duration::days(14)).await.idle);
    assert_eq!(count(&f, user).await, 2);
    sqlx::query("UPDATE users SET prefs=$2 WHERE id=$1")
        .bind(user)
        .bind(json!({"dailyReminder":false}))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let played = now + Duration::days(14) + Duration::seconds(1);
    run(&f, user, played, true, Some(true), None).await;
    assert!(!refresh(&f, user, played).await.idle);
    let enabled: bool =
        sqlx::query_scalar("SELECT prefs->'dailyReminder'='true'::jsonb FROM users WHERE id=$1")
            .bind(user)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert!(!enabled);
    assert_eq!(count(&f, user).await, 2);
    f.close().await;
}

#[tokio::test]
async fn mismatched_null_and_guest_rows_do_not_make_idle_accounts_active() {
    let f = Fixture::new().await;
    let now = f.clock.now();
    let user = account(&f, now - Duration::days(30), true).await;
    run(&f, user, now, false, Some(true), None).await;
    run(&f, user, now, true, None, None).await;
    let unrelated = account(&f, now, true).await;
    run(&f, unrelated, now, true, Some(true), None).await;
    let state = refresh(&f, user, now).await;
    assert!(state.idle);
    assert_eq!(state.activity.run, None);
    f.close().await;
}

#[tokio::test]
async fn delayed_judge_and_review_keep_original_play_time_and_exclude_ghosts() {
    let f = Fixture::new().await;
    let now = f.clock.now();
    let started = now - Duration::days(20);
    let ended = started + Duration::minutes(2);
    let human = account(&f, started - Duration::days(1), true).await;
    let ghost = account(&f, started - Duration::days(2), true).await;
    let duel = Uuid::now_v7();
    sqlx::query("INSERT INTO duels(id,level_ref,seed,status,started_at,ends_at) VALUES($1,'signal-01','1','finished',$2,$3)")
        .bind(duel).bind(started).bind(ended).execute(&f.worker.pool).await.unwrap();
    for (user, is_ghost) in [(human, false), (ghost, true)] {
        sqlx::query("INSERT INTO duel_players(duel_id,user_id,rating_before,is_ghost) VALUES($1,$2,1500,$3)")
            .bind(duel).bind(user).bind(is_ghost).execute(&f.worker.pool).await.unwrap();
    }
    let held = run(&f, human, now, false, Some(true), Some(duel)).await;
    let ghost_run = run(&f, ghost, now, true, Some(true), Some(duel)).await;
    for (user, run_id) in [(human, held), (ghost, ghost_run)] {
        sqlx::query("UPDATE duel_players SET run_id=$3 WHERE duel_id=$1 AND user_id=$2")
            .bind(duel)
            .bind(user)
            .bind(run_id)
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    assert_eq!(refresh(&f, human, now).await.activity.run, None);
    let mut review = super::notice_history::locked(&f, &[human]).await;
    sqlx::query("UPDATE runs SET verified=true WHERE id=$1")
        .bind(held)
        .execute(&mut *review)
        .await
        .unwrap();
    notice_history::finalize(&mut review, f.clock.now())
        .await
        .unwrap();
    review.commit().await.unwrap();
    let same_day = refresh(&f, human, now).await;
    assert_eq!(same_day.epoch, 1);
    assert_eq!(count(&f, human).await, 1);
    let reviewed = refresh(&f, human, now + Duration::days(4)).await;
    assert!(reviewed.idle);
    assert_eq!(reviewed.activity.at, ended);
    assert_eq!(reviewed.activity.run, Some(held));
    assert_eq!(reviewed.epoch, 1);
    assert_eq!(count(&f, human).await, 1);
    // A second later acceptance still belongs to the same uninterrupted pause.
    run(
        &f,
        human,
        ended + Duration::days(1),
        true,
        Some(false),
        None,
    )
    .await;
    let later = refresh(&f, human, now + Duration::days(5)).await;
    assert!(later.idle);
    assert_eq!(later.epoch, 1);
    assert_eq!(count(&f, human).await, 1);
    assert_eq!(refresh(&f, ghost, now).await.activity.run, None);
    let live = run(
        &f,
        human,
        started + Duration::seconds(30),
        true,
        Some(false),
        Some(duel),
    )
    .await;
    let mut tx = f.worker.pool.begin().await.unwrap();
    let live_at: OffsetDateTime =
        sqlx::query_scalar("SELECT notice_activity_time(r) FROM runs r WHERE id=$1")
            .bind(live)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(live_at, started + Duration::seconds(30));
    tx.rollback().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn state_and_item_roll_back_together_and_future_activity_fails_closed() {
    let f = Fixture::new().await;
    let now = f.clock.now();
    let user = account(&f, now - Duration::days(15), true).await;
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        notice_delivery::refresh(&mut tx, user, now)
            .await
            .unwrap()
            .unwrap()
            .idle
    );
    tx.rollback().await.unwrap();
    assert_eq!(count(&f, user).await, 0);
    let states: i64 =
        sqlx::query_scalar("SELECT count(*) FROM retention_notice_state WHERE user_id=$1")
            .bind(user)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(states, 0);
    run(
        &f,
        user,
        now + Duration::microseconds(1),
        true,
        Some(true),
        None,
    )
    .await;
    let mut tx = f.worker.pool.begin().await.unwrap();
    assert!(notice_delivery::refresh(&mut tx, user, now).await.is_err());
    tx.rollback().await.unwrap();
    assert_eq!(count(&f, user).await, 0);
    f.close().await;
}
