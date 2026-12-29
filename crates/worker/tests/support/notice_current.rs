//! Real private SQL/worker boundaries. Scalar reports are prior-state inputs,
//! not proof of native gameplay verification or a public notice endpoint.
use super::leaderboards::PackFile;
use super::notice_history::{account, locked};
use super::*;
use cogore_db::notice_history::{self, Best, Target, current};
use cogore_worker::{Job, JobError};

struct Data {
    f: Fixture,
    pack: PackFile,
    worker: Worker,
    owner: Uuid,
    next: u128,
}
impl Data {
    async fn close(self) {
        self.f.close().await;
    }
    async fn new() -> Self {
        let f = Fixture::new().await;
        let pack = PackFile::new("notice-current-test");
        let worker = pack.worker(&f);
        worker.set_leaderboard_source_version().await.unwrap();
        let owner = account(&f).await;
        Self {
            f,
            pack,
            worker,
            owner,
            next: 100,
        }
    }
    fn target(&self) -> current::CurrentTarget {
        let mut value = serde_json::to_value(&self.pack.pack).unwrap();
        value.sort_all_objects();
        let bytes = serde_json::to_vec(&value).unwrap();
        current::CurrentTarget::from_trusted(
            Target {
                level: "signal-01",
                seed: &self.pack.pack.levels["signal-01"].spec.seed.to_string(),
                sim: &self.pack.pack.sim_version,
                content: &self.pack.pack.content_version,
            },
            *blake3::hash(&bytes).as_bytes(),
        )
        .unwrap()
    }
    async fn append(&mut self, count: usize, cost: f64) -> Vec<Uuid> {
        let mut ids = vec![];
        for chunk in (0..count).collect::<Vec<_>>().chunks(64) {
            let mut tx = locked(&self.f, &[self.owner]).await;
            for _ in chunk {
                let id = Uuid::from_u128(self.next);
                self.next += 1;
                let report = json!({"pass":true,"costUsdMonth":cost,"p99Ms":20,"parts":3});
                sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','prior-scalar','{}',$3,$4,$5,$6,'null',0,true,1,$7)")
                    .bind(id).bind(self.owner).bind(self.pack.pack.levels["signal-01"].spec.seed.to_string())
                    .bind(&self.pack.pack.sim_version).bind(&self.pack.pack.content_version).bind(report)
                    .bind(self.f.clock.now()).execute(&mut *tx).await.unwrap();
                ids.push(id);
            }
            notice_history::finalize(&mut tx, self.f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
        ids
    }
    async fn status(&self) -> current::Status {
        let mut tx = locked(&self.f, &[self.owner]).await;
        notice_history::bounds(&mut tx).await.unwrap();
        let status = current::request(&mut tx, self.owner, &self.target(), self.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        status
    }
    async fn checkpoint(&self) -> Uuid {
        match self.status().await {
            current::Status::Pending(id) => id,
            _ => panic!("the first current read must be pending"),
        }
    }
    async fn job(&self, checkpoint: Uuid) -> Job {
        let mut tx = self.f.worker.pool.begin().await.unwrap();
        let row = sqlx::query("SELECT id,payload FROM jobs WHERE kind='notice.current.refresh' AND payload->>'checkpointId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1 FOR UPDATE")
            .bind(checkpoint.to_string()).fetch_one(&mut *tx).await.unwrap();
        let id: Uuid = row.get("id");
        let lease = Uuid::now_v7();
        sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1")
            .bind(id).bind(lease).bind(self.f.clock.now()+Duration::seconds(60)).execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        Job {
            id,
            kind: "notice.current.refresh".into(),
            payload: row.get("payload"),
            lease,
            attempt: 1,
            max_attempts: 4,
        }
    }
    async fn page(&self, checkpoint: Uuid) {
        let job = self.job(checkpoint).await;
        self.worker.dispatch(&job).await.unwrap();
        self.worker.finish(&job, Ok(())).await.unwrap();
    }
    async fn row(&self, checkpoint: Uuid) -> serde_json::Value {
        sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE id=$1")
            .bind(checkpoint)
            .fetch_one(&self.f.worker.pool)
            .await
            .unwrap()
    }
    async fn ready(&self, checkpoint: Uuid) -> Best {
        for _ in 0..8 {
            if let current::Status::Ready(best) = self.status().await {
                return best;
            }
            self.page(checkpoint).await;
        }
        panic!("the bounded current scan did not finish");
    }
}

#[tokio::test]
async fn current_best_stays_pending_until_the_last_page_and_keeps_complete_ties() {
    let mut d = Data::new().await;
    let first = d.append(512, 50.0).await[0];
    let last = d.append(1, 1.0).await[0];
    let id = d.checkpoint().await;
    for expected in [1, 2] {
        d.page(id).await;
        assert_eq!(d.status().await, current::Status::Pending(id));
        assert_eq!(d.row(id).await["page_no"], json!(expected));
    }
    d.page(id).await;
    let best = match d.status().await {
        current::Status::Ready(best) => best,
        _ => panic!("final page stayed pending"),
    };
    assert_eq!(best.values(), [Some(1.0), Some(20.0), Some(3.0)]);
    assert_eq!(best.runs(), [Some(last), Some(first), Some(first)]);
    d.close().await;
}

#[tokio::test]
async fn owner_write_restarts_with_an_empty_cursor_and_a_new_token() {
    let mut d = Data::new().await;
    d.append(300, 50.0).await;
    let id = d.checkpoint().await;
    d.page(id).await;
    let before = d.row(id).await;
    let last = d.append(1, 2.0).await[0];
    // Run the already queued old continuation. It can only save a restart.
    d.page(id).await;
    let reset = d.row(id).await;
    assert_ne!(reset["scan_token"], before["scan_token"]);
    assert_eq!(reset["page_no"], 0);
    assert_eq!(reset["after_run"], json!(null));
    assert!(
        reset["owner_generation"].as_i64().unwrap() > before["owner_generation"].as_i64().unwrap()
    );
    assert_eq!(d.ready(id).await.runs()[0], Some(last));
    d.close().await;
}

#[tokio::test]
async fn duplicate_continuation_cannot_advance_another_page() {
    let mut d = Data::new().await;
    d.append(300, 50.0).await;
    let id = d.checkpoint().await;
    let job = d.job(id).await;
    d.worker.dispatch(&job).await.unwrap();
    let before = d.row(id).await;
    d.worker.dispatch(&job).await.unwrap();
    assert_eq!(d.row(id).await, before);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='notice.current.refresh' AND payload->>'checkpointId'=$1")
        .bind(id.to_string()).fetch_one(&d.f.worker.pool).await.unwrap();
    assert_eq!(count, 2);
    d.close().await;
}

#[tokio::test]
async fn stale_lease_rolls_back_the_page_and_its_continuation() {
    let mut d = Data::new().await;
    d.append(300, 50.0).await;
    let id = d.checkpoint().await;
    let job = d.job(id).await;
    let before = d.row(id).await;
    sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
        .bind(job.id)
        .bind(Uuid::now_v7())
        .execute(&d.f.worker.pool)
        .await
        .unwrap();
    assert!(matches!(
        d.worker.dispatch(&job).await,
        Err(JobError::LeaseLost)
    ));
    assert_eq!(d.row(id).await, before);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='notice.current.refresh' AND payload->>'checkpointId'=$1")
        .bind(id.to_string()).fetch_one(&d.f.worker.pool).await.unwrap();
    assert_eq!(count, 1);
    d.close().await;
}

#[tokio::test]
async fn same_label_resource_change_cannot_reuse_an_old_ready_checkpoint() {
    let mut d = Data::new().await;
    d.append(1, 50.0).await;
    let old = d.checkpoint().await;
    d.ready(old).await;
    let before = d.row(old).await;
    d.pack.pack.network.same_host_ms += 0.01;
    std::fs::write(&d.pack.path, serde_json::to_vec(&d.pack.pack).unwrap()).unwrap();
    d.worker = d.pack.worker(&d.f);
    let new = d.checkpoint().await;
    assert_ne!(old, new);
    assert_eq!(d.row(old).await, before);
    assert_eq!(d.ready(new).await.values()[0], Some(50.0));
    d.close().await;
}

#[tokio::test]
async fn deleted_owner_removes_current_rows_and_old_jobs_do_nothing() {
    let d = Data::new().await;
    let id = d.checkpoint().await;
    let job = d.job(id).await;
    let mut tx = locked(&d.f, &[d.owner]).await;
    notice_history::before_account_delete(&mut tx, d.owner)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(d.owner)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    d.worker.dispatch(&job).await.unwrap();
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notice_current_checkpoints WHERE id=$1")
            .bind(id)
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(remaining, 0);
    d.close().await;
}

#[tokio::test]
async fn failed_or_invalid_current_evaluations_suppress_source_and_removal_restores_it() {
    let mut d = Data::new().await;
    let run = d.append(1, 50.0).await[0];
    let id = d.checkpoint().await;
    assert_eq!(d.ready(id).await.values()[0], Some(50.0));
    for status in ["invalid", "fail"] {
        let mut tx = locked(&d.f, &[d.owner]).await;
        if status == "invalid" {
            sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,$2,$3,'invalid',NULL,NULL,'invalid_input',$4)")
                .bind(run).bind(&d.pack.pack.sim_version).bind(&d.pack.pack.content_version)
                .bind(d.f.clock.now()).execute(&mut *tx).await.unwrap();
        } else {
            let report = json!({"simVersion":d.pack.pack.sim_version,"pass":false,"costUsdMonth":1,"p99Ms":1,"parts":1});
            sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,evaluated_at) VALUES($1,$2,$3,'fail',$4,decode(repeat('01',32),'hex'),$5)")
                .bind(run).bind(&d.pack.pack.sim_version).bind(&d.pack.pack.content_version)
                .bind(report).bind(d.f.clock.now()).execute(&mut *tx).await.unwrap();
        }
        notice_history::finalize(&mut tx, d.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(d.status().await, current::Status::Pending(id));
        assert_eq!(d.ready(id).await, Best::default());
        let mut tx = locked(&d.f, &[d.owner]).await;
        sqlx::query("DELETE FROM run_evaluations WHERE run_id=$1")
            .bind(run)
            .execute(&mut *tx)
            .await
            .unwrap();
        notice_history::finalize(&mut tx, d.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(d.status().await, current::Status::Pending(id));
        assert_eq!(d.ready(id).await.values()[0], Some(50.0));
    }
    d.close().await;
}

#[tokio::test]
async fn no_matching_pass_is_ready_only_after_every_key_is_scanned() {
    let mut d = Data::new().await;
    let ids = d.append(257, 50.0).await;
    for chunk in ids.chunks(64) {
        let mut tx = locked(&d.f, &[d.owner]).await;
        sqlx::query("UPDATE runs SET verified=false WHERE id=ANY($1)")
            .bind(chunk)
            .execute(&mut *tx)
            .await
            .unwrap();
        notice_history::finalize(&mut tx, d.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    let id = d.checkpoint().await;
    d.page(id).await;
    assert_eq!(d.status().await, current::Status::Pending(id));
    d.page(id).await;
    assert_eq!(d.status().await, current::Status::Ready(Best::default()));
    d.close().await;
}

#[tokio::test]
async fn source_report_removal_and_restoration_each_invalidate_ready_evidence() {
    let mut d = Data::new().await;
    let run = d.append(1, 50.0).await[0];
    let id = d.checkpoint().await;
    d.ready(id).await;
    for (report, expected) in [
        (json!(null), None),
        (
            json!({"pass":true,"costUsdMonth":20,"p99Ms":10,"parts":2}),
            Some(20.0),
        ),
    ] {
        let mut tx = locked(&d.f, &[d.owner]).await;
        sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
            .bind(run)
            .bind(report)
            .execute(&mut *tx)
            .await
            .unwrap();
        notice_history::finalize(&mut tx, d.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(d.status().await, current::Status::Pending(id));
        assert_eq!(d.ready(id).await.values()[0], expected);
    }
    d.close().await;
}

#[tokio::test]
async fn current_requests_reject_unaccepted_writes_and_writes_after_final_acceptance() {
    let mut d = Data::new().await;
    let run = d.append(1, 50.0).await[0];
    let id = d.checkpoint().await;
    d.ready(id).await;
    let before = d.row(id).await;
    for finalized in [false, true] {
        let mut tx = locked(&d.f, &[d.owner]).await;
        sqlx::query("UPDATE runs SET report='null' WHERE id=$1")
            .bind(run)
            .execute(&mut *tx)
            .await
            .unwrap();
        if finalized {
            notice_history::finalize(&mut tx, d.f.clock.now())
                .await
                .unwrap();
        }
        assert!(
            current::request(&mut tx, d.owner, &d.target(), d.f.clock.now())
                .await
                .is_err()
        );
        tx.rollback().await.unwrap();
        assert_eq!(d.row(id).await, before);
        assert_eq!(d.ready(id).await.values()[0], Some(50.0));
    }
    d.close().await;
}

#[tokio::test]
async fn refresh_waits_for_owner_acceptance_then_restarts_at_its_new_boundary() {
    let mut d = Data::new().await;
    let run = d.append(300, 50.0).await[0];
    let id = d.checkpoint().await;
    d.page(id).await;
    let before = d.row(id).await;
    let job = d.job(id).await;
    let mut writer = locked(&d.f, &[d.owner]).await;
    sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
        .bind(run)
        .bind(json!({"pass":true,"costUsdMonth":2,"p99Ms":20,"parts":3}))
        .execute(&mut *writer)
        .await
        .unwrap();
    notice_history::finalize(&mut writer, d.f.clock.now())
        .await
        .unwrap();
    let worker = d.pack.worker(&d.f);
    let refresh = tokio::spawn(async move { worker.dispatch(&job).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query='SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE')")
                .fetch_one(&d.f.worker.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.expect("refresh did not wait on the real owner lock");
    writer.commit().await.unwrap();
    refresh.await.unwrap().unwrap();
    let after = d.row(id).await;
    assert_ne!(before["scan_token"], after["scan_token"]);
    assert_eq!(after["page_no"], 0);
    assert!(after["boundary"].as_i64().unwrap() > before["boundary"].as_i64().unwrap());
    assert_eq!(d.ready(id).await.runs()[0], Some(run));
    assert_eq!(d.ready(id).await.values()[0], Some(2.0));
    d.close().await;
}
