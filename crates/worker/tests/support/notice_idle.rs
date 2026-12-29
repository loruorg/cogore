//! Bounded idle cleanup over real SQL and jobs. Reports are scalar prior-state
//! fixtures, not native gameplay. SMTP has its separate real local regression.
use super::notice_history::locked;
use super::*;
use cogore_auth::{notice_delivery, notices};
use cogore_db::notice_history;
use cogore_worker::Job;

struct Idle {
    f: Fixture,
    owner: Uuid,
}
impl Idle {
    async fn new(rows: i64) -> Self {
        let f = Fixture::new().await;
        let owner = Uuid::now_v7();
        sqlx::query("INSERT INTO users(id,handle,created_at,prefs) VALUES($1,$2,$3,'{\"dailyReminder\":true}')")
            .bind(owner).bind(format!("prune-{}",&owner.simple().to_string()[20..]))
            .bind(f.clock.now()-Duration::days(15)).execute(&f.worker.pool).await.unwrap();
        let mut tx = locked(&f, &[owner]).await;
        notices::ensure(&mut tx, owner).await.unwrap();
        sqlx::query("UPDATE retention_notice_state SET idle_epoch=500,pause_notice_epoch=500 WHERE user_id=$1")
            .bind(owner).execute(&mut *tx).await.unwrap();
        for index in 1..=rows {
            let created = if index > 250 {
                f.clock.now() - Duration::days(91)
            } else {
                f.clock.now() - Duration::seconds(index)
            };
            sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,idle_epoch,created_at) VALUES($1,$2,'reminderPaused',$3,0,$4,$5)")
                .bind(Uuid::now_v7()).bind(owner).bind(f.clock.now().date()-Duration::days(index))
                .bind(index).bind(created).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
        Self { f, owner }
    }
    async fn refresh(&self) -> notice_delivery::IdleState {
        let mut tx = locked(&self.f, &[self.owner]).await;
        let state = notice_delivery::refresh(&mut tx, self.owner, self.f.clock.now())
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();
        state
    }
    async fn counts(&self) -> (i64, i64) {
        sqlx::query_as("SELECT count(*),count(*) FILTER(WHERE idle_epoch>500) FROM retention_notices WHERE user_id=$1")
            .bind(self.owner).fetch_one(&self.f.worker.pool).await.unwrap()
    }
    async fn ids(&self) -> Vec<Uuid> {
        sqlx::query_scalar("SELECT id FROM retention_notices WHERE user_id=$1 ORDER BY id")
            .bind(self.owner)
            .fetch_all(&self.f.worker.pool)
            .await
            .unwrap()
    }
    async fn marker(&self) -> (i64, i64) {
        sqlx::query_as(
            "SELECT idle_epoch,pause_notice_epoch FROM retention_notice_state WHERE user_id=$1",
        )
        .bind(self.owner)
        .fetch_one(&self.f.worker.pool)
        .await
        .unwrap()
    }
    async fn snapshot(&self) -> serde_json::Value {
        sqlx::query_scalar("SELECT jsonb_build_object('state',(SELECT to_jsonb(s) FROM retention_notice_state s WHERE user_id=$1),'rows',(SELECT jsonb_agg(to_jsonb(n) ORDER BY id) FROM retention_notices n WHERE user_id=$1),'jobs',(SELECT jsonb_agg(to_jsonb(j) ORDER BY id) FROM jobs j WHERE kind='notice.idle.refresh'))")
            .bind(self.owner).fetch_one(&self.f.worker.pool).await.unwrap()
    }
    async fn claim(&self) -> Job {
        self.f.clock.advance(5);
        let lease = Uuid::now_v7();
        let row=sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$1,locked_until=$2 WHERE id=(SELECT id FROM jobs WHERE kind='notice.idle.refresh' AND status='pending' AND run_at<=$3 ORDER BY run_at,id LIMIT 1) RETURNING id,payload,attempts,max_attempts")
            .bind(lease).bind(self.f.clock.now()+Duration::seconds(60)).bind(self.f.clock.now())
            .fetch_one(&self.f.worker.pool).await.unwrap();
        Job {
            id: row.get("id"),
            kind: "notice.idle.refresh".into(),
            payload: row.get("payload"),
            lease,
            attempt: row.get("attempts"),
            max_attempts: row.get("max_attempts"),
        }
    }
    async fn run(&self, job: &Job) {
        self.f.worker.dispatch(job).await.unwrap();
        self.f.worker.finish(job, Ok(())).await.unwrap();
    }
    async fn finish(&self) {
        for _ in 0..10 {
            let pending:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE kind='notice.idle.refresh' AND status='pending')")
                .fetch_one(&self.f.worker.pool).await.unwrap();
            if !pending {
                return;
            }
            let before = self.ids().await;
            self.run(&self.claim().await).await;
            let after = self.ids().await;
            assert!(before.iter().filter(|id| !after.contains(id)).count() <= 65);
        }
        panic!("idle cleanup did not finish");
    }
    async fn play(&self) -> Uuid {
        let mut tx = locked(&self.f, &[self.owner]).await;
        let run = insert_play(&mut tx, self.owner, self.f.clock.now()).await;
        notice_history::finalize(&mut tx, self.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        run
    }
    async fn close(self) {
        self.f.close().await;
    }
}
async fn insert_play(tx: &mut sqlx::PgConnection, owner: Uuid, now: time::OffsetDateTime) -> Uuid {
    let run = Uuid::now_v7();
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','idle-prior','{}','1','prior-fixture','{\"pass\":false}','null',0,true,1,$3)")
        .bind(run).bind(owner).bind(now).execute(tx).await.unwrap();
    run
}
async fn wait_for_blocker(f: &Fixture, blocker: i32) {
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))",
            )
            .bind(blocker)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
            if waiting {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("idle job did not wait on the real lock");
}

#[tokio::test]
async fn more_than_256_display_rows_need_bounded_jobs_before_one_pause_marker() {
    let h = Idle::new(300).await;
    assert!(h.refresh().await.idle);
    assert_eq!(h.counts().await, (236, 0));
    assert_eq!(h.marker().await, (501, 500));
    let job = h.claim().await;
    h.f.worker.dispatch(&job).await.unwrap();
    assert_eq!(h.counts().await, (172, 0));
    assert_eq!(h.marker().await, (501, 500));
    let before = h.snapshot().await;
    h.f.worker.dispatch(&job).await.unwrap();
    assert_eq!(h.snapshot().await, before);
    h.f.worker.finish(&job, Ok(())).await.unwrap();
    h.finish().await;
    assert_eq!(h.counts().await, (100, 1));
    assert_eq!(h.marker().await, (501, 501));
    let expired: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM retention_notices WHERE user_id=$1 AND created_at<$2",
    )
    .bind(h.owner)
    .bind(h.f.clock.now() - Duration::days(90))
    .fetch_one(&h.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(expired, 0);
    h.close().await;
}

#[tokio::test]
async fn a_ready_job_deletes_at_most_64_rows_plus_one_slot_for_the_pause_item() {
    let h = Idle::new(228).await;
    h.refresh().await;
    assert_eq!(h.counts().await, (164, 0));
    assert_eq!(h.marker().await, (501, 500));
    let before = h.ids().await;
    h.run(&h.claim().await).await;
    let after = h.ids().await;
    assert_eq!(before.iter().filter(|id| !after.contains(id)).count(), 65);
    assert_eq!(after.iter().filter(|id| !before.contains(id)).count(), 1);
    assert_eq!(h.counts().await, (100, 1));
    assert_eq!(h.marker().await, (501, 501));
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='notice.idle.refresh' AND status='pending'",
    )
    .fetch_one(&h.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(pending, 0);
    h.close().await;
}

#[tokio::test]
async fn initial_request_rollback_keeps_display_rows_state_and_job_outbox_exact() {
    let h = Idle::new(300).await;
    let before = h.snapshot().await;
    let mut tx = locked(&h.f, &[h.owner]).await;
    assert!(
        notice_delivery::refresh(&mut tx, h.owner, h.f.clock.now())
            .await
            .unwrap()
            .unwrap()
            .idle
    );
    tx.rollback().await.unwrap();
    assert_eq!(h.snapshot().await, before);
    h.close().await;
}

#[tokio::test]
async fn a_retried_old_job_cannot_recreate_a_pruned_pause_item() {
    let h = Idle::new(300).await;
    h.refresh().await;
    h.finish().await;
    sqlx::query("DELETE FROM retention_notices WHERE user_id=$1 AND idle_epoch=501")
        .bind(h.owner)
        .execute(&h.f.worker.pool)
        .await
        .unwrap();
    h.f.enqueue("notice.idle.refresh", json!({"owner":h.owner}))
        .await;
    h.finish().await;
    assert_eq!(h.counts().await, (99, 0));
    assert_eq!(h.marker().await, (501, 501));
    h.refresh().await;
    assert_eq!(h.counts().await, (99, 0));
    h.close().await;
}

#[tokio::test]
async fn new_play_disable_ban_and_deletion_during_cleanup_do_not_publish_old_idle_state() {
    for change in ["play", "consent", "ban", "delete"] {
        let h = Idle::new(300).await;
        h.refresh().await;
        if change == "play" {
            h.play().await;
        } else {
            let mut tx = locked(&h.f, &[h.owner]).await;
            match change {
                "consent" => {
                    sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{dailyReminder}','false') WHERE id=$1")
                        .bind(h.owner).execute(&mut *tx).await.unwrap();
                    notices::advance(&mut tx, h.owner, notices::Purpose::DailyReminder)
                        .await
                        .unwrap();
                }
                "ban" => {
                    sqlx::query("UPDATE users SET banned_until=$2 WHERE id=$1")
                        .bind(h.owner)
                        .bind(h.f.clock.now() + Duration::days(1))
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                }
                _ => {
                    notice_history::before_account_delete(&mut tx, h.owner)
                        .await
                        .unwrap();
                    sqlx::query("DELETE FROM users WHERE id=$1")
                        .bind(h.owner)
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                }
            }
            tx.commit().await.unwrap();
        }
        h.finish().await;
        assert_eq!(h.counts().await.1, 0);
        if change != "delete" {
            assert_eq!(h.marker().await, (501, 500));
        }
        if change == "play" {
            assert!(!h.refresh().await.idle);
        }
        if change == "consent" {
            let enabled: bool = sqlx::query_scalar(
                "SELECT prefs->'dailyReminder'='true'::jsonb FROM users WHERE id=$1",
            )
            .bind(h.owner)
            .fetch_one(&h.f.worker.pool)
            .await
            .unwrap();
            assert!(!enabled);
        }
        h.close().await;
    }
}

#[tokio::test]
async fn a_new_idle_epoch_uses_live_activity_instead_of_the_old_job_epoch() {
    let h = Idle::new(300).await;
    h.refresh().await;
    h.play().await;
    assert!(!h.refresh().await.idle);
    h.f.clock.advance(336 * 3600);
    h.finish().await;
    assert_eq!(h.marker().await, (502, 502));
    let epochs:Vec<i64>=sqlx::query_scalar("SELECT idle_epoch FROM retention_notices WHERE user_id=$1 AND idle_epoch>500 ORDER BY idle_epoch")
        .bind(h.owner).fetch_all(&h.f.worker.pool).await.unwrap();
    assert_eq!(epochs, vec![502]);
    h.close().await;
}

#[tokio::test]
async fn lease_expiry_after_the_cleanup_row_wait_rolls_back_every_delete() {
    let h = Idle::new(300).await;
    h.refresh().await;
    let job = h.claim().await;
    let before = h.snapshot().await;
    let mut guard = h.f.worker.pool.begin().await.unwrap();
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *guard)
        .await
        .unwrap();
    sqlx::query("SELECT id FROM retention_notices WHERE user_id=$1 ORDER BY created_at DESC,id DESC OFFSET 100 LIMIT 1 FOR UPDATE")
        .bind(h.owner).fetch_one(&mut *guard).await.unwrap();
    let worker = h.f.worker.clone();
    let running = tokio::spawn(async move { worker.dispatch(&job).await });
    wait_for_blocker(&h.f, blocker).await;
    h.f.clock.advance(61);
    guard.commit().await.unwrap();
    assert!(matches!(running.await.unwrap(), Err(JobError::LeaseLost)));
    assert_eq!(h.snapshot().await, before);
    h.close().await;
}

#[tokio::test]
async fn accepted_play_before_the_owner_lock_wins_over_a_pending_idle_job() {
    let h = Idle::new(100).await;
    h.f.enqueue("notice.idle.refresh", json!({"owner":h.owner}))
        .await;
    let job = h.claim().await;
    let mut guard = locked(&h.f, &[h.owner]).await;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *guard)
        .await
        .unwrap();
    insert_play(&mut guard, h.owner, h.f.clock.now()).await;
    notice_history::finalize(&mut guard, h.f.clock.now())
        .await
        .unwrap();
    let worker = h.f.worker.clone();
    let running = tokio::spawn(async move { worker.dispatch(&job).await });
    wait_for_blocker(&h.f, blocker).await;
    guard.commit().await.unwrap();
    running.await.unwrap().unwrap();
    assert_eq!(h.counts().await, (100, 0));
    assert_eq!(h.marker().await, (500, 500));
    assert!(!h.refresh().await.idle);
    h.close().await;
}

#[tokio::test]
async fn auth_refresh_rejects_post_acceptance_work_before_state_or_cleanup_changes() {
    let h = Idle::new(300).await;
    let before = h.snapshot().await;
    let mut tx = locked(&h.f, &[h.owner]).await;
    insert_play(&mut tx, h.owner, h.f.clock.now()).await;
    notice_history::finalize(&mut tx, h.f.clock.now())
        .await
        .unwrap();
    assert!(
        notice_delivery::refresh(&mut tx, h.owner, h.f.clock.now())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert_eq!(h.snapshot().await, before);
    h.close().await;
}
