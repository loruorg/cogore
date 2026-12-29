//! Real sync, judge and moderation writers must preserve trusted play time.
use super::*;

async fn early_invalid_edit(f: &Fixture, cookie: &str, duel: &Value) -> Socket {
    let board = duel["myBoardId"].as_str().unwrap();
    let token = super::super::sync_http::token(f, cookie, board).await;
    let (mut socket, doc) = super::super::sync_http::connect(&token).await;
    let vector = doc.transact().state_vector();
    {
        let nodes = doc.get_or_insert_map("nodes");
        let mut tx = doc.transact_mut();
        for n in 0..3 {
            let node = nodes.insert(&mut tx, format!("bulk{n}"), MapPrelim::default());
            for (key, value) in [("kind", "part"), ("type", "unknown.part"), ("z", "0")] {
                node.insert(&mut tx, key, value);
            }
            node.insert(&mut tx, "x", 0);
            node.insert(&mut tx, "y", 0);
            node.insert(&mut tx, "parent", Any::Null);
            node.insert(&mut tx, "locked", false);
            node.insert(&mut tx, "v", 1);
            node.insert(&mut tx, "label", TextPrelim::new(""));
            node.insert(&mut tx, "props", MapPrelim::default());
        }
    }
    let update = doc.transact().encode_state_as_update_v1(&vector);
    socket
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(update))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
    for _ in 0..10 {
        super::super::sync_http::read(&mut socket, &doc).await;
        let flagged: bool =
            sqlx::query_scalar("SELECT review_required FROM duel_players WHERE board_id=$1")
                .bind(board)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        if flagged {
            return socket;
        }
    }
    panic!("The real early edit did not reach the review guard");
}

async fn history(f: &Fixture, run: Uuid) -> Vec<(i64, Value)> {
    sqlx::query_as("SELECT revision,to_jsonb(projection) FROM notice_run_history WHERE run_id=$1 ORDER BY revision")
        .bind(run).fetch_all(&f.pool).await.unwrap()
}

async fn idle(f: &Fixture, owner: Uuid) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('lastAt',last_verified_run_at,'lastRun',last_verified_run_id,'pausedAt',idle_paused_at,'anchor',idle_anchor_at,'epoch',idle_epoch,'notified',pause_notice_epoch,'generation',daily_reminder_generation,'notices',(SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused')) FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&f.pool).await.unwrap()
}

async fn assert_activity(f: &Fixture, owner: Uuid, expected: Option<(Uuid, time::OffsetDateTime)>) {
    let mut connection = f.pool.acquire().await.unwrap();
    let fallback = cogore_auth::notice_delivery::activity(&mut connection, owner)
        .await
        .unwrap()
        .unwrap();
    let stored: (Option<Uuid>, Option<time::OffsetDateTime>) = sqlx::query_as("SELECT last_verified_run_id,last_verified_run_at FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&mut *connection).await.unwrap();
    assert_eq!(stored, (expected.map(|p| p.0), expected.map(|p| p.1)));
    assert_eq!(fallback.run, expected.map(|p| p.0));
    if let Some((_, at)) = expected {
        assert_eq!(fallback.at, at);
    }
    assert!(cogore_auth::notice_delivery::is_idle(fallback.at, f.clock.now()).unwrap());
}

async fn dispatch_duel(f: &Fixture, duel: Uuid, kind: &str) {
    let mut tx = f.pool.begin().await.unwrap();
    let row = sqlx::query("SELECT id,payload,attempts,max_attempts FROM jobs WHERE kind=$3 AND payload->>'duelId'=$1 AND status='pending' AND run_at<=$2 ORDER BY run_at,id LIMIT 1 FOR UPDATE")
        .bind(duel.to_string()).bind(f.clock.now()).bind(kind).fetch_one(&mut *tx).await.unwrap();
    let lease = Uuid::now_v7();
    let id: Uuid = row.get("id");
    sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1")
        .bind(id).bind(lease).bind(f.clock.now()+time::Duration::seconds(60))
        .execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let job = cogore_worker::Job {
        id,
        kind: kind.into(),
        payload: row.get("payload"),
        lease,
        attempt: row.get::<i32, _>("attempts") + 1,
        max_attempts: row.get("max_attempts"),
    };
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
}

#[tokio::test]
async fn delayed_real_judge_and_later_allow_keep_activity_old_and_null_projection_absent() {
    let f = setup_pool(&["signal-01"]).await;
    let a = f.signin("notice-review-native@example.test").await;
    let b = f.signin("notice-review-null@example.test").await;
    let owners = [me(&f, &a).await, me(&f, &b).await];
    for cookie in [&a, &b] {
        assert_status(
            f.request("POST", "/v1/me/notices/dailyReminder/enable", Some(cookie))
                .json(&json!({"expectedGeneration":"0"}))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }
    let (mut aw, mut bw, ad, bd) = matched(&f, &a, &b).await;
    let duel = Uuid::parse_str(ad["id"].as_str().unwrap()).unwrap();
    let mut invalid_a = early_invalid_edit(&f, &a, &ad).await;
    let mut invalid_b = early_invalid_edit(&f, &b, &bd).await;
    f.clock.advance(6);
    let (mut repaired, _, board) = solve(&f, &a, &ad).await;
    assert_eq!(run_body(&f, &ad, &board)["clientReport"]["pass"], true);
    let ended: time::OffsetDateTime = sqlx::query_scalar("SELECT ends_at FROM duels WHERE id=$1")
        .bind(duel)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    f.clock
        .advance(ended.unix_timestamp() + 15 * 86400 - f.clock.unix_seconds());
    let judged_at = f.clock.now();
    judge(&f).await;
    let mut runs = Vec::new();
    for owner in owners {
        runs.push(
            sqlx::query_scalar::<_, Uuid>(
                "SELECT run_id FROM duel_players WHERE duel_id=$1 AND user_id=$2",
            )
            .bind(duel)
            .bind(owner)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        );
        assert_activity(&f, owner, None).await;
        let state = idle(&f, owner).await;
        assert_eq!(state["epoch"], 1);
        assert_eq!(state["notices"], 1);
    }
    let before_valid = history(&f, runs[0]).await;
    let before_null = history(&f, runs[1]).await;
    assert_eq!(before_valid.len(), 1);
    assert_eq!(before_null.len(), 1);
    assert_eq!(before_valid[0].0, before_null[0].0);
    let valid = &before_valid[0].1;
    assert_eq!(valid["report_state"], "present");
    assert_eq!(valid["verified"], false);
    assert_eq!(valid["passed"], true);
    assert!(valid["played_at"].is_null());
    let report: Value = sqlx::query_scalar("SELECT report FROM runs WHERE id=$1")
        .bind(runs[0])
        .fetch_one(&f.pool)
        .await
        .unwrap();
    for (field, metric) in [
        ("cost", "costUsdMonth"),
        ("p99", "p99Ms"),
        ("parts", "parts"),
    ] {
        assert_eq!(valid[field].as_f64(), report[metric].as_f64());
    }
    assert_eq!(before_null[0].1["report_state"], "absent");
    for field in ["passed", "cost", "p99", "parts", "played_at"] {
        assert!(before_null[0].1[field].is_null(), "{field}");
    }
    let paused = idle(&f, owners[0]).await;
    f.clock.advance(4 * 86400);
    let admin = super::super::coach_admin::admin_cookie(&f).await;
    let flag: Uuid = sqlx::query_scalar(
        "SELECT id FROM moderation_flags WHERE subject_kind='duel' AND subject_id=$1",
    )
    .bind(duel.to_string())
    .fetch_one(&f.pool)
    .await
    .unwrap();
    for _ in 0..2 {
        assert_status(
            f.request(
                "POST",
                &format!("/v1/admin/moderation/{flag}/resolve"),
                Some(&admin),
            )
            .json(&json!({"action":"allow","reason":"The real delayed duel was reviewed."}))
            .send()
            .await
            .unwrap(),
            200,
        )
        .await;
    }
    let after_valid = history(&f, runs[0]).await;
    assert_eq!(after_valid.len(), 2);
    assert_eq!(after_valid[0], before_valid[0]);
    assert!(after_valid[1].0 > after_valid[0].0);
    let mut expected = valid.clone();
    expected["verified"] = json!(true);
    expected["played_at"] =
        sqlx::query_scalar::<_, Value>("SELECT to_jsonb(ends_at) FROM duels WHERE id=$1")
            .bind(duel)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(after_valid[1].1, expected);
    assert_eq!(history(&f, runs[1]).await, before_null);
    assert_activity(&f, owners[0], Some((runs[0], ended))).await;
    assert_activity(&f, owners[1], None).await;
    let after = idle(&f, owners[0]).await;
    for field in ["pausedAt", "epoch", "notified", "generation", "notices"] {
        assert_eq!(after[field], paused[field], "{field}");
    }
    assert_eq!(after["anchor"], expected["played_at"]);
    assert!(ended < judged_at && judged_at < f.clock.now());
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM notice_record_sources WHERE source_run_id=ANY($1)"
        )
        .bind(&runs)
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        0
    );
    // Viewing the actual replay must not become new play or new history.
    let cookie = f.signin("notice-review-native@example.test").await;
    assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(idle(&f, owners[0]).await, after);
    assert_eq!(history(&f, runs[0]).await, after_valid);
    dispatch_duel(&f, duel, "duel.settle").await;
    // Use this actual reviewed recording through the real ghost queue. The
    // source account must not receive new activity when its recording plays.
    assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let live = f.signin("notice-ghost-player@example.test").await;
    let ticket = queue(&f, &live).await;
    let mut ghost_socket = socket(&f, &live, &ticket).await;
    f.clock.advance(25);
    let mut offer = None;
    for _ in 0..10 {
        let state = event(&mut ghost_socket, "state").await;
        if !state["ghostOffer"].is_null() {
            offer = Some(state["ghostOffer"].clone());
            break;
        }
    }
    let offer = offer.expect("The accepted real recording must provide a ghost offer");
    ghost_socket
        .send(Ws::Text(
            json!({"type":"accept_ghost","data":{"ghost_id":offer["id"]}})
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let ghost = event(&mut ghost_socket, "matched").await;
    assert_eq!(ghost["isGhost"], true);
    let ghost_duel = Uuid::parse_str(ghost["id"].as_str().unwrap()).unwrap();
    f.clock.advance(240);
    dispatch_duel(&f, ghost_duel, "duel.judge").await;
    let recorded = sqlx::query(
        "SELECT user_id,run_id,ghost_run_id FROM duel_players WHERE duel_id=$1 AND is_ghost",
    )
    .bind(ghost_duel)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(recorded.get::<Uuid, _>("user_id"), owners[0]);
    assert_eq!(recorded.get::<Uuid, _>("ghost_run_id"), runs[0]);
    let ghost_run: Uuid = recorded.get("run_id");
    let ghost_history = history(&f, ghost_run).await;
    assert_eq!(ghost_history.len(), 1);
    assert_eq!(ghost_history[0].1["report_state"], "present");
    assert_eq!(ghost_history[0].1["verified"], true);
    assert_eq!(ghost_history[0].1["passed"], true);
    assert!(ghost_history[0].1["played_at"].is_null());
    assert_activity(&f, owners[0], Some((runs[0], ended))).await;
    assert_eq!(idle(&f, owners[0]).await, after);
    assert_eq!(history(&f, runs[0]).await, after_valid);
    let _ = ghost_socket.close(None).await;
    let _ = invalid_a.close(None).await;
    let _ = invalid_b.close(None).await;
    let _ = repaired.close(None).await;
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    f.close().await;
}
