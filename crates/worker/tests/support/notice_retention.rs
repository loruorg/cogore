//! Real SQL and worker tests over explicit prior-state fixtures. No SMTP or
//! browser gameplay proof is inferred from these cases.
use super::friend_digest::{Case, claim};
use super::notice_history::{account, locked};
use super::*;
use cogore_db::notice_history::{
    self,
    digest::{self, CleanupSweep},
    retention,
};
use time::Date;

fn sweep(c: &Case) -> CleanupSweep {
    CleanupSweep::checked(c.data.f.clock.now().date(), c.data.f.clock.now()).unwrap()
}
async fn age(c: &Case) {
    c.data.f.clock.advance(100 * 86400);
    sqlx::query("UPDATE jobs SET locked_until=$2 WHERE id=$1")
        .bind(c.lease.id)
        .bind(c.data.f.clock.now() + Duration::hours(2))
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
}
async fn source_exists(c: &Case) -> bool {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_sources WHERE source_run_id=$1)")
        .bind(c.data.source)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap()
}
async fn decisions(c: &Case) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM notice_record_decisions WHERE source_run_id=$1")
        .bind(c.data.source)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap()
}
async fn history(c: &Case) -> serde_json::Value {
    sqlx::query_scalar("SELECT jsonb_build_object('runs',(SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id,revision) FROM notice_run_history h),'evaluations',(SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id,sim_version,content_version,revision) FROM notice_evaluation_history h),'origins',(SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id) FROM notice_run_origins h))").fetch_one(&c.data.f.worker.pool).await.unwrap()
}
async fn batches(c: &Case) -> retention::Counts {
    let p = retention::batch_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        sweep(c),
        c.data.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    let mut tx = locked(&c.data.f, p.accounts()).await;
    let n = retention::prune_batches(&mut tx, &p, sweep(c), c.lease, &|| c.data.f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    n
}
async fn sources(c: &Case) -> retention::Counts {
    let p = retention::source_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        sweep(c),
        c.data.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    let mut tx = locked(&c.data.f, p.accounts()).await;
    let n = retention::prune_sources(&mut tx, &p, sweep(c), c.lease, &|| c.data.f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    n
}
#[tokio::test]
async fn migration_034_preserves_033_state_and_changes_only_the_source_delete_rule() {
    let f = Fixture::at_version(Some(202610050033)).await;
    let owner = account(&f).await;
    let day = f.clock.now().date();
    sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) VALUES($1,'friendDigest',$2,0,$3,'skipped')").bind(owner).bind(day).bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    let before: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(b) FROM notice_record_batches b WHERE user_id=$1")
            .bind(owner)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let after: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(b) FROM notice_record_batches b WHERE user_id=$1")
            .bind(owner)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    let action:String=sqlx::query_scalar("SELECT confdeltype::text FROM pg_constraint WHERE conname='notice_record_decisions_source_no_cascade'").fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(action, "a");
    f.close().await;
}
#[tokio::test]
async fn source_and_run_deletes_cannot_cascade_terminal_decisions() {
    let c = Case::new().await;
    c.seal().await;
    let before = decisions(&c).await;
    assert!(before > 0);
    for sql in [
        "DELETE FROM notice_record_sources WHERE source_run_id=$1",
        "DELETE FROM runs WHERE id=$1",
    ] {
        let mut tx = locked(&c.data.f, &[c.owner, c.data.peer]).await;
        assert!(
            sqlx::query(sql)
                .bind(c.data.source)
                .execute(&mut *tx)
                .await
                .is_err()
        );
        tx.rollback().await.unwrap();
        assert_eq!(decisions(&c).await, before);
    }
    age(&c).await;
    let p = retention::decision_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        sweep(&c),
        c.data.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    let mut tx = locked(&c.data.f, p.accounts()).await;
    assert_eq!(
        retention::prune_decisions(&mut tx, &p, sweep(&c), c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap()
            .decisions,
        before as u64
    );
    tx.commit().await.unwrap();
    let mut tx = locked(&c.data.f, &[c.owner, c.data.peer]).await;
    sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(c.data.source)
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, c.data.f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(c.saved().await.members().is_empty());
    assert!(c.attempt().await.sealed().is_some());
    c.close().await;
}
#[tokio::test]
async fn ten_thousand_decisions_are_removed_by_exact_thirty_two_key_pages() {
    let c = Case::new().await;
    let bucket = c.data.f.clock.now().date();
    // Dense explicit decision state, not fabricated gameplay.
    sqlx::query("INSERT INTO users(id,handle,created_at) SELECT md5('retention-'||n)::uuid,'retention-'||n,$1 FROM generate_series(1,10001) n").bind(c.data.f.clock.now()).execute(&c.data.f.worker.pool).await.unwrap();
    sqlx::query("INSERT INTO notice_record_decisions(source_run_id,recipient_id,purpose,generation,bucket,before_revision,result,reason) SELECT $1,md5('retention-'||n)::uuid,'friendDigest',0,$2,0,'skipped','expired' FROM generate_series(1,10001) n").bind(c.data.source).bind(bucket).execute(&c.data.f.worker.pool).await.unwrap();
    age(&c).await;
    let total = decisions(&c).await;
    let mut after = None;
    let mut removed = 0;
    loop {
        let p = retention::decision_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            sweep(&c),
            c.data.f.clock.now(),
            after,
        )
        .await
        .unwrap();
        assert!(p.len() <= 32);
        assert!(p.accounts().len() <= 64);
        let mut tx = locked(&c.data.f, p.accounts()).await;
        let n =
            retention::prune_decisions(&mut tx, &p, sweep(&c), c.lease, &|| c.data.f.clock.now())
                .await
                .unwrap();
        assert!(n.decisions <= 32);
        removed += n.decisions;
        tx.commit().await.unwrap();
        assert!(source_exists(&c).await);
        after = p.after();
        if after.is_none() {
            break;
        }
    }
    assert_eq!(removed, total as u64);
    assert_eq!(decisions(&c).await, 0);
    assert_eq!(
        sources(&c).await.parents,
        0,
        "live daily references must still hold the source"
    );
    c.close().await;
}
#[tokio::test]
async fn weekly_members_recent_display_and_open_batches_block_daily_removal() {
    let c = Case::new().await;
    c.seal().await;
    let held = history(&c).await;
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
        .bind(c.owner)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    age(&c).await;
    let bucket:Date=sqlx::query_scalar("SELECT bucket FROM notice_record_batches WHERE user_id=$1 AND purpose='friendRecordNotices'").bind(c.owner).fetch_one(&c.data.f.worker.pool).await.unwrap();
    sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,created_at,batch_purpose) VALUES($1,$2,'friendRecordBeaten',$3,0,$4,'friendRecordNotices')").bind(Uuid::now_v7()).bind(c.owner).bind(bucket).bind(c.data.f.clock.now()).execute(&c.data.f.worker.pool).await.unwrap();
    assert_eq!(batches(&c).await.parents, 0);
    let p = digest::cleanup_page(&mut c.data.f.worker.pool.acquire().await.unwrap(), None)
        .await
        .unwrap();
    let mut tx = locked(&c.data.f, &p.accounts()).await;
    assert_eq!(
        digest::cleanup_weeks(&mut tx, &p, sweep(&c), c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    assert_eq!(
        batches(&c).await.parents,
        1,
        "only the Digest parent may leave"
    );
    sqlx::query("UPDATE notice_record_batches SET state='open' WHERE user_id=$1")
        .bind(c.owner)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    age(&c).await;
    assert_eq!(batches(&c).await.parents, 0, "old Pending/open state stays");
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
        .bind(c.owner)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    let n = batches(&c).await;
    assert_eq!(n.parents, 1);
    assert_eq!(n.refs, 1);
    assert_eq!(n.display, 1);
    assert_eq!(history(&c).await, held);
    c.close().await;
}
#[tokio::test]
async fn source_and_recipient_pending_pins_keep_old_decisions_and_daily_identity() {
    for phase in ["source", "friends"] {
        let c = Case::new().await;
        sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
            .bind(c.owner)
            .execute(&c.data.f.worker.pool)
            .await
            .unwrap();
        let bucket: Date = sqlx::query_scalar(
            "SELECT bucket FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest'",
        )
        .bind(c.owner)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
        let incarnation: i64 = sqlx::query_scalar(
            "SELECT notice_incarnation FROM friends WHERE user_id=$1 AND friend_id=$2",
        )
        .bind(c.owner)
        .bind(c.data.peer)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
        // Exact cursor/accumulator setup is explicit prior state for this guard test.
        sqlx::query("UPDATE notice_record_sources SET phase=$2,recipient_id=$3,recipient_incarnation=$4,recipient_digest_generation=0,recipient_bucket=$5,recipient_best=ROW(NULL,NULL,NULL,NULL,NULL,NULL)::notice_best_projection WHERE source_run_id=$1").bind(c.data.source).bind(phase).bind(c.owner).bind(incarnation).bind(bucket).execute(&c.data.f.worker.pool).await.unwrap();
        age(&c).await;
        let before = decisions(&c).await;
        let held = history(&c).await;
        assert_eq!(batches(&c).await.parents, 0);
        assert_eq!(sources(&c).await.parents, 0);
        let p = retention::decision_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            sweep(&c),
            c.data.f.clock.now(),
            None,
        )
        .await
        .unwrap();
        let mut tx = locked(&c.data.f, p.accounts()).await;
        assert_eq!(
            retention::prune_decisions(&mut tx, &p, sweep(&c), c.lease, &|| c.data.f.clock.now())
                .await
                .unwrap()
                .decisions,
            0
        );
        tx.commit().await.unwrap();
        assert_eq!(decisions(&c).await, before);
        assert_eq!(history(&c).await, held);
        c.close().await;
    }
}
#[tokio::test]
async fn current_scan_resumes_at_its_saved_boundary_after_batch_and_source_cleanup() {
    let c = Case::new().await;
    super::record_notices::append_metrics(&c.data.f, &c.data.pack, c.owner, 300, [90.0, 20.0, 3.0])
        .await;
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    let status =
        notice_history::current::request(&mut tx, c.owner, &c.target(), c.data.f.clock.now())
            .await
            .unwrap();
    assert!(matches!(
        status,
        notice_history::current::Status::Pending(_)
    ));
    tx.commit().await.unwrap();
    let id:Uuid=sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.current.refresh' AND status='pending' ORDER BY id LIMIT 1").fetch_one(&c.data.f.worker.pool).await.unwrap();
    let job = claim(&c.data.f, id).await;
    c.data.worker.dispatch(&job).await.unwrap();
    c.data.worker.finish(&job, Ok(())).await.unwrap();
    let before: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before["state"], "scanning");
    let held = history(&c).await;
    age(&c).await;
    batches(&c).await;
    sources(&c).await;
    let after: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    assert_eq!(held, history(&c).await);
    c.warm().await;
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    let best = notice_history::current::peek_ready(&mut tx, c.owner, &c.target())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(best.values(), [Some(80.0), Some(20.0), Some(3.0)]);
    tx.rollback().await.unwrap();
    c.close().await;
}
#[tokio::test]
async fn a_real_lease_wait_and_a_backward_final_clock_roll_back_the_page() {
    for lose_lease in [true, false] {
        let c = Case::new().await;
        age(&c).await;
        let before = decisions(&c).await;
        let p = retention::decision_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            sweep(&c),
            c.data.f.clock.now(),
            None,
        )
        .await
        .unwrap();
        if lose_lease {
            let mut held = c.data.f.worker.pool.begin().await.unwrap();
            sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
                .bind(c.lease.id)
                .fetch_one(&mut *held)
                .await
                .unwrap();
            let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            let pool = c.data.f.worker.pool.clone();
            let clock = c.data.f.clock.clone();
            let lease = c.lease;
            let cutoff = sweep(&c);
            let task = tokio::spawn(async move {
                let mut tx = pool.begin().await.unwrap();
                sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
                    .bind(p.accounts())
                    .fetch_all(&mut *tx)
                    .await
                    .unwrap();
                let result =
                    retention::prune_decisions(&mut tx, &p, cutoff, lease, &|| clock.now()).await;
                tx.rollback().await.unwrap();
                result
            });
            tokio::time::timeout(std::time::Duration::from_secs(1),async{loop{let waits:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))").bind(pid).fetch_one(&c.data.f.worker.pool).await.unwrap();if waits{break;}tokio::task::yield_now().await;}}).await.unwrap();
            sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
                .bind(c.lease.id)
                .bind(Uuid::now_v7())
                .execute(&mut *held)
                .await
                .unwrap();
            held.commit().await.unwrap();
            assert!(task.await.unwrap().is_err());
        } else {
            let mut tx = locked(&c.data.f, p.accounts()).await;
            let first = c.data.f.clock.now();
            let count = std::sync::atomic::AtomicUsize::new(0);
            let clock = || {
                if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                    first
                } else {
                    first - Duration::seconds(1)
                }
            };
            assert!(
                retention::prune_decisions(&mut tx, &p, sweep(&c), c.lease, &clock)
                    .await
                    .is_err()
            );
            tx.rollback().await.unwrap();
        }
        assert_eq!(decisions(&c).await, before);
        c.close().await;
    }
}
#[tokio::test]
async fn final_worker_page_has_one_done_marker_and_replay_does_no_more_work() {
    let c = Case::new().await;
    age(&c).await;
    let id=c.data.f.enqueue("notice.retention",json!({"phase":"sources","sweepDay":c.data.f.clock.now().date().to_string(),"after":null})).await;
    let job = claim(&c.data.f, id).await;
    c.data.worker.dispatch(&job).await.unwrap();
    let key = format!("notice.retention:continue:{}", job.id);
    let before: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(j) FROM jobs j WHERE dedupe_key=$1")
            .bind(&key)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before["status"], "done");
    c.data.worker.dispatch(&job).await.unwrap();
    let after: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(j) FROM jobs j WHERE dedupe_key=$1")
            .bind(&key)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    assert!(source_exists(&c).await);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
        .bind(key)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    c.close().await;
}
#[tokio::test]
async fn raw_full_pages_advance_when_all_parents_are_open_and_sweeps_do_not_expand() {
    let c = Case::new().await;
    age(&c).await;
    let day = c.data.f.clock.now().date();
    sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) SELECT $1,'friendDigest',$2::date-200-n,0,$3,'open' FROM generate_series(1,66) n").bind(c.owner).bind(day).bind(c.data.f.clock.now()-Duration::days(201)).execute(&c.data.f.worker.pool).await.unwrap();
    let old = sweep(&c);
    let p = retention::batch_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        old,
        c.data.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    assert_eq!(p.len(), 64);
    assert!(p.after().is_some());
    let mut tx = locked(&c.data.f, p.accounts()).await;
    assert_eq!(
        retention::prune_batches(&mut tx, &p, old, c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap()
            .parents,
        0
    );
    tx.commit().await.unwrap();
    let next = retention::batch_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        old,
        c.data.f.clock.now(),
        p.after(),
    )
    .await
    .unwrap();
    assert!(!next.is_empty());
    assert!(next.after().is_none());
    sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) VALUES($1,'friendDigest',$2,0,$3,'skipped')").bind(c.owner).bind(day).bind(c.data.f.clock.now()).execute(&c.data.f.worker.pool).await.unwrap();
    age(&c).await;
    let mut after = None;
    let mut raw = 0;
    loop {
        let p = retention::batch_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            old,
            c.data.f.clock.now(),
            after,
        )
        .await
        .unwrap();
        raw += p.len();
        after = p.after();
        if after.is_none() {
            break;
        }
    }
    assert_eq!(raw, 68, "old sweep does not gain the later daily parent");
    c.close().await;
}

#[tokio::test]
async fn old_sweep_keeps_late_batch_creation_and_display_dates() {
    let c = Case::new().await;
    age(&c).await;
    let original = sweep(&c);
    let cutoff = original.cutoff(c.data.f.clock.now()).unwrap();
    let owner = account(&c.data.f).await;
    let late = cutoff.midnight().assume_utc() + Duration::hours(1);
    let bucket = cutoff - Duration::days(10);
    for (purpose, created) in [
        ("friendDigest", late),
        ("friendRecordNotices", late - Duration::days(20)),
    ] {
        sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) VALUES($1,$2,$3,0,$4,'sealed')")
            .bind(owner).bind(purpose).bind(bucket).bind(created).execute(&c.data.f.worker.pool).await.unwrap();
    }
    sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,created_at,batch_purpose) VALUES($1,$2,'friendRecordBeaten',$3,0,$4,'friendRecordNotices')")
        .bind(Uuid::now_v7()).bind(owner).bind(bucket).bind(late).execute(&c.data.f.worker.pool).await.unwrap();
    let held = history(&c).await;
    age(&c).await;
    for (checked, expected) in [(original, 2_i64), (sweep(&c), 0)] {
        let page = retention::batch_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            checked,
            c.data.f.clock.now(),
            None,
        )
        .await
        .unwrap();
        let mut tx = locked(&c.data.f, page.accounts()).await;
        retention::prune_batches(&mut tx, &page, checked, c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let left: i64 =
            sqlx::query_scalar("SELECT count(*) FROM notice_record_batches WHERE user_id=$1")
                .bind(owner)
                .fetch_one(&c.data.f.worker.pool)
                .await
                .unwrap();
        assert_eq!(left, expected);
        let display: i64 =
            sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
                .bind(owner)
                .fetch_one(&c.data.f.worker.pool)
                .await
                .unwrap();
        assert_eq!(display, i64::from(expected > 0));
    }
    assert_eq!(history(&c).await, held);
    c.close().await;
}

async fn lease_waiters(pool: &sqlx::PgPool, expected: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        loop {
            let count:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE 'SELECT locked_until FROM jobs%' AND cardinality(pg_blocking_pids(pid))>0")
                .fetch_one(pool).await.unwrap();
            if count >= expected { break; }
            tokio::task::yield_now().await;
        }
    }).await.unwrap();
}

#[tokio::test]
async fn duplicate_dispatch_with_disjoint_changed_hints_deletes_one_page_only() {
    let c = Case::new().await;
    age(&c).await;
    let first_owner = account(&c.data.f).await;
    let second_owner = account(&c.data.f).await;
    let now = c.data.f.clock.now();
    let insert = |owner, offset| {
        let pool = c.data.f.worker.pool.clone();
        async move {
            sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) SELECT $1,'friendDigest',$2::date-$3::integer-n,0,$4,'skipped' FROM generate_series(1,64) n")
                .bind(owner).bind(now.date()).bind(offset).bind(now-Duration::days(1000)).execute(&pool).await.unwrap();
        }
    };
    insert(first_owner, 200_i32).await;
    let id = c
        .data
        .f
        .enqueue(
            "notice.retention",
            json!({"phase":"batches","sweepDay":now.date().to_string(),"after":null}),
        )
        .await;
    let job = std::sync::Arc::new(claim(&c.data.f, id).await);
    let mut held = c.data.f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let worker = c.data.worker.clone();
    let first_job = job.clone();
    let first = tokio::spawn(async move { worker.dispatch(&first_job).await });
    lease_waiters(&c.data.f.worker.pool, 1).await;
    // The first dispatch holds only its first owner's parent rows. Insert a
    // complete earlier page under a different owner before the second hint.
    insert(second_owner, 400_i32).await;
    let changed = retention::batch_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        sweep(&c),
        now,
        None,
    )
    .await
    .unwrap();
    assert_eq!(changed.len(), 64);
    assert_eq!(changed.accounts(), &[second_owner]);
    let worker = c.data.worker.clone();
    let second_job = job.clone();
    let second = tokio::spawn(async move { worker.dispatch(&second_job).await });
    lease_waiters(&c.data.f.worker.pool, 2).await;
    held.commit().await.unwrap();
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notice_record_batches WHERE user_id=ANY($1)")
            .bind([first_owner, second_owner].as_slice())
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(remaining, 64, "both dispatches share one commit boundary");
    let marker = format!("notice.retention:continue:{id}");
    let before: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(j) FROM jobs j WHERE dedupe_key=$1")
            .bind(&marker)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    c.data.worker.dispatch(&job).await.unwrap();
    let after: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(j) FROM jobs j WHERE dedupe_key=$1")
            .bind(&marker)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
        .bind(marker)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    c.close().await;
}

#[tokio::test]
async fn weekly_phase_advances_one_raw_page_and_replay_cannot_change_pending_rows() {
    let c = Case::new().await;
    sqlx::query("INSERT INTO friend_digest_attempts(user_id,week_start,generation,prepared_at,state,authority_hash) SELECT $1,$2::date-(n+100)*7,0,($2::date-(n+99)*7+TIME '09:00') AT TIME ZONE 'UTC','pending',$3 FROM generate_series(1,65) n")
        .bind(c.owner).bind(c.week.date()).bind(c.authority.as_slice()).execute(&c.data.f.worker.pool).await.unwrap();
    let input =
        json!({"phase":"weeks","sweepDay":c.data.f.clock.now().date().to_string(),"after":null});
    let id = c.data.f.enqueue("notice.retention", input.clone()).await;
    let job = claim(&c.data.f, id).await;
    c.data.worker.dispatch(&job).await.unwrap();
    let key = format!("notice.retention:continue:{id}");
    let next: serde_json::Value =
        sqlx::query_scalar("SELECT payload FROM jobs WHERE dedupe_key=$1")
            .bind(&key)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(next["phase"], "weeks");
    assert_eq!(next["sweepDay"], input["sweepDay"]);
    assert!(next["after"].is_object());
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM friend_digest_attempts WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(left, 1);
    // A changed hint now names the last old Pending row. The marker must be
    // checked before its terminal UPDATE, not only before the DELETE.
    let page = digest::cleanup_page(&mut c.data.f.worker.pool.acquire().await.unwrap(), None)
        .await
        .unwrap();
    let before: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(a) FROM friend_digest_attempts a WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    let mut tx = locked(&c.data.f, &page.accounts()).await;
    let lease = digest::Lease {
        id,
        token: job.lease,
    };
    assert_eq!(
        digest::cleanup_weeks(&mut tx, &page, sweep(&c), lease, &|| c.data.f.clock.now())
            .await
            .unwrap(),
        0
    );
    tx.commit().await.unwrap();
    let after: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(a) FROM friend_digest_attempts a WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    assert_eq!(after["state"], "pending");
    c.close().await;
}

#[tokio::test]
async fn source_delete_serializes_a_new_decision_writer_and_keeps_history() {
    let c = Case::new().await;
    age(&c).await;
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
        .bind(c.owner)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    batches(&c).await;
    let p = retention::decision_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        sweep(&c),
        c.data.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    let mut tx = locked(&c.data.f, p.accounts()).await;
    retention::prune_decisions(&mut tx, &p, sweep(&c), c.lease, &|| c.data.f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(decisions(&c).await, 0);
    let saved = history(&c).await;
    let p = retention::source_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        sweep(&c),
        c.data.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    let mut held = c.data.f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
        .bind(c.lease.id)
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let pool = c.data.f.worker.pool.clone();
    let clock = c.data.f.clock.clone();
    let lease = c.lease;
    let cutoff = sweep(&c);
    let remove = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
            .bind(p.accounts())
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        let n = retention::prune_sources(&mut tx, &p, cutoff, lease, &|| clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        (pid, n)
    });
    lease_waiters(&c.data.f.worker.pool, 1).await;
    let pool = c.data.f.worker.pool.clone();
    let owner = c.data.peer;
    let recipient = c.owner;
    let source = c.data.source;
    let bucket = c.data.f.clock.now().date();
    let insert = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
            .bind([owner, recipient].as_slice())
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        let result=sqlx::query("INSERT INTO notice_record_decisions(source_run_id,recipient_id,purpose,generation,bucket,before_revision,result,reason) VALUES($1,$2,'friendDigest',0,$3,0,'skipped','expired')").bind(source).bind(recipient).bind(bucket).execute(&mut *tx).await;
        tx.rollback().await.unwrap();
        result
    });
    tokio::time::timeout(std::time::Duration::from_secs(1),async{loop{
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE 'SELECT id FROM users WHERE id=ANY%')").fetch_one(&c.data.f.worker.pool).await.unwrap();
        if waiting{break;}tokio::task::yield_now().await;
    }}).await.unwrap();
    held.commit().await.unwrap();
    let (_, removed) = remove.await.unwrap();
    assert!(removed.parents >= 1);
    let failure = insert.await.unwrap().unwrap_err();
    assert_eq!(
        failure.as_database_error().unwrap().code().as_deref(),
        Some("23503")
    );
    assert!(!source_exists(&c).await);
    assert_eq!(decisions(&c).await, 0);
    assert_eq!(history(&c).await, saved);
    c.close().await;
}
