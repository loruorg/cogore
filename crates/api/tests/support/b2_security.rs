use super::*;

pub(super) async fn totp_account(f: &Fixture, email: &str) -> (String, totp_rs::Totp, Vec<String>) {
    let cookie = f.signin(email).await;
    email_step_up(f, &cookie).await;
    let setup = assert_status(
        f.request("POST", "/v1/me/totp/setup", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let secret = totp_rs::Secret::try_from_base32(setup["secret"].as_str().unwrap()).unwrap();
    let totp = totp_rs::Builder::new().with_secret(secret).build().unwrap();
    let response = f
        .request("POST", "/v1/me/totp/confirm", Some(&cookie))
        .json(&json!({"code":totp.generate(f.clock.unix_seconds() as u64).to_string()}))
        .send()
        .await
        .unwrap();
    let cookie = response_cookie(&response);
    let result = assert_status(response, 200).await;
    let codes = serde_json::from_value(result["codes"].clone()).unwrap();
    (cookie, totp, codes)
}

#[tokio::test]
async fn b2_implemented_step_up_routes_enforce_the_declared_contract() {
    let f = Fixture::new().await;
    let cookie = f.signin("guard@example.test").await;
    let manifest: Vec<Value> =
        serde_json::from_str(include_str!("../../contract-routes.json")).unwrap();
    let mut checked = 0;
    for row in manifest
        .into_iter()
        .filter(|r| r["auth"] == "step_up" && r["implementation"] == "implemented")
    {
        let path = format!(
            "/v1{}",
            row["path"]
                .as_str()
                .unwrap()
                .replace("{id}", &Uuid::nil().to_string())
        );
        let body = match row["request"].as_str() {
            None => json!({}),
            Some("Code") => json!({"code":"000000"}),
            Some("PasskeyStart") => json!({"name":"Test"}),
            Some("PasskeyFinish") => json!({"challengeId":"test","credential":{}}),
            Some("EmailChange") => json!({"email":"next@example.test","turnstile":"fixture-proof"}),
            Some("EmailVerify") => json!({"email":"next@example.test","code":"000000"}),
            Some(other) => panic!("Add a real contract body for {other}"),
        };
        let response = f
            .request(
                &row["method"].as_str().unwrap().to_ascii_uppercase(),
                &path,
                Some(&cookie),
            )
            .json(&body)
            .send()
            .await
            .unwrap();
        let result = assert_status(response, 403).await;
        assert_eq!(result["code"], "auth.step_up", "{path}");
        checked += 1;
    }
    assert_eq!(checked, 13);
    f.close().await;
}

#[tokio::test]
async fn b2_mfa_limits_cross_tokens_and_ips_and_send_one_notice() {
    let f = Fixture::with_config(vec![("TRUSTED_PROXY_CIDRS".into(), "127.0.0.1/32".into())]).await;
    let (cookie, totp, _) = totp_account(&f, "mfa-limit@example.test").await;
    f.clock.advance(16 * 60);
    let valid = totp.generate(f.clock.unix_seconds() as u64).to_string();
    let wrong = if valid == "000000" {
        "000001"
    } else {
        "000000"
    };
    for index in 0..2 {
        let code = f.start("mfa-limit@example.test").await;
        let signin = assert_status(f.verify("mfa-limit@example.test", &code).await, 200).await;
        let pending = signin["pendingToken"].as_str().unwrap();
        for attempt in 0..5 {
            let status = if index == 1 && attempt == 4 { 429 } else { 400 };
            assert_status(
                f.request("POST", "/v1/auth/2fa/verify", None)
                    .header("cf-connecting-ip", format!("192.0.2.{}", index + 1))
                    .json(&json!({"pendingToken":pending,"method":"totp","code":wrong}))
                    .send()
                    .await
                    .unwrap(),
                status,
            )
            .await;
        }
        // Five failures consume this token. Correct proof cannot revive it.
        assert_status(
            f.request("POST", "/v1/auth/2fa/verify", None)
                .json(&json!({"pendingToken":pending,"method":"totp","code":valid}))
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    let code = f.start("mfa-limit@example.test").await;
    let pending = assert_status(f.verify("mfa-limit@example.test", &code).await, 200).await;
    assert_status(
        f.request("POST", "/v1/auth/2fa/verify", None)
            .json(&json!({"pendingToken":pending["pendingToken"],"method":"totp","code":valid}))
            .send()
            .await
            .unwrap(),
        429,
    )
    .await;
    for (path, body, actor) in [
        (
            "/v1/auth/2fa/passkey/start",
            json!({"pendingToken":pending["pendingToken"]}),
            None,
        ),
        (
            "/v1/me/step-up/passkey/start",
            json!({}),
            Some(cookie.as_str()),
        ),
    ] {
        assert_status(
            f.request("POST", path, actor)
                .json(&body)
                .send()
                .await
                .unwrap(),
            429,
        )
        .await;
    }
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE kind='mfa.locked'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(audits, 1);
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    while worker.run_once().await.unwrap() {}
    assert_eq!(
        f.mail
            .lock()
            .await
            .iter()
            .filter(|m| m.contains("Sign-in checks locked"))
            .count(),
        1
    );
    f.clock.advance(901);
    let code = f.start("mfa-limit@example.test").await;
    let pending = assert_status(f.verify("mfa-limit@example.test", &code).await, 200).await;
    let valid = totp.generate(f.clock.unix_seconds() as u64).to_string();
    assert_status(
        f.request("POST", "/v1/auth/2fa/verify", None)
            .json(&json!({"pendingToken":pending["pendingToken"],"method":"totp","code":valid}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    f.close().await;
}

#[tokio::test]
async fn b2_recovery_session_cancel_strong_signin_and_notice_deadlines() {
    let f = Fixture::new().await;
    let (cookie, totp, _) = totp_account(&f, "notice@example.test").await;
    f.clock.advance(16 * 60);
    async fn start(f: &Fixture) -> Value {
        assert_status(f.request("POST","/v1/auth/recovery/start",None).json(&json!({"email":"notice@example.test","locale":"en","turnstile":"fixture-proof"})).send().await.unwrap(),202).await;
        let code = f
            .mail
            .lock()
            .await
            .last()
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
            .unwrap()
            .trim()
            .to_owned();
        assert_status(
            f.request("POST", "/v1/auth/recovery/verify", None)
                .json(&json!({"email":"notice@example.test","code":code}))
                .send()
                .await
                .unwrap(),
            202,
        )
        .await
    }
    let first = start(&f).await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(me["recovery"]["eligibleAt"], first["eligibleAt"]);
    for _ in 0..2 {
        assert_status(
            f.request("POST", "/v1/me/recovery/cancel", Some(&cookie))
                .send()
                .await
                .unwrap(),
            204,
        )
        .await;
    }
    let status = assert_status(
        f.request("POST", "/v1/auth/recovery/status", None)
            .json(&json!({"recoveryToken":first["recoveryToken"]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(status["state"], "cancelled");
    let second = start(&f).await;
    let code = f.start("notice@example.test").await;
    let pending = assert_status(f.verify("notice@example.test", &code).await, 200).await;
    let valid = totp.generate(f.clock.unix_seconds() as u64).to_string();
    assert_status(
        f.request("POST", "/v1/auth/2fa/verify", None)
            .json(&json!({"pendingToken":pending["pendingToken"],"method":"totp","code":valid}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let status = assert_status(
        f.request("POST", "/v1/auth/recovery/status", None)
            .json(&json!({"recoveryToken":second["recoveryToken"]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(status["state"], "cancelled");
    f.clock.advance(16 * 60);
    let _third = start(&f).await;
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    f.clock.advance(48 * 3600);
    while worker.run_once().await.unwrap() {}
    assert_eq!(
        f.mail
            .lock()
            .await
            .iter()
            .filter(|m| m.contains("wait ends in 24 hour"))
            .count(),
        1
    );
    f.clock.advance(23 * 3600);
    while worker.run_once().await.unwrap() {}
    assert_eq!(
        f.mail
            .lock()
            .await
            .iter()
            .filter(|m| m.contains("wait ends in 1 hour"))
            .count(),
        1
    );
    f.close().await;
}

#[tokio::test]
async fn b2_recovery_lookup_avoids_argon2_for_wrong_codes_and_keeps_legacy_access() {
    use std::sync::atomic::Ordering;
    let f = Fixture::new().await;
    let (_, _, codes) = totp_account(&f, "lookup@example.test").await;
    f.clock.advance(16 * 60);
    let code = f.start("lookup@example.test").await;
    let pending = assert_status(f.verify("lookup@example.test", &code).await, 200).await;
    let auth = f.state.auth.as_ref().unwrap();
    assert_status(f.request("POST","/v1/auth/2fa/verify",None).json(&json!({"pendingToken":pending["pendingToken"],"method":"recovery","code":"AAAAAAAAAA"})).send().await.unwrap(),400).await;
    assert_eq!(auth.recovery_verifications.load(Ordering::Relaxed), 0);
    assert_status(f.request("POST","/v1/auth/2fa/verify",None).json(&json!({"pendingToken":pending["pendingToken"],"method":"recovery","code":codes[0]})).send().await.unwrap(),200).await;
    assert_eq!(auth.recovery_verifications.load(Ordering::Relaxed), 1);
    // Retain one genuine Argon2 row from before migration017.
    sqlx::query(
        "UPDATE recovery_codes SET lookup_mac=NULL,lookup_key_id=NULL WHERE used_at IS NULL",
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let code = f.start("lookup@example.test").await;
    let pending = assert_status(f.verify("lookup@example.test", &code).await, 200).await;
    assert_status(f.request("POST","/v1/auth/2fa/verify",None).json(&json!({"pendingToken":pending["pendingToken"],"method":"recovery","code":codes[1]})).send().await.unwrap(),200).await;
    let total = auth.recovery_verifications.load(Ordering::Relaxed);
    assert!((2..=10).contains(&total));
    f.close().await;
}

#[tokio::test]
async fn b2_admin_needs_a_strong_proof_and_email_change_removes_the_role() {
    let f = Fixture::with_config(vec![(
        "ADMIN_EMAILS".into(),
        "admin-factor@example.test".into(),
    )])
    .await;
    let cookie = f.signin("admin-factor@example.test").await;
    // An old admin row and a real email step-up are still insufficient.
    sqlx::query("UPDATE users SET role='admin' WHERE email='admin-factor@example.test'")
        .execute(&f.pool)
        .await
        .unwrap();
    email_step_up(&f, &cookie).await;
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&cookie))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let setup = assert_status(
        f.request("POST", "/v1/me/totp/setup", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let totp = totp_rs::Builder::new()
        .with_secret(totp_rs::Secret::try_from_base32(setup["secret"].as_str().unwrap()).unwrap())
        .build()
        .unwrap();
    let response = f
        .request("POST", "/v1/me/totp/confirm", Some(&cookie))
        .json(&json!({"code":totp.generate(f.clock.unix_seconds() as u64).to_string()}))
        .send()
        .await
        .unwrap();
    let strong = response_cookie(&response);
    assert_status(response, 200).await;
    f.clock.advance(30);
    assert_status(f.request("POST","/v1/me/step-up",Some(&strong)).json(&json!({"method":"totp","code":totp.generate(f.clock.unix_seconds() as u64).to_string()})).send().await.unwrap(),200).await;
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&strong))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/me/email/change/start", Some(&strong))
            .json(&json!({"email":"ordinary@example.test","turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let code = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned();
    let response = f
        .request("POST", "/v1/me/email/change/verify", Some(&strong))
        .json(&json!({"email":"ordinary@example.test","code":code}))
        .send()
        .await
        .unwrap();
    let changed = response_cookie(&response);
    assert_status(response, 200).await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&changed))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(me["role"], "player");
    assert_status(
        f.request("GET", "/v1/me", Some(&strong))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&changed))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let audits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE kind='role.admin_removed'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(audits, 1);
    f.close().await;
}

#[tokio::test]
async fn b2_scheduled_deletion_clears_only_after_the_second_factor() {
    let f = Fixture::new().await;
    let (cookie, totp, _) = totp_account(&f, "delete-factor@example.test").await;
    f.clock.advance(30);
    assert_status(f.request("POST","/v1/me/step-up",Some(&cookie)).json(&json!({"method":"totp","code":totp.generate(f.clock.unix_seconds() as u64).to_string()})).send().await.unwrap(),200).await;
    assert_status(
        f.request("DELETE", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let code = f.start("delete-factor@example.test").await;
    let pending = assert_status(f.verify("delete-factor@example.test", &code).await, 200).await;
    assert!(pending["pendingToken"].is_string());
    let deleted: bool = sqlx::query_scalar(
        "SELECT deleted_at IS NOT NULL FROM users WHERE email='delete-factor@example.test'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(deleted);
    f.clock.advance(30);
    assert_status(f.request("POST","/v1/auth/2fa/verify",None).json(&json!({"pendingToken":pending["pendingToken"],"method":"totp","code":totp.generate(f.clock.unix_seconds() as u64).to_string()})).send().await.unwrap(),200).await;
    let deleted: bool = sqlx::query_scalar(
        "SELECT deleted_at IS NOT NULL FROM users WHERE email='delete-factor@example.test'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(!deleted);
    f.close().await;
}
