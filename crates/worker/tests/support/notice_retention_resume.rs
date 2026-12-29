//! Real accepted scalar writes and worker pages. No delivery or gameplay claim.
use super::friend_digest::{Case, claim};
use super::notice_history::locked;
use super::record_notices::{Data, append_metrics};
use super::*;
use cogore_db::notice_history::{self, Best, Target, current};
use serde_json::Value;

pub(super) async fn protected(f: &Fixture) -> Value {
    let mut result = serde_json::Map::new();
    for table in [
        "notice_run_history",
        "notice_evaluation_history",
        "notice_run_origins",
        "notice_evaluation_origins",
        "notice_run_pending",
        "notice_evaluation_pending",
        "notice_friendship_pending",
        "friendship_incarnations",
        "retention_notice_state",
        "notice_current_checkpoints",
        "notice_acceptance_clock",
    ] {
        let rows: Value = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text),'[]'::jsonb) FROM {table} t"
        ))).fetch_one(&f.worker.pool).await.unwrap();
        result.insert(table.into(), rows);
    }
    Value::Object(result)
}

async fn source(d: &Data) -> Value {
    sqlx::query_scalar("SELECT to_jsonb(s) FROM notice_record_sources s WHERE source_run_id=$1")
        .bind(d.source)
        .fetch_one(&d.f.worker.pool)
        .await
        .unwrap()
}

/// Run the real daily chain, including each continuation and the done marker.
/// The caller can require unchanged private evidence after every page.
pub(super) async fn sweep(f: &Fixture, worker: &Worker, held: Option<&Value>) {
    worker.schedule_notice_retention().await.unwrap();
    worker.schedule_notice_retention().await.unwrap();
    let key = format!("notice.retention:{}", f.clock.now().date());
    let (mut id, count): (Uuid, i64) =
        sqlx::query_as("SELECT id,count(*) OVER () FROM jobs WHERE dedupe_key=$1")
            .bind(key)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    let mut phases = Vec::<String>::new();
    for _ in 0..40 {
        let job = claim(f, id).await;
        let phase = job.payload["phase"].as_str().unwrap().to_owned();
        if phases.last() != Some(&phase) {
            phases.push(phase);
        }
        worker.dispatch(&job).await.unwrap();
        if let Some(held) = held {
            assert_eq!(protected(f).await, *held);
        }
        let next_key = format!("notice.retention:continue:{}", job.id);
        let row = sqlx::query("SELECT id,status,payload FROM jobs WHERE dedupe_key=$1")
            .bind(&next_key)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        let next: Uuid = row.get("id");
        let status: String = row.get("status");
        // A replay cannot process another page or add another continuation.
        worker.dispatch(&job).await.unwrap();
        let next_count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
            .bind(&next_key)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        assert_eq!(next_count, 1);
        worker.finish(&job, Ok(())).await.unwrap();
        if status == "done" {
            assert_eq!(phases, ["weeks", "batches", "decisions", "sources"]);
            assert_eq!(row.get::<Value, _>("payload")["phase"], "sources");
            return;
        }
        assert_eq!(status, "pending");
        id = next;
    }
    panic!("The retention chain exceeded its fixture bound");
}

async fn source_page(d: &Data) {
    let id: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.record.source' AND payload->>'runId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1")
        .bind(d.source.to_string()).fetch_one(&d.f.worker.pool).await.unwrap();
    let job = claim(&d.f, id).await;
    d.worker.dispatch(&job).await.unwrap();
    d.worker.finish(&job, Ok(())).await.unwrap();
}

async fn decisions(d: &Data) -> Vec<Value> {
    // Independent fixtures use different IDs. Replace only these two identity
    // fields with their exact fixture role. Keep every decision field.
    let rows: Vec<Value> = sqlx::query_scalar("SELECT to_jsonb(d) FROM notice_record_decisions d WHERE source_run_id=$1 ORDER BY recipient_id,purpose")
        .bind(d.source).fetch_all(&d.f.worker.pool).await.unwrap();
    rows.into_iter()
        .map(|mut row| {
            assert_eq!(row["source_run_id"], d.source.to_string());
            let recipient = Uuid::parse_str(row["recipient_id"].as_str().unwrap()).unwrap();
            let role = d.recipients.iter().position(|id| *id == recipient).unwrap();
            row["source_run_id"] = json!("source");
            row["recipient_id"] = json!(role);
            row
        })
        .collect()
}

async fn pending_control(expired: bool) {
    // source, friends without a pin, and second recipient with a saved page.
    for pages in [0, 1, 4] {
        let retained = Data::new(260, 2).await;
        let control = Data::new(260, 2).await;
        assert_eq!(retained.f.clock.now(), control.f.clock.now());
        for d in [&retained, &control] {
            for _ in 0..pages {
                source_page(d).await;
            }
            if expired {
                d.f.clock.advance(100 * 86400);
            }
        }
        let saved = source(&retained).await;
        assert_eq!(
            saved["phase"],
            if pages == 0 { "source" } else { "friends" }
        );
        if pages == 4 {
            assert!(!saved["recipient_cursor"].is_null());
            assert_eq!(saved["recipient_best"]["cost"], 80);
            assert_eq!(decisions(&retained).await.len(), 2);
        }
        let held = protected(&retained.f).await;
        sweep(&retained.f, &retained.worker, Some(&held)).await;
        assert_eq!(source(&retained).await, saved);
        assert_eq!(decisions(&retained).await, decisions(&control).await);
        retained.finish().await;
        control.finish().await;
        let actual = decisions(&retained).await;
        assert_eq!(actual, decisions(&control).await);
        assert_eq!(
            actual.len(),
            if expired {
                if pages == 4 { 2 } else { 0 }
            } else {
                4
            }
        );
        assert!(
            actual
                .iter()
                .all(|row| row["result"] == "selected" && row["reason"] == "crossed")
        );
        assert_eq!(
            source(&retained).await["phase"],
            if expired { "skipped" } else { "done" }
        );
        assert_eq!(protected(&retained.f).await, held);
        retained.f.close().await;
        control.f.close().await;
    }
}

#[tokio::test]
async fn pending_source_and_saved_recipient_resume_like_a_separate_control_database() {
    pending_control(false).await;
}

#[tokio::test]
async fn expired_pending_sources_keep_saved_decisions_and_match_a_separate_control_database() {
    pending_control(true).await;
}

async fn scan(c: &Case, boundary: i64) -> Best {
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    notice_history::bounds(&mut tx).await.unwrap();
    let mut after = None;
    let mut best = Best::default();
    for _ in 0..4 {
        let page = notice_history::scan_page(
            &mut tx,
            c.owner,
            boundary,
            after,
            Target {
                level: "signal-01",
                seed: &c.data.pack.pack.levels["signal-01"].spec.seed.to_string(),
                sim: &c.data.pack.pack.sim_version,
                content: &c.data.pack.pack.content_version,
            },
            best,
        )
        .await
        .unwrap();
        after = page.after;
        best = page.best;
        if page.done {
            tx.commit().await.unwrap();
            return best;
        }
    }
    panic!("The history scan exceeded its fixture bound");
}

async fn refresh(c: &Case, checkpoint: Uuid) {
    let id: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.current.refresh' AND payload->>'checkpointId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1")
        .bind(checkpoint.to_string()).fetch_one(&c.data.f.worker.pool).await.unwrap();
    let job = claim(&c.data.f, id).await;
    c.data.worker.dispatch(&job).await.unwrap();
    c.data.worker.finish(&job, Ok(())).await.unwrap();
}

#[tokio::test]
async fn corrected_deleted_and_evaluated_history_survives_each_phase_and_current_scan_resumes() {
    let c = Case::new().await;
    c.seal().await;
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
        .bind(c.owner)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    // Put changed evidence beyond the first saved 256-key page.
    append_metrics(&c.data.f, &c.data.pack, c.owner, 260, [90.0, 30.0, 4.0]).await;
    let ids = append_metrics(&c.data.f, &c.data.pack, c.owner, 5, [1.0, 1.0, 1.0]).await;
    let before: i64 = sqlx::query_scalar("SELECT revision FROM notice_acceptance_clock")
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    let old = scan(&c, before).await;
    assert_eq!(old.values(), [Some(1.0); 3]);
    assert_eq!(old.runs(), [Some(ids[0]); 3]);
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
        .bind(ids[0])
        .bind(json!({"pass":true,"costUsdMonth":9,"p99Ms":9,"parts":9}))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(ids[1])
        .execute(&mut *tx)
        .await
        .unwrap();
    for (id, status) in [(ids[2], "invalid"), (ids[3], "fail"), (ids[4], "pass")] {
        if status == "invalid" {
            sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,$2,$3,'invalid',NULL,NULL,'invalid_input',$4)")
                .bind(id).bind(&c.data.pack.pack.sim_version).bind(&c.data.pack.pack.content_version)
                .bind(c.data.f.clock.now()).execute(&mut *tx).await.unwrap();
        } else {
            sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,evaluated_at) VALUES($1,$2,$3,$4,$5,decode(repeat('01',32),'hex'),$6)")
                .bind(id).bind(&c.data.pack.pack.sim_version).bind(&c.data.pack.pack.content_version).bind(status)
                .bind(json!({"simVersion":c.data.pack.pack.sim_version,"pass":status=="pass","costUsdMonth":4,"p99Ms":5,"parts":2}))
                .bind(c.data.f.clock.now()).execute(&mut *tx).await.unwrap();
        }
    }
    let boundary = notice_history::finalize(&mut tx, c.data.f.clock.now())
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    let expected = scan(&c, boundary).await;
    assert_eq!(expected.values(), [Some(4.0), Some(5.0), Some(2.0)]);
    assert_eq!(expected.runs(), [Some(ids[4]); 3]);
    assert_eq!(scan(&c, before).await, old);
    let tombstones: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_run_history WHERE run_id=$1 AND (projection).report_state='deleted'")
        .bind(ids[1]).fetch_one(&c.data.f.worker.pool).await.unwrap();
    assert_eq!(tombstones, 1);
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    let current::Status::Pending(checkpoint) =
        current::request(&mut tx, c.owner, &c.target(), c.data.f.clock.now())
            .await
            .unwrap()
    else {
        panic!("A new scan must be pending")
    };
    tx.commit().await.unwrap();
    refresh(&c, checkpoint).await;
    let saved: Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE id=$1")
            .bind(checkpoint)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(saved["state"], "scanning");
    assert_eq!(saved["page_no"], 1);
    assert_eq!(saved["boundary"], boundary);
    let held = protected(&c.data.f).await;
    c.data.f.clock.advance(100 * 86400);
    sweep(&c.data.f, &c.data.worker, Some(&held)).await;
    // These rows existed before the sweep. All four real phases removed work.
    for sql in [
        "SELECT count(*) FROM friend_digest_attempts WHERE user_id=$1",
        "SELECT count(*) FROM notice_record_batches WHERE user_id=$1",
        "SELECT count(*) FROM notice_record_decisions WHERE recipient_id=$1",
        "SELECT count(*) FROM notice_record_sources WHERE source_run_id=$1",
    ] {
        let id = if sql.contains("source_run_id") {
            c.data.source
        } else {
            c.owner
        };
        let left: i64 = sqlx::query_scalar(sql)
            .bind(id)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
        assert_eq!(left, 0, "{sql}");
    }
    assert_eq!(scan(&c, before).await, old);
    assert_eq!(scan(&c, boundary).await, expected);
    refresh(&c, checkpoint).await;
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    assert_eq!(
        current::peek_ready(&mut tx, c.owner, &c.target())
            .await
            .unwrap(),
        Some(expected)
    );
    tx.commit().await.unwrap();
    let ready: Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE id=$1")
            .bind(checkpoint)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(ready["scan_token"], saved["scan_token"]);
    assert_eq!(ready["boundary"], saved["boundary"]);
    assert_eq!(ready["page_no"], 2);
    c.close().await;
}
