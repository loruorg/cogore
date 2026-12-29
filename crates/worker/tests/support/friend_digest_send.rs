//! Local SMTP and lease proof over explicit scalar fixtures. These cases do
//! not claim native HTTP gameplay or four-profile browser coverage.
use super::friend_digest::{Case, claim};
use super::*;
use cogore_db::notice_history::digest;
use std::sync::atomic::Ordering;
#[path = "notice_digest_delivery_edges.rs"]
mod delivery_edges;
fn worker(c: &Case, smtp: &super::smtp::Smtp) -> Worker {
    let mut config = c.data.f.config.clone();
    config.smtp_host = "127.0.0.1".into();
    config.smtp_port = smtp.port;
    config.content_pack_path = Some(c.data.pack.path.to_string_lossy().into());
    config.unsubscribe_keys = keys_config().unsubscribe_keys;
    Worker::new(
        c.data.f.worker.pool.clone(),
        c.data.f.clock.clone(),
        &config,
    )
    .unwrap()
}
fn keys_config() -> Config {
    Config::from_values([("APP_ENV".into(),"dev".into()),("UNSUBSCRIBE_CURRENT_KEY_ID".into(),"digest1".into()),("UNSUBSCRIBE_KEYRING".into(),json!([{"id":"digest1","key":cogore_auth::crypto::encode(&[19;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string())]).unwrap()
}
fn job(c: &Case) -> cogore_worker::Job {
    cogore_worker::Job {
        id: c.lease.id,
        lease: c.lease.token,
        kind: "email.friend_digest".into(),
        payload: json!({"type":"send","owner":c.owner,"week":c.week.date().to_string()}),
        attempt: 1,
        max_attempts: 4,
    }
}
async fn token_count(c: &Case) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1 AND purpose='friendDigest'",
    )
    .bind(c.owner)
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn ready_guard_allows_atomic_token_start_and_heartbeat_without_second_mail() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let worker = worker(&c, &smtp).with_digest_gate_for_test(reached.clone(), release.clone());
    let run = worker.clone();
    let owned = job(&c);
    let task = tokio::spawn(async move { run.dispatch(&owned).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Started);
    assert_eq!(token_count(&c).await, 1);
    tokio::time::timeout(std::time::Duration::from_secs(1), worker.renew(&job(&c)))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    release.add_permits(1);
    task.await.unwrap().unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(c.attempt().await.state(), digest::State::Complete);
    worker.dispatch(&job(&c)).await.unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(token_count(&c).await, 1);
    c.close().await;
}
#[tokio::test]
async fn held_checkpoint_write_lock_does_not_block_ready_reads_or_token_start() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let prepared = Arc::new(tokio::sync::Notify::new());
    let release_prepare = Arc::new(tokio::sync::Semaphore::new(0));
    let started = Arc::new(tokio::sync::Notify::new());
    let release_send = Arc::new(tokio::sync::Semaphore::new(0));
    let worker = worker(&c, &smtp)
        .with_digest_prepare_gate_for_test(prepared.clone(), release_prepare.clone())
        .with_digest_gate_for_test(started.clone(), release_send.clone());
    let run = worker.clone();
    let owned = job(&c);
    let task = tokio::spawn(async move { run.dispatch(&owned).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), prepared.notified())
        .await
        .unwrap();
    // This connection holds only the checkpoint, after preparation committed.
    // It does not hold the account guard needed by the real sender.
    let mut held = c.data.f.worker.pool.begin().await.unwrap();
    let before:serde_json::Value=sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE user_id=$1 AND state='ready' FOR UPDATE").bind(c.owner).fetch_one(&mut *held).await.unwrap();
    let mut read = super::notice_history::locked(&c.data.f, &[c.owner]).await;
    let best = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        cogore_db::notice_history::current::peek_ready(&mut read, c.owner, &c.target()),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(best.is_some());
    read.commit().await.unwrap();
    release_prepare.add_permits(1);
    tokio::time::timeout(std::time::Duration::from_secs(5), started.notified())
        .await
        .unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Started);
    assert_eq!(token_count(&c).await, 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    let after: serde_json::Value = sqlx::query_scalar(
        "SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE user_id=$1 AND state='ready'",
    )
    .bind(c.owner)
    .fetch_one(&mut *held)
    .await
    .unwrap();
    assert_eq!(before, after);
    // Keep the row lock through the real SMTP path as well.
    release_send.add_permits(1);
    tokio::time::timeout(std::time::Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 1);
    held.rollback().await.unwrap();
    c.close().await;
}
#[tokio::test]
async fn token_full_retains_exact_seal_and_only_schedules_same_slot_continuation() {
    let c = Case::new().await;
    c.warm().await;
    let selected = c.seal().await;
    let before = c.attempt().await;
    let config = keys_config();
    let keys = config.unsubscribe_keys.as_ref().unwrap();
    let mut tx = super::notice_history::locked(&c.data.f, &[c.owner]).await;
    for _ in 0..256 {
        assert!(
            cogore_auth::notices::issue(
                &mut tx,
                keys,
                c.owner,
                cogore_auth::notices::Purpose::FriendDigest,
                c.data.f.clock.now()
            )
            .await
            .unwrap()
            .is_some()
        );
    }
    tx.commit().await.unwrap();
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&c, &smtp);
    worker.dispatch(&job(&c)).await.unwrap();
    assert_eq!(before, c.attempt().await);
    assert!(digest::same_selection(&selected, &c.saved().await));
    assert_eq!(token_count(&c).await, 256);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    let at: time::OffsetDateTime =
        sqlx::query_scalar("SELECT run_at FROM jobs WHERE dedupe_key=$1")
            .bind(format!("email.friend_digest:continue:{}", c.lease.id))
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(at, c.data.f.clock.now() + Duration::seconds(5));
    assert!(at < digest::Window::at(c.data.f.clock.now()).unwrap().end());
    c.close().await;
}
#[tokio::test]
async fn lost_data_reply_and_timeout_leave_one_irreversible_start() {
    for stall in [false, true] {
        let c = Case::new().await;
        c.warm().await;
        let smtp = if stall {
            super::smtp::Smtp::stall().await
        } else {
            super::smtp::Smtp::new(true).await
        };
        let worker = worker(&c, &smtp);
        assert!(matches!(
            worker.dispatch(&job(&c)).await,
            Err(JobError::DeliveryUncertain)
        ));
        assert_eq!(smtp.letters.lock().await.len(), 1);
        worker.dispatch(&job(&c)).await.unwrap();
        assert_eq!(c.attempt().await.state(), digest::State::Uncertain);
        worker.dispatch(&job(&c)).await.unwrap();
        assert_eq!(smtp.letters.lock().await.len(), 1);
        assert_eq!(token_count(&c).await, 1);
        c.close().await;
    }
}
#[tokio::test]
async fn cancellation_after_start_never_sends_on_restart() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let worker = worker(&c, &smtp);
    let gated = worker
        .clone()
        .with_digest_gate_for_test(reached.clone(), release);
    let owned = job(&c);
    let task = tokio::spawn(async move { gated.dispatch(&owned).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert!(matches!(
        worker.dispatch(&job(&c)).await,
        Err(JobError::DeliveryUncertain)
    ));
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    assert_eq!(c.attempt().await.state(), digest::State::Uncertain);
    c.close().await;
}
#[tokio::test]
async fn final_clock_and_lease_checks_after_gate_prevent_smtp() {
    for lease_loss in [false, true] {
        let c = Case::new().await;
        c.warm().await;
        let smtp = super::smtp::Smtp::new(false).await;
        let reached = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Semaphore::new(0));
        let base = worker(&c, &smtp);
        let gated = base.with_digest_gate_for_test(reached.clone(), release.clone());
        let owned = job(&c);
        let task = tokio::spawn(async move { gated.dispatch(&owned).await });
        tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
            .await
            .unwrap();
        if lease_loss {
            sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
                .bind(c.lease.id)
                .bind(Uuid::now_v7())
                .execute(&c.data.f.worker.pool)
                .await
                .unwrap();
        } else {
            c.data.f.clock.advance(3600);
        }
        release.add_permits(1);
        let result = task.await.unwrap();
        if lease_loss {
            assert!(matches!(result, Err(JobError::DeliveryUncertain)));
        } else {
            result.unwrap();
            assert_eq!(c.attempt().await.state(), digest::State::Skipped);
        }
        assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
        assert_eq!(token_count(&c).await, 1);
        c.close().await;
    }
}
#[tokio::test]
async fn pending_preparation_preserves_members_and_never_issues_a_token() {
    let c = Case::new().await;
    let selected = c.seal().await;
    let before = c.attempt().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&c, &smtp);
    worker.dispatch(&job(&c)).await.unwrap();
    assert_eq!(before, c.attempt().await);
    assert!(digest::same_selection(&selected, &c.saved().await));
    assert_eq!(token_count(&c).await, 0);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    let refresh: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='notice.current.refresh'")
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(refresh, 1);
    c.warm().await;
    c.data.f.clock.advance(5);
    let id: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE dedupe_key=$1")
        .bind(format!("email.friend_digest:continue:{}", c.lease.id))
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    let next = claim(&c.data.f, id).await;
    worker.dispatch(&next).await.unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 1);
    c.close().await;
}
#[tokio::test]
async fn digest_daily_seal_creates_no_inbox_item_and_requires_no_session() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&c, &smtp);
    sqlx::query(
        "UPDATE notice_record_batches SET state='open' WHERE user_id=$1 AND purpose='friendDigest'",
    )
    .bind(c.owner)
    .execute(&c.data.f.worker.pool)
    .await
    .unwrap();
    let bucket: time::Date = sqlx::query_scalar(
        "SELECT bucket FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest'",
    )
    .bind(c.owner)
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    let id = c
        .data
        .f
        .enqueue(
            "notice.record.seal",
            json!({"type":"digest","owner":c.owner,"bucket":bucket.to_string()}),
        )
        .await;
    let seal = claim(&c.data.f, id).await;
    worker.dispatch(&seal).await.unwrap();
    let state: String = sqlx::query_scalar(
        "SELECT state FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest'",
    )
    .bind(c.owner)
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(state, "sealed");
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id=$1")
        .bind(c.owner)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
    worker.dispatch(&job(&c)).await.unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 1);
    let inbox: i64 = sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
        .bind(c.owner)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(inbox, 0);
    c.close().await;
}

#[tokio::test]
async fn current_change_after_prepare_releases_ready_guard_before_refresh_write() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let base = worker(&c, &smtp);
    let gated = base.with_digest_prepare_gate_for_test(reached.clone(), release.clone());
    let owned = job(&c);
    let task = tokio::spawn(async move { gated.dispatch(&owned).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let selected = c.saved().await;
    let before = c.attempt().await;
    super::record_notices::append_metrics(&c.data.f, &c.data.pack, c.owner, 1, [90.0, 20.0, 3.0])
        .await;
    release.add_permits(1);
    tokio::time::timeout(std::time::Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(c.attempt().await, before);
    assert!(digest::same_selection(&selected, &c.saved().await));
    assert_eq!(token_count(&c).await, 0);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='notice.current.refresh' AND status='pending'",
    )
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(pending, 1);
    c.close().await;
}

fn mail_token(letter: &str) -> String {
    let unfolded = letter.replace("\n ", "").replace("\n\t", "");
    assert!(
        unfolded
            .lines()
            .any(|line| line == "List-Unsubscribe-Post: List-Unsubscribe=One-Click")
    );
    let value = unfolded
        .lines()
        .find_map(|line| line.strip_prefix("List-Unsubscribe: <"))
        .unwrap()
        .trim_end_matches('>');
    value.rsplit_once("/v1/unsubscribe/").unwrap().1.into()
}
fn parts(letter: &str) -> Vec<String> {
    use base64::Engine;
    let boundary = letter
        .split_once("boundary=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let mut parts = vec![];
    for part in letter.split(&format!("--{boundary}")) {
        let Some((headers, body)) = part.trim_start().split_once("\n\n") else {
            continue;
        };
        if !headers.contains("Content-Type: text/") {
            continue;
        }
        let bytes = if headers.contains("Content-Transfer-Encoding: base64") {
            base64::engine::general_purpose::STANDARD
                .decode(body.lines().collect::<String>())
                .unwrap()
        } else if headers.contains("Content-Transfer-Encoding: quoted-printable") {
            let body = body.replace("=\n", "");
            let mut result = vec![];
            let mut index = 0;
            while index < body.len() {
                if body.as_bytes()[index] == b'=' {
                    assert!(index + 2 < body.len());
                    result.push(u8::from_str_radix(&body[index + 1..index + 3], 16).unwrap());
                    index += 3;
                } else {
                    result.push(body.as_bytes()[index]);
                    index += 1;
                }
            }
            result
        } else {
            assert!(headers.contains("Content-Transfer-Encoding: 7bit"));
            assert!(body.is_ascii());
            body.as_bytes().to_vec()
        };
        parts.push(String::from_utf8(bytes).unwrap());
    }
    assert_eq!(parts.len(), 2);
    parts
}
#[tokio::test]
async fn all_eleven_real_mime_messages_have_only_fixed_count_and_checked_links() {
    for locale in [
        "en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko",
    ] {
        let c = Case::new().await;
        c.warm().await;
        let smtp = super::smtp::Smtp::new(false).await;
        let worker = worker(&c, &smtp);
        sqlx::query("UPDATE users SET locale=$2 WHERE id=$1")
            .bind(c.owner)
            .bind(locale)
            .execute(&c.data.f.worker.pool)
            .await
            .unwrap();
        worker.dispatch(&job(&c)).await.unwrap();
        let letter = smtp.letters.lock().await[0].clone();
        let token = mail_token(&letter);
        let config = keys_config();
        assert!(
            cogore_auth::unsubscribe::check(config.unsubscribe_keys.as_ref().unwrap(), &token)
                .is_ok()
        );
        let fixed = cogore_common::digest_text::load(locale, 1).unwrap();
        let mut html = false;
        for body in parts(&letter) {
            assert!(body.contains(&fixed.count));
            assert!(body.contains(&fixed.settings));
            assert!(body.contains(&fixed.stop));
            assert!(body.contains("/settings"));
            assert!(body.contains("/v1/unsubscribe/"));
            assert!(!body.contains("history-"));
            assert!(!body.contains("/u/"));
            assert!(!body.contains("signal-01"));
            assert!(!body.contains("40.0"));
            if body.contains("<!doctype html>") {
                html = true;
                assert!(body.contains(&format!("lang=\"{}\"", fixed.tag)));
            }
        }
        assert!(html);
        c.close().await;
    }
}
#[tokio::test]
async fn three_weeks_keep_first_digest_link_without_disabling_app_notices() {
    let mut c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&c, &smtp);
    for number in 0..3 {
        if number > 0 {
            let peer = super::notice_history::account(&c.data.f).await;
            let mut tx = super::notice_history::locked(&c.data.f, &[peer, c.owner]).await;
            cogore_db::notice_history::accept_friendship(
                &mut tx,
                peer,
                c.owner,
                c.data.f.clock.now(),
            )
            .await
            .unwrap();
            cogore_db::notice_history::finalize(&mut tx, c.data.f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
            super::record_notices::append_metrics(
                &c.data.f,
                &c.data.pack,
                peer,
                1,
                [100.0, 20.0, 3.0],
            )
            .await;
            let source = super::record_notices::append_metrics(
                &c.data.f,
                &c.data.pack,
                peer,
                1,
                [40.0, 20.0, 3.0],
            )
            .await[0];
            super::friend_digest::finish_source(&c.data, source).await;
            let bucket = c.data.f.clock.now().date();
            c.data.f.clock.advance(7 * 86400);
            c.week = digest::Window::at(c.data.f.clock.now()).unwrap().week();
            let id = c
                .data
                .f
                .enqueue(
                    "notice.record.seal",
                    json!({"type":"digest","owner":c.owner,"bucket":bucket.to_string()}),
                )
                .await;
            let seal = claim(&c.data.f, id).await;
            worker.dispatch(&seal).await.unwrap();
            let id = c
                .data
                .f
                .enqueue(
                    "email.friend_digest",
                    json!({"type":"send","owner":c.owner,"week":c.week.date().to_string()}),
                )
                .await;
            let send = claim(&c.data.f, id).await;
            c.lease = digest::Lease {
                id,
                token: send.lease,
            };
        }
        worker.dispatch(&job(&c)).await.unwrap();
        assert_eq!(smtp.letters.lock().await.len(), number + 1);
    }
    let first = mail_token(&smtp.letters.lock().await[0]);
    assert_eq!(token_count(&c).await, 3);
    let config = keys_config();
    cogore_auth::notices::consume(
        &c.data.f.worker.pool,
        config.unsubscribe_keys.as_ref().unwrap(),
        &first,
        c.data.f.clock.as_ref(),
    )
    .await
    .unwrap();
    let prefs: serde_json::Value = sqlx::query_scalar("SELECT prefs FROM users WHERE id=$1")
        .bind(c.owner)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(prefs["friendRecordDigest"], false);
    assert_eq!(prefs["friendRecordNotices"], true);
    assert_eq!(token_count(&c).await, 3);
    worker.dispatch(&job(&c)).await.unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 3);
    c.close().await;
}

#[tokio::test]
async fn privacy_before_prepare_removes_the_saved_member_without_token_or_refill() {
    let c = Case::new().await;
    c.warm().await;
    c.seal().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&c, &smtp);
    let mut tx = super::notice_history::locked(&c.data.f, &[c.data.peer]).await;
    sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
        .bind(c.data.peer)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    worker.dispatch(&job(&c)).await.unwrap();
    assert!(c.saved().await.members().is_empty());
    assert_eq!(c.attempt().await.state(), digest::State::Skipped);
    assert_eq!(token_count(&c).await, 0);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(c.data.peer)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    worker.dispatch(&job(&c)).await.unwrap();
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    c.close().await;
}
#[tokio::test]
async fn smtp_guard_serializes_peer_privacy_until_the_one_send_finishes() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let base = worker(&c, &smtp);
    let gated = base.with_digest_gate_for_test(reached.clone(), release.clone());
    let owned = job(&c);
    let send = tokio::spawn(async move { gated.dispatch(&owned).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let mut edit = c.data.f.worker.pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *edit)
        .await
        .unwrap();
    let peer = c.data.peer;
    let editing = tokio::spawn(async move {
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(peer)
            .execute(&mut *edit)
            .await
            .unwrap();
        sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
            .bind(peer)
            .execute(&mut *edit)
            .await
            .unwrap();
        edit.commit().await.unwrap();
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let blocked: bool = sqlx::query_scalar("SELECT cardinality(pg_blocking_pids($1))>0")
            .bind(pid)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
        if blocked {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    release.add_permits(1);
    send.await.unwrap().unwrap();
    editing.await.unwrap();
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(c.attempt().await.state(), digest::State::Complete);
    c.close().await;
}
