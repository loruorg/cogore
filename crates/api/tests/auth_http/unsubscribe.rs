use super::*;
use cogore_auth::notices::{self, Purpose};

fn key_config(current: u8, ids: &[u8]) -> Vec<(String, String)> {
    vec![("UNSUBSCRIBE_CURRENT_KEY_ID".into(),format!("k{current}")),("UNSUBSCRIBE_KEYRING".into(),json!(ids.iter().map(|id|json!({"id":format!("k{id}"),"key":cogore_auth::crypto::encode(&[*id;32]),"verifyUntil":"2035-01-01T00:00:00Z"})).collect::<Vec<_>>()).to_string())]
}
fn keys(current: u8, ids: &[u8]) -> cogore_common::config::NoticeKeys {
    let mut values = key_config(current, ids);
    values.push(("APP_ENV".into(), "dev".into()));
    Config::from_values(values)
        .unwrap()
        .unsubscribe_keys
        .unwrap()
}
async fn user(f: &Fixture, cookie: &str) -> Value {
    assert_status(
        f.request("GET", "/v1/me", Some(cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await
}
async fn settings(f: &Fixture, cookie: &str) -> Value {
    let response = f
        .request("GET", "/v1/me/notice-settings", Some(cookie))
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "private, no-store");
    assert_status(response, 200).await
}

async fn enable(f: &Fixture, cookie: &str, generation: &str, status: u16) -> Value {
    assert_status(
        f.request("POST", "/v1/me/notices/dailyReminder/enable", Some(cookie))
            .json(&json!({"expectedGeneration":generation}))
            .send()
            .await
            .unwrap(),
        status,
    )
    .await
}
async fn issue(
    f: &Fixture,
    user: Uuid,
    keys: &cogore_common::config::NoticeKeys,
) -> Option<String> {
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    let token = notices::issue(&mut tx, keys, user, Purpose::DailyReminder, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    token
}
async fn post(f: &Fixture, token: &str) -> Response {
    // Deliberately omit cookie, Origin, CSRF, and content-type headers.
    f.client
        .post(format!("{}/v1/unsubscribe/{token}", f.base))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn sessionless_unsubscribe_preserves_scanner_safety_and_requires_explicit_fresh_enable() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("notice@example.com").await;
    let uid = Uuid::parse_str(user(&f, &cookie).await["id"].as_str().unwrap()).unwrap();
    assert_eq!(settings(&f, &cookie).await["items"][0]["generation"], "0");
    let bad = assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"prefs":{"dailyReminder":true,"sound":true}}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(bad["code"], "notice.explicit_enable");
    assert_eq!(user(&f, &cookie).await["prefs"]["sound"], false);
    assert_eq!(enable(&f, &cookie, "0", 200).await["generation"], "1");
    let token = issue(&f, uid, &keys(1, &[1])).await.unwrap();
    for method in [reqwest::Method::GET, reqwest::Method::HEAD] {
        let response = f
            .client
            .request(method.clone(), format!("{}/v1/unsubscribe/{token}", f.base))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["referrer-policy"], "no-referrer");
        assert_eq!(response.headers()["x-robots-tag"], "noindex, nofollow");
        assert!(
            response.headers()["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("style-src 'nonce-")
        );
        let body = response.text().await.unwrap();
        if method == reqwest::Method::HEAD {
            assert!(body.is_empty());
        } else {
            assert!(body.contains("<form method=\"post\""));
            assert!(!body.contains("notice@example.com"));
            assert!(!body.contains("<script"));
        }
        assert_eq!(user(&f, &cookie).await["prefs"]["dailyReminder"], true);
    }
    for body in ["other=1", "List-Unsubscribe=One-Click&other=1"] {
        assert_status(
            f.client
                .post(format!("{}/v1/unsubscribe/{token}", f.base))
                .body(body)
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    assert_status(
        f.client
            .post(format!("{}/v1/unsubscribe/{token}", f.base))
            .body("x".repeat(65))
            .send()
            .await
            .unwrap(),
        413,
    )
    .await;
    assert_status(
        f.client
            .post(format!("{}/v1/unsubscribe/{token}", f.base))
            .body("List-Unsubscribe=One-Click")
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    assert_eq!(user(&f, &cookie).await["prefs"]["dailyReminder"], false);
    assert_eq!(
        enable(&f, &cookie, "1", 409).await["code"],
        "notice.stale_generation"
    );
    assert_eq!(enable(&f, &cookie, "2", 200).await["generation"], "3");
    assert_status(post(&f, &token).await, 204).await;
    assert_eq!(user(&f, &cookie).await["prefs"]["dailyReminder"], true);
    for invalid in [
        "-1",
        "+1",
        "01",
        " 3",
        "3.0",
        "9223372036854775808",
        "9999999999999999999",
    ] {
        enable(&f, &cookie, invalid, 400).await;
    }
    sqlx::query("UPDATE retention_notice_state SET daily_reminder_generation=9007199254740993 WHERE user_id=$1").bind(uid).execute(&f.pool).await.unwrap();
    assert_eq!(
        settings(&f, &cookie).await["items"][0]["generation"],
        "9007199254740993"
    );
    assert_eq!(
        enable(&f, &cookie, "9007199254740993", 200).await["generation"],
        "9007199254740994"
    );
    sqlx::query("UPDATE retention_notice_state SET daily_reminder_generation=9223372036854775807 WHERE user_id=$1").bind(uid).execute(&f.pool).await.unwrap();
    enable(&f, &cookie, "9223372036854775807", 503).await;
    assert_eq!(
        settings(&f, &cookie).await["items"][0]["generation"],
        "9223372036854775807"
    );
    f.close().await;
}

#[tokio::test]
async fn registry_retains_all_rotated_verifiers_and_rejects_missing_changed_or_short_keys() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("rotate@example.com").await;
    let uid = Uuid::parse_str(user(&f, &cookie).await["id"].as_str().unwrap()).unwrap();
    enable(&f, &cookie, "0", 200).await;
    let first = issue(&f, uid, &keys(1, &[1])).await.unwrap();
    let second = issue(&f, uid, &keys(2, &[1, 2])).await.unwrap();
    let third = issue(&f, uid, &keys(3, &[1, 2, 3])).await.unwrap();
    assert!(
        notices::startup(&f.pool, Some(&keys(3, &[2, 3])), f.clock.now())
            .await
            .is_err()
    );
    assert!(
        notices::startup(&f.pool, None, f.clock.now())
            .await
            .is_err()
    );
    let mut changed = keys(3, &[1, 2, 3]);
    changed.entries.get_mut("k1").unwrap().key = keys(4, &[4]).entries["k4"].key.clone();
    assert!(
        notices::startup(&f.pool, Some(&changed), f.clock.now())
            .await
            .is_err()
    );
    let mut short = keys(3, &[1, 2, 3]);
    short.entries.get_mut("k1").unwrap().verify_until = f.clock.now() + time::Duration::days(89);
    assert!(
        notices::startup(&f.pool, Some(&short), f.clock.now())
            .await
            .is_err()
    );
    // A process that passed startup before the rotation must check again in
    // the issuance transaction. It cannot use its stale, incomplete ring.
    let mut stale = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(uid)
        .execute(&mut *stale)
        .await
        .unwrap();
    assert!(
        notices::issue(
            &mut stale,
            &keys(1, &[1]),
            uid,
            Purpose::DailyReminder,
            f.clock.now()
        )
        .await
        .is_err()
    );
    stale.rollback().await.unwrap();
    let final_keys = keys(3, &[1, 2, 3]);
    for token in [&first, &second, &third] {
        assert!(cogore_auth::unsubscribe::check(&final_keys, token).is_ok());
    }
    notices::consume(&f.pool, &final_keys, &first, f.clock.as_ref())
        .await
        .unwrap();
    assert_eq!(user(&f, &cookie).await["prefs"]["dailyReminder"], false);
    let retained: i64 =
        sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(retained, 3);
    // Used and stale-generation links still require their verifier until expiry.
    assert!(
        notices::startup(&f.pool, Some(&keys(3, &[2, 3])), f.clock.now())
            .await
            .is_err()
    );
    assert!(
        sqlx::query(
            "UPDATE unsubscribe_keys SET fingerprint=decode(repeat('01',32),'hex') WHERE id='k1'"
        )
        .execute(&f.pool)
        .await
        .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM unsubscribe_keys WHERE id='k1'")
            .execute(&f.pool)
            .await
            .is_err()
    );
    f.close().await;
}

#[tokio::test]
async fn token_bound_defers_without_removing_a_valid_old_link_and_only_expired_rows_leave() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("bounded@example.com").await;
    let uid = Uuid::parse_str(user(&f, &cookie).await["id"].as_str().unwrap()).unwrap();
    enable(&f, &cookie, "0", 200).await;
    let keys = keys(1, &[1]);
    let first = issue(&f, uid, &keys).await.unwrap();
    for _ in 1..256 {
        assert!(issue(&f, uid, &keys).await.is_some());
    }
    assert!(issue(&f, uid, &keys).await.is_none());
    assert_status(post(&f, &first).await, 204).await;
    assert!(issue(&f, uid, &keys).await.is_none());
    f.clock.advance(90 * 24 * 3600);
    assert!(issue(&f, uid, &keys).await.is_some());
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(remaining, 1);
    // The retained verifier can authenticate an expired link, without a change.
    assert_status(post(&f, &first).await, 204).await;
    f.close().await;
}

async fn wait_locks(f: &Fixture, count: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(5),async {
        loop {
            let waiting:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'SELECT%FROM users WHERE id=$1 FOR NO KEY UPDATE'").fetch_one(&f.pool).await.unwrap();
            if waiting>=count {break;}
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.expect("The real HTTP request must wait for the account row");
}

#[tokio::test]
async fn stale_full_prefs_and_old_enable_waiting_behind_unsubscribe_cannot_restore_consent() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("race-notice@example.com").await;
    let current = user(&f, &cookie).await;
    let uid = Uuid::parse_str(current["id"].as_str().unwrap()).unwrap();
    enable(&f, &cookie, "0", 200).await;
    let before = user(&f, &cookie).await;
    let token = issue(&f, uid, &keys(1, &[1])).await.unwrap();
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .unwrap();
    let url = format!("{}/v1/unsubscribe/{token}", f.base);
    let client = f.client.clone();
    let unsubscribe = tokio::spawn(async move { client.post(url).send().await.unwrap() });
    wait_locks(&f, 1).await;
    let patch = f
        .request("PATCH", "/v1/me", Some(&cookie))
        .json(&json!({"prefs":before["prefs"],"locale":"fr"}));
    let stale = tokio::spawn(async move { patch.send().await.unwrap() });
    wait_locks(&f, 2).await;
    let request = f
        .request("POST", "/v1/me/notices/dailyReminder/enable", Some(&cookie))
        .json(&json!({"expectedGeneration":"1"}));
    let old_enable = tokio::spawn(async move { request.send().await.unwrap() });
    wait_locks(&f, 3).await;
    tx.commit().await.unwrap();
    assert_status(unsubscribe.await.unwrap(), 204).await;
    assert_eq!(
        assert_status(stale.await.unwrap(), 409).await["code"],
        "notice.explicit_enable"
    );
    assert_eq!(
        assert_status(old_enable.await.unwrap(), 409).await["code"],
        "notice.stale_generation"
    );
    let after = user(&f, &cookie).await;
    assert_eq!(after["prefs"]["dailyReminder"], false);
    assert_eq!(after["locale"], before["locale"]);
    assert_eq!(settings(&f, &cookie).await["items"][0]["generation"], "2");
    enable(&f, &cookie, "2", 200).await;
    f.close().await;
}

#[tokio::test]
async fn notice_enable_rechecks_revoked_session_after_wait_and_deleted_tokens_are_generic() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("revoked-notice@example.com").await;
    let uid = Uuid::parse_str(user(&f, &cookie).await["id"].as_str().unwrap()).unwrap();
    enable(&f, &cookie, "0", 200).await;
    let token = issue(&f, uid, &keys(1, &[1])).await.unwrap();
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .unwrap();
    let request = f
        .request("POST", "/v1/me/notices/dailyReminder/enable", Some(&cookie))
        .json(&json!({"expectedGeneration":"1"}));
    let pending = tokio::spawn(async move { request.send().await.unwrap() });
    wait_locks(&f, 1).await;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(pending.await.unwrap(), 401).await;
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(uid)
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(post(&f, &token).await, 204).await;
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(remaining, 0);
    f.close().await;
}

#[tokio::test]
async fn issuance_requires_the_complete_ninety_day_verifier_lifetime() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("lifetime@example.com").await;
    let uid = Uuid::parse_str(user(&f, &cookie).await["id"].as_str().unwrap()).unwrap();
    enable(&f, &cookie, "0", 200).await;
    let mut short = keys(1, &[1]);
    short.entries.get_mut("k1").unwrap().verify_until =
        f.clock.now() + time::Duration::days(90) - time::Duration::nanoseconds(1);
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        notices::issue(&mut tx, &short, uid, Purpose::DailyReminder, f.clock.now())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
        .bind(uid)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let mut exact = keys(1, &[1]);
    exact.entries.get_mut("k1").unwrap().verify_until = f.clock.now() + time::Duration::days(90);
    assert!(issue(&f, uid, &exact).await.is_some());
    f.clock.advance(1);
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        notices::issue(&mut tx, &exact, uid, Purpose::DailyReminder, f.clock.now())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn scanner_confirmation_selects_all_locales_without_account_data_or_mutation() {
    let f = Fixture::with_config(key_config(1, &[1])).await;
    let cookie = f.signin("scanner-locales@example.com").await;
    let uid = Uuid::parse_str(user(&f, &cookie).await["id"].as_str().unwrap()).unwrap();
    enable(&f, &cookie, "0", 200).await;
    let token = issue(&f, uid, &keys(1, &[1])).await.unwrap();
    let url = format!("{}/v1/unsubscribe/{token}", f.base);
    for locale in [
        "en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko",
    ] {
        let texts = cogore_common::notice_text::load(locale).unwrap();
        for method in [reqwest::Method::GET, reqwest::Method::HEAD] {
            let response = f
                .client
                .request(method.clone(), &url)
                .header("Accept-Language", locale)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), 200);
            assert_eq!(response.headers()["content-language"], texts.tag);
            assert!(response.headers().get_all("vary").iter().any(|value| {
                value
                    .to_str()
                    .unwrap()
                    .split(',')
                    .any(|name| name.trim().eq_ignore_ascii_case("Accept-Language"))
            }));
            let html = response.text().await.unwrap();
            if method == reqwest::Method::GET {
                assert!(html.contains(&format!("<html lang=\"{}\">", texts.tag)));
                assert!(html.contains(&format!(
                    "<h1>{}</h1>",
                    cogore_common::notice_text::escape(&texts.stop)
                )));
                assert!(html.contains(&format!(
                    "<p>{}</p>",
                    cogore_common::notice_text::escape(&texts.confirmation)
                )));
                assert!(!html.contains("scanner-locales@example.com"));
                assert!(!html.contains("<script"));
            } else {
                assert!(html.is_empty());
            }
        }
    }
    for (header, expected) in [
        ("de;q=0.8,ru;q=0.8".to_owned(), "de"),
        ("de;q=0,ru;q=0.001".to_owned(), "ru"),
        ("pt-PT".to_owned(), "pt-BR"),
        ("zh-CN".to_owned(), "zh-Hans"),
        ("fr,".repeat(17), "en"),
        (format!("de,{}", "x".repeat(510)), "en"),
    ] {
        let response = f
            .client
            .get(&url)
            .header("Accept-Language", header)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-language"], expected);
    }
    assert_eq!(user(&f, &cookie).await["prefs"]["dailyReminder"], true);
    assert_eq!(settings(&f, &cookie).await["items"][0]["generation"], "1");
    let used: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1 AND used_at IS NOT NULL",
    )
    .bind(uid)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(used, 0);
    f.close().await;
}
