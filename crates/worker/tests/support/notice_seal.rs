//! Actual private seal/current/source jobs over scalar prior-state fixtures.
//! These cases do not claim native gameplay, HTTP inbox or SMTP proof.
use super::notice_history::{account, locked};
use super::record_notices::{Data, append_metrics};
use super::*;
use cogore_db::notice_history::{self, Target, current, display};
use cogore_worker::Job;
use time::{Date, OffsetDateTime};

struct Seal {
    data: Data,
    owner: Uuid,
    bucket: Date,
}
impl Seal {
    async fn new(rows: usize) -> Self {
        let data = Data::new(rows, 1).await;
        data.finish().await;
        let owner = data.recipients[0];
        let bucket = data.f.clock.now().date();
        Self {
            data,
            owner,
            bucket,
        }
    }
    fn tomorrow(&self) {
        self.data.f.clock.advance(86400);
    }
    async fn job(&self, payload: serde_json::Value) -> Job {
        let id = self.data.f.enqueue("notice.record.seal", payload).await;
        claim(&self.data.f, id).await
    }
    async fn batch(&self) -> Job {
        self.job(json!({"type":"batch","owner":self.owner,"bucket":self.bucket.to_string()}))
            .await
    }
    async fn run(&self, job: &Job) {
        self.data.worker.dispatch(job).await.unwrap();
        self.data.worker.finish(job, Ok(())).await.unwrap();
    }
    async fn state(&self) -> String {
        sqlx::query_scalar("SELECT state FROM notice_record_batches WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2")
            .bind(self.owner).bind(self.bucket).fetch_one(&self.data.f.worker.pool).await.unwrap()
    }
    async fn snapshot(&self) -> serde_json::Value {
        sqlx::query_scalar("SELECT jsonb_build_object('refs',(SELECT jsonb_agg(to_jsonb(r) ORDER BY slot) FROM notice_record_refs r WHERE user_id=$1 AND purpose='friendRecordNotices'),'batch',(SELECT to_jsonb(b) FROM notice_record_batches b WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2),'notices',(SELECT jsonb_agg(to_jsonb(n) ORDER BY id) FROM retention_notices n WHERE user_id=$1))")
            .bind(self.owner).bind(self.bucket).fetch_one(&self.data.f.worker.pool).await.unwrap()
    }
    async fn count(&self) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='friendRecordBeaten'",
        )
        .bind(self.owner)
        .fetch_one(&self.data.f.worker.pool)
        .await
        .unwrap()
    }
    async fn warm(&self) {
        let pack = &self.data.pack.pack;
        let mut value = serde_json::to_value(pack).unwrap();
        value.sort_all_objects();
        let target = current::CurrentTarget::from_trusted(
            Target {
                level: "signal-01",
                seed: &pack.levels["signal-01"].spec.seed.to_string(),
                sim: &pack.sim_version,
                content: &pack.content_version,
            },
            *blake3::hash(&serde_json::to_vec(&value).unwrap()).as_bytes(),
        )
        .unwrap();
        for _ in 0..10 {
            let mut tx = locked(&self.data.f, &[self.owner]).await;
            let status = current::request(&mut tx, self.owner, &target, self.data.f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
            let current::Status::Pending(id) = status else {
                return;
            };
            self.refresh(id).await;
        }
        panic!("current checkpoint did not finish");
    }
    async fn refresh(&self, id: Uuid) {
        let job: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.current.refresh' AND payload->>'checkpointId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1")
            .bind(id.to_string()).fetch_one(&self.data.f.worker.pool).await.unwrap();
        let job = claim(&self.data.f, job).await;
        self.run(&job).await;
    }
    async fn next(&self, previous: &Job) -> Job {
        let id: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE dedupe_key=$1")
            .bind(format!("notice.record.seal:continue:{}", previous.id))
            .fetch_one(&self.data.f.worker.pool)
            .await
            .unwrap();
        self.data.f.clock.advance(5);
        claim(&self.data.f, id).await
    }
    async fn other_peer(&self) -> Uuid {
        let peer = account(&self.data.f).await;
        let mut tx = locked(&self.data.f, &[self.owner, peer]).await;
        notice_history::accept_friendship(&mut tx, self.owner, peer, self.data.f.clock.now())
            .await
            .unwrap();
        notice_history::finalize(&mut tx, self.data.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        append_metrics(&self.data.f, &self.data.pack, peer, 1, [100.0, 20.0, 3.0]).await;
        append_metrics(&self.data.f, &self.data.pack, peer, 1, [30.0, 20.0, 3.0]).await[0]
    }
    async fn source_job(&self, source: Uuid) -> Job {
        let id:Uuid=sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.record.source' AND payload->>'runId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1")
            .bind(source.to_string()).fetch_one(&self.data.f.worker.pool).await.unwrap();
        claim(&self.data.f, id).await
    }
    async fn source_done(&self, source: Uuid) {
        for _ in 0..12 {
            let phase: String = sqlx::query_scalar(
                "SELECT phase FROM notice_record_sources WHERE source_run_id=$1",
            )
            .bind(source)
            .fetch_one(&self.data.f.worker.pool)
            .await
            .unwrap();
            if phase == "done" || phase == "skipped" {
                return;
            }
            self.run(&self.source_job(source).await).await;
        }
        panic!("source did not finish");
    }
    async fn close(self) {
        self.data.f.close().await;
    }
}
async fn claim(f: &Fixture, id: Uuid) -> Job {
    let lease = Uuid::now_v7();
    let row=sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1 AND status='pending' RETURNING kind,payload,attempts,max_attempts")
        .bind(id).bind(lease).bind(f.clock.now()+Duration::seconds(60)).fetch_one(&f.worker.pool).await.unwrap();
    Job {
        id,
        lease,
        kind: row.get("kind"),
        payload: row.get("payload"),
        attempt: row.get("attempts"),
        max_attempts: row.get("max_attempts"),
    }
}
async fn wait_lock(f: &Fixture, blocker: i32) {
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
    .expect("worker did not wait on the real lock");
}

#[tokio::test]
async fn pending_keeps_every_reference_and_one_continuation_until_both_pages_finish() {
    let h = Seal::new(300).await;
    h.tomorrow();
    let before = h.snapshot().await;
    let first = h.batch().await;
    h.data.worker.dispatch(&first).await.unwrap();
    h.data.worker.dispatch(&first).await.unwrap();
    assert_eq!(h.snapshot().await, before);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
        .bind(format!("notice.record.seal:continue:{}", first.id))
        .fetch_one(&h.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    let checkpoint: Uuid =
        sqlx::query_scalar("SELECT id FROM notice_current_checkpoints WHERE user_id=$1")
            .bind(h.owner)
            .fetch_one(&h.data.f.worker.pool)
            .await
            .unwrap();
    h.refresh(checkpoint).await;
    let second = h.next(&first).await;
    h.run(&second).await;
    assert_eq!(h.snapshot().await, before);
    h.refresh(checkpoint).await;
    let third = h.next(&second).await;
    h.run(&third).await;
    assert_eq!(h.state().await, "sealed");
    assert_eq!(h.count().await, 1);
    let created: OffsetDateTime =
        sqlx::query_scalar("SELECT created_at FROM retention_notices WHERE user_id=$1")
            .bind(h.owner)
            .fetch_one(&h.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(created, h.data.f.clock.now());
    h.close().await;
}

#[tokio::test]
async fn owner_write_during_pending_refresh_restarts_and_hides_the_tied_record() {
    let h = Seal::new(300).await;
    h.tomorrow();
    let first = h.batch().await;
    h.run(&first).await;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM notice_current_checkpoints WHERE user_id=$1")
        .bind(h.owner)
        .fetch_one(&h.data.f.worker.pool)
        .await
        .unwrap();
    h.refresh(id).await;
    append_metrics(&h.data.f, &h.data.pack, h.owner, 1, [40.0, 20.0, 3.0]).await;
    let next = h.next(&first).await;
    h.run(&next).await;
    assert_eq!(h.state().await, "open");
    assert_eq!(h.count().await, 0);
    h.warm().await;
    let final_job = h.next(&next).await;
    h.run(&final_job).await;
    assert_eq!(h.state().await, "skipped");
    assert_eq!(h.count().await, 0);
    h.close().await;
}

#[tokio::test]
async fn same_label_resource_change_cannot_seal_from_an_old_ready_checkpoint() {
    let mut h = Seal::new(1).await;
    h.warm().await;
    h.tomorrow();
    h.data.pack.pack.network.same_host_ms += 0.01;
    std::fs::write(
        &h.data.pack.path,
        serde_json::to_vec(&h.data.pack.pack).unwrap(),
    )
    .unwrap();
    h.data.worker = h.data.pack.worker(&h.data.f);
    let first = h.batch().await;
    h.run(&first).await;
    assert_eq!(h.state().await, "open");
    assert_eq!(h.count().await, 0);
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notice_current_checkpoints WHERE user_id=$1")
            .bind(h.owner)
            .fetch_one(&h.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(count, 2);
    h.warm().await;
    let next = h.next(&first).await;
    h.run(&next).await;
    assert_eq!(h.count().await, 1);
    h.close().await;
}

#[tokio::test]
async fn two_workers_seal_three_selected_refs_once_and_never_reset_read_state() {
    let h = Seal::new(1).await;
    for _ in 0..2 {
        let source = h.other_peer().await;
        h.source_done(source).await;
    }
    h.warm().await;
    h.tomorrow();
    let a = h.batch().await;
    let b = h.batch().await;
    let (a_result, b_result) = tokio::join!(h.data.worker.dispatch(&a), h.data.worker.dispatch(&b));
    a_result.unwrap();
    b_result.unwrap();
    assert_eq!(h.count().await, 1);
    let refs:i64=sqlx::query_scalar("SELECT count(*) FROM notice_record_refs WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2")
        .bind(h.owner).bind(h.bucket).fetch_one(&h.data.f.worker.pool).await.unwrap();
    assert_eq!(refs, 3);
    sqlx::query("UPDATE retention_notices SET read_at=created_at WHERE user_id=$1")
        .bind(h.owner)
        .execute(&h.data.f.worker.pool)
        .await
        .unwrap();
    let before = h.snapshot().await;
    h.data.worker.dispatch(&a).await.unwrap();
    h.data.worker.dispatch(&b).await.unwrap();
    assert_eq!(h.snapshot().await, before);
    h.close().await;
}

#[tokio::test]
async fn no_consent_hidden_peer_or_failed_source_skips_without_a_display_item() {
    for change in ["consent", "peer", "source"] {
        let h = Seal::new(1).await;
        h.tomorrow();
        let mut tx = locked(&h.data.f, &[h.owner, h.data.peer]).await;
        match change {
            "consent" => {
                cogore_auth::notices::advance(
                    &mut tx,
                    h.owner,
                    cogore_auth::notices::Purpose::FriendRecordNotices,
                )
                .await
                .unwrap();
            }
            "peer" => {
                sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
                    .bind(h.data.peer)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            _ => {
                sqlx::query(
                    "UPDATE runs SET report=jsonb_set(report,'{pass}','false') WHERE id=$1",
                )
                .bind(h.data.source)
                .execute(&mut *tx)
                .await
                .unwrap();
                notice_history::finalize(&mut tx, h.data.f.clock.now())
                    .await
                    .unwrap();
            }
        }
        tx.commit().await.unwrap();
        h.run(&h.batch().await).await;
        assert_eq!(h.state().await, "skipped");
        assert_eq!(h.count().await, 0);
        h.close().await;
    }
}

#[tokio::test]
async fn lease_loss_and_midnight_wait_rollback_the_terminal_batch_and_prune() {
    for midnight in [false, true] {
        let h = Seal::new(1).await;
        h.warm().await;
        h.tomorrow();
        if midnight {
            h.data.f.clock.advance(86399);
        }
        let before = h.snapshot().await;
        let job = h.batch().await;
        let id = job.id;
        let mut guard = h.data.f.worker.pool.begin().await.unwrap();
        let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *guard)
            .await
            .unwrap();
        sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
            .bind(id)
            .execute(&mut *guard)
            .await
            .unwrap();
        let worker = h.data.worker.clone();
        let running = tokio::spawn(async move { worker.dispatch(&job).await });
        wait_lock(&h.data.f, blocker).await;
        if midnight {
            h.data.f.clock.advance(1);
        } else {
            sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
                .bind(id)
                .bind(Uuid::now_v7())
                .execute(&mut *guard)
                .await
                .unwrap();
        }
        guard.commit().await.unwrap();
        let result = running.await.unwrap();
        assert!(if midnight {
            matches!(result, Err(JobError::Continue))
        } else {
            matches!(result, Err(JobError::LeaseLost))
        });
        assert_eq!(h.snapshot().await, before);
        h.close().await;
    }
}

#[tokio::test]
async fn a_changed_locked_reference_set_retries_without_extending_the_peer_lock_set() {
    let h = Seal::new(1).await;
    h.tomorrow();
    let mut guard = locked(&h.data.f, &[h.owner, h.data.peer]).await;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *guard)
        .await
        .unwrap();
    let job = h.batch().await;
    let worker = h.data.worker.clone();
    let running = tokio::spawn(async move { worker.dispatch(&job).await });
    wait_lock(&h.data.f, blocker).await;
    sqlx::query(
        "DELETE FROM notice_record_refs WHERE user_id=$1 AND purpose='friendRecordNotices'",
    )
    .bind(h.owner)
    .execute(&mut *guard)
    .await
    .unwrap();
    guard.commit().await.unwrap();
    assert!(matches!(running.await.unwrap(), Err(JobError::Continue)));
    assert_eq!(h.state().await, "open");
    assert_eq!(h.count().await, 0);
    h.run(&h.batch().await).await;
    assert_eq!(h.state().await, "skipped");
    h.close().await;
}

#[tokio::test]
async fn raw_scan_advances_past_digest_rows_and_dedupes_one_hour_of_jobs() {
    let h = Seal::new(1).await;
    h.tomorrow();
    for offset in 1..=70 {
        let date = h.bucket - Duration::days(offset);
        sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at) VALUES($1,'friendDigest',$2,0,$3)")
            .bind(h.owner).bind(date).bind(h.data.f.clock.now()).execute(&h.data.f.worker.pool).await.unwrap();
    }
    h.data.worker.schedule_record_seals().await.unwrap();
    h.data.worker.schedule_record_seals().await.unwrap();
    let mut id: Uuid = sqlx::query_scalar(
        "SELECT id FROM jobs WHERE kind='notice.record.seal' AND payload->>'type'='scan'",
    )
    .fetch_one(&h.data.f.worker.pool)
    .await
    .unwrap();
    let mut pages = 0;
    loop {
        let job = claim(&h.data.f, id).await;
        h.data.worker.dispatch(&job).await.unwrap();
        h.data.worker.dispatch(&job).await.unwrap();
        h.data.worker.finish(&job, Ok(())).await.unwrap();
        pages += 1;
        let next: Option<Uuid> = sqlx::query_scalar("SELECT id FROM jobs WHERE dedupe_key=$1")
            .bind(format!("notice.record.seal:continue:{}", job.id))
            .fetch_optional(&h.data.f.worker.pool)
            .await
            .unwrap();
        if let Some(next) = next {
            id = next;
        } else {
            break;
        }
        assert!(pages < 4);
    }
    assert_eq!(pages, 3);
    let batches: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='notice.record.seal' AND payload->>'type'='batch'",
    )
    .fetch_one(&h.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(batches, 1);
    h.close().await;
}

#[tokio::test]
async fn display_cleanup_commits_bounded_pages_before_insert_and_old_jobs_do_not_refill() {
    let h = Seal::new(1).await;
    h.warm().await;
    h.tomorrow();
    for index in 0..270 {
        let created = if index < 250 {
            h.data.f.clock.now() - Duration::seconds(index + 1)
        } else {
            h.data.f.clock.now() - Duration::days(91)
        };
        sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,idle_epoch,created_at) VALUES($1,$2,'reminderPaused',$3,0,$4,$5)")
            .bind(Uuid::now_v7()).bind(h.owner).bind(h.bucket-Duration::days(index))
            .bind(index+1).bind(created).execute(&h.data.f.worker.pool).await.unwrap();
    }
    let mut job = h.batch().await;
    let original_id = job.id;
    for page in 0..3 {
        let before: i64 =
            sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
                .bind(h.owner)
                .fetch_one(&h.data.f.worker.pool)
                .await
                .unwrap();
        h.run(&job).await;
        let after: i64 =
            sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
                .bind(h.owner)
                .fetch_one(&h.data.f.worker.pool)
                .await
                .unwrap();
        assert!(before - after <= 64);
        if page < 2 {
            assert_eq!(h.state().await, "open");
            assert_eq!(h.count().await, 0);
            job = h.next(&job).await;
        }
    }
    assert_eq!(h.state().await, "sealed");
    assert_eq!(h.count().await, 1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
        .bind(h.owner)
        .fetch_one(&h.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 100);
    let expired: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM retention_notices WHERE user_id=$1 AND created_at<$2",
    )
    .bind(h.owner)
    .bind(h.data.f.clock.now() - Duration::days(90))
    .fetch_one(&h.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(expired, 0);
    sqlx::query("DELETE FROM retention_notices WHERE user_id=$1 AND kind='friendRecordBeaten'")
        .bind(h.owner)
        .execute(&h.data.f.worker.pool)
        .await
        .unwrap();
    let old: serde_json::Value = sqlx::query_scalar("SELECT payload FROM jobs WHERE id=$1")
        .bind(original_id)
        .fetch_one(&h.data.f.worker.pool)
        .await
        .unwrap();
    h.run(&h.job(old).await).await;
    assert_eq!(h.count().await, 0);
    assert_eq!(h.state().await, "sealed");
    h.close().await;
}

#[tokio::test]
async fn bounded_display_cleanup_rejects_bad_limits_and_post_acceptance_writes() {
    let h = Seal::new(1).await;
    let mut tx = locked(&h.data.f, &[h.owner]).await;
    assert!(
        display::prune(&mut tx, h.owner, h.data.f.clock.now(), 98)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let mut tx = locked(&h.data.f, &[h.owner]).await;
    sqlx::query("UPDATE runs SET report=jsonb_set(report,'{costUsdMonth}','79') WHERE user_id=$1")
        .bind(h.owner)
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, h.data.f.clock.now())
        .await
        .unwrap();
    assert!(
        display::prune(&mut tx, h.owner, h.data.f.clock.now(), 100)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    h.close().await;
}

#[tokio::test]
async fn source_and_seal_lock_orders_cannot_refill_the_closed_day() {
    for source_first in [true, false] {
        let h = Seal::new(1).await;
        let source = h.other_peer().await;
        h.run(&h.source_job(source).await).await; // source minima are complete
        h.warm().await;
        if source_first {
            h.data.f.clock.advance(86399);
        } else {
            h.tomorrow();
        }
        let source_job = h.source_job(source).await;
        let seal_job = h.batch().await;
        let first_id = if source_first {
            source_job.id
        } else {
            seal_job.id
        };
        let mut guard = h.data.f.worker.pool.begin().await.unwrap();
        let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *guard)
            .await
            .unwrap();
        sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
            .bind(first_id)
            .execute(&mut *guard)
            .await
            .unwrap();
        let source_worker = h.data.worker.clone();
        let seal_worker = h.data.worker.clone();
        let (source_result, seal_result) = if source_first {
            let source_run = tokio::spawn(async move { source_worker.dispatch(&source_job).await });
            wait_lock(&h.data.f, blocker).await;
            let seal_run = tokio::spawn(async move { seal_worker.dispatch(&seal_job).await });
            h.data.f.clock.advance(1);
            guard.commit().await.unwrap();
            (source_run.await.unwrap(), seal_run.await.unwrap())
        } else {
            let seal_run = tokio::spawn(async move { seal_worker.dispatch(&seal_job).await });
            wait_lock(&h.data.f, blocker).await;
            let source_run = tokio::spawn(async move { source_worker.dispatch(&source_job).await });
            guard.commit().await.unwrap();
            (source_run.await.unwrap(), seal_run.await.unwrap())
        };
        seal_result.unwrap();
        if source_first {
            assert!(matches!(source_result, Err(JobError::Continue)));
        } else {
            source_result.unwrap();
            h.source_done(source).await;
            let new_day: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_record_refs WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2 AND source_run_id=$3")
                .bind(h.owner).bind(h.data.f.clock.now().date()).bind(source)
                .fetch_one(&h.data.f.worker.pool).await.unwrap();
            assert_eq!(new_day, 1);
        }
        assert_eq!(h.state().await, "sealed");
        assert_eq!(h.count().await, 1);
        let old: Vec<Uuid> = sqlx::query_scalar("SELECT source_run_id FROM notice_record_refs WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2 ORDER BY slot")
            .bind(h.owner).bind(h.bucket).fetch_all(&h.data.f.worker.pool).await.unwrap();
        assert_eq!(old, vec![h.data.source]);
        h.close().await;
    }
}

#[tokio::test]
async fn current_day_expired_batches_stale_scans_and_deleted_owners_do_not_publish() {
    for case in ["current", "expired", "scan", "deleted"] {
        let h = Seal::new(1).await;
        let job = if case == "scan" {
            h.tomorrow();
            h.job(json!({"type":"scan","hour":h.data.f.clock.now().unix_timestamp().div_euclid(3600)-1,"after":null})).await
        } else {
            if case == "expired" {
                h.data.f.clock.advance(91 * 86400);
            }
            h.batch().await
        };
        if case == "deleted" {
            let mut tx = locked(&h.data.f, &[h.owner, h.data.peer]).await;
            notice_history::before_account_delete(&mut tx, h.owner)
                .await
                .unwrap();
            sqlx::query("DELETE FROM users WHERE id=$1")
                .bind(h.owner)
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
        h.run(&job).await;
        assert_eq!(h.count().await, 0);
        if case != "deleted" {
            assert_eq!(
                h.state().await,
                if case == "expired" { "skipped" } else { "open" }
            );
        }
        let continuation: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
            .bind(format!("notice.record.seal:continue:{}", job.id))
            .fetch_one(&h.data.f.worker.pool)
            .await
            .unwrap();
        assert_eq!(continuation, 0);
        h.close().await;
    }
}

#[tokio::test]
async fn scan_rechecks_the_hour_after_a_job_dedupe_write_wait() {
    let h = Seal::new(1).await;
    h.tomorrow();
    h.data.f.clock.advance(3599);
    let hour = h.data.f.clock.now().unix_timestamp().div_euclid(3600);
    let scan = h.job(json!({"type":"scan","hour":hour,"after":null})).await;
    let scan_id = scan.id;
    let mut guard = h.data.f.worker.pool.begin().await.unwrap();
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *guard)
        .await
        .unwrap();
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.record.seal',$2,$3,$4)")
        .bind(Uuid::now_v7()).bind(json!({"type":"batch","owner":h.owner,"bucket":h.bucket.to_string()}))
        .bind(h.data.f.clock.now()).bind(format!("notice.record.seal:batch:{}:{}:{hour}",h.owner,h.bucket))
        .execute(&mut *guard).await.unwrap();
    let worker = h.data.worker.clone();
    let running = tokio::spawn(async move { worker.dispatch(&scan).await });
    wait_lock(&h.data.f, blocker).await;
    h.data.f.clock.advance(1);
    guard.commit().await.unwrap();
    assert!(matches!(running.await.unwrap(), Err(JobError::Continue)));
    assert_eq!(h.state().await, "open");
    assert_eq!(h.count().await, 0);
    let extra: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
        .bind(format!("notice.record.seal:continue:{scan_id}"))
        .fetch_one(&h.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(extra, 0);
    h.close().await;
}
