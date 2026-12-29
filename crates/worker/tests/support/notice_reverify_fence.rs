//! Real native reverify commits must respect saved source acceptance boundaries.
use super::friend_digest::claim;
use super::leaderboards::{PackFile, run};
use super::notice_history::{account, locked};
use super::record_notices::append_metrics;
use super::*;
use cogore_db::notice_history::{self, Best, Page, Target};

async fn page(
    f: &Fixture,
    pack: &PackFile,
    owner: Uuid,
    boundary: i64,
    prior: Option<&Page>,
) -> Page {
    let seed = pack.pack.levels["signal-01"].spec.seed.to_string();
    let mut tx = locked(f, &[owner]).await;
    let result = notice_history::scan_page(
        &mut tx,
        owner,
        boundary,
        prior.and_then(|p| p.after),
        Target {
            level: "signal-01",
            seed: &seed,
            sim: &pack.pack.sim_version,
            content: &pack.pack.content_version,
        },
        prior.map_or_else(Best::default, |p| p.best),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    result
}

async fn scenario(recipient_history: bool, evaluation_first: bool) {
    let f = Fixture::new().await;
    let now: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    f.clock
        .advance(now.unix_timestamp() + 1 - f.clock.unix_seconds());
    let frozen = f.clock.now();
    let pack = PackFile::new("notice-native-reverify-fence");
    let worker = pack.worker(&f);
    worker.set_leaderboard_source_version().await.unwrap();
    let peer = account(&f).await;
    let recipient = account(&f).await;
    let mut tx = locked(&f, &[peer, recipient]).await;
    notice_history::accept_friendship(&mut tx, peer, recipient, frozen)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, frozen).await.unwrap();
    tx.commit().await.unwrap();
    let owner = if recipient_history { recipient } else { peer };
    let padding = append_metrics(&f, &pack, owner, 258, [1000.0; 3]).await;
    let prior = run(&f, &pack.pack, owner, Some("prior-content"), frozen).await;
    assert!(padding.iter().all(|id| *id < prior));
    let original: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM runs r WHERE id=$1")
            .bind(prior)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    let native = &original["report"];
    let metrics = [
        native["costUsdMonth"].as_f64().unwrap(),
        native["p99Ms"].as_f64().unwrap(),
        native["parts"].as_f64().unwrap(),
    ];
    assert!(metrics.into_iter().all(|v| v < 1000.0));
    let id = f.enqueue("runs.reverify", json!({"type":"runs","sourceVersion":pack.pack.content_version,"simVersion":pack.pack.sim_version,"level":"signal-01","runs":[prior]})).await;
    let job = claim(&f, id).await;
    let ready = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let gated = worker
        .clone()
        .with_reverify_write_gate(ready.clone(), release.clone());
    let mut task = Some(tokio::spawn(async move { gated.dispatch(&job).await }));
    tokio::time::timeout(std::time::Duration::from_secs(30), ready.notified())
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM run_evaluations WHERE run_id=$1")
            .bind(prior)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    if evaluation_first {
        release.add_permits(1);
        task.take().unwrap().await.unwrap().unwrap();
    }
    // This is an actual accepted native report. No success row or revision is invented.
    let source = run(
        &f,
        &pack.pack,
        peer,
        Some(&pack.pack.content_version),
        frozen,
    )
    .await;
    let (accepted, boundary): (i64, i64) = sqlx::query_as("SELECT acceptance_revision,before_revision FROM notice_record_sources WHERE source_run_id=$1")
        .bind(source).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(accepted, boundary + 1);
    let first = page(&f, &pack, owner, boundary, None).await;
    assert!(!first.done);
    assert_eq!(first.after, Some(padding[255]));
    assert_eq!(first.best.values(), [Some(1000.0); 3]);
    assert_eq!(first.best.runs(), [Some(padding[0]); 3]);
    let saved = page(&f, &pack, owner, boundary, Some(&first)).await;
    if !evaluation_first {
        release.add_permits(1);
        task.take().unwrap().await.unwrap().unwrap();
    }
    let evaluation = sqlx::query("SELECT e.report,e.input_hash,h.revision,to_jsonb(h.projection) AS projection FROM run_evaluations e JOIN notice_evaluation_history h USING(run_id,sim_version,content_version) WHERE e.run_id=$1 AND h.revision>0")
        .bind(prior).fetch_one(&f.worker.pool).await.unwrap();
    let revision: i64 = evaluation.get("revision");
    assert_eq!(
        revision,
        if evaluation_first {
            boundary
        } else {
            accepted + 1
        }
    );
    assert_eq!(evaluation.get::<serde_json::Value, _>("report"), *native);
    assert_eq!(evaluation.get::<Vec<u8>, _>("input_hash").len(), 32);
    let projection: serde_json::Value = evaluation.get("projection");
    assert_eq!(projection["status"], "pass");
    for (key, value) in ["cost", "p99", "parts"].into_iter().zip(metrics) {
        assert_eq!(projection[key].as_f64(), Some(value));
    }
    let resumed = page(&f, &pack, owner, boundary, Some(&first)).await;
    assert!(resumed.done);
    assert_eq!(resumed.after, saved.after);
    assert_eq!(resumed.best, saved.best);
    assert_eq!(
        resumed.best.values(),
        if evaluation_first {
            metrics.map(Some)
        } else {
            [Some(1000.0); 3]
        }
    );
    assert_eq!(
        resumed.best.runs(),
        [Some(if evaluation_first { prior } else { padding[0] }); 3]
    );
    let current_first = page(&f, &pack, owner, accepted.max(revision), None).await;
    let current = page(
        &f,
        &pack,
        owner,
        accepted.max(revision),
        Some(&current_first),
    )
    .await;
    assert!(current.done);
    assert_eq!(current.best.values(), metrics.map(Some));
    assert_eq!(current.best.runs(), [Some(prior); 3]);
    assert_eq!(
        sqlx::query_scalar::<_, serde_json::Value>("SELECT to_jsonb(r) FROM runs r WHERE id=$1")
            .bind(prior)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        original
    );
    assert_eq!(f.clock.now(), frozen);
    f.close().await;
}

#[tokio::test]
async fn native_reverify_after_source_acceptance_stays_out_of_both_saved_histories() {
    for recipient in [false, true] {
        scenario(recipient, false).await;
    }
}

#[tokio::test]
async fn native_reverify_before_source_acceptance_enters_both_saved_histories() {
    for recipient in [false, true] {
        scenario(recipient, true).await;
    }
}

#[tokio::test]
async fn earlier_native_play_time_uses_commit_order_for_saved_recipient_history() {
    for prior_first in [false, true] {
        let f = Fixture::new().await;
        let now: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        f.clock
            .advance(now.unix_timestamp() + 1 - f.clock.unix_seconds());
        let pack = PackFile::new("notice-native-earlier-commit");
        let peer = account(&f).await;
        let owner = account(&f).await;
        let mut friends = locked(&f, &[peer, owner]).await;
        notice_history::accept_friendship(&mut friends, peer, owner, f.clock.now())
            .await
            .unwrap();
        notice_history::finalize(&mut friends, f.clock.now())
            .await
            .unwrap();
        friends.commit().await.unwrap();
        f.clock.advance(7200);
        let frozen = f.clock.now();
        let padding = append_metrics(&f, &pack, owner, 258, [1000.0; 3]).await;
        let built = &pack.pack.levels["signal-01"];
        let board: cogore_content::BoardSnapshot = serde_json::from_str(include_str!(
            "../../../../packages/content/levels/signal/signal-01.ref.json"
        ))
        .unwrap();
        let simulator = cogore_sim::Simulator::new(
            pack.pack.catalog.clone(),
            pack.pack.protocols.clone(),
            pack.pack.network.clone(),
            pack.pack.prices[&built.spec.price_table].clone(),
        );
        let input = cogore_sim::SimInput {
            level: built.spec.clone(),
            board,
            seed: built.spec.seed,
            options: cogore_sim::SimOptions {
                timeline: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: Some(built.par.clone()),
        };
        let report = simulator.run(&input).unwrap().report;
        assert!(report.pass && simulator.verify(&input, &report).unwrap().accepted);
        let metrics = [
            report.cost_usd_month,
            report.p99_ms,
            f64::from(report.parts),
        ];
        assert!(metrics.into_iter().all(|v| v < 1000.0));
        let prior = Uuid::now_v7();
        // The real native run is still uncommitted while the other account can
        // accept its source. Its earlier play time is not an acceptance fence.
        let mut writing = locked(&f, &[owner]).await;
        sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','native-earlier-commit',$3,$4,$5,$6,$7,$7,$8,true,1000,$9)")
            .bind(prior).bind(owner).bind(json!(input.board)).bind(built.spec.seed.to_string()).bind(&pack.pack.sim_version).bind(&pack.pack.content_version).bind(json!(report)).bind(report.composite_score as i32).bind(frozen-Duration::hours(1)).execute(&mut *writing).await.unwrap();
        let mut writing = Some(writing);
        let mut prior_revision = None;
        if prior_first {
            let mut tx = writing.take().unwrap();
            prior_revision = notice_history::finalize(&mut tx, frozen).await.unwrap();
            tx.commit().await.unwrap();
        }
        let source = run(
            &f,
            &pack.pack,
            peer,
            Some(&pack.pack.content_version),
            frozen,
        )
        .await;
        let (accepted,boundary):(i64,i64)=sqlx::query_as("SELECT acceptance_revision,before_revision FROM notice_record_sources WHERE source_run_id=$1")
            .bind(source).fetch_one(&f.worker.pool).await.unwrap();
        if let Some(mut tx) = writing {
            prior_revision = notice_history::finalize(&mut tx, frozen).await.unwrap();
            tx.commit().await.unwrap();
        }
        let prior_revision = prior_revision.unwrap();
        assert_eq!(
            prior_revision,
            if prior_first { boundary } else { accepted + 1 }
        );
        let first = page(&f, &pack, owner, boundary, None).await;
        assert_eq!(first.after, Some(padding[255]));
        assert_eq!(first.best.values(), [Some(1000.0); 3]);
        let saved = page(&f, &pack, owner, boundary, Some(&first)).await;
        assert!(saved.done);
        assert_eq!(
            saved.best.values(),
            if prior_first {
                metrics.map(Some)
            } else {
                [Some(1000.0); 3]
            }
        );
        assert_eq!(
            saved.best.runs(),
            [Some(if prior_first { prior } else { padding[0] }); 3]
        );
        let current_first = page(&f, &pack, owner, accepted.max(prior_revision), None).await;
        let current = page(
            &f,
            &pack,
            owner,
            accepted.max(prior_revision),
            Some(&current_first),
        )
        .await;
        assert!(current.done);
        assert_eq!(current.best.values(), metrics.map(Some));
        assert_eq!(current.best.runs(), [Some(prior); 3]);
        let stored: (time::OffsetDateTime, serde_json::Value) =
            sqlx::query_as("SELECT created_at,report FROM runs WHERE id=$1")
                .bind(prior)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap();
        assert_eq!(stored, (frozen - Duration::hours(1), json!(report)));
        assert_eq!(f.clock.now(), frozen);
        f.close().await;
    }
}
