//! Actual native earning, weekly SMTP and stale Settings behind unsubscribe.
use super::*;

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
    assert_status(
        f.request("GET", "/v1/me/notice-settings", Some(cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await
}
async fn enable(f: &Fixture, cookie: &str, purpose: &str) {
    assert_status(
        f.request(
            "POST",
            &format!("/v1/me/notices/{purpose}/enable"),
            Some(cookie),
        )
        .json(&json!({"expectedGeneration":"0"}))
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
}
async fn letters(f: &Fixture) -> Vec<String> {
    f.mail
        .lock()
        .await
        .iter()
        .filter(|value| value.contains("List-Unsubscribe:"))
        .cloned()
        .collect()
}
async fn locks(f: &Fixture, count: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(5),async {
        loop {
            let waiting:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'SELECT%FROM users WHERE id=$1 FOR NO KEY UPDATE'")
                .fetch_one(&f.pool).await.unwrap();
            if waiting>=count {return;}
            tokio::task::yield_now().await;
        }
    }).await.expect("The exact stale Settings requests must wait behind unsubscribe");
}

async fn scenario(f: &Fixture) {
    let now: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let start = now
        .max(f.clock.now())
        .date()
        .next_day()
        .unwrap()
        .midnight()
        .assume_utc();
    f.clock.advance((start - f.clock.now()).whole_seconds());
    let initial = f.signin("cross-owner@example.com").await;
    let off = settings(f, &initial).await;
    assert_eq!(
        off["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["purpose"] == "friendDigest")
            .unwrap()["enabled"],
        false
    );
    enable(f, &initial, "friendDigest").await;
    enable(f, &initial, "dailyReminder").await;
    let c = Crossing::new(f, 0, false).await;
    let refs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notice_record_refs WHERE user_id=$1 AND purpose='friendDigest'",
    )
    .bind(c.owner)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(
        refs, 1,
        "The actual native HTTP crossing must earn this digest"
    );
    let mut monday = f.clock.now().date().next_day().unwrap();
    while monday.weekday() != time::Weekday::Monday {
        monday = monday.next_day().unwrap();
    }
    let send_at = monday.with_hms(9, 0, 0).unwrap().assume_utc();
    f.clock.advance((send_at - f.clock.now()).whole_seconds());
    c.worker.schedule_record_seals().await.unwrap();
    for _ in 0..32 {
        let refresh = job(f, &c.worker, "notice.current.refresh", None).await;
        let seal = job(f, &c.worker, "notice.record.seal", None).await;
        if !refresh && !seal {
            break;
        }
    }
    c.worker.schedule_friend_digests().await.unwrap();
    for _ in 0..32 {
        let refresh = job(f, &c.worker, "notice.current.refresh", None).await;
        let send = job(f, &c.worker, "email.friend_digest", None).await;
        if !refresh && !send {
            break;
        }
    }
    let sent = letters(f).await;
    assert_eq!(sent.len(), 1);
    let first = sent[0].replace("\n ", "").replace("\n\t", "");
    let url = first
        .lines()
        .find_map(|line| line.strip_prefix("List-Unsubscribe: <"))
        .unwrap()
        .trim_end_matches('>');
    assert!(url.starts_with(&format!("{}/v1/unsubscribe/", f.base)));
    let attempts: Vec<(time::Date, String)> =
        sqlx::query_as("SELECT week_start,state FROM friend_digest_attempts WHERE user_id=$1")
            .bind(c.owner)
            .fetch_all(&f.pool)
            .await
            .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].1, "complete");
    let cookie = f.signin("cross-owner@example.com").await;
    let before = user(f, &cookie).await;
    let states = settings(f, &cookie).await;
    let digest = states["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["purpose"] == "friendDigest")
        .unwrap();
    let generation = digest["generation"].as_str().unwrap();
    assert_eq!(digest["enabled"], true);
    let mut stale_prefs = before["prefs"].clone();
    // Notice Settings supplies this field; GET /v1/me omits it.
    stale_prefs["friendRecordDigest"] = digest["enabled"].clone();
    // The first actual weekly link works without a session, and GET is read-only.
    let confirmation = f.client.get(url).send().await.unwrap();
    assert_eq!(confirmation.status(), 200);
    let html = confirmation.text().await.unwrap();
    assert!(html.contains("<form method=\"post\""));
    assert!(!html.contains("cross-owner@example.com"));
    assert_eq!(user(f, &cookie).await["prefs"], before["prefs"]);
    let mut guard = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(c.owner)
        .execute(&mut *guard)
        .await
        .unwrap();
    let request = f.client.post(url).body("List-Unsubscribe=One-Click");
    let unsubscribe = tokio::spawn(async move { request.send().await.unwrap() });
    locks(f, 1).await;
    let request = f
        .request("PATCH", "/v1/me", Some(&cookie))
        .json(&json!({"prefs":stale_prefs,"locale":"fr"}));
    let stale = tokio::spawn(async move { request.send().await.unwrap() });
    locks(f, 2).await;
    let request = f
        .request("POST", "/v1/me/notices/friendDigest/enable", Some(&cookie))
        .json(&json!({"expectedGeneration":generation}));
    let stale_enable = tokio::spawn(async move { request.send().await.unwrap() });
    locks(f, 3).await;
    guard.commit().await.unwrap();
    assert_status(unsubscribe.await.unwrap(), 204).await;
    assert_eq!(
        assert_status(stale.await.unwrap(), 409).await["code"],
        "notice.explicit_enable"
    );
    assert_eq!(
        assert_status(stale_enable.await.unwrap(), 409).await["code"],
        "notice.stale_generation"
    );
    let after = user(f, &cookie).await;
    assert_eq!(after["prefs"]["dailyReminder"], true);
    assert_eq!(after["locale"], before["locale"]);
    let after_states = settings(f, &cookie).await;
    for old in states["items"].as_array().unwrap() {
        let current = after_states["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["purpose"] == old["purpose"])
            .unwrap();
        if old["purpose"] == "friendDigest" {
            assert_eq!(current["enabled"], false);
            assert_eq!(
                current["generation"],
                (generation.parse::<i64>().unwrap() + 1).to_string()
            );
        } else {
            assert_eq!(current["enabled"], old["enabled"]);
            assert_eq!(current["generation"], old["generation"]);
        }
    }
    // A distinct real queued job cannot reopen the completed week after unsubscribe.
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,'email.friend_digest',$2,$3)")
        .bind(Uuid::now_v7())
        .bind(json!({"type":"send","owner":c.owner,"week":attempts[0].0.to_string()}))
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    assert!(job(f, &c.worker, "email.friend_digest", None).await);
    assert_eq!(letters(f).await, sent);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1 AND purpose='friendDigest'"
        )
        .bind(c.owner)
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        1
    );
}

#[tokio::test]
async fn actual_weekly_link_beats_stale_settings_and_never_disables_other_purposes() {
    let f=Fixture::with_config(vec![("UNSUBSCRIBE_CURRENT_KEY_ID".into(),"weekly-http".into()),("UNSUBSCRIBE_KEYRING".into(),json!([{"id":"weekly-http","key":cogore_auth::crypto::encode(&[29;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string())]).await;
    let result = AssertUnwindSafe(scenario(&f)).catch_unwind().await;
    f.close().await;
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}
