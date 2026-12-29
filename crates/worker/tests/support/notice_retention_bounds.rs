//! Dense prior-state SQL fixtures. These tests do not claim gameplay proof.
use super::friend_digest::claim;
use super::notice_history::{account, locked};
use super::*;
use cogore_db::notice_history::{self, batch::Purpose, digest, retention};

struct Dense {
    f: Fixture,
    owner: Uuid,
    recipient: Uuid,
    at: time::OffsetDateTime,
    lease: digest::Lease,
    sweep: digest::CleanupSweep,
}
impl Dense {
    async fn new() -> Self {
        let f = Fixture::at_version(Some(202610030029)).await;
        let owner = account(&f).await;
        let recipient = account(&f).await;
        let at = f.clock.now() - Duration::days(200);
        // Old scalar runs are loaded before guarded projection migrations.
        sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) SELECT lpad(to_hex(n),32,'0')::uuid,$1,'signal-01','practice','retention-plan','{}','1','1.0.0','old-pack','null','null',0,false,1,$2 FROM generate_series(0,9999) n")
            .bind(owner).bind(at).execute(&f.worker.pool).await.unwrap();
        cogore_db::migrate(&f.worker.pool).await.unwrap();
        // Materialize history through the real acceptance fence. A source
        // cannot cite a made-up revision, even in this scalar SQL fixture.
        for start in (0..10000_u128).step_by(64) {
            let mut tx = locked(&f, &[owner]).await;
            sqlx::query("UPDATE runs SET seed='2' WHERE user_id=$1 AND id>=$2 AND id<$3")
                .bind(owner)
                .bind(Uuid::from_u128(start))
                .bind(Uuid::from_u128((start + 64).min(10000)))
                .execute(&mut *tx)
                .await
                .unwrap();
            assert!(
                notice_history::finalize(&mut tx, at)
                    .await
                    .unwrap()
                    .is_some()
            );
            tx.commit().await.unwrap();
        }
        // Explicit terminal outboxes and decisions exercise access and delete
        // bounds. No report, history or current checkpoint is fabricated.
        sqlx::query("INSERT INTO notice_record_sources(source_run_id,user_id,acceptance_revision,before_revision,visibility_epoch,source_eligible,level_ref,seed,sim_version,content_version,accepted_at,phase) SELECT r.id,r.user_id,o.final_revision,o.final_revision-1,0,false,r.level_ref,r.seed,r.sim_version,r.content_version,r.created_at,'skipped' FROM runs r JOIN notice_run_origins o ON o.run_id=r.id WHERE r.user_id=$1")
            .bind(owner).execute(&f.worker.pool).await.unwrap();
        sqlx::query("INSERT INTO notice_record_decisions(source_run_id,recipient_id,purpose,generation,bucket,before_revision,result,reason) SELECT source_run_id,$1,'friendDigest',0,$2,0,'skipped','expired' FROM notice_record_sources WHERE user_id=$3")
            .bind(recipient).bind(at.date()).bind(owner).execute(&f.worker.pool).await.unwrap();
        sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) SELECT $1,'friendDigest',$2::date-10000+n,0,$3,'skipped' FROM generate_series(0,9999) n")
            .bind(owner).bind(at.date()).bind(at).execute(&f.worker.pool).await.unwrap();
        for table in [
            "notice_record_sources",
            "notice_record_decisions",
            "notice_record_batches",
            "notice_record_refs",
            "friend_digest_selection",
            "retention_notices",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(format!("ANALYZE {table}")))
                .execute(&f.worker.pool)
                .await
                .unwrap();
        }
        let id = f
            .enqueue(
                "notice.retention",
                json!({"phase":"weeks","sweepDay":f.clock.now().date().to_string(),"after":null}),
            )
            .await;
        let job = claim(&f, id).await;
        let sweep = digest::CleanupSweep::checked(f.clock.now().date(), f.clock.now()).unwrap();
        Self {
            f,
            owner,
            recipient,
            at,
            lease: digest::Lease {
                id,
                token: job.lease,
            },
            sweep,
        }
    }
}
fn plan_count(plan: &serde_json::Value, key: &str, optional: bool) -> u64 {
    let Some(value) = plan.get(key) else {
        assert!(optional, "Missing executed plan field: {key}");
        return 0;
    };
    let value = value.as_f64().expect("Executed plan count must be numeric");
    assert!(value.is_finite() && value >= 0.0 && value < u64::MAX as f64);
    // PostgreSQL can report an average per loop. Round up to avoid an undercount.
    value.ceil() as u64
}
fn examined(plan: &serde_json::Value) -> u64 {
    let own = if plan.get("Relation Name").is_some() {
        (plan_count(plan, "Actual Rows", false)
            + plan_count(plan, "Rows Removed by Filter", true)
            + plan_count(plan, "Rows Removed by Index Recheck", true))
        .checked_mul(plan_count(plan, "Actual Loops", false))
        .expect("Executed plan work overflow")
    } else {
        0
    };
    own + plan["Plans"]
        .as_array()
        .map_or(0, |plans| plans.iter().map(examined).sum())
}
fn checked_sql(sql: &str) -> sqlx::AssertSqlSafe<String> {
    let source = include_str!("../../../db/src/notice_history/retention.rs");
    assert!(source.contains(sql), "Plan must use the exact helper SQL");
    sqlx::AssertSqlSafe(format!("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) {sql}"))
}
fn bound(plan: &serde_json::Value, max: u64, label: &str) {
    let n = examined(&plan[0]["Plan"]);
    assert!(n <= max, "{label} examined {n}, above {max}: {plan}");
    eprintln!("Notice retention exact plan {label}: {plan}");
}
async fn mode(c: &mut sqlx::PgConnection, generic: bool) {
    notice_history::bounds(c).await.unwrap();
    sqlx::query(if generic {
        "SET LOCAL plan_cache_mode='force_generic_plan'"
    } else {
        "SET LOCAL plan_cache_mode='force_custom_plan'"
    })
    .execute(c)
    .await
    .unwrap();
}
#[tokio::test]
async fn dense_raw_pages_use_exact_first_and_late_cursor_sql_under_both_plan_modes() {
    let d = Dense::new().await;
    let cutoff = d.sweep.cutoff(d.f.clock.now()).unwrap();
    for generic in [false, true] {
        let mut tx = d.f.worker.pool.begin().await.unwrap();
        mode(&mut tx, generic).await;
        let plan:serde_json::Value=sqlx::query_scalar(checked_sql("SELECT bucket,user_id,purpose FROM notice_record_batches WHERE bucket<$1 ORDER BY bucket,user_id,purpose LIMIT 65")).bind(cutoff).fetch_one(&mut *tx).await.unwrap();
        bound(&plan, 65, "batch-first");
        let plan:serde_json::Value=sqlx::query_scalar(checked_sql("SELECT bucket,source_run_id,recipient_id,purpose FROM notice_record_decisions WHERE bucket<$1 ORDER BY bucket,source_run_id,recipient_id,purpose LIMIT 33")).bind(cutoff).fetch_one(&mut *tx).await.unwrap();
        bound(&plan, 33, "decision-first");
        let plan:serde_json::Value=sqlx::query_scalar(checked_sql("SELECT accepted_at,source_run_id,user_id FROM notice_record_sources WHERE accepted_at<=$1 ORDER BY accepted_at,source_run_id LIMIT 65")).bind(cutoff.midnight().assume_utc()).fetch_one(&mut *tx).await.unwrap();
        bound(&plan, 65, "source-first");
        for offset in [0_u128, 9900] {
            let key = Uuid::from_u128(offset);
            let bucket = d.at.date() - Duration::days(10000 - offset as i64);
            let plan:serde_json::Value=sqlx::query_scalar(checked_sql("SELECT bucket,user_id,purpose FROM notice_record_batches WHERE bucket<$1 AND (bucket,user_id,purpose)>($2,$3,$4) ORDER BY bucket,user_id,purpose LIMIT 65")).bind(cutoff).bind(bucket).bind(d.owner).bind("friendDigest").fetch_one(&mut *tx).await.unwrap();
            bound(&plan, 65, "batch-cursor");
            let plan:serde_json::Value=sqlx::query_scalar(checked_sql("SELECT bucket,source_run_id,recipient_id,purpose FROM notice_record_decisions WHERE bucket<$1 AND (bucket,source_run_id,recipient_id,purpose)>($2,$3,$4,$5) ORDER BY bucket,source_run_id,recipient_id,purpose LIMIT 33")).bind(cutoff).bind(d.at.date()).bind(key).bind(d.recipient).bind("friendDigest").fetch_one(&mut *tx).await.unwrap();
            bound(&plan, 33, "decision-cursor");
            let plan:serde_json::Value=sqlx::query_scalar(checked_sql("SELECT accepted_at,source_run_id,user_id FROM notice_record_sources WHERE accepted_at<=$1 AND (accepted_at,source_run_id)>($2,$3) ORDER BY accepted_at,source_run_id LIMIT 65")).bind(cutoff.midnight().assume_utc()).bind(d.at).bind(key).fetch_one(&mut *tx).await.unwrap();
            bound(&plan, 65, "source-cursor");
        }
        tx.rollback().await.unwrap();
    }
    // No supplied nil cursor may remove the first nil source from a first page.
    let p = retention::source_page(
        &mut d.f.worker.pool.acquire().await.unwrap(),
        d.sweep,
        d.f.clock.now(),
        None,
    )
    .await
    .unwrap();
    assert_eq!(p.len(), 64);
    assert_eq!(p.after().unwrap().source, Uuid::from_u128(63));
    d.f.close().await;
}
async fn work(c: &mut sqlx::PgConnection) -> (i64, i64) {
    sqlx::query_as("SELECT COALESCE(sum(seq_tup_read+idx_tup_fetch),0)::bigint,COALESCE(sum(n_tup_del),0)::bigint FROM pg_stat_xact_user_tables WHERE relname IN ('notice_record_sources','notice_record_decisions','notice_record_batches','notice_record_refs','friend_digest_selection','retention_notices')").fetch_one(c).await.unwrap()
}
#[tokio::test]
async fn exact_cleanup_helpers_bound_dense_reads_and_delete_only_page_keys() {
    let d = Dense::new().await;
    for generic in [false, true] {
        for offset in [None, Some(9900_u128)] {
            let mut tx = locked(&d.f, &[d.owner, d.recipient]).await;
            mode(&mut tx, generic).await;
            let now = d.f.clock.now();
            let batches = retention::batch_page(
                &mut tx,
                d.sweep,
                now,
                offset.map(|n| retention::BatchKey {
                    bucket: d.at.date() - Duration::days(10000 - n as i64),
                    owner: d.owner,
                    purpose: Purpose::Digest,
                }),
            )
            .await
            .unwrap();
            let first = retention::decision_page(
                &mut tx,
                d.sweep,
                now,
                offset.map(|n| retention::DecisionKey {
                    bucket: d.at.date(),
                    source: Uuid::from_u128(n),
                    recipient: d.recipient,
                    purpose: Purpose::Digest,
                }),
            )
            .await
            .unwrap();
            let second = retention::decision_page(&mut tx, d.sweep, now, first.after())
                .await
                .unwrap();
            let sources = retention::source_page(
                &mut tx,
                d.sweep,
                now,
                offset.map(|n| retention::SourceKey {
                    accepted: d.at,
                    source: Uuid::from_u128(n),
                }),
            )
            .await
            .unwrap();
            let before = work(&mut tx).await;
            assert_eq!(
                retention::prune_batches(&mut tx, &batches, d.sweep, d.lease, &|| now)
                    .await
                    .unwrap()
                    .parents,
                64
            );
            assert_eq!(
                retention::prune_decisions(&mut tx, &first, d.sweep, d.lease, &|| now)
                    .await
                    .unwrap()
                    .decisions,
                32
            );
            assert_eq!(
                retention::prune_decisions(&mut tx, &second, d.sweep, d.lease, &|| now)
                    .await
                    .unwrap()
                    .decisions,
                32
            );
            assert_eq!(
                retention::prune_sources(&mut tx, &sources, d.sweep, d.lease, &|| now)
                    .await
                    .unwrap()
                    .parents,
                64
            );
            let after = work(&mut tx).await;
            assert_eq!(after.1 - before.1, 192);
            assert!(
                after.0 - before.0 <= 2048,
                "bounded page read work exceeded: {before:?} -> {after:?}"
            );
            eprintln!(
                "Notice retention helper work generic={generic} offset={offset:?}: {before:?} -> {after:?}"
            );
            tx.rollback().await.unwrap();
        }
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_record_sources")
        .fetch_one(&d.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(rows, 10000, "all measured deletes rolled back");
    d.f.close().await;
}
