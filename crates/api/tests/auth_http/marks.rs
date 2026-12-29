use super::*;

async fn account(f: &Fixture, email: &str) -> (String, Uuid) {
    let cookie = f.signin(email).await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    (cookie, Uuid::parse_str(me["id"].as_str().unwrap()).unwrap())
}
async fn marks(f: &Fixture, cookie: &str) -> Value {
    let response = f
        .request("GET", "/v1/me/progression", Some(cookie))
        .send()
        .await
        .unwrap();
    let body = assert_status(response, 200).await;
    for mark in body["marks"].as_array().unwrap() {
        assert_eq!(
            mark.as_object().unwrap().len(),
            2,
            "Private evidence must not leave the service"
        );
    }
    body["marks"].clone()
}
async fn prior_world(f: &Fixture, user: Uuid, replace_last: bool) {
    let prior = Uuid::now_v7();
    // Run writes need the notice history in the same transaction.
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-02','ranked','fixture','{}','1','fixture',$3,$3,100,true,1,$4)")
        .bind(prior).bind(user).bind(json!({"pass":true,"stars":3})).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    for row in cogore_content::expected::LEVELS
        .iter()
        .filter(|entry| entry.world == "signal" && entry.id != "signal-01")
    {
        let level = if replace_last && row.id == "signal-20" {
            "signal-99"
        } else {
            row.id
        };
        sqlx::query("INSERT INTO verified_level_bests(user_id,level_ref,cost,p99,parts,stars,best_run_id,updated_at) VALUES($1,$2,1,1,1,3,$3,$4)")
            .bind(user).bind(level).bind(prior).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    }
}
fn changed_seed_request(f: &Fixture) -> Value {
    let mut body = run_request();
    let pack = f.state.content.as_ref().unwrap();
    let built = &pack.levels["signal-01"];
    let seed = built.spec.seed.wrapping_add(1);
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let report = simulator
        .run(&cogore_sim::SimInput {
            level: built.spec.clone(),
            board: serde_json::from_value(body["board"].clone()).unwrap(),
            seed,
            options: cogore_sim::SimOptions {
                timeline: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: Some(built.par.clone()),
        })
        .unwrap()
        .report;
    body["mode"] = json!("practice");
    body["seed"] = json!(seed.to_string());
    body["clientReport"] = json!(report);
    body
}

#[tokio::test]
async fn world_mark_requires_exact_membership_and_trusted_seed_then_survives_retries() {
    let f = Fixture::new().await;
    let (cookie, user) = account(&f, "mark-world@example.test").await;
    prior_world(&f, user, false).await;
    assert_eq!(marks(&f, &cookie).await, json!([]));
    let wrong = changed_seed_request(&f);
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&wrong)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(marks(&f, &cookie).await, json!([]));
    let mut valid = run_request();
    assert_eq!(valid["clientReport"]["stars"], 3);
    valid["mode"] = json!("practice");
    let first = f
        .request("POST", "/v1/runs", Some(&cookie))
        .json(&valid)
        .send();
    let repeated = f
        .request("POST", "/v1/runs", Some(&cookie))
        .json(&valid)
        .send();
    let (first, repeated) = tokio::join!(first, repeated);
    assert_status(first.unwrap(), 201).await;
    assert_status(repeated.unwrap(), 201).await;
    let earned = marks(&f, &cookie).await;
    assert_eq!(earned.as_array().unwrap().len(), 1);
    assert_eq!(earned[0]["id"], "first-three-star-world");
    let saved: Value = sqlx::query_scalar("SELECT evidence FROM user_marks WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let world = cogore_content::expected::LEVELS
        .iter()
        .filter(|entry| entry.world == "signal")
        .count();
    assert_eq!(saved["levels"].as_array().unwrap().len(), world);
    // A later pack/result change does not rebuild or erase a historical award.
    sqlx::query("DELETE FROM verified_level_bests WHERE user_id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    f.clock.advance(61);
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&valid)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(marks(&f, &cookie).await, earned);
    let unchanged: Value = sqlx::query_scalar("SELECT evidence FROM user_marks WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(unchanged, saved);
    let (other, other_id) = account(&f, "mark-extra@example.test").await;
    prior_world(&f, other_id, true).await;
    assert_status(
        f.request("POST", "/v1/runs", Some(&other))
            .json(&valid)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(
        marks(&f, &other).await,
        json!([]),
        "An extra ID cannot replace signal-20"
    );
    // Guest results and reads do not create any extra award.
    assert_status(
        f.request("POST", "/v1/runs", None)
            .json(&valid)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM user_marks")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    f.close().await;
}

#[tokio::test]
async fn streak_mark_is_the_thirtieth_real_ranked_pass_with_the_existing_freeze_law() {
    let f = Fixture::new().await;
    let (mut cookie, user) = account(&f, "mark-streak@example.test").await;
    let pack = f.state.content.as_ref().unwrap();
    let built = &pack.levels["signal-01"];
    let mut body = run_request();
    body["mode"] = json!("daily");
    let mut before = json!([]);
    for n in 1..=30_i32 {
        if n > 1 {
            f.clock
                .advance(if n == 8 || n == 16 { 172800 } else { 86400 });
        }
        if n % 6 == 0 {
            cookie = f.signin("mark-streak@example.test").await;
        }
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'published',$3,$4,'manual')")
            .bind(n).bind(f.clock.now().date()).bind(json!(built.spec))
            .bind(json!({"par":built.par,"packUrls":{"core":"http://localhost:59000/cogore-public/daily-test.json"}}))
            .execute(&f.pool).await.unwrap();
        body["levelRef"] = json!(format!("daily:{n}"));
        assert_status(
            f.request("POST", "/v1/runs", Some(&cookie))
                .json(&body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let count: i32 =
            sqlx::query_scalar("SELECT current_streak FROM daily_streaks WHERE user_id=$1")
                .bind(user)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        assert_eq!(
            count, n,
            "Only the stored freeze law can bridge these two missed days"
        );
        let current = marks(&f, &cookie).await;
        if n < 30 {
            assert_eq!(current, json!([]));
        } else {
            assert_eq!(current.as_array().unwrap().len(), 1);
            assert_eq!(current[0]["id"], "thirty-day-streak");
            before = current;
        }
    }
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(marks(&f, &cookie).await, before);
    let passes: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_results WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(passes, 30);
    let amount: i64 = sqlx::query_scalar("SELECT count(*) FROM user_marks WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(amount, 1);
    f.close().await;
}

#[tokio::test]
async fn mark_storage_has_only_four_private_kinds_and_cascades_with_the_account() {
    let f = Fixture::new().await;
    let (cookie, user) = account(&f, "mark-storage@example.test").await;
    let kinds = [
        cogore_db::marks::Kind::World,
        cogore_db::marks::Kind::Streak,
        cogore_db::marks::Kind::Duel,
        cogore_db::marks::Kind::Daily,
    ];
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    for kind in kinds {
        assert!(
            cogore_db::marks::award(
                &mut tx,
                user,
                kind,
                f.clock.now(),
                json!({"rule":1,"private":"test evidence"})
            )
            .await
            .unwrap()
        );
        assert!(
            !cogore_db::marks::award(
                &mut tx,
                user,
                kind,
                f.clock.now() + time::Duration::days(1),
                json!({"rule":1,"private":"replacement"})
            )
            .await
            .unwrap()
        );
    }
    tx.commit().await.unwrap();
    let rows = marks(&f, &cookie).await;
    assert_eq!(rows.as_array().unwrap().len(), 4);
    assert!(!rows.to_string().contains("private"));
    assert!(sqlx::query("INSERT INTO user_marks(user_id,mark_id,earned_at,evidence) VALUES($1,'other',now(),'{}')").bind(user).execute(&f.pool).await.is_err());
    assert!(
        sqlx::query("UPDATE user_marks SET evidence=$2 WHERE user_id=$1")
            .bind(user)
            .bind(json!({"text":"x".repeat(8192)}))
            .execute(&f.pool)
            .await
            .is_err()
    );
    let requested = f.clock.now();
    sqlx::query("UPDATE users SET deleted_at=$2 WHERE id=$1")
        .bind(user)
        .bind(requested)
        .execute(&f.pool)
        .await
        .unwrap();
    f.clock.advance(7 * 86400);
    assert!(
        cogore_db::delete_account_if_due(&f.pool, user, requested.unix_timestamp(), f.clock.now())
            .await
            .unwrap()
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM user_marks WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    f.close().await;
}

#[tokio::test]
async fn daily_ranked_writer_rechecks_midnight_after_each_database_lock() {
    let f = Fixture::new().await;
    let (cookie, user) = account(&f, "mark-midnight@example.test").await;
    let built = &f.state.content.as_ref().unwrap().levels["signal-01"];
    for n in 1..=2 {
        let date = f.clock.now().date();
        let close = date.next_day().unwrap().midnight().assume_utc();
        f.clock
            .advance(close.unix_timestamp() - f.clock.unix_seconds() - 1);
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'published',$3,$4,'manual')")
            .bind(n).bind(date).bind(json!(built.spec)).bind(json!({"par":built.par,"packUrls":{"core":"http://localhost:59000/cogore-public/daily-test.json"}}))
            .execute(&f.pool).await.unwrap();
        let mut body = run_request();
        body["mode"] = json!("daily");
        body["levelRef"] = json!(format!("daily:{n}"));
        let mut lock = f.pool.begin().await.unwrap();
        if n == 1 {
            sqlx::query("SELECT n FROM daily_levels WHERE n=$1 FOR UPDATE")
                .bind(n)
                .execute(&mut *lock)
                .await
                .unwrap();
        } else {
            sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
                .bind(user)
                .execute(&mut *lock)
                .await
                .unwrap();
        }
        let request = f.request("POST", "/v1/runs", Some(&cookie)).json(&body);
        let running = tokio::spawn(async move { request.send().await.unwrap() });
        let expected = if n == 1 {
            "SELECT date,status,level_spec FROM daily_levels WHERE n=$1 FOR SHARE"
        } else {
            "SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE"
        };
        tokio::time::timeout(std::time::Duration::from_secs(5),async {
            loop {
                let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query=$1)").bind(expected).fetch_one(&f.pool).await.unwrap();
                if waiting { break; }
                tokio::task::yield_now().await;
            }
        }).await.unwrap();
        f.clock.advance(2);
        lock.commit().await.unwrap();
        let response = assert_status(running.await.unwrap(), 201).await;
        let run = Uuid::parse_str(response["id"].as_str().unwrap()).unwrap();
        let (mode, created): (String, time::OffsetDateTime) =
            sqlx::query_as("SELECT mode,created_at FROM runs WHERE id=$1")
                .bind(run)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        assert_eq!(mode, "practice");
        assert!(created >= close);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_results WHERE n=$1")
            .bind(n)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(
            count, 0,
            "A late commit cannot enter the closed day's cohort"
        );
    }
    f.close().await;
}

#[tokio::test]
async fn daily_award_during_pending_deletion_survives_real_signin_cancellation() {
    let f = Fixture::new().await;
    let date: time::Date = sqlx::query_scalar(
        "SELECT (value #>> '{}')::date FROM feature_flags WHERE key='marks.daily.starts_on'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let created = date.midnight().assume_utc() + time::Duration::hours(1);
    f.clock
        .advance(created.unix_timestamp() - f.clock.unix_seconds());
    let (cookie, user) = account(&f, "mark-cancel-delete@example.test").await;
    let built = &f.state.content.as_ref().unwrap().levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES(1,$1,'published',$2,$3,'manual')")
        .bind(date).bind(json!(built.spec)).bind(json!({"par":built.par,"packUrls":{"core":"http://localhost:59000/cogore-public/daily-test.json"}})).execute(&f.pool).await.unwrap();
    let mut body = run_request();
    body["levelRef"] = json!("daily:1");
    body["mode"] = json!("daily");
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let score: i32 = sqlx::query_scalar("SELECT score FROM daily_results WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(score > 0);
    // Ninety-nine saved lower passing scores establish the exact one-percent
    // cohort; the affected player's first pass above uses real verification.
    sqlx::query("INSERT INTO users(id,handle,created_at) SELECT md5('cancel-mark-'||i)::uuid,'cancel-mark-'||i,$1 FROM generate_series(1,99) i")
        .bind(created).execute(&f.pool).await.unwrap();
    // Run writes need the notice history in the same transaction, at most 64 per group.
    for (first, last) in [(1, 64), (65, 99)] {
        let mut tx = f.pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id IN (SELECT md5('cancel-mark-'||i)::uuid FROM generate_series($1::int,$2::int) i) ORDER BY id FOR NO KEY UPDATE")
            .bind(first).bind(last).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) SELECT md5('cancel-run-'||i)::uuid,md5('cancel-mark-'||i)::uuid,'daily:1','daily','fixture','{}',$1,'fixture','{\"pass\":true}','{\"pass\":true}',0,true,1,$2 FROM generate_series($3::int,$4::int) i")
            .bind(built.spec.seed.to_string()).bind(created).bind(first).bind(last).execute(&mut *tx).await.unwrap();
        cogore_db::notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    sqlx::query("INSERT INTO daily_results(n,user_id,run_id,score,created_at) SELECT 1,user_id,id,score,created_at FROM runs WHERE level_ref='daily:1' AND user_id<>$1")
        .bind(user).execute(&f.pool).await.unwrap();
    let close = date.next_day().unwrap().midnight().assume_utc();
    f.clock
        .advance(close.unix_timestamp() + 1 - f.clock.unix_seconds());
    let cookie = f.signin("mark-cancel-delete@example.test").await;
    email_step_up(&f, &cookie).await;
    assert_status(
        f.request("DELETE", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    for action in ["close", "award"] {
        let id = Uuid::now_v7();
        let lease = Uuid::now_v7();
        let payload = json!({"type":action,"n":1});
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,status,attempts,lease_id,locked_until) VALUES($1,'marks.daily',$2,$3,'running',1,$4,$5)")
            .bind(id).bind(&payload).bind(f.clock.now()).bind(lease).bind(f.clock.now()+time::Duration::seconds(60)).execute(&f.pool).await.unwrap();
        let job = cogore_worker::Job {
            id,
            kind: "marks.daily".into(),
            payload,
            attempt: 1,
            max_attempts: 4,
            lease,
        };
        worker.dispatch(&job).await.unwrap();
        worker.finish(&job, Ok(())).await.unwrap();
    }
    let earned: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT earned_at FROM user_marks WHERE user_id=$1 AND mark_id='daily-top-one-percent'",
    )
    .bind(user)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(earned, close);
    let restored = f.signin("mark-cancel-delete@example.test").await;
    let pending: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT deleted_at FROM users WHERE id=$1")
            .bind(user)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert!(pending.is_none());
    let marks = marks(&f, &restored).await;
    assert_eq!(marks.as_array().unwrap().len(), 1);
    assert_eq!(marks[0]["id"], "daily-top-one-percent");
    f.close().await;
}
