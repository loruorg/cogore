//! Private batch storage laws. These scalar rows are local fixtures, not proof
//! of a gameplay event or consent. The service/browser tests cover those paths.
use super::notice_history::{accepted, account, locked};
use super::*;
use cogore_db::notice_history::{
    self, Best, Candidate, Metrics,
    batch::{self, Batch, Placement, Purpose, Reference},
};

fn report(cost: f64) -> serde_json::Value {
    json!({"simVersion":"1.0.0","pass":true,"costUsdMonth":cost,"p99Ms":20.0,"parts":3})
}
async fn evidence(f: &Fixture, recipient: Uuid, target: Uuid) -> Reference {
    let peer = account(f).await;
    let (prior, _) = accepted(f, peer, report(100.0)).await;
    let mut tx = locked(f, &[peer, recipient]).await;
    let incarnation = notice_history::accept_friendship(&mut tx, peer, recipient, f.clock.now())
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let (run, revision) = accepted(f, peer, report(40.0)).await;
    Reference {
        candidate: Candidate {
            revision,
            source: run,
            peer,
            level: "signal-01".into(),
            metrics: 1,
        },
        visibility_epoch: 0,
        incarnation,
        sim: "1.0.0".into(),
        content: "pack-a".into(),
        seed: "1".into(),
        accepted: f.clock.now(),
        source: Metrics([Some(40.0), Some(20.0), Some(3.0)]),
        previous: Best::checked([Some(100.0), Some(20.0), Some(3.0)], [Some(prior); 3]).unwrap(),
        target: Best::checked([Some(80.0), Some(20.0), Some(3.0)], [Some(target); 3]).unwrap(),
    }
}
fn key(f: &Fixture, owner: Uuid) -> Batch {
    Batch {
        owner,
        purpose: Purpose::Record,
        generation: 0,
        date: f.clock.now().date(),
    }
}
async fn refs(f: &Fixture, owner: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT source_run_id FROM notice_record_refs WHERE user_id=$1 ORDER BY slot",
    )
    .bind(owner)
    .fetch_all(&f.worker.pool)
    .await
    .unwrap()
}
async fn add(f: &Fixture, owner: Uuid, value: &Reference) -> Placement {
    let mut tx = locked(f, &[owner, value.candidate.peer]).await;
    let result = batch::place(&mut tx, key(f, owner), f.clock.now(), value)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    result
}

#[tokio::test]
async fn reverse_arrival_reorders_slots_atomically_and_rollback_keeps_prior_three() {
    let f = Fixture::new().await;
    let owner = account(&f).await;
    let (target, _) = accepted(&f, owner, report(80.0)).await;
    let mut values = vec![];
    for _ in 0..4 {
        values.push(evidence(&f, owner, target).await);
    }
    for index in [2, 1, 3] {
        assert_eq!(add(&f, owner, &values[index]).await, Placement::Selected);
    }
    let prior = vec![
        values[1].candidate.source,
        values[2].candidate.source,
        values[3].candidate.source,
    ];
    assert_eq!(refs(&f, owner).await, prior);
    let mut tx = locked(&f, &[owner, values[0].candidate.peer]).await;
    assert_eq!(
        batch::place(&mut tx, key(&f, owner), f.clock.now(), &values[0])
            .await
            .unwrap(),
        Placement::Selected
    );
    tx.rollback().await.unwrap();
    assert_eq!(refs(&f, owner).await, prior);
    assert_eq!(add(&f, owner, &values[0]).await, Placement::Selected);
    let expected = values[..3]
        .iter()
        .map(|v| v.candidate.source)
        .collect::<Vec<_>>();
    assert_eq!(refs(&f, owner).await, expected);
    assert_eq!(add(&f, owner, &values[3]).await, Placement::Discarded);
    assert_eq!(add(&f, owner, &values[1]).await, Placement::Selected);
    assert_eq!(refs(&f, owner).await, expected);
    f.close().await;
}

#[tokio::test]
async fn slot_update_does_not_lock_an_unrelated_retained_peer() {
    let f = Fixture::new().await;
    let owner = account(&f).await;
    let (target, _) = accepted(&f, owner, report(80.0)).await;
    let early = evidence(&f, owner, target).await;
    let incoming = evidence(&f, owner, target).await;
    let later = evidence(&f, owner, target).await;
    add(&f, owner, &early).await;
    add(&f, owner, &later).await;
    let mut peer_guard = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(later.candidate.peer)
        .fetch_one(&mut *peer_guard)
        .await
        .unwrap();
    // This real conflicting account lock stays held while the other pair moves
    // the retained slot. No new FK check may wait for that account.
    tokio::time::timeout(std::time::Duration::from_secs(2), add(&f, owner, &incoming))
        .await
        .unwrap();
    peer_guard.rollback().await.unwrap();
    assert_eq!(
        refs(&f, owner).await,
        [
            early.candidate.source,
            incoming.candidate.source,
            later.candidate.source
        ]
    );
    f.close().await;
}

#[tokio::test]
async fn removed_evidence_cannot_refill_a_sealed_read_item_and_pair_owners_are_checked() {
    let f = Fixture::new().await;
    let owner = account(&f).await;
    let (target, _) = accepted(&f, owner, report(80.0)).await;
    let one = evidence(&f, owner, target).await;
    let two = evidence(&f, owner, target).await;
    let three = evidence(&f, owner, target).await;
    let mut wrong = one.clone();
    wrong.previous = Best::checked(one.previous.values(), [Some(target); 3]).unwrap();
    let mut tx = locked(&f, &[owner, one.candidate.peer]).await;
    assert!(
        batch::place(&mut tx, key(&f, owner), f.clock.now(), &wrong)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let mut wrong = one.clone();
    wrong.target = Best::checked(one.target.values(), one.previous.runs()).unwrap();
    let mut tx = locked(&f, &[owner, one.candidate.peer]).await;
    assert!(
        batch::place(&mut tx, key(&f, owner), f.clock.now(), &wrong)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    add(&f, owner, &one).await;
    add(&f, owner, &two).await;
    let mut tx = locked(&f, &[owner]).await;
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
        .bind(owner)
        .execute(&mut *tx)
        .await
        .unwrap();
    let notice = Uuid::now_v7();
    let read = f.clock.now();
    sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,created_at,read_at,batch_purpose) VALUES($1,$2,'friendRecordBeaten',$3,0,$4,$4,'friendRecordNotices')")
        .bind(notice).bind(owner).bind(read.date()).bind(read).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let mut tx = locked(&f, &[one.candidate.peer]).await;
    sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(one.previous.runs()[0])
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(refs(&f, owner).await, [two.candidate.source]);
    assert_eq!(add(&f, owner, &three).await, Placement::Sealed);
    assert_eq!(refs(&f, owner).await, [two.candidate.source]);
    let unchanged: time::OffsetDateTime =
        sqlx::query_scalar("SELECT read_at FROM retention_notices WHERE id=$1")
            .bind(notice)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(unchanged, read);
    // Removing the recipient's shared evidence removes the last reference too.
    let mut tx = locked(&f, &[owner]).await;
    sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(target)
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(refs(&f, owner).await.is_empty());
    assert_eq!(add(&f, owner, &three).await, Placement::Sealed);
    assert_eq!(
        sqlx::query_scalar::<_, time::OffsetDateTime>(
            "SELECT read_at FROM retention_notices WHERE id=$1"
        )
        .bind(notice)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        read
    );
    f.close().await;
}

async fn rejected(f: &Fixture, owner: Uuid, value: &Reference) {
    let mut tx = locked(f, &[owner, value.candidate.peer]).await;
    assert!(
        batch::place(&mut tx, key(f, owner), f.clock.now(), value)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
}
async fn saved(f: &Fixture, owner: Uuid) -> serde_json::Value {
    sqlx::query_scalar(
        "SELECT to_jsonb(r) FROM notice_record_refs r WHERE user_id=$1 ORDER BY slot LIMIT 1",
    )
    .bind(owner)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap()
}
#[tokio::test]
async fn same_candidate_retry_keeps_complete_reference_and_direct_rewrite_rejects() {
    let f = Fixture::new().await;
    let owner = account(&f).await;
    let (target, _) = accepted(&f, owner, report(80.0)).await;
    let value = evidence(&f, owner, target).await;
    add(&f, owner, &value).await;
    let original = saved(&f, owner).await;
    let (later, _) = accepted(&f, value.candidate.peer, report(90.0)).await;
    let mut retry = value.clone();
    retry.previous = Best::checked([Some(90.0), Some(20.0), Some(3.0)], [Some(later); 3]).unwrap();
    assert_eq!(add(&f, owner, &retry).await, Placement::Selected);
    assert_eq!(saved(&f, owner).await, original);
    let mut tx = locked(&f, &[owner, value.candidate.peer]).await;
    assert!(
        sqlx::query("UPDATE notice_record_refs SET old_cost=90,old_cost_run=$2 WHERE user_id=$1")
            .bind(owner)
            .bind(later)
            .execute(&mut *tx)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert_eq!(saved(&f, owner).await, original);
    f.close().await;
}
#[tokio::test]
async fn copied_source_identity_and_metrics_must_match_the_acceptance_row() {
    let f = Fixture::new().await;
    let owner = account(&f).await;
    let (target, _) = accepted(&f, owner, report(80.0)).await;
    let value = evidence(&f, owner, target).await;
    for field in 0..9 {
        let mut wrong = value.clone();
        match field {
            0 => wrong.candidate.revision += 1,
            1 => wrong.sim = "2.0.0".into(),
            2 => wrong.content = "other".into(),
            3 => wrong.seed = "2".into(),
            4 => wrong.source.0[0] = Some(39.0),
            5 => wrong.accepted -= time::Duration::seconds(1),
            6 => wrong.candidate.level = "signal-02".into(),
            7 => wrong.visibility_epoch += 1,
            _ => wrong.source.0[1] = Some(19.0),
        }
        // Keep a valid crossing mask so rejection proves source binding.
        wrong.candidate.metrics = notice_history::crossing(
            Metrics(wrong.previous.values()),
            wrong.source,
            Metrics(wrong.target.values()),
        )
        .unwrap();
        rejected(&f, owner, &wrong).await;
        assert!(refs(&f, owner).await.is_empty());
    }
    assert_eq!(add(&f, owner, &value).await, Placement::Selected);
    f.close().await;
}
#[tokio::test]
async fn selected_evidence_uses_the_frozen_boundary_not_its_current_value() {
    let f = Fixture::new().await;
    let owner = account(&f).await;
    let (target, _) = accepted(&f, owner, report(80.0)).await;
    let value = evidence(&f, owner, target).await;
    let (late, _) = accepted(&f, owner, report(70.0)).await;
    let mut wrong = value.clone();
    wrong.target = Best::checked([Some(70.0), Some(20.0), Some(3.0)], [Some(late); 3]).unwrap();
    rejected(&f, owner, &wrong).await;
    let mut tx = locked(&f, &[owner]).await;
    sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
        .bind(target)
        .bind(report(60.0))
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    wrong.target = Best::checked([Some(60.0), Some(20.0), Some(3.0)], [Some(target); 3]).unwrap();
    rejected(&f, owner, &wrong).await;
    // The saved old value remains valid at N-1 even after a later run write.
    assert_eq!(add(&f, owner, &value).await, Placement::Selected);
    f.close().await;
}
