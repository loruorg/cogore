//! Private visibility checks over real worker-created references. These tests
//! do not prove an inbox route, a seal job, SMTP, or browser delivery.
use super::notice_history::locked;
use super::record_notices::{Data, append_metrics};
use super::*;
use cogore_db::notice_history::{self, Target, batch, current, visible};
use cogore_worker::Job;

struct Check {
    data: Data,
    key: batch::Batch,
    reference: batch::Reference,
    target: current::CurrentTarget,
}
fn target(pack: &cogore_content::CorePack) -> current::CurrentTarget {
    let mut value = serde_json::to_value(pack).unwrap();
    value.sort_all_objects();
    let hash = *blake3::hash(&serde_json::to_vec(&value).unwrap()).as_bytes();
    current::CurrentTarget::from_trusted(
        Target {
            level: "signal-01",
            seed: &pack.levels["signal-01"].spec.seed.to_string(),
            sim: &pack.sim_version,
            content: &pack.content_version,
        },
        hash,
    )
    .unwrap()
}
impl Check {
    async fn new(rows: usize) -> Self {
        let data = Data::new(rows, 1).await;
        data.finish().await;
        let owner = data.recipients[0];
        let generation: i64 = sqlx::query_scalar("SELECT generation FROM notice_record_batches WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2")
            .bind(owner).bind(data.f.clock.now().date()).fetch_one(&data.f.worker.pool).await.unwrap();
        let key = batch::Batch {
            owner,
            purpose: batch::Purpose::Record,
            generation,
            date: data.f.clock.now().date(),
        };
        let mut tx = locked(&data.f, &[owner, data.peer]).await;
        let mut references = visible::references(&mut tx, key).await.unwrap();
        assert_eq!(references.len(), 1);
        let reference = references.remove(0);
        // A sealed/read sentinel proves the private helper does not refill the
        // batch or change its existing inbox state while a scan is pending.
        sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$2")
            .bind(owner).bind(key.date).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,created_at,read_at,batch_purpose) VALUES($1,$2,'friendRecordBeaten',$3,$4,$5,$5,'friendRecordNotices')")
            .bind(Uuid::now_v7()).bind(owner).bind(key.date).bind(generation).bind(data.f.clock.now())
            .execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        let target = target(&data.pack.pack);
        Self {
            data,
            key,
            reference,
            target,
        }
    }
    async fn check(&self) -> visible::CurrentStatus {
        let mut tx = locked(&self.data.f, &[self.key.owner, self.data.peer]).await;
        notice_history::bounds(&mut tx).await.unwrap();
        let status = if visible::consent_current(&mut tx, self.key, self.data.f.clock.now())
            .await
            .unwrap()
        {
            visible::check(
                &mut tx,
                self.key.owner,
                &self.reference,
                &self.target,
                self.data.f.clock.now(),
            )
            .await
            .unwrap()
        } else {
            visible::CurrentStatus::Hidden
        };
        tx.commit().await.unwrap();
        status
    }
    async fn snapshot(&self) -> serde_json::Value {
        sqlx::query_scalar("SELECT jsonb_build_object('refs',(SELECT jsonb_agg(to_jsonb(r) ORDER BY slot) FROM notice_record_refs r WHERE user_id=$1),'batches',(SELECT jsonb_agg(to_jsonb(b) ORDER BY purpose) FROM notice_record_batches b WHERE user_id=$1),'notices',(SELECT jsonb_agg(to_jsonb(n) ORDER BY id) FROM retention_notices n WHERE user_id=$1))")
            .bind(self.key.owner).fetch_one(&self.data.f.worker.pool).await.unwrap()
    }
    async fn page(&self) {
        let mut tx = locked(&self.data.f, &[self.key.owner]).await;
        let id = match current::request(
            &mut tx,
            self.key.owner,
            &self.target,
            self.data.f.clock.now(),
        )
        .await
        .unwrap()
        {
            current::Status::Pending(id) => id,
            _ => panic!("refresh requested after the checkpoint was ready"),
        };
        let row = sqlx::query("SELECT id,payload FROM jobs WHERE kind='notice.current.refresh' AND payload->>'checkpointId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1 FOR UPDATE")
            .bind(id.to_string()).fetch_one(&mut *tx).await.unwrap();
        let job_id: Uuid = row.get("id");
        let lease = Uuid::now_v7();
        sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1")
            .bind(job_id).bind(lease).bind(self.data.f.clock.now()+Duration::seconds(60))
            .execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        let job = Job {
            id: job_id,
            kind: "notice.current.refresh".into(),
            payload: row.get("payload"),
            lease,
            attempt: 1,
            max_attempts: 4,
        };
        self.data.worker.dispatch(&job).await.unwrap();
        self.data.worker.finish(&job, Ok(())).await.unwrap();
    }
    async fn settled(&self) -> visible::CurrentStatus {
        for _ in 0..8 {
            match self.check().await {
                visible::CurrentStatus::Pending => self.page().await,
                status => return status,
            }
        }
        panic!("bounded visibility refresh did not settle");
    }
    async fn assert_peer(&self) {
        match self.settled().await {
            visible::CurrentStatus::Visible(peer) => {
                let expected: (String, String) =
                    sqlx::query_as("SELECT handle::text,display_name FROM users WHERE id=$1")
                        .bind(self.data.peer)
                        .fetch_one(&self.data.f.worker.pool)
                        .await
                        .unwrap();
                assert_eq!(peer.user_id, self.data.peer);
                assert_eq!((peer.handle, peer.display_name), expected);
            }
            status => panic!("expected the exact peer, got {status:?}"),
        }
    }
    async fn close(self) {
        self.data.f.close().await;
    }
}

#[tokio::test]
async fn pending_keeps_sealed_refs_and_read_state_until_all_recipient_pages_finish() {
    let h = Check::new(300).await;
    let before = h.snapshot().await;
    for _ in 0..3 {
        assert!(matches!(h.check().await, visible::CurrentStatus::Pending));
    }
    let jobs: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='notice.current.refresh'")
            .fetch_one(&h.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(jobs, 1);
    assert_eq!(h.snapshot().await, before);
    h.page().await;
    assert!(matches!(h.check().await, visible::CurrentStatus::Pending));
    assert_eq!(h.snapshot().await, before);
    h.page().await;
    h.assert_peer().await;
    assert_eq!(h.snapshot().await, before);
    h.close().await;
}

#[tokio::test]
async fn a_new_owner_tie_or_better_result_is_pending_then_hides_without_refill() {
    for cost in [40.0, 20.0] {
        let h = Check::new(1).await;
        h.assert_peer().await;
        let before = h.snapshot().await;
        append_metrics(&h.data.f, &h.data.pack, h.key.owner, 1, [cost, 20.0, 3.0]).await;
        assert!(matches!(h.check().await, visible::CurrentStatus::Pending));
        assert!(matches!(h.settled().await, visible::CurrentStatus::Hidden));
        assert_eq!(h.snapshot().await, before);
        h.close().await;
    }
}

#[tokio::test]
async fn selected_source_previous_and_target_evidence_must_still_pass() {
    for role in 0..3 {
        for change in ["fail", "invalid", "removed"] {
            let h = Check::new(1).await;
            h.assert_peer().await;
            let (owner, run) = match role {
                0 => (h.data.peer, h.reference.candidate.source),
                1 => (h.data.peer, h.reference.previous.0[0].unwrap().run),
                _ => (h.key.owner, h.reference.target.0[0].unwrap().run),
            };
            let mut tx = locked(&h.data.f, &[owner]).await;
            if change == "invalid" {
                sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,$2,$3,'invalid',NULL,NULL,'invalid_input',$4)")
                    .bind(run).bind(&h.reference.sim).bind(&h.reference.content).bind(h.data.f.clock.now())
                    .execute(&mut *tx).await.unwrap();
            } else {
                let report = if change == "removed" {
                    json!(null)
                } else {
                    json!({"pass":false,"costUsdMonth":40,"p99Ms":20,"parts":3})
                };
                sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
                    .bind(run)
                    .bind(report)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            notice_history::finalize(&mut tx, h.data.f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
            assert!(
                matches!(h.check().await, visible::CurrentStatus::Hidden),
                "{role}/{change}"
            );
            h.close().await;
        }
    }
}

#[tokio::test]
async fn same_label_authority_change_requires_a_new_complete_refresh() {
    let mut h = Check::new(300).await;
    h.assert_peer().await;
    let before = h.snapshot().await;
    h.data.pack.pack.network.same_host_ms += 0.01;
    std::fs::write(
        &h.data.pack.path,
        serde_json::to_vec(&h.data.pack.pack).unwrap(),
    )
    .unwrap();
    h.data.worker = h.data.pack.worker(&h.data.f);
    h.target = target(&h.data.pack.pack);
    assert!(matches!(h.check().await, visible::CurrentStatus::Pending));
    h.page().await;
    assert!(matches!(h.check().await, visible::CurrentStatus::Pending));
    h.page().await;
    h.assert_peer().await;
    assert_eq!(h.snapshot().await, before);
    h.close().await;
}

#[tokio::test]
async fn peer_visibility_ban_and_deletion_epochs_do_not_revive_an_old_reference() {
    for field in [
        "public_profile",
        "show_on_leaderboards",
        "banned_until",
        "deleted_at",
    ] {
        let h = Check::new(1).await;
        h.assert_peer().await;
        let (hide, restore) = match field {
            "public_profile" => (
                "UPDATE users SET public_profile=false WHERE id=$1",
                "UPDATE users SET public_profile=true WHERE id=$1",
            ),
            "show_on_leaderboards" => (
                "UPDATE users SET show_on_leaderboards=false WHERE id=$1",
                "UPDATE users SET show_on_leaderboards=true WHERE id=$1",
            ),
            "banned_until" => (
                "UPDATE users SET banned_until='2999-01-01 00:00:00+00' WHERE id=$1",
                "UPDATE users SET banned_until=NULL WHERE id=$1",
            ),
            _ => (
                "UPDATE users SET deleted_at=clock_timestamp() WHERE id=$1",
                "UPDATE users SET deleted_at=NULL WHERE id=$1",
            ),
        };
        sqlx::query(sqlx::AssertSqlSafe(hide))
            .bind(h.data.peer)
            .execute(&h.data.f.worker.pool)
            .await
            .unwrap();
        assert!(matches!(h.check().await, visible::CurrentStatus::Hidden));
        sqlx::query(sqlx::AssertSqlSafe(restore))
            .bind(h.data.peer)
            .execute(&h.data.f.worker.pool)
            .await
            .unwrap();
        assert!(matches!(h.check().await, visible::CurrentStatus::Hidden));
        h.close().await;
    }
}

#[tokio::test]
async fn same_clock_friendship_readd_and_consent_reenable_keep_old_refs_hidden() {
    for friendship in [true, false] {
        let h = Check::new(1).await;
        h.assert_peer().await;
        let mut tx = locked(&h.data.f, &[h.key.owner, h.data.peer]).await;
        if friendship {
            notice_history::remove_friendship(&mut tx, h.key.owner, h.data.peer)
                .await
                .unwrap();
        } else {
            sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{friendRecordNotices}','false') WHERE id=$1")
                .bind(h.key.owner).execute(&mut *tx).await.unwrap();
            cogore_auth::notices::advance(
                &mut tx,
                h.key.owner,
                cogore_auth::notices::Purpose::FriendRecordNotices,
            )
            .await
            .unwrap();
        }
        notice_history::finalize(&mut tx, h.data.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(matches!(h.check().await, visible::CurrentStatus::Hidden));
        let mut tx = locked(&h.data.f, &[h.key.owner, h.data.peer]).await;
        if friendship {
            notice_history::accept_friendship(
                &mut tx,
                h.key.owner,
                h.data.peer,
                h.data.f.clock.now(),
            )
            .await
            .unwrap();
        } else {
            sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{friendRecordNotices}','true') WHERE id=$1")
                .bind(h.key.owner).execute(&mut *tx).await.unwrap();
        }
        notice_history::finalize(&mut tx, h.data.f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(matches!(h.check().await, visible::CurrentStatus::Hidden));
        h.close().await;
    }
}

#[tokio::test]
async fn deleted_owner_or_peer_removes_saved_refs_and_cannot_use_a_captured_reference() {
    for delete_peer in [true, false] {
        let h = Check::new(1).await;
        h.assert_peer().await;
        let removed = if delete_peer {
            h.data.peer
        } else {
            h.key.owner
        };
        let mut tx = locked(&h.data.f, &[h.key.owner, h.data.peer]).await;
        notice_history::before_account_delete(&mut tx, removed)
            .await
            .unwrap();
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(removed)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(matches!(h.check().await, visible::CurrentStatus::Hidden));
        let mut tx = locked(&h.data.f, &[h.key.owner]).await;
        assert!(
            visible::references(&mut tx, h.key)
                .await
                .unwrap()
                .is_empty()
        );
        tx.commit().await.unwrap();
        h.close().await;
    }
}
