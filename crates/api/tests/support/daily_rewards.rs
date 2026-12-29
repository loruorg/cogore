use super::*;

async fn fixture() -> Fixture {
    let fixture = Fixture::new().await;
    eprintln!("Daily reward fixture: {}", fixture.database);
    fixture
}

async fn close(f: Fixture) {
    let mut redis = f.state.redis.clone().unwrap();
    let mut cursor = 0_u64;
    loop {
        let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(format!("{}:*", f.database))
            .arg("COUNT")
            .arg(100)
            .query_async(&mut redis)
            .await
            .unwrap();
        if !keys.is_empty() {
            let _: u64 = redis::cmd("UNLINK")
                .arg(keys)
                .query_async(&mut redis)
                .await
                .unwrap();
        }
        cursor = next;
        if cursor == 0 {
            break;
        }
    }
    f.close().await;
}

async fn account(f: &Fixture, email: &str) -> (String, Uuid) {
    let cookie = f.signin(email).await;
    let me = me(f, &cookie).await;
    (cookie, Uuid::parse_str(me["id"].as_str().unwrap()).unwrap())
}

async fn me(f: &Fixture, cookie: &str) -> Value {
    assert_status(
        f.request("GET", "/v1/me", Some(cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await
}

async fn publish(f: &Fixture, n: i32) {
    let built = &f.state.content.as_ref().unwrap().levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'published',$3,$4,'manual')")
        .bind(n).bind(f.clock.now().date()).bind(json!(built.spec))
        .bind(json!({"par":built.par,"packUrls":{"core":"http://localhost:59000/cogore-public/daily-test.json"}}))
        .execute(&f.pool).await.unwrap();
}

fn body(f: &Fixture, n: i32, pass: bool) -> Value {
    let mut body = run_request();
    body["mode"] = json!("daily");
    body["levelRef"] = json!(format!("daily:{n}"));
    if !pass {
        let pack = f.state.content.as_ref().unwrap();
        let built = &pack.levels["signal-01"];
        let board = built.spec.given.clone();
        let report = cogore_sim::Simulator::new(
            pack.catalog.clone(),
            pack.protocols.clone(),
            pack.network.clone(),
            pack.prices[&built.spec.price_table].clone(),
        )
        .run(&cogore_sim::SimInput {
            level: built.spec.clone(),
            board: board.clone(),
            seed: built.spec.seed,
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
        assert!(!report.pass, "The given board must fail the real simulator");
        body["board"] = json!(board);
        body["clientReport"] = json!(report);
    }
    body
}

async fn submit(f: &Fixture, cookie: &str, body: &Value, key: &str) -> Value {
    assert_status(
        f.request("POST", "/v1/runs", Some(cookie))
            .header("Idempotency-Key", key)
            .json(body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await
}

#[tokio::test]
async fn flat_reward_preserves_prior_balance_streak_freezes_and_old_awards() {
    let f = fixture().await;
    publish(&f, 1).await;
    let body = body(&f, 1, true);
    // Prior state is a fixture. The new reward comes from real HTTP verification.
    for (index, (streak, days_since, freezes, expected_streak, expected_freezes)) in [
        (0, 1, 0, 1, 0),
        (7, 1, 1, 8, 1),
        (28, 1, 2, 29, 2),
        (29, 1, 0, 30, 0),
        (12, 2, 1, 13, 0),
        (12, 2, 0, 1, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let (cookie, user) = account(&f, &format!("daily-flat-{index}@example.test")).await;
        sqlx::query("UPDATE users SET xp=1250 WHERE id=$1")
            .bind(user)
            .execute(&f.pool)
            .await
            .unwrap();
        if streak > 0 {
            sqlx::query("INSERT INTO daily_streaks(user_id,current_streak,best_streak,last_pass_date,freezes) VALUES($1,$2,$2,$3,$4)")
                .bind(user).bind(streak).bind(f.clock.now().date()-time::Duration::days(days_since))
                .bind(freezes as i16).execute(&f.pool).await.unwrap();
        }
        let evidence = json!({"rule":1,"source":"historical-test-fixture","levels":["old-id"]});
        let earned = f.clock.now() - time::Duration::days(100);
        sqlx::query("INSERT INTO user_marks(user_id,mark_id,earned_at,evidence) VALUES($1,'first-three-star-world',$2,$3)")
            .bind(user).bind(earned).bind(&evidence).execute(&f.pool).await.unwrap();
        let result = submit(&f, &cookie, &body, "first").await;
        assert_eq!(result["verified"], true);
        assert!(result["rank"].is_number());
        assert_eq!(me(&f, &cookie).await["xp"], 1350);
        let row = sqlx::query(
            "SELECT current_streak,best_streak,freezes FROM daily_streaks WHERE user_id=$1",
        )
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
        assert_eq!(row.get::<i32, _>("current_streak"), expected_streak);
        assert_eq!(
            row.get::<i32, _>("best_streak"),
            streak.max(expected_streak)
        );
        assert_eq!(row.get::<i16, _>("freezes"), expected_freezes);
        let old: (time::OffsetDateTime, Value) = sqlx::query_as("SELECT earned_at,evidence FROM user_marks WHERE user_id=$1 AND mark_id='first-three-star-world'")
            .bind(user).fetch_one(&f.pool).await.unwrap();
        assert_eq!(old, (earned, evidence));
        let mark: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM user_marks WHERE user_id=$1 AND mark_id='thirty-day-streak')")
            .bind(user).fetch_one(&f.pool).await.unwrap();
        assert_eq!(mark, expected_streak == 30);
        assert_eq!(submit(&f, &cookie, &body, "first").await, result);
        assert!(submit(&f, &cookie, &body, "practice").await["rank"].is_null());
        assert_eq!(me(&f, &cookie).await["xp"], 1350);
    }
    close(f).await;
}

#[tokio::test]
async fn failure_guest_concurrency_and_replay_cannot_add_extra_daily_xp() {
    let f = fixture().await;
    publish(&f, 1).await;
    let (cookie, user) = account(&f, "daily-no-extra@example.test").await;
    let failed = submit(&f, &cookie, &body(&f, 1, false), "failed").await;
    assert_eq!(failed["verified"], true);
    assert_eq!(failed["report"]["pass"], false);
    assert!(failed["rank"].is_null());
    assert_eq!(me(&f, &cookie).await["xp"], 0);
    let body = body(&f, 1, true);
    let guest = assert_status(
        f.request("POST", "/v1/runs", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert!(guest["rank"].is_null());
    assert_eq!(me(&f, &cookie).await["xp"], 0);
    let (a, b) = tokio::join!(
        submit(&f, &cookie, &body, "one"),
        submit(&f, &cookie, &body, "two")
    );
    assert_ne!(a["rank"].is_null(), b["rank"].is_null());
    assert_eq!(submit(&f, &cookie, &body, "one").await, a);
    assert_eq!(submit(&f, &cookie, &body, "two").await, b);
    assert_eq!(me(&f, &cookie).await["xp"], 100);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_results WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    close(f).await;
}

#[tokio::test]
async fn midnight_archive_gives_zero_and_the_new_day_gives_one_flat_reward() {
    let f = fixture().await;
    let (cookie, _) = account(&f, "daily-flat-midnight@example.test").await;
    let (late_cookie, _) = account(&f, "daily-flat-late@example.test").await;
    let midnight = f
        .clock
        .now()
        .date()
        .next_day()
        .unwrap()
        .midnight()
        .assume_utc();
    f.clock
        .advance(midnight.unix_timestamp() - f.clock.unix_seconds() - 1);
    publish(&f, 1).await;
    let queued = body(&f, 1, true);
    assert!(submit(&f, &cookie, &body(&f, 1, true), "before").await["rank"].is_number());
    assert_eq!(me(&f, &cookie).await["xp"], 100);
    f.clock.advance(1);
    assert!(submit(&f, &late_cookie, &queued, "queued-before-close").await["rank"].is_null());
    assert_eq!(me(&f, &late_cookie).await["xp"], 0);
    assert!(submit(&f, &cookie, &body(&f, 1, true), "late").await["rank"].is_null());
    assert_eq!(me(&f, &cookie).await["xp"], 100);
    publish(&f, 2).await;
    assert!(submit(&f, &cookie, &body(&f, 2, true), "new-day").await["rank"].is_number());
    assert_eq!(me(&f, &cookie).await["xp"], 200);
    assert!(submit(&f, &late_cookie, &body(&f, 2, true), "new-day").await["rank"].is_number());
    assert_eq!(me(&f, &late_cookie).await["xp"], 100);
    close(f).await;
}

#[tokio::test]
async fn result_insert_failure_rolls_back_xp_streak_and_idempotency() {
    let f = fixture().await;
    let (cookie, user) = account(&f, "daily-flat-rollback@example.test").await;
    publish(&f, 1).await;
    sqlx::query("UPDATE users SET xp=875 WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("CREATE FUNCTION reject_daily_fixture() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture result failure'; END $$")
        .execute(&f.pool).await.unwrap();
    sqlx::query("CREATE TRIGGER reject_daily_fixture BEFORE INSERT ON daily_results FOR EACH ROW EXECUTE FUNCTION reject_daily_fixture()")
        .execute(&f.pool).await.unwrap();
    let body = body(&f, 1, true);
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", "rollback")
            .json(&body)
            .send()
            .await
            .unwrap(),
        503,
    )
    .await;
    assert_eq!(me(&f, &cookie).await["xp"], 875);
    let counts: (i64, i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM runs),(SELECT count(*) FROM daily_results),(SELECT count(*) FROM daily_streaks),(SELECT count(*) FROM run_idempotency)")
        .fetch_one(&f.pool).await.unwrap();
    assert_eq!(counts, (0, 0, 0, 0));
    sqlx::query("DROP TRIGGER reject_daily_fixture ON daily_results")
        .execute(&f.pool)
        .await
        .unwrap();
    submit(&f, &cookie, &body, "rollback").await;
    assert_eq!(me(&f, &cookie).await["xp"], 975);
    close(f).await;
}
