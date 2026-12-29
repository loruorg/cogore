use super::*;

async fn account(f: &Fixture, email: &str) -> (String, Uuid, String) {
    let cookie = f.signin(email).await;
    let user = assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    (
        cookie,
        Uuid::parse_str(user["id"].as_str().unwrap()).unwrap(),
        user["handle"].as_str().unwrap().into(),
    )
}
async fn send(f: &Fixture, cookie: &str, handle: &str, status: u16) -> Value {
    assert_status(
        f.request("POST", "/v1/me/friend-requests", Some(cookie))
            .json(&json!({"handle":handle}))
            .send()
            .await
            .unwrap(),
        status,
    )
    .await
}
async fn read(f: &Fixture, cookie: &str, path: &str) -> Value {
    let response = f.request("GET", path, Some(cookie)).send().await.unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_status(response, 200).await
}
async fn edge_count(f: &Fixture) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM friends")
        .fetch_one(&f.pool)
        .await
        .unwrap()
}
async fn wait_pair(f: &Fixture) {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query LIKE 'SELECT id,handle::text,display_name,avatar_url,public_profile,deleted_at,banned_until FROM users WHERE id=ANY%')")
                .fetch_one(&f.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }).await.expect("HTTP must wait on the actual account pair lock");
}

#[tokio::test]
async fn friends_require_explicit_acceptance_and_drive_the_real_leaderboard() {
    let f = Fixture::new().await;
    let (a, aid, ah) = account(&f, "friend-a@example.com").await;
    let (b, bid, bh) = account(&f, "friend-b@example.com").await;
    let (c, _, _) = account(&f, "friend-c@example.com").await;
    for cookie in [&a, &b] {
        assert_status(
            f.request("POST", "/v1/runs", Some(cookie))
                .json(&run_request())
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
    }
    let sent = send(&f, &a, &bh, 201).await;
    assert_eq!(send(&f, &a, &bh, 201).await, sent);
    assert_eq!(sent["from"]["userId"], aid.to_string());
    assert_eq!(sent["to"]["userId"], bid.to_string());
    assert_eq!(
        sent["from"].as_object().unwrap().len(),
        4,
        "Only minimal identity fields are sent"
    );
    let crossed = send(&f, &b, &ah, 201).await;
    assert_eq!(edge_count(&f).await, 0);
    let requests = read(&f, &b, "/v1/me/friend-requests").await;
    assert_eq!(requests["incoming"], json!([sent]));
    assert_eq!(requests["outgoing"], json!([crossed]));
    assert_eq!(
        read(&f, &c, "/v1/me/friend-requests").await,
        json!({"incoming":[],"outgoing":[]})
    );
    let rank_path = "/v1/leaderboards/level:signal-01:cost?friends=1";
    assert_eq!(
        read(&f, &a, rank_path).await["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let accept = format!(
        "/v1/me/friend-requests/{}/accept",
        sent["id"].as_str().unwrap()
    );
    let cancel = accept.trim_end_matches("/accept");
    for cookie in [&a, &c] {
        assert_status(
            f.request("POST", &accept, Some(cookie))
                .send()
                .await
                .unwrap(),
            404,
        )
        .await;
    }
    assert_status(
        f.request("DELETE", cancel, Some(&c)).send().await.unwrap(),
        404,
    )
    .await;
    let friend = assert_status(
        f.request("POST", &accept, Some(&b)).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(friend["userId"], aid.to_string());
    assert_eq!(edge_count(&f).await, 2);
    assert_eq!(
        read(&f, &a, "/v1/me/friend-requests").await,
        json!({"incoming":[],"outgoing":[]})
    );
    assert_eq!(
        read(&f, &b, "/v1/me/friends").await["items"],
        json!([friend])
    );
    assert_eq!(
        read(&f, &a, rank_path).await["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_status(
        f.request("POST", &accept, Some(&b)).send().await.unwrap(),
        404,
    )
    .await;
    send(&f, &a, &bh, 400).await;
    // An accepted friend keeps minimal identity, not private profile access.
    assert_status(
        f.request("PATCH", "/v1/me", Some(&b))
            .json(&json!({"publicProfile":false,"showOnLeaderboards":false}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(
        read(&f, &a, "/v1/me/friends").await["items"][0]["userId"],
        bid.to_string()
    );
    assert_status(
        f.request("GET", &format!("/v1/users/{bh}"), Some(&a))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    assert_eq!(
        read(&f, &a, rank_path).await["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let remove = format!("/v1/me/friends/{aid}");
    assert_status(
        f.request("DELETE", &remove, Some(&b)).send().await.unwrap(),
        204,
    )
    .await;
    assert_status(
        f.request("DELETE", &remove, Some(&b)).send().await.unwrap(),
        204,
    )
    .await;
    assert_eq!(edge_count(&f).await, 0);
    assert_eq!(read(&f, &a, "/v1/me/friends").await["items"], json!([]));
    f.close().await;
}

#[tokio::test]
async fn friends_enforce_sessions_csrf_status_privacy_and_exact_ids() {
    let f = Fixture::new().await;
    let (a, aid, ah) = account(&f, "friend-guard-a@example.com").await;
    let (b, bid, bh) = account(&f, "friend-guard-b@example.com").await;
    for (method, path) in [
        ("GET", "/v1/me/friends".into()),
        ("GET", "/v1/me/friend-requests".into()),
        ("POST", "/v1/me/friend-requests".into()),
        ("POST", format!("/v1/me/friend-requests/{bid}/accept")),
        ("DELETE", format!("/v1/me/friend-requests/{bid}")),
        ("DELETE", format!("/v1/me/friends/{bid}")),
    ] {
        let response = f
            .request(method, &path, None)
            .json(&json!({"handle":bh}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_status(response, 401).await;
    }
    for origin in [None, Some("https://foreign.invalid")] {
        let mut request = f
            .client
            .post(format!("{}/v1/me/friend-requests", f.base))
            .header("Cookie", &a)
            .header("X-Cogore-CSRF", "1");
        if let Some(origin) = origin {
            request = request.header("Origin", origin);
        }
        assert_status(
            request.json(&json!({"handle":bh})).send().await.unwrap(),
            403,
        )
        .await;
    }
    assert_status(
        f.client
            .post(format!("{}/v1/me/friend-requests", f.base))
            .header("Cookie", &a)
            .header("Origin", "http://localhost:4321")
            .json(&json!({"handle":bh}))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    for handle in ["", "ab", "UPPER", "a_b", "-abc", "abc-", "a/../b"] {
        send(&f, &a, handle, 400).await;
    }
    send(&f, &a, &ah, 400).await;
    for field in [
        "public_profile=false",
        "deleted_at=now()",
        "banned_until='2099-01-01'",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET {field} WHERE id=$1"
        )))
        .bind(bid)
        .execute(&f.pool)
        .await
        .unwrap();
        send(&f, &a, &bh, 404).await;
        sqlx::query(
            "UPDATE users SET public_profile=true,deleted_at=NULL,banned_until=NULL WHERE id=$1",
        )
        .bind(bid)
        .execute(&f.pool)
        .await
        .unwrap();
    }
    send(&f, &a, "missing-person", 404).await;
    for cursor in [
        "1",
        "",
        "00000000000000000000000000000000",
        "null",
        "1000000000000000000000000000000000000000",
    ] {
        assert_status(
            f.request("GET", &format!("/v1/me/friends?cursor={cursor}"), Some(&a))
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    let sent = send(&f, &a, &bh, 201).await;
    let remove = format!("/v1/me/friend-requests/{}", sent["id"].as_str().unwrap());
    assert_status(
        f.request("DELETE", &remove, Some(&b)).send().await.unwrap(),
        204,
    )
    .await;
    let sent = send(&f, &a, &bh, 201).await;
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/me/friend-requests/{}", sent["id"].as_str().unwrap()),
            Some(&a),
        )
        .send()
        .await
        .unwrap(),
        204,
    )
    .await;
    sqlx::query("UPDATE users SET deleted_at=now() WHERE id=$1")
        .bind(aid)
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request("GET", "/v1/me/friends", Some(&a))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    assert_status(
        f.request("DELETE", &format!("/v1/me/friends/{bid}"), Some(&a))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    send(&f, &a, "missing-person", 401).await;
    assert_eq!(edge_count(&f).await, 0);
    f.close().await;
}

#[tokio::test]
async fn friends_serialize_duplicate_crossed_accept_cancel_and_remove_requests() {
    let f = Fixture::new().await;
    let (a, aid, ah) = account(&f, "friend-race-a@example.com").await;
    let (b, bid, bh) = account(&f, "friend-race-b@example.com").await;
    let pending = futures_util::future::join_all((0..8).map(|_| send(&f, &a, &bh, 201))).await;
    assert!(pending.iter().all(|value| value == &pending[0]));
    send(&f, &b, &ah, 201).await;
    assert_eq!(edge_count(&f).await, 0);
    let path = format!(
        "/v1/me/friend-requests/{}/accept",
        pending[0]["id"].as_str().unwrap()
    );
    let (one, two) = tokio::join!(
        f.request("POST", &path, Some(&b)).send(),
        f.request("POST", &path, Some(&b)).send()
    );
    let mut statuses = [
        one.unwrap().status().as_u16(),
        two.unwrap().status().as_u16(),
    ];
    statuses.sort();
    assert_eq!(statuses, [200, 404]);
    assert_eq!(edge_count(&f).await, 2);
    let (one, two) = tokio::join!(
        f.request("DELETE", &format!("/v1/me/friends/{bid}"), Some(&a))
            .send(),
        f.request("DELETE", &format!("/v1/me/friends/{aid}"), Some(&b))
            .send()
    );
    assert_status(one.unwrap(), 204).await;
    assert_status(two.unwrap(), 204).await;
    assert_eq!(edge_count(&f).await, 0);
    let next = send(&f, &a, &bh, 201).await;
    let cancel = format!("/v1/me/friend-requests/{}", next["id"].as_str().unwrap());
    let accept = format!("{cancel}/accept");
    let (one, two) = tokio::join!(
        f.request("POST", &accept, Some(&b)).send(),
        f.request("DELETE", &cancel, Some(&a)).send()
    );
    let statuses = (
        one.unwrap().status().as_u16(),
        two.unwrap().status().as_u16(),
    );
    assert!(matches!(statuses, (200, 404) | (404, 204)), "{statuses:?}");
    assert_eq!(edge_count(&f).await, if statuses.0 == 200 { 2 } else { 0 });
    assert_status(
        f.request("DELETE", &format!("/v1/me/friends/{bid}"), Some(&a))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    let next = send(&f, &a, &bh, 201).await;
    let accept = format!(
        "/v1/me/friend-requests/{}/accept",
        next["id"].as_str().unwrap()
    );
    let (one, two) = tokio::join!(
        f.request("POST", &accept, Some(&b)).send(),
        f.request("DELETE", &format!("/v1/me/friends/{bid}"), Some(&a))
            .send()
    );
    assert_status(one.unwrap(), 200).await;
    assert_status(two.unwrap(), 204).await;
    assert!([0, 2].contains(&edge_count(&f).await));
    assert_eq!(
        read(&f, &a, "/v1/me/friend-requests").await["outgoing"],
        json!([])
    );
    f.close().await;
}

#[tokio::test]
async fn friends_recheck_privacy_identity_and_revoked_sessions_after_row_waits() {
    let f = Fixture::new().await;
    let (a, aid, _) = account(&f, "friend-wait-a@example.com").await;
    let (b, bid, bh) = account(&f, "friend-wait-b@example.com").await;
    for mutation in [
        "public_profile=false",
        "handle='changed-handle'",
        "banned_until='2099-01-01'",
        "deleted_at=now()",
    ] {
        let mut tx = f.pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
            .bind(bid)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        let request = f
            .request("POST", "/v1/me/friend-requests", Some(&a))
            .json(&json!({"handle":bh}));
        let task = tokio::spawn(async move { request.send().await.unwrap() });
        wait_pair(&f).await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET {mutation} WHERE id=$1"
        )))
        .bind(bid)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        assert_status(task.await.unwrap(), 404).await;
        sqlx::query("UPDATE users SET handle=$2,public_profile=true,deleted_at=NULL,banned_until=NULL WHERE id=$1").bind(bid).bind(&bh).execute(&f.pool).await.unwrap();
    }
    let sent = send(&f, &a, &bh, 201).await;
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(aid)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let request = f.request(
        "POST",
        &format!(
            "/v1/me/friend-requests/{}/accept",
            sent["id"].as_str().unwrap()
        ),
        Some(&b),
    );
    let task = tokio::spawn(async move { request.send().await.unwrap() });
    wait_pair(&f).await;
    sqlx::query("UPDATE users SET banned_until='2099-01-01' WHERE id=$1")
        .bind(aid)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(task.await.unwrap(), 404).await;
    sqlx::query("UPDATE users SET banned_until=NULL WHERE id=$1")
        .bind(aid)
        .execute(&f.pool)
        .await
        .unwrap();
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(bid)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let request = f.request(
        "POST",
        &format!(
            "/v1/me/friend-requests/{}/accept",
            sent["id"].as_str().unwrap()
        ),
        Some(&b),
    );
    let task = tokio::spawn(async move { request.send().await.unwrap() });
    wait_pair(&f).await;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
        .bind(bid)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(task.await.unwrap(), 401).await;
    assert_eq!(edge_count(&f).await, 0);
    assert_eq!(
        read(&f, &a, "/v1/me/friend-requests").await["outgoing"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    f.close().await;
}

#[tokio::test]
async fn friends_bound_pending_queues_rate_and_live_uuid_pagination() {
    let f = Fixture::new().await;
    let index: String = sqlx::query_scalar("SELECT indexdef FROM pg_indexes WHERE schemaname='public' AND indexname='friend_requests_recipient_order'")
        .fetch_one(&f.pool).await.unwrap();
    assert!(index.ends_with("(recipient_id, created_at, id)"));
    let (a, aid, _) = account(&f, "friend-limit-a@example.com").await;
    let (b, bid, bh) = account(&f, "friend-limit-b@example.com").await;
    let others: Vec<Uuid> = sqlx::query_scalar("INSERT INTO users(id,handle,display_name,public_profile,created_at) SELECT gen_random_uuid(),'limit-'||n,'Fixture',true,$1 FROM generate_series(1,102) n RETURNING id")
        .bind(f.clock.now()).fetch_all(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO friend_requests(id,sender_id,recipient_id,created_at) SELECT gen_random_uuid(),$1,id,$2 FROM users WHERE id=ANY($3)")
        .bind(aid).bind(f.clock.now()).bind(&others[..100]).execute(&f.pool).await.unwrap();
    send(&f, &a, &bh, 400).await;
    assert_eq!(
        read(&f, &a, "/v1/me/friend-requests").await["outgoing"]
            .as_array()
            .unwrap()
            .len(),
        100
    );
    sqlx::query("DELETE FROM friend_requests")
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO friend_requests(id,sender_id,recipient_id,created_at) SELECT gen_random_uuid(),id,$1,$2 FROM users WHERE id=ANY($3)")
        .bind(bid).bind(f.clock.now()).bind(&others[..100]).execute(&f.pool).await.unwrap();
    send(&f, &a, &bh, 400).await;
    assert_eq!(
        read(&f, &b, "/v1/me/friend-requests").await["incoming"]
            .as_array()
            .unwrap()
            .len(),
        100
    );
    sqlx::query("DELETE FROM friend_requests")
        .execute(&f.pool)
        .await
        .unwrap();
    // Two attempts above consumed the normal quota, including failed requests.
    for _ in 0..28 {
        send(&f, &a, &bh, 201).await;
    }
    send(&f, &a, &bh, 429).await;
    // Friendships are finalized two-way pairs, as the accept route writes them.
    for other in &others {
        super::befriend(&f, aid, *other).await;
    }
    sqlx::query("UPDATE users SET deleted_at=now() WHERE id=$1")
        .bind(others[0])
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET banned_until='2099-01-01' WHERE id=$1")
        .bind(others[1])
        .execute(&f.pool)
        .await
        .unwrap();
    let first = read(&f, &a, "/v1/me/friends").await;
    assert_eq!(first["items"].as_array().unwrap().len(), 50);
    let cursor = first["nextCursor"].as_str().unwrap();
    // The keyset is still valid when the last item is removed between reads.
    let removed = Uuid::parse_str(cursor).unwrap();
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
        .bind(vec![aid, removed])
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::remove_friendship(&mut tx, aid, removed)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let second = read(&f, &a, &format!("/v1/me/friends?cursor={cursor}")).await;
    assert_eq!(second["items"].as_array().unwrap().len(), 50);
    assert!(second["nextCursor"].is_null());
    let ids: Vec<_> = first["items"]
        .as_array()
        .unwrap()
        .iter()
        .chain(second["items"].as_array().unwrap())
        .map(|item| item["userId"].as_str().unwrap())
        .collect();
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(!ids.contains(&others[0].to_string().as_str()));
    assert!(!ids.contains(&others[1].to_string().as_str()));
    f.close().await;
}

#[tokio::test]
async fn friends_clear_hidden_inactive_queue_rows_without_revealing_or_reviving_them() {
    let f = Fixture::new().await;
    let (a, aid, _) = account(&f, "friend-clean-a@example.com").await;
    let (b, bid, bh) = account(&f, "friend-clean-b@example.com").await;
    let peers: Vec<Uuid> = sqlx::query_scalar("INSERT INTO users(id,handle,display_name,public_profile,created_at) SELECT gen_random_uuid(),'hidden-'||n,'Private label',true,$1 FROM generate_series(1,100) n RETURNING id")
        .bind(f.clock.now()).fetch_all(&f.pool).await.unwrap();
    for direction in ["incoming", "outgoing"] {
        for inactive in ["banned_until='2099-01-01'", "deleted_at=now()"] {
            sqlx::query("DELETE FROM friend_requests")
                .execute(&f.pool)
                .await
                .unwrap();
            if direction == "incoming" {
                sqlx::query("INSERT INTO friend_requests(id,sender_id,recipient_id,created_at) SELECT gen_random_uuid(),id,$1,$2 FROM users WHERE id=ANY($3)")
                    .bind(bid).bind(f.clock.now()).bind(&peers).execute(&f.pool).await.unwrap();
            } else {
                sqlx::query("INSERT INTO friend_requests(id,sender_id,recipient_id,created_at) SELECT gen_random_uuid(),$1,id,$2 FROM users WHERE id=ANY($3)")
                    .bind(aid).bind(f.clock.now()).bind(&peers).execute(&f.pool).await.unwrap();
            }
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE users SET {inactive} WHERE id=ANY($1)"
            )))
            .bind(&peers)
            .execute(&f.pool)
            .await
            .unwrap();
            assert_eq!(
                read(&f, &a, "/v1/me/friend-requests").await,
                json!({"incoming":[],"outgoing":[]})
            );
            assert_eq!(
                read(&f, &b, "/v1/me/friend-requests").await,
                json!({"incoming":[],"outgoing":[]})
            );
            let sent = send(&f, &a, &bh, 201).await;
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM friend_requests")
                    .fetch_one(&f.pool)
                    .await
                    .unwrap(),
                1
            );
            sqlx::query("UPDATE users SET banned_until=NULL,deleted_at=NULL WHERE id=ANY($1)")
                .bind(&peers)
                .execute(&f.pool)
                .await
                .unwrap();
            assert_eq!(
                read(&f, &a, "/v1/me/friend-requests").await["outgoing"],
                json!([sent])
            );
        }
    }
    assert_eq!(edge_count(&f).await, 0);
    f.close().await;
}

#[tokio::test]
async fn friends_checked_target_never_follows_handle_reuse() {
    let f = Fixture::new().await;
    let (a, _, _) = account(&f, "friend-identity-a@example.com").await;
    let (_, bid, bh) = account(&f, "friend-identity-b@example.com").await;
    let (_, cid, ch) = account(&f, "friend-identity-c@example.com").await;
    for value in [
        json!("not-an-id"),
        json!(bid.simple().to_string()),
        json!("AAAAAAAA-AAAA-4AAA-8AAA-AAAAAAAAAAAA"),
        json!(17),
    ] {
        assert_status(
            f.request("POST", "/v1/me/friend-requests", Some(&a))
                .json(&json!({"handle":bh,"expectedUserId":value}))
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    assert_status(
        f.request("POST", "/v1/me/friend-requests", Some(&a))
            .json(&json!({"handle":bh,"expectedUserId":cid}))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    // The old page has B's ID. C takes that handle before the request begins.
    sqlx::query("UPDATE users SET handle='old-owner-new-handle' WHERE id=$1")
        .bind(bid)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET handle=$2 WHERE id=$1")
        .bind(cid)
        .bind(&bh)
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request("POST", "/v1/me/friend-requests", Some(&a))
            .json(&json!({"handle":bh,"expectedUserId":bid}))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM friend_requests")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        0
    );
    sqlx::query("UPDATE users SET handle=$2 WHERE id=$1")
        .bind(cid)
        .bind(&ch)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET handle=$2 WHERE id=$1")
        .bind(bid)
        .bind(&bh)
        .execute(&f.pool)
        .await
        .unwrap();
    // The lookup sees B, then waits while the locked account changes its handle.
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(bid)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let request = f
        .request("POST", "/v1/me/friend-requests", Some(&a))
        .json(&json!({"handle":bh,"expectedUserId":bid}));
    let task = tokio::spawn(async move { request.send().await.unwrap() });
    wait_pair(&f).await;
    sqlx::query("UPDATE users SET handle='old-owner-new-handle' WHERE id=$1")
        .bind(bid)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET handle=$2 WHERE id=$1")
        .bind(cid)
        .bind(&bh)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(task.await.unwrap(), 404).await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM friend_requests")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        0
    );
    let sent = assert_status(
        f.request("POST", "/v1/me/friend-requests", Some(&a))
            .json(&json!({"handle":bh,"expectedUserId":cid}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(sent["to"]["userId"], cid.to_string());
    f.close().await;
}
