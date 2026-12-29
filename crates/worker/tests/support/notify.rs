use super::*;
use base64::Engine;
use std::sync::atomic::Ordering;
#[path = "notice_idle_smtp.rs"]
mod idle_chain;

fn at(f: &Fixture, when: &str) {
    let now =
        time::OffsetDateTime::parse(when, &time::format_description::well_known::Rfc3339).unwrap();
    f.clock
        .advance(now.unix_timestamp() - f.clock.unix_seconds());
}
async fn daily(f: &Fixture) {
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES(1,$1,'published','{}','manual')").bind(f.clock.now().date()).execute(&f.worker.pool).await.unwrap();
}
async fn account(f: &Fixture, zone: Option<&str>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,email,email_verified_at,prefs,created_at) VALUES($1,$2,$3,$4,$5,$4)")
        .bind(id).bind(format!("mail-{}",&id.simple().to_string()[20..])).bind(format!("{id}@example.com")).bind(f.clock.now())
        .bind(json!({"dailyReminder":true,"timezone":zone})).execute(&f.worker.pool).await.unwrap();
    id
}
fn worker(f: &Fixture, smtp: &super::smtp::Smtp) -> Worker {
    let mut config = f.config.clone();
    config.smtp_host = "127.0.0.1".into();
    config.smtp_port = smtp.port;
    config.unsubscribe_keys=cogore_common::config::Config::from_values([
        ("APP_ENV".into(),"dev".into()),("UNSUBSCRIBE_CURRENT_KEY_ID".into(),"local1".into()),
        ("UNSUBSCRIBE_KEYRING".into(),json!([{"id":"local1","key":cogore_auth::crypto::encode(&[17;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string()),
    ]).unwrap().unsubscribe_keys;
    Worker::new(f.worker.pool.clone(), f.clock.clone(), &config).unwrap()
}
async fn scan(worker: &Worker) {
    worker.schedule_daily_reminders().await.unwrap();
    assert!(worker.run_once().await.unwrap());
}
async fn queued(f: &Fixture) -> Vec<(Uuid, serde_json::Value)> {
    sqlx::query_as("SELECT id,payload FROM jobs WHERE kind='email.daily_reminder' AND payload->>'type'='send' ORDER BY id").fetch_all(&f.worker.pool).await.unwrap()
}

fn notice_keys() -> cogore_common::config::NoticeKeys {
    Config::from_values([("APP_ENV".into(),"dev".into()),("UNSUBSCRIBE_CURRENT_KEY_ID".into(),"local1".into()),("UNSUBSCRIBE_KEYRING".into(),json!([{"id":"local1","key":cogore_auth::crypto::encode(&[17;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string())]).unwrap().unsubscribe_keys.unwrap()
}
fn mail_token(letter: &str) -> String {
    let unfolded = letter.replace("\n ", "").replace("\n\t", "");
    let value = unfolded
        .lines()
        .find_map(|line| line.strip_prefix("List-Unsubscribe: "))
        .expect("Every reminder has its list header");
    assert!(value.starts_with('<') && value.ends_with('>'));
    let token = value
        .trim_end_matches('>')
        .rsplit_once("/v1/unsubscribe/")
        .unwrap()
        .1;
    assert!(cogore_auth::unsubscribe::check(&notice_keys(), token).is_ok());
    assert!(
        unfolded
            .lines()
            .any(|line| line == "List-Unsubscribe-Post: List-Unsubscribe=One-Click")
    );
    token.into()
}

#[tokio::test]
async fn three_real_reminders_keep_the_first_link_and_unsubscribe_stops_future_smtp() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    let uid = account(&f, None).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    for n in 1..=3 {
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published','{}','manual')").bind(n).bind(f.clock.now().date()).execute(&f.worker.pool).await.unwrap();
        scan(&worker).await;
        assert!(worker.run_once().await.unwrap());
        assert_eq!(smtp.letters.lock().await.len(), n as usize);
        f.clock.advance(24 * 3600);
    }
    let first = mail_token(&smtp.letters.lock().await[0]);
    let retained: i64 =
        sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(retained, 3);
    cogore_auth::notices::consume(&f.worker.pool, &notice_keys(), &first, f.clock.as_ref())
        .await
        .unwrap();
    let enabled: bool =
        sqlx::query_scalar("SELECT prefs->'dailyReminder'='true'::jsonb FROM users WHERE id=$1")
            .bind(uid)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert!(!enabled);
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES(4,$1,'published','{}','manual')").bind(f.clock.now().date()).execute(&f.worker.pool).await.unwrap();
    scan(&worker).await;
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(smtp.letters.lock().await.len(), 3);
    f.close().await;
}

#[tokio::test]
async fn all_eleven_locales_send_the_fixed_headers_and_a_visible_unsubscribe_link() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let mut recipients = Vec::new();
    for locale in [
        "en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr",
    ] {
        let id = account(&f, None).await;
        recipients.push((id, locale));
        sqlx::query("UPDATE users SET locale=$2 WHERE id=$1")
            .bind(id)
            .bind(locale)
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    for _ in 0..11 {
        assert!(worker.run_once().await.unwrap());
    }
    let letters = smtp.letters.lock().await;
    assert_eq!(letters.len(), 11);
    for letter in letters.iter() {
        let token = mail_token(letter);
        assert!(letter.contains("text/plain"));
        assert!(letter.contains("text/html"));
        assert!(letter.contains("/v1/unsubscribe/"));
        assert!(token.len() <= 160);
        let (_, locale) = recipients
            .iter()
            .find(|(id, _)| letter.contains(&format!("{id}@example.com")))
            .unwrap();
        if let Ok(directory) = std::env::var("TEST_NOTICE_MIME_OUTPUT") {
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                std::path::Path::new(&directory).join(format!("{locale}.eml")),
                letter,
            )
            .unwrap();
        }
        let text_path = format!(
            "{}/../../packages/i18n/messages/{locale}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let texts: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(text_path).unwrap()).unwrap();
        let label = texts["email.dailyReminder.unsubscribe"].as_str().unwrap();
        let boundary = letter
            .split_once("boundary=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let mut decoded_parts = 0;
        for part in letter.split(&format!("--{boundary}")) {
            let Some((headers, body)) = part.trim_start().split_once("\n\n") else {
                continue;
            };
            if !headers.contains("Content-Type: text/") {
                continue;
            }
            let bytes = if headers.contains("Content-Transfer-Encoding: base64") {
                let joined = body.lines().collect::<String>();
                base64::engine::general_purpose::STANDARD
                    .decode(joined)
                    .unwrap()
            } else if headers.contains("Content-Transfer-Encoding: 7bit") {
                assert!(body.is_ascii());
                body.as_bytes().to_vec()
            } else {
                assert!(headers.contains("Content-Transfer-Encoding: quoted-printable"));
                let joined = body.replace("=\n", "");
                let mut bytes = Vec::new();
                let mut at = 0;
                while at < joined.len() {
                    let rest = &joined.as_bytes()[at..];
                    if rest.len() >= 3
                        && rest[0] == b'='
                        && rest[1].is_ascii_hexdigit()
                        && rest[2].is_ascii_hexdigit()
                    {
                        bytes.push(
                            u8::from_str_radix(std::str::from_utf8(&rest[1..3]).unwrap(), 16)
                                .unwrap(),
                        );
                        at += 3;
                    } else {
                        bytes.push(rest[0]);
                        at += 1;
                    }
                }
                bytes
            };
            let decoded = String::from_utf8(bytes).unwrap();
            assert!(
                decoded.contains(label),
                "Visible localized stop label: {locale}"
            );
            assert!(decoded.contains("/v1/unsubscribe/"));
            if headers.contains("text/html") {
                assert!(decoded.contains(&format!("lang=\"{locale}\"")));
                assert!(decoded.contains(&format!(">{label}</a>")));
            }
            decoded_parts += 1;
        }
        assert_eq!(decoded_parts, 2, "Plain and HTML parts: {locale}");
    }
    drop(letters);
    f.close().await;
}

#[tokio::test]
async fn a_full_token_store_defers_smtp_without_consuming_or_removing_old_links() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let user = account(&f, None).await;
    let keys = notice_keys();
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    for _ in 0..256 {
        assert!(
            cogore_auth::notices::issue(
                &mut tx,
                &keys,
                user,
                cogore_auth::notices::Purpose::DailyReminder,
                f.clock.now()
            )
            .await
            .unwrap()
            .is_some()
        );
    }
    tx.commit().await.unwrap();
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    assert!(worker.run_once().await.unwrap());
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    let job = queued(&f).await.remove(0);
    assert_eq!(f.status(job.0).await, "pending");
    assert!(job.1.get("deliveryStatus").is_none());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 256);
    assert!(!worker.run_once().await.unwrap());
    f.clock.advance(3600);
    assert!(worker.run_once().await.unwrap());
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    f.close().await;
}
#[tokio::test]
async fn reminders_use_current_verified_email_local_smtp_and_one_claim_per_local_date() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    let user = account(&f, None).await;
    let unknown = account(&f, Some("Unknown/Zone")).await;
    for change in [
        "prefs='{}'::jsonb",
        "email_verified_at=NULL",
        "deleted_at=now()",
        "banned_until='2099-01-01'::timestamptz",
    ] {
        let id = account(&f, Some("UTC")).await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET {change} WHERE id=$1"
        )))
        .bind(id)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    }
    worker.schedule_daily_reminders().await.unwrap();
    worker.schedule_daily_reminders().await.unwrap();
    assert!(worker.run_once().await.unwrap());
    let jobs = queued(&f).await;
    assert_eq!(jobs.len(), 1);
    assert_ne!(jobs[0].1["userId"], unknown.to_string());
    sqlx::query("UPDATE users SET email='changed@example.com' WHERE id=$1")
        .bind(user)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let (a, b) = tokio::join!(worker.run_once(), worker.run_once());
    assert_ne!(a.unwrap(), b.unwrap());
    let letters = smtp.letters.lock().await;
    assert_eq!(letters.len(), 1);
    let letter = &letters[0];
    assert!(letter.contains("changed@example.com"));
    assert!(!letter.contains(&format!("{user}@example.com")));
    assert!(letter.contains("multipart/alternative"));
    assert!(letter.contains("text/plain"));
    assert!(letter.contains("text/html"));
    assert!(letter.contains("/daily/1"));
    assert!(letter.contains("/settings"));
    assert!(!letter.contains("<img"));
    drop(letters);
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "complete");
    worker.schedule_daily_reminders().await.unwrap();
    assert!(!worker.run_once().await.unwrap());
    f.close().await;
}
#[tokio::test]
async fn accepted_data_with_lost_reply_is_terminal_uncertain_and_never_sent_again() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    account(&f, None).await;
    let smtp = super::smtp::Smtp::new(true).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    assert!(worker.run_once().await.unwrap());
    let rows = queued(&f).await;
    assert_eq!(rows[0].1["deliveryStatus"], "started");
    assert_eq!(f.status(rows[0].0).await, "failed");
    let error: String = sqlx::query_scalar("SELECT last_error FROM jobs WHERE id=$1")
        .bind(rows[0].0)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(error, "Delivery uncertain");
    f.clock.advance(61);
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    f.close().await;
}
#[tokio::test]
async fn crash_after_start_before_smtp_does_not_send_or_mark_delivery_complete() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    account(&f, None).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let paused = worker
        .clone()
        .with_reminder_gate_for_test(reached.clone(), release)
        .with_heartbeat_for_test(std::time::Duration::from_millis(50));
    let task = tokio::spawn(async move { paused.run_once().await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let row = queued(&f).await.remove(0);
    assert_eq!(row.1["deliveryStatus"], "started");
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    // The account lock and persisted start marker must not block renewal.
    f.clock.advance(30);
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let until: time::OffsetDateTime =
                sqlx::query_scalar("SELECT locked_until FROM jobs WHERE id=$1")
                    .bind(row.0)
                    .fetch_one(&f.worker.pool)
                    .await
                    .unwrap();
            if until >= f.clock.now() + Duration::seconds(60) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("Lease renewal must complete while the account lock is held");
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    f.clock.advance(61);
    assert!(worker.run_once().await.unwrap());
    assert_eq!(f.status(row.0).await, "failed");
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "started");
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    assert!(smtp.letters.lock().await.is_empty());
    f.close().await;
}
#[tokio::test]
async fn opt_out_and_local_date_are_rechecked_after_the_scan() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let a = account(&f, None).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{dailyReminder}','false') WHERE id=$1")
        .bind(a)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    assert!(worker.run_once().await.unwrap());
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "skipped");
    let b = account(&f, None).await;
    f.enqueue(
        "email.daily_reminder",
        json!({"type":"scan","hour":f.clock.unix_seconds().div_euclid(3600)}),
    )
    .await;
    assert!(worker.run_once().await.unwrap());
    f.clock.advance(86400);
    assert!(worker.run_once().await.unwrap());
    let rows = queued(&f).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].1["userId"], b.to_string());
    assert_eq!(rows[1].1["deliveryStatus"], "skipped");
    assert!(smtp.letters.lock().await.is_empty());
    f.close().await;
}
#[tokio::test]
async fn quarter_hour_time_zones_schedule_exact_local_nine_without_an_early_send() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T03:00:00Z");
    daily(&f).await;
    account(&f, Some("Asia/Kathmandu")).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    assert_eq!(queued(&f).await.len(), 1);
    assert!(!worker.run_once().await.unwrap());
    let due: time::OffsetDateTime =
        sqlx::query_scalar("SELECT run_at FROM jobs WHERE payload->>'type'='send'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(due, f.clock.now() + Duration::minutes(15));
    f.clock.advance(899);
    assert!(!worker.run_once().await.unwrap());
    f.clock.advance(1);
    assert!(worker.run_once().await.unwrap());
    assert_eq!(smtp.letters.lock().await.len(), 1);
    f.enqueue(
        "email.daily_reminder",
        json!({"type":"scan","hour":f.clock.unix_seconds().div_euclid(3600)}),
    )
    .await;
    assert!(worker.run_once().await.unwrap());
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(queued(&f).await.len(), 1);
    f.close().await;
}
#[tokio::test]
async fn dst_repeat_does_not_send_in_the_repeated_hour_or_duplicate_the_local_date() {
    let f = Fixture::new().await;
    at(&f, "2026-11-01T05:30:00Z");
    daily(&f).await;
    account(&f, Some("America/New_York")).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    assert!(queued(&f).await.is_empty());
    at(&f, "2026-11-01T06:30:00Z");
    scan(&worker).await;
    assert!(queued(&f).await.is_empty());
    at(&f, "2026-11-01T14:00:00Z");
    scan(&worker).await;
    assert!(worker.run_once().await.unwrap());
    assert_eq!(smtp.letters.lock().await.len(), 1);
    f.enqueue(
        "email.daily_reminder",
        json!({"type":"scan","hour":f.clock.unix_seconds().div_euclid(3600)}),
    )
    .await;
    assert!(worker.run_once().await.unwrap());
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(queued(&f).await.len(), 1);
    f.close().await;
}
#[tokio::test]
async fn reminder_scan_pages_and_retries_are_bounded() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    for _ in 0..65 {
        account(&f, None).await;
    }
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    worker.schedule_daily_reminders().await.unwrap();
    let job = worker.claim().await.unwrap().unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.dispatch(&job).await.unwrap();
    assert_eq!(queued(&f).await.len(), 64);
    let scans: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE payload->>'type'='scan'")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(scans, 2);
    worker.finish(&job, Ok(())).await.unwrap();
    sqlx::query("UPDATE jobs SET run_at=$1 WHERE payload->>'type'='send'")
        .bind(f.clock.now() + Duration::hours(1))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    assert!(worker.run_once().await.unwrap());
    assert_eq!(queued(&f).await.len(), 65);
    assert!(smtp.letters.lock().await.is_empty());
    f.close().await;
}

#[tokio::test]
async fn native_daily_completion_before_or_after_scan_prevents_a_reminder() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let a = account(&f, None).await;
    let b = account(&f, None).await;
    let path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack =
        cogore_common::content::load(std::path::Path::new(&path), cogore_sim::SIM_VERSION).unwrap();
    sqlx::query("UPDATE daily_levels SET level_spec=$1 WHERE n=1")
        .bind(json!(pack.levels["signal-01"].spec))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    async fn complete(f: &Fixture, pack: &cogore_content::CorePack, user: Uuid) {
        let run =
            super::leaderboards::run(f, pack, user, Some(&pack.content_version), f.clock.now())
                .await;
        let mut tx = super::notice_history::locked(f, &[user]).await;
        sqlx::query("UPDATE runs SET mode='daily',level_ref='daily:1' WHERE id=$1")
            .bind(run)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO daily_results(n,user_id,run_id,score,created_at) SELECT 1,user_id,id,score,created_at FROM runs WHERE id=$1").bind(run).execute(&mut *tx).await.unwrap();
        cogore_db::notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    complete(&f, &pack, a).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    async fn finish_exact(f: &Fixture, worker: &Worker, id: Uuid) {
        // A finalized native run can enqueue source work before a reminder.
        // Keep real claims and prove the exact expected job completed.
        for _ in 0..16 {
            let state = f.status(id).await;
            if state == "done" {
                return;
            }
            assert_eq!(state, "pending");
            assert!(worker.run_once().await.unwrap());
        }
        assert_eq!(f.status(id).await, "done", "Exact job exceeded16 claims");
    }
    worker.schedule_daily_reminders().await.unwrap();
    let scan: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE dedupe_key=$1")
        .bind(format!(
            "email.daily_reminder:scan:{}",
            f.clock.unix_seconds().div_euclid(3600)
        ))
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    finish_exact(&f, &worker, scan).await;
    assert_eq!(queued(&f).await.len(), 1);
    assert_eq!(queued(&f).await[0].1["userId"], b.to_string());
    let send = queued(&f).await[0].0;
    complete(&f, &pack, b).await;
    finish_exact(&f, &worker, send).await;
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "skipped");
    assert!(smtp.letters.lock().await.is_empty());
    f.close().await;
}

#[tokio::test]
async fn eligibility_uses_the_clock_after_waiting_for_a_profile_write() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:59:59Z");
    daily(&f).await;
    let user = account(&f, None).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    let mut lock = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user)
        .fetch_one(&mut *lock)
        .await
        .unwrap();
    let task = tokio::spawn(async move { worker.run_once().await });
    tokio::time::timeout(std::time::Duration::from_secs(5),async{
        loop{
            let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE%')").fetch_one(&f.worker.pool).await.unwrap();
            if waiting{break;}
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    f.clock.advance(1);
    lock.commit().await.unwrap();
    assert!(task.await.unwrap().unwrap());
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "skipped");
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    f.close().await;
}

#[tokio::test]
async fn stalled_smtp_has_a_bounded_attempt_and_a_terminal_uncertain_result() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    account(&f, None).await;
    let smtp = super::smtp::Smtp::stall().await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    let started = std::time::Instant::now();
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(12), worker.run_once())
            .await
            .expect("The SMTP attempt must stop at its ten-second bound")
            .unwrap()
    );
    assert!(started.elapsed() >= std::time::Duration::from_secs(9));
    let row = queued(&f).await.remove(0);
    assert_eq!(row.1["deliveryStatus"], "started");
    assert_eq!(f.status(row.0).await, "failed");
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    assert!(!worker.run_once().await.unwrap());
    f.close().await;
}

#[tokio::test]
async fn idle_day_fifteen_stops_real_smtp_and_keeps_one_pause_item() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    let uid = account(&f, None).await;
    sqlx::query("UPDATE users SET created_at=$2 WHERE id=$1")
        .bind(uid)
        .bind(f.clock.now() - Duration::days(15))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    for n in 1..=2 {
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published','{}','manual')")
            .bind(n).bind(f.clock.now().date()).execute(&f.worker.pool).await.unwrap();
        scan(&worker).await;
        assert!(worker.run_once().await.unwrap());
        assert!(smtp.letters.lock().await.is_empty());
        let (epoch, notified): (i64, i64) = sqlx::query_as(
            "SELECT idle_epoch,pause_notice_epoch FROM retention_notice_state WHERE user_id=$1",
        )
        .bind(uid)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
        assert_eq!((epoch, notified), (1, 1));
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused'",
        )
        .bind(uid)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
        assert_eq!(count, 1);
        let tokens: i64 =
            sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
                .bind(uid)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap();
        assert_eq!(tokens, 0);
        f.clock.advance(24 * 3600);
    }
    f.close().await;
}

#[tokio::test]
async fn a_started_send_that_crosses_idle_before_smtp_is_skipped_once() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let uid = account(&f, None).await;
    sqlx::query("UPDATE users SET created_at=$2 WHERE id=$1")
        .bind(uid)
        .bind(f.clock.now() - Duration::hours(336) + Duration::seconds(1))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let paused = worker
        .clone()
        .with_reminder_gate_for_test(reached.clone(), release.clone());
    let task = tokio::spawn(async move { paused.run_once().await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let row = queued(&f).await.remove(0);
    assert_eq!(row.1["deliveryStatus"], "started");
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    f.clock.advance(1);
    release.add_permits(1);
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    );
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "skipped");
    assert_eq!(f.status(row.0).await, "done");
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    assert!(smtp.letters.lock().await.is_empty());
    let pauses: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused'",
    )
    .bind(uid)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(pauses, 1);
    // The already committed link remains retained. It is not proof of delivery.
    let tokens: i64 =
        sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(tokens, 1);
    assert!(!worker.run_once().await.unwrap());
    f.close().await;
}

#[tokio::test]
async fn lost_lease_after_idle_state_work_rolls_back_the_pause_item() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    daily(&f).await;
    let uid = account(&f, None).await;
    sqlx::query("UPDATE users SET created_at=$2 WHERE id=$1")
        .bind(uid)
        .bind(f.clock.now() - Duration::days(15))
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    let job = worker.claim().await.unwrap().unwrap();
    let mut lock = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
        .bind(job.id)
        .fetch_one(&mut *lock)
        .await
        .unwrap();
    let job_id = job.id;
    let task = tokio::spawn(async move { worker.dispatch(&job).await });
    tokio::time::timeout(std::time::Duration::from_secs(1),async {
        loop {
            let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'SELECT true FROM jobs WHERE id=$1%')")
                .fetch_one(&f.worker.pool).await.unwrap();
            if waiting { break }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
        .bind(job_id)
        .bind(Uuid::now_v7())
        .execute(&mut *lock)
        .await
        .unwrap();
    lock.commit().await.unwrap();
    assert!(matches!(task.await.unwrap(), Err(JobError::LeaseLost)));
    let pauses: i64 = sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
        .bind(uid)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    let states: i64 =
        sqlx::query_scalar("SELECT count(*) FROM retention_notice_state WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!((pauses, states), (0, 0));
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    f.close().await;
}

#[tokio::test]
async fn a_started_send_that_leaves_the_local_slot_before_smtp_is_skipped() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:59:59Z");
    daily(&f).await;
    let uid = account(&f, None).await;
    let smtp = super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    scan(&worker).await;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let paused = worker
        .clone()
        .with_reminder_gate_for_test(reached.clone(), release.clone());
    let task = tokio::spawn(async move { paused.run_once().await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let row = queued(&f).await.remove(0);
    assert_eq!(row.1["deliveryStatus"], "started");
    f.clock.advance(1);
    release.add_permits(1);
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    );
    assert_eq!(queued(&f).await[0].1["deliveryStatus"], "skipped");
    assert_eq!(f.status(row.0).await, "done");
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    assert!(smtp.letters.lock().await.is_empty());
    let pauses: i64 = sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
        .bind(uid)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(pauses, 0);
    assert!(!worker.run_once().await.unwrap());
    f.close().await;
}
