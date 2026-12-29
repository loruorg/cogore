//! Real worker jobs over exact local scalar history. These tests prove paging,
//! locks and notice selection; normal HTTP/browser tests prove gameplay input.
use super::leaderboards::PackFile;
use super::notice_history::{account, locked};
use super::*;
use cogore_db::notice_history;
use cogore_worker::Job;

pub(super) struct Data {
    pub(super) f: Fixture,
    pub(super) pack: PackFile,
    pub(super) worker: Worker,
    pub(super) peer: Uuid,
    unrelated: Uuid,
    pub(super) recipients: Vec<Uuid>,
    pub(super) source: Uuid,
}
impl Data {
    pub(super) async fn new(rows: usize, count: usize) -> Self {
        Self::scenario(
            rows,
            count,
            Some([100.0, 20.0, 3.0]),
            [40.0, 20.0, 3.0],
            [80.0, 20.0, 3.0],
        )
        .await
    }
    pub(super) async fn scenario(
        rows: usize,
        count: usize,
        previous: Option<[f64; 3]>,
        current: [f64; 3],
        target: [f64; 3],
    ) -> Self {
        let f = Fixture::new().await;
        // New worker scenarios start after the real database policy time.
        // Earlier scalar history tests keep their separate fixed old boundary.
        let database_time: time::OffsetDateTime = sqlx::query_scalar(
            "SELECT GREATEST(clock_timestamp(),(SELECT activated_at FROM duel_reward_policy WHERE singleton))",
        ).fetch_one(&f.worker.pool).await.unwrap();
        let start = database_time
            .max(f.clock.now())
            .date()
            .next_day()
            .unwrap()
            .with_hms(0, 0, 0)
            .unwrap()
            .assume_utc();
        f.clock.advance((start - f.clock.now()).whole_seconds());
        let pack = PackFile::new("notice-record-test");
        let worker = pack.worker(&f);
        worker.set_leaderboard_source_version().await.unwrap();
        let peer = account(&f).await;
        let mut recipients = vec![];
        for _ in 0..count {
            let user = account(&f).await;
            sqlx::query("UPDATE users SET prefs=jsonb_build_object('friendRecordNotices',true,'friendRecordDigest',true) WHERE id=$1")
                .bind(user).execute(&f.worker.pool).await.unwrap();
            let mut tx = locked(&f, &[peer, user]).await;
            notice_history::accept_friendship(&mut tx, peer, user, f.clock.now())
                .await
                .unwrap();
            notice_history::finalize(&mut tx, f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
            append_metrics(&f, &pack, user, rows, target).await;
            recipients.push(user);
        }
        let unrelated = account(&f).await;
        sqlx::query("UPDATE users SET prefs=jsonb_build_object('friendRecordNotices',true,'friendRecordDigest',true) WHERE id=$1")
            .bind(unrelated).execute(&f.worker.pool).await.unwrap();
        append_metrics(&f, &pack, unrelated, 1, target).await;
        if let Some(previous) = previous {
            append_metrics(&f, &pack, peer, 1, previous).await;
        }
        let source = append_metrics(&f, &pack, peer, 1, current).await[0];
        recipients.sort_unstable();
        Self {
            f,
            pack,
            worker,
            peer,
            unrelated,
            recipients,
            source,
        }
    }
    async fn one(&self) -> Job {
        // Select only this source's job. Earlier fixture passes have their own
        // durable jobs; this test does not confuse them with the source under test.
        let mut tx = self.f.worker.pool.begin().await.unwrap();
        let row=sqlx::query("SELECT id,payload FROM jobs WHERE kind='notice.record.source' AND payload->>'runId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1 FOR UPDATE")
            .bind(self.source.to_string()).fetch_one(&mut *tx).await.unwrap();
        let id: Uuid = row.get("id");
        let lease = Uuid::now_v7();
        sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1")
            .bind(id).bind(lease).bind(self.f.clock.now()+Duration::seconds(60)).execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        Job {
            id,
            kind: "notice.record.source".into(),
            payload: row.get("payload"),
            lease,
            attempt: 1,
            max_attempts: 4,
        }
    }
    async fn page(&self) {
        let job = self.one().await;
        self.worker.dispatch(&job).await.unwrap();
        self.worker.finish(&job, Ok(())).await.unwrap();
    }
    pub(super) async fn finish(&self) {
        for _ in 0..20 {
            let phase: String = sqlx::query_scalar(
                "SELECT phase FROM notice_record_sources WHERE source_run_id=$1",
            )
            .bind(self.source)
            .fetch_one(&self.f.worker.pool)
            .await
            .unwrap();
            if phase == "done" || phase == "skipped" {
                return;
            }
            self.page().await;
        }
        panic!("bounded source did not finish");
    }
    async fn count(&self, purpose: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM notice_record_refs WHERE source_run_id=$1 AND purpose=$2",
        )
        .bind(self.source)
        .bind(purpose)
        .fetch_one(&self.f.worker.pool)
        .await
        .unwrap()
    }
}
pub(super) async fn append_metrics(
    f: &Fixture,
    pack: &PackFile,
    user: Uuid,
    count: usize,
    values: [f64; 3],
) -> Vec<Uuid> {
    let mut ids = vec![];
    for chunk in (0..count).collect::<Vec<_>>().chunks(64) {
        let mut tx = locked(f, &[user]).await;
        for _ in chunk {
            let id = Uuid::now_v7();
            let report =
                json!({"pass":true,"costUsdMonth":values[0],"p99Ms":values[1],"parts":values[2]});
            sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','history-fixture','{}',$3,$4,$5,$6,'null',0,true,1,$7)")
                .bind(id).bind(user).bind(pack.pack.levels["signal-01"].spec.seed.to_string()).bind(&pack.pack.sim_version)
                .bind(&pack.pack.content_version).bind(report).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
            ids.push(id);
        }
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    ids
}
#[tokio::test]
async fn late_friendships_advance_one_raw_candidate_per_job() {
    let d = Data::new(1, 0).await;
    let mut late = vec![];
    for _ in 0..3 {
        let user = account(&d.f).await;
        let mut tx = locked(&d.f, &[d.peer, user]).await;
        notice_history::accept_friendship(&mut tx, d.peer, user, d.f.clock.now())
            .await
            .unwrap();
        notice_history::finalize(&mut tx, d.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        late.push(user);
    }
    late.sort_unstable();
    d.page().await;
    for expected in late {
        d.page().await;
        let row = sqlx::query("SELECT phase,friend_cursor,recipient_id FROM notice_record_sources WHERE source_run_id=$1")
            .bind(d.source).fetch_one(&d.f.worker.pool).await.unwrap();
        assert_eq!(row.get::<String, _>("phase"), "friends");
        assert_eq!(row.get::<Option<Uuid>, _>("friend_cursor"), Some(expected));
        assert_eq!(row.get::<Option<Uuid>, _>("recipient_id"), None);
    }
    d.page().await;
    let phase: String =
        sqlx::query_scalar("SELECT phase FROM notice_record_sources WHERE source_run_id=$1")
            .bind(d.source)
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(phase, "done");
    assert_eq!(d.count("friendRecordNotices").await, 0);
    assert_eq!(d.count("friendDigest").await, 0);
    d.f.close().await;
}

#[tokio::test]
async fn recipient_two_pages_and_next_friend_survive_restart_with_independent_consent() {
    let mut d = Data::new(260, 2).await;
    d.page().await; // complete source minima
    d.page().await; // first recipient's first256 rows
    let pin: Uuid =
        sqlx::query_scalar("SELECT recipient_id FROM notice_record_sources WHERE source_run_id=$1")
            .bind(d.source)
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(pin, d.recipients[0]);
    let mut tx = locked(&d.f, &[pin]).await;
    sqlx::query(
        "UPDATE users SET prefs=jsonb_set(prefs,'{friendRecordNotices}','false') WHERE id=$1",
    )
    .bind(pin)
    .execute(&mut *tx)
    .await
    .unwrap();
    cogore_auth::notices::advance(
        &mut tx,
        pin,
        cogore_auth::notices::Purpose::FriendRecordNotices,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    // A fresh worker has no in-memory page or recipient accumulator.
    d.worker = d.pack.worker(&d.f);
    d.finish().await;
    assert_eq!(d.count("friendRecordNotices").await, 1);
    assert_eq!(d.count("friendDigest").await, 2);
    let decisions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notice_record_decisions WHERE source_run_id=$1")
            .bind(d.source)
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(decisions, 4);
    d.f.close().await;
}
#[tokio::test]
async fn delayed_first_fanout_cannot_reuse_visibility_or_relationship_identity() {
    for change in ["visibility", "readd", "new"] {
        let d = Data::new(1, 1).await;
        let recipient = d.recipients[0];
        let mut tx = locked(&d.f, &[d.peer, recipient]).await;
        if change == "visibility" {
            sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
                .bind(d.peer)
                .execute(&mut *tx)
                .await
                .unwrap();
            sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
                .bind(d.peer)
                .execute(&mut *tx)
                .await
                .unwrap();
        } else {
            notice_history::remove_friendship(&mut tx, d.peer, recipient)
                .await
                .unwrap();
            notice_history::accept_friendship(&mut tx, d.peer, recipient, d.f.clock.now())
                .await
                .unwrap();
            notice_history::finalize(&mut tx, d.f.clock.now())
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        if change == "new" {
            let new = d.unrelated;
            let mut tx = locked(&d.f, &[d.peer, new]).await;
            notice_history::accept_friendship(&mut tx, d.peer, new, d.f.clock.now())
                .await
                .unwrap();
            notice_history::finalize(&mut tx, d.f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
        d.finish().await;
        assert_eq!(d.count("friendRecordNotices").await, 0);
        assert_eq!(d.count("friendDigest").await, 0);
        d.f.close().await;
    }
}

#[tokio::test]
async fn lost_lease_and_midnight_wait_rollback_the_whole_page() {
    for cross_midnight in [false, true] {
        let d = Data::new(1, 1).await;
        if cross_midnight {
            let now = d.f.clock.now();
            let next = now
                .date()
                .next_day()
                .unwrap()
                .with_hms(0, 0, 0)
                .unwrap()
                .assume_utc();
            d.f.clock.advance((next - now).whole_seconds() - 1);
        }
        let job = d.one().await;
        let mut guard = d.f.worker.pool.begin().await.unwrap();
        let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *guard)
            .await
            .unwrap();
        sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
            .bind(job.id)
            .fetch_one(&mut *guard)
            .await
            .unwrap();
        let id = job.id;
        let worker = d.worker.clone();
        let pending = tokio::spawn(async move { worker.dispatch(&job).await });
        tokio::time::timeout(std::time::Duration::from_secs(1),async {
            loop {
                let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))")
                    .bind(blocker).fetch_one(&d.f.worker.pool).await.unwrap();
                if waiting {break;}
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        }).await.unwrap();
        if cross_midnight {
            d.f.clock.advance(1);
        } else {
            sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
                .bind(id)
                .bind(Uuid::now_v7())
                .execute(&mut *guard)
                .await
                .unwrap();
        }
        guard.commit().await.unwrap();
        let result = pending.await.unwrap();
        if cross_midnight {
            assert!(matches!(result, Err(JobError::Continue)));
        } else {
            assert!(matches!(result, Err(JobError::LeaseLost)));
        }
        let row = sqlx::query(
            "SELECT phase,source_cursor FROM notice_record_sources WHERE source_run_id=$1",
        )
        .bind(d.source)
        .fetch_one(&d.f.worker.pool)
        .await
        .unwrap();
        assert_eq!(row.get::<String, _>("phase"), "source");
        assert!(row.get::<Option<Uuid>, _>("source_cursor").is_none());
        assert_eq!(d.count("friendRecordNotices").await, 0);
        let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
            .bind(format!("notice.record.source:continue:{id}"))
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
        assert_eq!(jobs, 0);
        d.f.close().await;
    }
}
#[tokio::test]
async fn source_retry_does_not_repeat_a_page_or_a_decision() {
    let d = Data::new(1, 1).await;
    let job = d.one().await;
    d.worker.dispatch(&job).await.unwrap();
    let before: serde_json::Value = sqlx::query_scalar(
        "SELECT to_jsonb(s) FROM notice_record_sources s WHERE source_run_id=$1",
    )
    .bind(d.source)
    .fetch_one(&d.f.worker.pool)
    .await
    .unwrap();
    // Re-enter after a simulated crash before finish. The continuation is the
    // only page which can advance; this lease must not execute a second page.
    d.worker.dispatch(&job).await.unwrap();
    let after: serde_json::Value = sqlx::query_scalar(
        "SELECT to_jsonb(s) FROM notice_record_sources s WHERE source_run_id=$1",
    )
    .bind(d.source)
    .fetch_one(&d.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(before, after);
    d.worker.finish(&job, Ok(())).await.unwrap();
    d.finish().await;
    assert_eq!(d.count("friendRecordNotices").await, 1);
    assert_eq!(d.count("friendDigest").await, 1);
    let decisions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notice_record_decisions WHERE source_run_id=$1")
            .bind(d.source)
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(decisions, 2);
    d.f.close().await;
}

#[tokio::test]
async fn changed_source_metrics_or_active_version_end_without_a_reference() {
    for change in ["metrics", "verified", "version"] {
        let d = Data::new(1, 1).await;
        let mut tx = locked(&d.f, &[d.peer]).await;
        match change {
            "metrics" => {
                sqlx::query(
                    "UPDATE runs SET report=jsonb_set(report,'{costUsdMonth}','39') WHERE id=$1",
                )
                .bind(d.source)
                .execute(&mut *tx)
                .await
                .unwrap();
            }
            "verified" => {
                sqlx::query("UPDATE runs SET verified=false WHERE id=$1")
                    .bind(d.source)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            _ => {
                sqlx::query("UPDATE feature_flags SET value='\"different-pack\"'::jsonb WHERE key='leaderboard.source_version'")
                .execute(&mut *tx).await.unwrap();
            }
        }
        notice_history::finalize(&mut tx, d.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        d.finish().await;
        let phase: String =
            sqlx::query_scalar("SELECT phase FROM notice_record_sources WHERE source_run_id=$1")
                .bind(d.source)
                .fetch_one(&d.f.worker.pool)
                .await
                .unwrap();
        assert_eq!(phase, "skipped");
        assert_eq!(d.count("friendRecordNotices").await, 0);
        d.f.close().await;
    }
}

#[tokio::test]
async fn first_pass_ties_prior_lead_and_missing_target_do_not_make_record_refs() {
    for (rows, previous, current, target) in [
        (1, None, [40.0, 10.0, 1.0], [80.0, 20.0, 3.0]),
        (
            1,
            Some([100.0, 30.0, 4.0]),
            [80.0, 20.0, 3.0],
            [80.0, 20.0, 3.0],
        ),
        (
            1,
            Some([70.0, 15.0, 2.0]),
            [40.0, 10.0, 1.0],
            [80.0, 20.0, 3.0],
        ),
        (
            0,
            Some([100.0, 30.0, 4.0]),
            [40.0, 10.0, 1.0],
            [80.0, 20.0, 3.0],
        ),
    ] {
        let d = Data::scenario(rows, 1, previous, current, target).await;
        d.finish().await;
        assert_eq!(d.count("friendRecordNotices").await, 0);
        assert_eq!(d.count("friendDigest").await, 0);
        d.f.close().await;
    }
}

#[tokio::test]
async fn all_three_metrics_keep_one_exact_reference_per_independent_purpose() {
    let d = Data::scenario(
        1,
        1,
        Some([100.0, 30.0, 4.0]),
        [40.0, 10.0, 1.0],
        [80.0, 20.0, 3.0],
    )
    .await;
    d.finish().await;
    assert_eq!(d.count("friendRecordNotices").await, 1);
    assert_eq!(d.count("friendDigest").await, 1);
    let rows = sqlx::query("SELECT metrics,source_cost::float8 AS new_cost,source_p99::float8 AS new_p99,source_parts::bigint AS new_parts,old_cost::float8,old_p99::float8,old_parts::bigint,target_cost::float8,target_p99::float8,target_parts::bigint,old_cost_run,old_p99_run,old_parts_run,target_cost_run,target_p99_run,target_parts_run FROM notice_record_refs WHERE source_run_id=$1 ORDER BY purpose")
        .bind(d.source).fetch_all(&d.f.worker.pool).await.unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(row.get::<i16, _>("metrics"), 7);
        for (prefix, expected) in [
            ("new", [40.0, 10.0, 1.0]),
            ("old", [100.0, 30.0, 4.0]),
            ("target", [80.0, 20.0, 3.0]),
        ] {
            assert_eq!(
                row.get::<f64, _>(format!("{prefix}_cost").as_str()),
                expected[0]
            );
            assert_eq!(
                row.get::<f64, _>(format!("{prefix}_p99").as_str()),
                expected[1]
            );
            assert_eq!(
                row.get::<i64, _>(format!("{prefix}_parts").as_str()) as f64,
                expected[2]
            );
        }
        for prefix in ["old", "target"] {
            let run: Uuid = row.get(format!("{prefix}_cost_run").as_str());
            assert_eq!(
                row.get::<Uuid, _>(format!("{prefix}_p99_run").as_str()),
                run
            );
            assert_eq!(
                row.get::<Uuid, _>(format!("{prefix}_parts_run").as_str()),
                run
            );
            assert_ne!(run, d.source);
        }
    }
    // Source jobs only fill private batches. A daily seal or weekly sender
    // must perform its own final checks before it makes any visible delivery.
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM retention_notices")
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM friend_digest_attempts")
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap(),
        0
    );
    d.f.close().await;
}

#[tokio::test]
async fn each_purpose_is_off_or_enabled_without_changing_the_other() {
    for (record, digest) in [(false, false), (true, false), (false, true)] {
        let d = Data::new(1, 1).await;
        let recipient = d.recipients[0];
        let mut tx = locked(&d.f, &[recipient]).await;
        sqlx::query("UPDATE users SET prefs=jsonb_build_object('friendRecordNotices',$2::bool,'friendRecordDigest',$3::bool) WHERE id=$1")
            .bind(recipient).bind(record).bind(digest).execute(&mut *tx).await.unwrap();
        for (enabled, purpose) in [
            (record, cogore_auth::notices::Purpose::FriendRecordNotices),
            (digest, cogore_auth::notices::Purpose::FriendDigest),
        ] {
            if !enabled {
                cogore_auth::notices::advance(&mut tx, recipient, purpose)
                    .await
                    .unwrap();
            }
        }
        tx.commit().await.unwrap();
        d.finish().await;
        assert_eq!(d.count("friendRecordNotices").await, i64::from(record));
        assert_eq!(d.count("friendDigest").await, i64::from(digest));
        let email: Option<String> = sqlx::query_scalar("SELECT email::text FROM users WHERE id=$1")
            .bind(recipient)
            .fetch_one(&d.f.worker.pool)
            .await
            .unwrap();
        assert!(email.is_none());
        d.f.close().await;
    }
}
