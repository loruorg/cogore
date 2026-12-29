//! Private SQL and state tests. Prior report rows are explicit scalar fixtures;
//! these tests do not claim HTTP gameplay or SMTP delivery proof.
use super::notice_history::{account, locked};
use super::record_notices::{Data, append_metrics};
use super::*;
use cogore_db::notice_history::{self, Target, current, digest, visible};
use sqlx::{Postgres, Transaction};
use time::Weekday;

pub(super) struct Case {
    pub(super) data: Data,
    pub(super) owner: Uuid,
    pub(super) week: digest::Week,
    pub(super) generation: i64,
    pub(super) authority: [u8; 32],
    pub(super) lease: digest::Lease,
}
impl Case {
    pub(super) async fn new() -> Self {
        let data = Data::new(1, 1).await;
        data.finish().await;
        let owner = data.recipients[0];
        let mut value = serde_json::to_value(&data.pack.pack).unwrap();
        value.sort_all_objects();
        let authority = *blake3::hash(&serde_json::to_vec(&value).unwrap()).as_bytes();
        let generation: i64 = sqlx::query_scalar(
            "SELECT friend_digest_generation FROM retention_notice_state WHERE user_id=$1",
        )
        .bind(owner)
        .fetch_one(&data.f.worker.pool)
        .await
        .unwrap();
        sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1 AND purpose='friendDigest'")
            .bind(owner).execute(&data.f.worker.pool).await.unwrap();
        sqlx::query("UPDATE users SET email=$2,email_verified_at=$3 WHERE id=$1")
            .bind(owner)
            .bind(format!("digest-{}@example.test", owner.simple()))
            .bind(data.f.clock.now())
            .execute(&data.f.worker.pool)
            .await
            .unwrap();
        let current = data.f.clock.now();
        let days = 7 - i64::from(current.weekday().number_days_from_monday());
        let next = (current.date() + Duration::days(days))
            .with_hms(9, 0, 0)
            .unwrap()
            .assume_utc();
        data.f.clock.advance((next - current).whole_seconds());
        let week = digest::Window::at(data.f.clock.now()).unwrap().week();
        let id = data
            .f
            .enqueue(
                "email.friend_digest",
                json!({"type":"send","owner":owner,"week":week.date().to_string()}),
            )
            .await;
        let token = Uuid::now_v7();
        sqlx::query(
            "UPDATE jobs SET status='running',attempts=1,lease_id=$2,locked_until=$3 WHERE id=$1",
        )
        .bind(id)
        .bind(token)
        .bind(next + Duration::hours(2))
        .execute(&data.f.worker.pool)
        .await
        .unwrap();
        Self {
            data,
            owner,
            week,
            generation,
            authority,
            lease: digest::Lease { id, token },
        }
    }
    async fn inputs(&self) -> (Transaction<'static, Postgres>, digest::Hint) {
        let hint = digest::hint(
            &mut self.data.f.worker.pool.acquire().await.unwrap(),
            self.owner,
            self.week,
        )
        .await
        .unwrap();
        let mut tx = locked(&self.data.f, &hint.accounts()).await;
        digest::lock_inputs(&mut tx, &hint).await.unwrap();
        let actual = digest::hint(&mut tx, self.owner, self.week).await.unwrap();
        assert!(digest::same_hint(&hint, &actual));
        (tx, actual)
    }
    pub(super) async fn prepare(&self) -> digest::Attempt {
        let (mut tx, _) = self.inputs().await;
        let result = digest::prepare(
            &mut tx,
            self.owner,
            self.week,
            self.generation,
            self.authority,
            self.lease,
            &|| self.data.f.clock.now(),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        result
    }
    pub(super) async fn seal(&self) -> digest::Selection {
        self.prepare().await;
        let (mut tx, hint) = self.inputs().await;
        let selection = ready(
            digest::select(
                &hint,
                self.generation,
                &vec![digest::Decision::Visible; hint.members().count()],
            )
            .unwrap(),
        );
        digest::seal(
            &mut tx,
            &hint,
            &selection,
            self.authority,
            self.lease,
            &|| self.data.f.clock.now(),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        selection
    }
    pub(super) async fn attempt(&self) -> digest::Attempt {
        digest::load_attempt(
            &mut self.data.f.worker.pool.acquire().await.unwrap(),
            self.owner,
            self.week,
        )
        .await
        .unwrap()
        .unwrap()
    }
    pub(super) async fn saved(&self) -> digest::Selection {
        digest::load_selection(
            &mut self.data.f.worker.pool.acquire().await.unwrap(),
            &self.attempt().await,
        )
        .await
        .unwrap()
    }
    pub(super) fn target(&self) -> current::CurrentTarget {
        current::CurrentTarget::from_trusted(
            Target {
                level: "signal-01",
                seed: &self.data.pack.pack.levels["signal-01"]
                    .spec
                    .seed
                    .to_string(),
                sim: &self.data.pack.pack.sim_version,
                content: &self.data.pack.pack.content_version,
            },
            self.authority,
        )
        .unwrap()
    }
    pub(super) async fn warm(&self) {
        for _ in 0..4 {
            let mut tx = locked(&self.data.f, &[self.owner]).await;
            let status =
                current::request(&mut tx, self.owner, &self.target(), self.data.f.clock.now())
                    .await
                    .unwrap();
            tx.commit().await.unwrap();
            if matches!(status, current::Status::Ready(_)) {
                return;
            }
            let id:Uuid=sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.current.refresh' AND status='pending' ORDER BY run_at,id LIMIT 1")
                .fetch_one(&self.data.f.worker.pool).await.unwrap();
            let job = claim(&self.data.f, id).await;
            self.data.worker.dispatch(&job).await.unwrap();
            self.data.worker.finish(&job, Ok(())).await.unwrap();
        }
        panic!("current did not become Ready");
    }
    pub(super) async fn close(self) {
        self.data.f.close().await;
    }
}
fn ready(result: digest::Resolved) -> digest::Selection {
    match result {
        digest::Resolved::Ready(value) => value,
        digest::Resolved::Pending => panic!("unexpected Pending"),
    }
}
pub(super) async fn claim(f: &Fixture, id: Uuid) -> cogore_worker::Job {
    let lease = Uuid::now_v7();
    let row=sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1 AND status='pending' RETURNING kind,payload,attempts,max_attempts")
        .bind(id).bind(lease).bind(f.clock.now()+Duration::seconds(60)).fetch_one(&f.worker.pool).await.unwrap();
    cogore_worker::Job {
        id,
        lease,
        kind: row.get("kind"),
        payload: row.get("payload"),
        attempt: row.get("attempts"),
        max_attempts: row.get("max_attempts"),
    }
}
async fn rejected(tx: &mut Transaction<'_, Postgres>, query: &str) {
    sqlx::query("SAVEPOINT digest_rejection")
        .execute(&mut **tx)
        .await
        .unwrap();
    assert!(
        sqlx::query(sqlx::AssertSqlSafe(query.to_owned()))
            .execute(&mut **tx)
            .await
            .is_err(),
        "bad state was accepted"
    );
    sqlx::query("ROLLBACK TO SAVEPOINT digest_rejection")
        .execute(&mut **tx)
        .await
        .unwrap();
    sqlx::query("RELEASE SAVEPOINT digest_rejection")
        .execute(&mut **tx)
        .await
        .unwrap();
}

#[tokio::test]
async fn one_seal_copies_full_evidence_and_one_start_survives_restart() {
    let c = Case::new().await;
    let selected = c.seal().await;
    assert_eq!(selected.members().len(), 1);
    assert!(digest::same_selection(&selected, &c.saved().await));
    let attempt = c.attempt().await;
    assert!(attempt.sealed().is_some());
    assert_eq!(attempt.state(), digest::State::Pending);
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert_eq!(
        digest::daily_matches(&mut tx, &selected).await.unwrap(),
        [true]
    );
    assert!(
        digest::start(&mut tx, &selected, c.authority, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        !digest::start(&mut tx, &selected, c.authority, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    assert!(
        digest::finish(&mut tx, c.owner, c.week, true, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    let attempt = c.attempt().await;
    assert_eq!(attempt.state(), digest::State::Complete);
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    assert!(
        !digest::finish(&mut tx, c.owner, c.week, false, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    c.close().await;
}
#[tokio::test]
async fn hidden_removal_is_terminal_empty_and_cannot_refill() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let empty = ready(digest::retain(&selected, &[digest::Decision::Hidden]).unwrap());
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    digest::remove(&mut tx, &selected, &empty, c.lease, &|| {
        c.data.f.clock.now()
    })
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(c.saved().await.members().is_empty());
    assert_eq!(c.attempt().await.state(), digest::State::Skipped);
    let (mut tx, hint) = c.inputs().await;
    assert!(
        digest::seal(&mut tx, &hint, &selected, c.authority, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .is_err()
    );
    tx.rollback().await.unwrap();
    let row = c.prepare().await;
    assert_eq!(row.state(), digest::State::Skipped);
    c.close().await;
}
#[tokio::test]
async fn empty_week_seals_skipped_and_cannot_start_or_change_generation() {
    let c = Case::new().await;
    c.prepare().await;
    let (mut tx, hint) = c.inputs().await;
    let empty = ready(
        digest::select(
            &hint,
            c.generation,
            &vec![digest::Decision::Hidden; hint.members().count()],
        )
        .unwrap(),
    );
    digest::seal(&mut tx, &hint, &empty, c.authority, c.lease, &|| {
        c.data.f.clock.now()
    })
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let attempt = c.attempt().await;
    assert_eq!(attempt.state(), digest::State::Skipped);
    assert!(attempt.sealed().is_some());
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    rejected(
        &mut tx,
        "UPDATE friend_digest_attempts SET generation=generation+1",
    )
    .await;
    rejected(&mut tx, "UPDATE friend_digest_attempts SET state='pending'").await;
    rejected(
        &mut tx,
        "UPDATE friend_digest_attempts SET authority_hash=decode(repeat('01',32),'hex')",
    )
    .await;
    tx.commit().await.unwrap();
    c.close().await;
}
#[tokio::test]
async fn sql_guards_reject_partial_copies_bad_identity_and_state_edges() {
    let c = Case::new().await;
    c.prepare().await;
    let (mut tx, hint) = c.inputs().await;
    let selected =
        ready(digest::select(&hint, c.generation, &[digest::Decision::Visible]).unwrap());
    digest::seal(&mut tx, &hint, &selected, c.authority, c.lease, &|| {
        c.data.f.clock.now()
    })
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    for query in [
        "UPDATE friend_digest_selection SET slot=3",
        "UPDATE friend_digest_selection SET source_cost=0",
        "UPDATE friend_digest_selection SET source_cost='NaN'::float8",
        "UPDATE friend_digest_selection SET bucket=bucket+7",
        "UPDATE friend_digest_selection SET old_cost_run=NULL",
        "UPDATE friend_digest_attempts SET week_start=week_start+1",
        "UPDATE friend_digest_attempts SET selection_sealed_at=prepared_at-INTERVAL '1 second'",
        "UPDATE friend_digest_attempts SET state='complete',completed_at=prepared_at",
        "UPDATE friend_digest_attempts SET state='started',started_at=(week_start+7+TIME '10:00') AT TIME ZONE 'UTC'",
        "UPDATE friend_digest_attempts SET state='started',started_at=(week_start+7+TIME '08:59:59') AT TIME ZONE 'UTC'",
    ] {
        rejected(&mut tx, query).await;
    }
    tx.commit().await.unwrap();
    assert!(digest::same_selection(&selected, &c.saved().await));
    c.close().await;
}
#[tokio::test]
async fn stale_lease_rolls_back_every_attempt_and_selection_write() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let before = c.attempt().await;
    let stale = digest::Lease {
        id: c.lease.id,
        token: Uuid::now_v7(),
    };
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        digest::start(&mut tx, &selected, c.authority, stale, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .is_err()
    );
    tx.rollback().await.unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    let empty = ready(digest::retain(&selected, &[digest::Decision::Hidden]).unwrap());
    assert!(
        digest::remove(&mut tx, &selected, &empty, stale, &|| c.data.f.clock.now())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        digest::skip(&mut tx, c.owner, c.week, stale, &|| c.data.f.clock.now())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert_eq!(before, c.attempt().await);
    assert!(digest::same_selection(&selected, &c.saved().await));
    c.close().await;
}
#[tokio::test]
async fn uncertain_start_never_returns_to_pending_under_another_job() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        digest::start(&mut tx, &selected, c.authority, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        digest::finish(&mut tx, c.owner, c.week, false, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Uncertain);
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    rejected(
        &mut tx,
        "UPDATE friend_digest_attempts SET state='pending',started_at=NULL",
    )
    .await;
    assert!(
        !digest::start(&mut tx, &selected, c.authority, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    c.close().await;
}
#[tokio::test]
async fn ready_peek_and_visibility_never_write_jobs_or_checkpoints() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let snapshot = |pool: sqlx::PgPool| async move {
        sqlx::query_scalar::<_,serde_json::Value>("SELECT jsonb_build_object('jobs',(SELECT jsonb_agg(to_jsonb(j) ORDER BY id) FROM jobs j),'checkpoints',(SELECT jsonb_agg(to_jsonb(c) ORDER BY id) FROM notice_current_checkpoints c))").fetch_one(&pool).await.unwrap()
    };
    let before = snapshot(c.data.f.worker.pool.clone()).await;
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert_eq!(
        current::peek_ready(&mut tx, c.owner, &c.target())
            .await
            .unwrap(),
        None
    );
    assert!(matches!(
        visible::check_ready(
            &mut tx,
            c.owner,
            selected.members()[0].reference(),
            &c.target(),
            c.data.f.clock.now()
        )
        .await
        .unwrap(),
        visible::CurrentStatus::Pending
    ));
    tx.commit().await.unwrap();
    assert_eq!(before, snapshot(c.data.f.worker.pool.clone()).await);
    c.warm().await;
    let before = snapshot(c.data.f.worker.pool.clone()).await;
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        current::peek_ready(&mut tx, c.owner, &c.target())
            .await
            .unwrap()
            .is_some()
    );
    assert!(matches!(
        visible::check_ready(
            &mut tx,
            c.owner,
            selected.members()[0].reference(),
            &c.target(),
            c.data.f.clock.now()
        )
        .await
        .unwrap(),
        visible::CurrentStatus::Visible(_)
    ));
    tx.commit().await.unwrap();
    assert_eq!(before, snapshot(c.data.f.worker.pool.clone()).await);
    append_metrics(&c.data.f, &c.data.pack, c.owner, 1, [90.0, 20.0, 3.0]).await;
    let before = snapshot(c.data.f.worker.pool.clone()).await;
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert_eq!(
        current::peek_ready(&mut tx, c.owner, &c.target())
            .await
            .unwrap(),
        None
    );
    tx.commit().await.unwrap();
    assert_eq!(before, snapshot(c.data.f.worker.pool.clone()).await);
    assert!(digest::same_selection(&selected, &c.saved().await));
    c.close().await;
}
#[tokio::test]
async fn lock_wait_uses_fresh_clock_and_cannot_start_at_ten() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let mut blocker = c.data.f.worker.pool.begin().await.unwrap();
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
        .bind(c.lease.id)
        .execute(&mut *blocker)
        .await
        .unwrap();
    let pool = c.data.f.worker.pool.clone();
    let clock = c.data.f.clock.clone();
    let saved = selected.clone();
    let lease = c.lease;
    let authority = c.authority;
    let started = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
            .bind(saved.accounts())
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        let result = digest::start(&mut tx, &saved, authority, lease, &|| clock.now()).await;
        tx.rollback().await.unwrap();
        result
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))",
        )
        .bind(blocker_pid)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
        if waiting {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "job did not wait on the owned lease row"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    c.data.f.clock.advance(3600);
    blocker.commit().await.unwrap();
    assert!(started.await.unwrap().is_err());
    assert_eq!(c.attempt().await.state(), digest::State::Pending);
    assert!(digest::same_selection(&selected, &c.saved().await));
    c.close().await;
}
#[tokio::test]
async fn changed_generation_and_pack_cannot_create_another_week_attempt() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    let old = digest::prepare(
        &mut tx,
        c.owner,
        c.week,
        c.generation + 1,
        [1; 32],
        c.lease,
        &|| c.data.f.clock.now(),
    )
    .await
    .unwrap();
    assert_eq!(old.generation(), c.generation);
    assert_eq!(old.authority(), Some(c.authority));
    assert!(
        !digest::start(&mut tx, &selected, [1; 32], c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    assert!(digest::same_selection(&selected, &c.saved().await));
    c.close().await;
}
#[tokio::test]
async fn source_deletion_removes_child_and_keeps_week_identity() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    let rejected = sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(c.data.source)
        .execute(&mut *tx)
        .await
        .unwrap_err();
    assert_eq!(
        rejected.as_database_error().and_then(|error| error.code()),
        Some("23503".into())
    );
    tx.rollback().await.unwrap();
    assert!(digest::same_selection(&selected, &c.saved().await));

    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    let mut removed = 0;
    loop {
        let rows = sqlx::query(
            "SELECT recipient_id,purpose FROM notice_record_decisions WHERE source_run_id=$1 ORDER BY recipient_id,purpose LIMIT 32 FOR UPDATE",
        )
        .bind(c.data.source)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        if rows.is_empty() {
            break;
        }
        for row in rows {
            let recipient: Uuid = row.get("recipient_id");
            let purpose: String = row.get("purpose");
            removed += sqlx::query("DELETE FROM notice_record_decisions WHERE source_run_id=$1 AND recipient_id=$2 AND purpose=$3")
                .bind(c.data.source)
                .bind(recipient)
                .bind(purpose)
                .execute(&mut *tx)
                .await
                .unwrap()
                .rows_affected();
        }
    }
    assert!(removed > 0);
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
    let mut tx = locked(&c.data.f, &[c.owner]).await;
    assert!(
        !digest::start(&mut tx, &c.saved().await, c.authority, c.lease, &|| c
            .data
            .f
            .clock
            .now())
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    c.close().await;
}

pub(super) async fn finish_source(data: &Data, source: Uuid) {
    for _ in 0..24 {
        let phase: String =
            sqlx::query_scalar("SELECT phase FROM notice_record_sources WHERE source_run_id=$1")
                .bind(source)
                .fetch_one(&data.f.worker.pool)
                .await
                .unwrap();
        if matches!(phase.as_str(), "done" | "skipped") {
            return;
        }
        let id:Uuid=sqlx::query_scalar("SELECT id FROM jobs WHERE kind='notice.record.source' AND payload->>'runId'=$1 AND status='pending' ORDER BY run_at,id LIMIT 1")
            .bind(source.to_string()).fetch_one(&data.f.worker.pool).await.unwrap();
        let job = claim(&data.f, id).await;
        data.worker.dispatch(&job).await.unwrap();
        data.worker.finish(&job, Ok(())).await.unwrap();
    }
    panic!("source did not finish");
}
#[tokio::test]
async fn seven_processing_days_read_twenty_one_and_copy_exact_first_three() {
    let data = Data::new(1, 1).await;
    data.finish().await;
    let owner = data.recipients[0];
    let now = data.f.clock.now();
    let days = 7 - i64::from(now.weekday().number_days_from_monday());
    let monday = (now.date() + Duration::days(days)).midnight().assume_utc();
    data.f.clock.advance((monday - now).whole_seconds());
    let week = digest::Week::checked(monday.date()).unwrap();
    assert_eq!(monday.weekday(), Weekday::Monday);
    let mut all = vec![];
    for day in 0..7 {
        for _ in 0..3 {
            let peer = account(&data.f).await;
            let mut tx = locked(&data.f, &[peer, owner]).await;
            notice_history::accept_friendship(&mut tx, peer, owner, data.f.clock.now())
                .await
                .unwrap();
            notice_history::finalize(&mut tx, data.f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
            append_metrics(&data.f, &data.pack, peer, 1, [100.0, 20.0, 3.0]).await;
            let source = append_metrics(&data.f, &data.pack, peer, 1, [40.0, 20.0, 3.0]).await[0];
            finish_source(&data, source).await;
            all.push(source);
        }
        sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1 AND purpose='friendDigest' AND bucket=$2").bind(owner).bind(data.f.clock.now().date()).execute(&data.f.worker.pool).await.unwrap();
        data.f
            .clock
            .advance(if day == 6 { 86400 + 9 * 3600 } else { 86400 });
    }
    let hint = digest::hint(
        &mut data.f.worker.pool.acquire().await.unwrap(),
        owner,
        week,
    )
    .await
    .unwrap();
    assert_eq!(hint.members().count(), 21);
    assert_eq!(hint.accounts().len(), 22);
    let generation = hint.members().next().unwrap().generation();
    let selected =
        ready(digest::select(&hint, generation, &[digest::Decision::Visible; 21]).unwrap());
    assert_eq!(
        selected
            .members()
            .iter()
            .map(|member| member.reference().candidate.source)
            .collect::<Vec<_>>(),
        all[..3]
    );
    let plans:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT user_id,purpose,bucket FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest' AND bucket>=$2 AND bucket<$2+7 ORDER BY bucket LIMIT 7")
        .bind(owner).bind(week.date()).fetch_one(&data.f.worker.pool).await.unwrap();
    assert_eq!(plans[0]["Plan"]["Actual Rows"].as_f64(), Some(7.0));
    eprintln!("Digest seven-key plan: {plans}");
    data.f.close().await;
}

const COPY_DAILY: &str = "INSERT INTO friend_digest_selection(user_id,week_start,slot,bucket,generation,purpose,source_slot,peer_id,visibility_epoch,incarnation,level_ref,sim_version,content_version,seed,source_run_id,source_revision,source_at,metrics,source_cost,source_p99,source_parts,old_cost,old_p99,old_parts,target_cost,target_p99,target_parts,old_cost_run,old_p99_run,old_parts_run,target_cost_run,target_p99_run,target_parts_run) SELECT r.user_id,$2,$3,r.bucket,b.generation,r.purpose,r.slot,r.peer_id,r.visibility_epoch,r.incarnation,r.level_ref,r.sim_version,r.content_version,r.seed,r.source_run_id,r.source_revision,r.source_at,r.metrics,r.source_cost,r.source_p99,r.source_parts,r.old_cost,r.old_p99,r.old_parts,r.target_cost,r.target_p99,r.target_parts,r.old_cost_run,r.old_p99_run,r.old_parts_run,r.target_cost_run,r.target_p99_run,r.target_parts_run FROM notice_record_refs r JOIN notice_record_batches b USING(user_id,purpose,bucket) WHERE r.user_id=$1 AND r.purpose='friendDigest' AND r.bucket>=$2 AND r.bucket<$2+7 ORDER BY r.bucket,r.slot LIMIT 1";

#[tokio::test]
async fn direct_insert_rejects_fourth_duplicate_and_unsealed_commit() {
    let c = Case::new().await;
    c.prepare().await;
    let (mut tx, _) = c.inputs().await;
    sqlx::query("SAVEPOINT fourth")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        sqlx::query(COPY_DAILY)
            .bind(c.owner)
            .bind(c.week.date())
            .bind(3_i16)
            .execute(&mut *tx)
            .await
            .is_err()
    );
    sqlx::query("ROLLBACK TO SAVEPOINT fourth")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(COPY_DAILY)
        .bind(c.owner)
        .bind(c.week.date())
        .bind(0_i16)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("SAVEPOINT duplicate")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        sqlx::query(COPY_DAILY)
            .bind(c.owner)
            .bind(c.week.date())
            .bind(1_i16)
            .execute(&mut *tx)
            .await
            .is_err()
    );
    sqlx::query("ROLLBACK TO SAVEPOINT duplicate")
        .execute(&mut *tx)
        .await
        .unwrap();
    // The row exists only inside this transaction. It cannot survive a crash
    // or commit without the one durable weekly seal.
    assert!(tx.commit().await.is_err());
    assert!(c.saved().await.members().is_empty());
    assert!(c.attempt().await.sealed().is_none());
    let selected = c.seal().await;
    let (mut tx, _) = c.inputs().await;
    assert!(
        sqlx::query(COPY_DAILY)
            .bind(c.owner)
            .bind(c.week.date())
            .bind(1_i16)
            .execute(&mut *tx)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert!(digest::same_selection(&selected, &c.saved().await));
    c.close().await;
}

#[tokio::test]
async fn old_unsealed_ledger_is_not_rewritten_or_given_new_authority() {
    let f = Fixture::at_version(Some(202610030032)).await;
    let owner = account(&f).await;
    let now = f.clock.now();
    let days = 7 - i64::from(now.weekday().number_days_from_monday());
    let next = (now.date() + Duration::days(days))
        .with_hms(9, 0, 0)
        .unwrap()
        .assume_utc();
    f.clock.advance((next - now).whole_seconds());
    let week = digest::Window::at(f.clock.now()).unwrap().week();
    sqlx::query("INSERT INTO friend_digest_attempts(user_id,week_start,generation,prepared_at,state) VALUES($1,$2,0,$3,'pending')")
        .bind(owner).bind(week.date()).bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let row = digest::load_attempt(&mut f.worker.pool.acquire().await.unwrap(), owner, week)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.authority(), None);
    assert_eq!(row.sealed(), None);
    assert_eq!(row.state(), digest::State::Pending);
    let id = f
        .enqueue(
            "email.friend_digest",
            json!({"type":"send","owner":owner,"week":week.date().to_string()}),
        )
        .await;
    let job = claim(&f, id).await;
    let lease = digest::Lease {
        id,
        token: job.lease,
    };
    let mut tx = locked(&f, &[owner]).await;
    let again = digest::prepare(&mut tx, owner, week, 0, [7; 32], lease, &|| f.clock.now())
        .await
        .unwrap();
    assert_eq!(row, again);
    assert!(
        digest::skip(&mut tx, owner, week, lease, &|| f.clock.now())
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
    let row = digest::load_attempt(&mut f.worker.pool.acquire().await.unwrap(), owner, week)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.state(), digest::State::Skipped);
    assert_eq!(row.authority(), None);
    f.close().await;
}

#[tokio::test]
async fn ready_peek_rejects_changed_authority_and_unaccepted_local_writes() {
    let c = Case::new().await;
    let selected = c.seal().await;
    c.warm().await;
    let target = c.target();
    let changed = current::CurrentTarget::from_trusted(target.target(), [9; 32]).unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        current::peek_ready(&mut tx, c.owner, &target)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        current::peek_ready(&mut tx, c.owner, &changed)
            .await
            .unwrap()
            .is_none()
    );
    let run = selected.members()[0].reference().target.runs()[0].unwrap();
    sqlx::query(
        "UPDATE runs SET report=jsonb_set(report,'{costUsdMonth}','79'::jsonb) WHERE id=$1",
    )
    .bind(run)
    .execute(&mut *tx)
    .await
    .unwrap();
    assert!(
        current::peek_ready(&mut tx, c.owner, &target)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let mut tx = locked(&c.data.f, &selected.accounts()).await;
    assert!(
        current::peek_ready(&mut tx, c.owner, &target)
            .await
            .unwrap()
            .is_some()
    );
    tx.commit().await.unwrap();
    c.close().await;
}

#[tokio::test]
async fn scheduler_raw_page_limits_before_any_consent_filter() {
    let c = Case::new().await;
    for _ in 0..70 {
        account(&c.data.f).await;
    }
    let all: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM users ORDER BY id")
        .fetch_all(&c.data.f.worker.pool)
        .await
        .unwrap();
    let first = digest::scan_users(&mut c.data.f.worker.pool.acquire().await.unwrap(), None)
        .await
        .unwrap();
    assert_eq!(first.owners, all[..64]);
    assert_eq!(first.after, all.get(63).copied());
    let second = digest::scan_users(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        first.after,
    )
    .await
    .unwrap();
    assert_eq!(second.owners, all[64..]);
    assert!(second.after.is_none());
    let none = digest::scan_users(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        all.last().copied(),
    )
    .await
    .unwrap();
    assert!(none.owners.is_empty());
    assert!(none.after.is_none());
    c.close().await;
}
