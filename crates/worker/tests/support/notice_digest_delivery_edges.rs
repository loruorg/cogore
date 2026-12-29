//! Real SMTP checks for saved weekly identity, live account state and write failure.
use super::*;

async fn prepared(
    c: &Case,
    smtp: &super::super::smtp::Smtp,
) -> (
    tokio::task::JoinHandle<Result<(), JobError>>,
    Arc<tokio::sync::Semaphore>,
) {
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let sender =
        worker(c, smtp).with_digest_prepare_gate_for_test(reached.clone(), release.clone());
    let owned = job(c);
    let task = tokio::spawn(async move { sender.dispatch(&owned).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Pending);
    assert_eq!(token_count(c).await, 0);
    (task, release)
}

#[tokio::test]
async fn final_account_wait_uses_current_email_and_locale_or_rejects_unverified_email() {
    for unverified in [false, true] {
        let c = Case::new().await;
        c.warm().await;
        let smtp = super::super::smtp::Smtp::new(false).await;
        let (task, release) = prepared(&c, &smtp).await;
        let mut guard = super::super::notice_history::locked(&c.data.f, &[c.owner]).await;
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *guard)
            .await
            .unwrap();
        sqlx::query("UPDATE users SET email='changed-weekly@example.test',locale='de',email_verified_at=CASE WHEN $2 THEN NULL ELSE $3 END WHERE id=$1")
            .bind(c.owner).bind(unverified).bind(c.data.f.clock.now()).execute(&mut *guard).await.unwrap();
        release.add_permits(1);
        super::super::notice_retention_races::blocked(
            &c.data.f.worker.pool,
            pid,
            "SELECT id FROM users WHERE id=ANY",
        )
        .await;
        assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
        guard.commit().await.unwrap();
        task.await.unwrap().unwrap();
        if unverified {
            assert_eq!(c.attempt().await.state(), digest::State::Skipped);
            assert_eq!(token_count(&c).await, 0);
            assert!(smtp.letters.lock().await.is_empty());
            sqlx::query("UPDATE users SET email_verified_at=$2 WHERE id=$1")
                .bind(c.owner)
                .bind(c.data.f.clock.now())
                .execute(&c.data.f.worker.pool)
                .await
                .unwrap();
            worker(&c, &smtp).dispatch(&job(&c)).await.unwrap();
            assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
        } else {
            assert_eq!(c.attempt().await.state(), digest::State::Complete);
            assert_eq!(token_count(&c).await, 1);
            let letters = smtp.letters.lock().await;
            assert_eq!(letters.len(), 1);
            assert!(letters[0].contains("changed-weekly@example.test"));
            let fixed = cogore_common::digest_text::load("de", 1).unwrap();
            for text in parts(&letters[0]) {
                assert!(text.contains(&fixed.count));
                assert!(text.contains(&fixed.settings));
                assert!(text.contains(&fixed.stop));
            }
        }
        c.close().await;
    }
}

#[tokio::test]
async fn timezone_change_and_off_on_consent_cannot_send_again_in_the_same_week() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::super::smtp::Smtp::new(false).await;
    let sender = worker(&c, &smtp);
    sender.dispatch(&job(&c)).await.unwrap();
    let before = c.attempt().await;
    let saved = c.saved().await;
    for enabled in [false, true] {
        let mut tx = super::super::notice_history::locked(&c.data.f, &[c.owner]).await;
        sqlx::query("UPDATE users SET prefs=jsonb_set(jsonb_set(prefs,'{friendRecordDigest}',$2),'{timezone}',$3) WHERE id=$1")
            .bind(c.owner).bind(json!(enabled)).bind(json!(if enabled {"Pacific/Auckland"} else {"America/New_York"})).execute(&mut *tx).await.unwrap();
        cogore_auth::notices::advance(
            &mut tx,
            c.owner,
            cogore_auth::notices::Purpose::FriendDigest,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let id = c
            .data
            .f
            .enqueue(
                "email.friend_digest",
                json!({"type":"send","owner":c.owner,"week":c.week.date().to_string()}),
            )
            .await;
        let duplicate = claim(&c.data.f, id).await;
        sender.dispatch(&duplicate).await.unwrap();
        sender.finish(&duplicate, Ok(())).await.unwrap();
        assert_eq!(c.attempt().await, before);
        assert!(digest::same_selection(&c.saved().await, &saved));
        assert_eq!(smtp.letters.lock().await.len(), 1);
        assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
        assert_eq!(token_count(&c).await, 1);
    }
    c.close().await;
}

#[tokio::test]
async fn crash_after_preparation_before_start_allows_exactly_one_later_smtp_attempt() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::super::smtp::Smtp::new(false).await;
    let (task, _release) = prepared(&c, &smtp).await;
    let saved = c.saved().await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    let sender = worker(&c, &smtp);
    sender.dispatch(&job(&c)).await.unwrap();
    sender.dispatch(&job(&c)).await.unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Complete);
    assert!(digest::same_selection(&c.saved().await, &saved));
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    assert_eq!(token_count(&c).await, 1);
    c.close().await;
}

#[tokio::test]
async fn accepted_smtp_then_failed_completion_write_never_sends_again_on_restart() {
    let c = Case::new().await;
    c.warm().await;
    // Add a rejecting test constraint. All fixed identity and state guards stay on.
    // The actual completion UPDATE must fail after the local server accepts DATA.
    sqlx::raw_sql("CREATE FUNCTION test_reject_digest_complete() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.state='complete' THEN RAISE EXCEPTION 'test completion write failed'; END IF; RETURN NEW; END; $$; CREATE TRIGGER test_reject_digest_complete BEFORE UPDATE ON friend_digest_attempts FOR EACH ROW EXECUTE FUNCTION test_reject_digest_complete();")
        .execute(&c.data.f.worker.pool).await.unwrap();
    let smtp = super::super::smtp::Smtp::new(false).await;
    assert!(matches!(
        worker(&c, &smtp).dispatch(&job(&c)).await,
        Err(JobError::DeliveryUncertain)
    ));
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    assert_eq!(c.attempt().await.state(), digest::State::Started);
    assert_eq!(token_count(&c).await, 1);
    sqlx::raw_sql("DROP TRIGGER test_reject_digest_complete ON friend_digest_attempts; DROP FUNCTION test_reject_digest_complete();")
        .execute(&c.data.f.worker.pool).await.unwrap();
    let restarted = worker(&c, &smtp);
    assert!(matches!(
        restarted.dispatch(&job(&c)).await,
        Err(JobError::DeliveryUncertain)
    ));
    restarted.dispatch(&job(&c)).await.unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Uncertain);
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    assert_eq!(token_count(&c).await, 1);
    c.close().await;
}
