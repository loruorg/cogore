//! Supported source identity laws. Invalid writes must roll back with guards on.
use super::friend_digest::{Case, claim, finish_source};
use super::notice_history::{account, locked};
use super::notice_retention_resume::protected;
use super::record_notices::append_metrics;
use super::*;
use cogore_db::notice_history::{
    self,
    digest::{CleanupSweep, Lease},
    retention,
};
use serde_json::Value;

async fn state(c: &Case) -> Value {
    let mut evidence = protected(&c.data.f).await;
    let rows: Value = sqlx::query_scalar("SELECT jsonb_build_object('runs',(SELECT jsonb_agg(to_jsonb(r) ORDER BY id) FROM runs r),'sources',(SELECT jsonb_agg(to_jsonb(s) ORDER BY source_run_id) FROM notice_record_sources s),'decisions',(SELECT jsonb_agg(to_jsonb(d) ORDER BY source_run_id,recipient_id,purpose) FROM notice_record_decisions d))")
        .fetch_one(&c.data.f.worker.pool).await.unwrap();
    evidence
        .as_object_mut()
        .unwrap()
        .insert("live".into(), rows);
    evidence
}

async fn marker(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, now: time::OffsetDateTime) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,'cleanup','{}',$2)")
        .bind(id)
        .bind(now)
        .execute(&mut **tx)
        .await
        .unwrap();
    id
}

async fn absent(c: &Case, id: Uuid) {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE id=$1)")
        .bind(id)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert!(
        !exists,
        "The invalid write must roll back earlier work in its transaction"
    );
}

#[tokio::test]
async fn source_and_run_owner_drift_rejects_and_rolls_back_before_retention_can_observe_it() {
    let c = Case::new().await;
    let before = state(&c).await;
    for (sql, message) in [
        (
            "UPDATE notice_record_sources SET user_id=$2 WHERE source_run_id=$1",
            "notice source identity is immutable",
        ),
        (
            "UPDATE notice_record_sources SET accepted_at=accepted_at+INTERVAL '1 second' WHERE source_run_id=$1 AND user_id<>$2",
            "notice source identity is immutable",
        ),
        (
            "UPDATE notice_record_sources SET acceptance_revision=acceptance_revision+1,before_revision=before_revision+1 WHERE source_run_id=$1 AND user_id<>$2",
            "notice source identity is immutable",
        ),
        (
            "UPDATE runs SET user_id=$2 WHERE id=$1",
            "notice run owner is immutable",
        ),
        (
            "UPDATE runs SET id=$2 WHERE id=$1",
            "notice run identity is immutable",
        ),
    ] {
        let mut tx = locked(&c.data.f, &[c.data.peer, c.owner]).await;
        let id = marker(&mut tx, c.data.f.clock.now()).await;
        let error = sqlx::query(sql)
            .bind(c.data.source)
            .bind(c.owner)
            .execute(&mut *tx)
            .await
            .unwrap_err();
        assert_eq!(error.as_database_error().unwrap().message(), message);
        tx.rollback().await.unwrap();
        absent(&c, id).await;
        assert_eq!(state(&c).await, before);
    }
    let mut tx = locked(&c.data.f, &[c.data.peer]).await;
    let id = marker(&mut tx, c.data.f.clock.now()).await;
    sqlx::query("UPDATE runs SET user_id=NULL WHERE id=$1")
        .bind(c.data.source)
        .execute(&mut *tx)
        .await
        .unwrap();
    let error = tx.commit().await.unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().message(),
        "notice owner removal needs account deletion"
    );
    absent(&c, id).await;
    assert_eq!(state(&c).await, before);
    c.close().await;
}

#[tokio::test]
async fn real_retention_removal_cannot_recreate_a_source_through_update_or_owned_run_id_reuse() {
    let c = Case::new().await;
    let owner = account(&c.data.f).await;
    let run = append_metrics(&c.data.f, &c.data.pack, owner, 1, [75.0, 20.0, 3.0]).await[0];
    finish_source(&c.data, run).await;
    let original: Value = sqlx::query_scalar("SELECT to_jsonb(r) FROM runs r WHERE id=$1")
        .bind(run)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    let source: Value = sqlx::query_scalar(
        "SELECT to_jsonb(s) FROM notice_record_sources s WHERE source_run_id=$1",
    )
    .bind(run)
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(source["phase"], "skipped");
    c.data.f.clock.advance(100 * 86400);
    let id = c.data.f.enqueue("notice.retention", json!({"phase":"sources","sweepDay":c.data.f.clock.now().date().to_string(),"after":null})).await;
    let job = claim(&c.data.f, id).await;
    c.data.worker.dispatch(&job).await.unwrap();
    c.data.worker.finish(&job, Ok(())).await.unwrap();
    let exists = || async {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM notice_record_sources WHERE source_run_id=$1)",
        )
        .bind(run)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap()
    };
    assert!(!exists().await);
    let mut tx = locked(&c.data.f, &[owner]).await;
    sqlx::query("UPDATE runs SET report=jsonb_set(report,'{costUsdMonth}','70') WHERE id=$1")
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, c.data.f.clock.now())
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    assert!(
        !exists().await,
        "A finalized update is not a new source acceptance"
    );
    let before = state(&c).await;
    // An attempted replacement with another owner has no accepted projection.
    // The insert guard must reject commit; no fabricated history is inserted.
    let mut replacement = source;
    replacement["user_id"] = json!(c.owner);
    let mut tx = locked(&c.data.f, &[owner, c.owner]).await;
    let id = marker(&mut tx, c.data.f.clock.now()).await;
    sqlx::query("INSERT INTO notice_record_sources SELECT (jsonb_populate_record(NULL::notice_record_sources,$1)).*")
        .bind(replacement).execute(&mut *tx).await.unwrap();
    let error = tx.commit().await.unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().message(),
        "notice source acceptance is not finalized"
    );
    absent(&c, id).await;
    assert_eq!(state(&c).await, before);
    let mut tx = locked(&c.data.f, &[owner]).await;
    sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, c.data.f.clock.now())
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    let before = state(&c).await;
    let tombstone: String = sqlx::query_scalar("SELECT (h.projection).report_state FROM notice_run_origins o JOIN notice_run_history h ON h.run_id=o.run_id AND h.revision=o.final_revision WHERE o.run_id=$1")
        .bind(run).fetch_one(&c.data.f.worker.pool).await.unwrap();
    assert_eq!(tombstone, "deleted");
    for next_owner in [owner, c.owner] {
        let mut replacement = original.clone();
        replacement["user_id"] = json!(next_owner);
        // jsonb_populate_record maps JSON null to SQL NULL. Use the saved
        // report as the client report so this valid input reaches the guard.
        replacement["client_report"] = replacement["report"].clone();
        let mut tx = locked(&c.data.f, &[owner, c.owner]).await;
        let id = marker(&mut tx, c.data.f.clock.now()).await;
        let error = sqlx::query("INSERT INTO runs SELECT (jsonb_populate_record(NULL::runs,$1)).*")
            .bind(replacement)
            .execute(&mut *tx)
            .await
            .unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().code(),
            Some("23505".into()),
            "{error}"
        );
        assert_eq!(
            error.as_database_error().unwrap().constraint(),
            Some("notice_run_origins_pkey")
        );
        tx.rollback().await.unwrap();
        absent(&c, id).await;
        assert_eq!(state(&c).await, before);
    }
    c.close().await;
}

#[tokio::test]
async fn both_worker_account_delete_paths_leave_missing_hints_and_no_adoptable_anonymous_run() {
    for kind in ["account.delete", "cleanup"] {
        let c = Case::new().await;
        c.data.f.clock.advance(100 * 86400);
        let now = c.data.f.clock.now();
        let sweep = CleanupSweep::checked(now.date(), now).unwrap();
        let sources = retention::source_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            sweep,
            now,
            None,
        )
        .await
        .unwrap();
        let decisions = retention::decision_page(
            &mut c.data.f.worker.pool.acquire().await.unwrap(),
            sweep,
            now,
            None,
        )
        .await
        .unwrap();
        assert!(!sources.is_empty() && !decisions.is_empty());
        let lease_id = c
            .data
            .f
            .enqueue(
                "notice.retention",
                json!({"phase":"sources","sweepDay":now.date().to_string(),"after":null}),
            )
            .await;
        let lease_job = claim(&c.data.f, lease_id).await;
        let lease = Lease {
            id: lease_id,
            token: lease_job.lease,
        };
        let requested = now - Duration::days(7);
        sqlx::query("UPDATE users SET deleted_at=$2 WHERE id=$1")
            .bind(c.data.peer)
            .bind(requested)
            .execute(&c.data.f.worker.pool)
            .await
            .unwrap();
        let payload = if kind == "account.delete" {
            json!({"userId":c.data.peer,"requestedAt":requested.unix_timestamp()})
        } else {
            json!({})
        };
        let id = c.data.f.enqueue(kind, payload).await;
        let deletion = claim(&c.data.f, id).await;
        c.data.worker.dispatch(&deletion).await.unwrap();
        let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM runs WHERE id=$1")
            .bind(c.data.source)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
        assert_eq!(owner, None);
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id=$1) OR EXISTS(SELECT 1 FROM notice_run_origins WHERE user_id=$1) OR EXISTS(SELECT 1 FROM notice_record_sources WHERE user_id=$1)")
            .bind(c.data.peer).fetch_one(&c.data.f.worker.pool).await.unwrap();
        assert!(!exists);
        let before = state(&c).await;
        let mut tx = locked(&c.data.f, sources.accounts()).await;
        let count = retention::prune_sources(&mut tx, &sources, sweep, lease, &|| now)
            .await
            .unwrap();
        assert_eq!(count.parents, 0);
        tx.commit().await.unwrap();
        let mut tx = locked(&c.data.f, decisions.accounts()).await;
        let count = retention::prune_decisions(&mut tx, &decisions, sweep, lease, &|| now)
            .await
            .unwrap();
        assert_eq!(count.decisions, 0);
        tx.commit().await.unwrap();
        assert_eq!(
            state(&c).await,
            before,
            "Missing source hints are successful no-ops, not owner changes"
        );
        let mut tx = locked(&c.data.f, &[c.owner]).await;
        let id = marker(&mut tx, now).await;
        let error = sqlx::query("UPDATE runs SET user_id=$2 WHERE id=$1")
            .bind(c.data.source)
            .bind(c.owner)
            .execute(&mut *tx)
            .await
            .unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().message(),
            "notice run owner is immutable"
        );
        tx.rollback().await.unwrap();
        absent(&c, id).await;
        assert_eq!(state(&c).await, before);
        c.close().await;
    }
}
