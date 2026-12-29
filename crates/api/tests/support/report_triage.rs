use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{Notify, Semaphore};

struct Provider {
    calls: Mutex<Vec<Value>>,
    mode: AtomicUsize,
    arrived: Notify,
    release: Semaphore,
}
async fn decide(State(state): State<Arc<Provider>>, Json(body): Json<Value>) -> AxumResponse {
    state.calls.lock().await.push(body.clone());
    let mode = state.mode.load(Ordering::SeqCst);
    if mode == 4 {
        state.arrived.notify_one();
        state.release.acquire().await.unwrap().forget();
    }
    if mode == 3 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"fixture refusal"})),
        )
            .into_response();
    }
    if mode == 5 {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":"fixture unavailable"})),
        )
            .into_response();
    }
    let mut answers = serde_json::Map::new();
    for (key, question) in body["questions"].as_object().unwrap() {
        let answer = match question["type"].as_str().unwrap() {
            "noul" => json!({"type":"noul","noul":if mode==1 {0.89} else {0.96}}),
            "choice" => {
                let probabilities: serde_json::Map<String, Value> = question["criteria"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(|key| (key.clone(), json!(if key == "spam" { 1.0 } else { 0.0 })))
                    .collect();
                json!({"type":"choice","choice":"spam","probabilities":probabilities,"confidence":if mode==2 {None}else{Some(1.0)}})
            }
            "score" => {
                let legend: serde_json::Map<String, Value> = question["criteria"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v.clone()))
                    .collect();
                json!({"type":"score","score":3.0,"legend":legend,"probabilities":{"0":0.0,"1":0.0,"2":0.0,"3":1.0},"confidence":1.0})
            }
            _ => panic!("Unsupported fixture question"),
        };
        answers.insert(key.clone(), answer);
    }
    Json(json!({"answers":answers,"usage":{"input_tokens":100,"output_tokens":20,"cost":0.000001}}))
        .into_response()
}
async fn setup() -> (Fixture, Arc<Provider>, JoinHandle<()>, String, Uuid) {
    let provider = Arc::new(Provider {
        calls: Mutex::new(vec![]),
        mode: AtomicUsize::new(0),
        arrived: Notify::new(),
        release: Semaphore::new(0),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/systemone", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/systemone", post(decide))
        .with_state(provider.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let f = Fixture::with_config(vec![
        ("JEV_BASE_URL".into(), url),
        ("JEV_API_KEY".into(), "fixture-only".into()),
    ])
    .await;
    let cookie = f.signin("reporter@example.test").await;
    let user: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email='reporter@example.test'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO boards(id,owner_id,title,kind,updated_at) VALUES('ReportBoard1',$1,'Board','room',$2)").bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO rooms(id,owner_id,board_id,title,invite_code,created_at) VALUES('ReportRoom01',$1,'ReportBoard1','Discount credits','report-test',$2)").bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO room_members(room_id,user_id,role) VALUES('ReportRoom01',$1,'owner')")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    (f, provider, server, cookie, user)
}
async fn report(f: &Fixture, cookie: &str, kind: &str, target: &str) -> Uuid {
    let response = assert_status(f.request("POST","/v1/reports",Some(cookie)).json(&json!({"subjectKind":kind,"subjectId":target,"reason":"Spam. Contact reporter@example.test."})).send().await.unwrap(),201).await;
    Uuid::parse_str(response["id"].as_str().unwrap()).unwrap()
}
async fn triage(f: &Fixture, report: Uuid) -> Value {
    sqlx::query_scalar("SELECT details->'triage' FROM moderation_flags WHERE id=$1")
        .bind(report)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}
fn worker(f: &Fixture) -> cogore_worker::Worker {
    cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap()
}

#[tokio::test]
async fn report_job_is_atomic_private_idempotent_and_hides_without_banning() {
    let (f, provider, server, cookie, user) = setup().await;
    f.signin("affected@example.test").await;
    let affected: Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE email='affected@example.test'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    sqlx::query("UPDATE rooms SET owner_id=$1 WHERE id='ReportRoom01'")
        .bind(affected)
        .execute(&f.pool)
        .await
        .unwrap();
    let first = report(&f, &cookie, "room", "ReportRoom01").await;
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='report.triage' AND payload->>'reportId'=$1",
    )
    .bind(first.to_string())
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(count, 1);
    let worker = worker(&f);
    let job = worker.claim().await.unwrap().unwrap();
    assert_eq!(job.kind, "report.triage");
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    worker.dispatch(&job).await.unwrap();
    let checked = triage(&f, first).await;
    assert_eq!(checked["autoHidden"], true);
    assert_eq!(checked["redacted"], true);
    assert_eq!(checked["assessment"]["category"], "spam");
    assert_eq!(checked["assessment"]["priority"], 2.88);
    assert_eq!(checked["jobId"], job.id.to_string());
    assert_eq!(checked["action"], "hide");
    assert_eq!(
        checked["target"],
        json!({"kind":"room","id":"ReportRoom01"})
    );
    assert!(checked["actionAt"].as_str().is_some());
    let audit = sqlx::query("SELECT user_id,meta FROM audit_log WHERE kind='moderation.auto_hide'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(audit.get::<Uuid, _>("user_id"), affected);
    assert_ne!(affected, user);
    assert_eq!(audit.get::<Value, _>("meta")["actor"], "worker");
    assert_eq!(provider.calls.lock().await.len(), 1);
    let input = provider.calls.lock().await[0]["state"].clone();
    assert_eq!(input.as_object().unwrap().len(), 3);
    assert!(!input.to_string().contains("reporter@example.test"));
    assert!(!input.to_string().contains(&user.to_string()));
    assert!(!input.to_string().contains("ReportRoom01"));
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT closed_at IS NOT NULL FROM rooms WHERE id='ReportRoom01'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap()
    );
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT banned_until IS NULL FROM users WHERE id=$1")
            .bind(user)
            .fetch_one(&f.pool)
            .await
            .unwrap()
    );
    let duplicate = report(&f, &cookie, "room", "ReportRoom01").await;
    worker.run_once().await.unwrap();
    assert_eq!(triage(&f, duplicate).await["autoHidden"], false);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_log WHERE kind='moderation.auto_hide'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM jobs WHERE kind='report.triage' AND status='done'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        2
    );
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn report_guest_subject_keeps_its_complete_private_action_record() {
    let (f, _, server, cookie, _) = setup().await;
    sqlx::query("INSERT INTO user_levels(id,review_token_hash,spec,texts,reference_board,naive_board,status,created_at) VALUES('GuestLevel01',$1,'{}',$2,'{}','{}','published',$3)")
        .bind(vec![7u8;32]).bind(json!({"en":{"title":"Discount credits","brief":"Advertising text."}}))
        .bind(f.clock.now()).execute(&f.pool).await.unwrap();
    let flag = report(&f, &cookie, "user_level", "GuestLevel01").await;
    let worker = worker(&f);
    let job = worker.claim().await.unwrap().unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    let first = triage(&f, flag).await;
    assert_eq!(first["autoHidden"], true);
    assert_eq!(first["action"], "hide");
    assert_eq!(first["jobId"], job.id.to_string());
    assert_eq!(
        first["target"],
        json!({"kind":"user_level","id":"GuestLevel01"})
    );
    assert!(first["actionAt"].as_str().is_some());
    assert!(first["decisions"].is_object());
    worker.dispatch(&job).await.unwrap();
    assert_eq!(triage(&f, flag).await, first);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_log WHERE kind='moderation.auto_hide'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM user_levels WHERE id='GuestLevel01'")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        "rejected"
    );
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&cookie))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let admin = super::coach_admin::admin_cookie(&f).await;
    let queue = assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(queue["items"][0]["details"]["triage"], first);
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn report_queue_has_bounded_priority_pages_and_checked_legacy_cursors() {
    let f = Fixture::new().await;
    let cookie = f.signin("queue@example.test").await;
    let admin = super::coach_admin::admin_cookie(&f).await;
    assert_status(
        f.request("GET", "/v1/admin/moderation", None)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&cookie))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let mut expected = vec![];
    for index in 0..113u128 {
        let id = Uuid::from_u128(index + 1);
        let (scores, priority) = match index {
            0 => (json!({}), 0.0),
            1 => (json!({"breaksRules":"NaN","severity":3}), 0.0),
            2 => (json!({"breaksRules":1,"severity":"Infinity"}), 0.0),
            3 => (json!({"breaksRules":1.01,"severity":3}), 0.0),
            4 => (json!({"breaksRules":1,"severity":3.01}), 0.0),
            5 => (json!({"breaksRules":-0.1,"severity":3}), 0.0),
            6 => (json!({"breaksRules":1,"severity":-1}), 0.0),
            7 => (json!({"breaksRules":[],"severity":{},"priority":9999}), 0.0),
            8 => (json!({}), 0.0),
            _ => {
                let value = (index % 3) as f64 / 2.0;
                (
                    json!({"breaksRules":value,"severity":3,"priority":-9999}),
                    value * 3.0,
                )
            }
        };
        expected.push((priority, id));
        sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,scores,created_at) VALUES($1,'room','ReportRoom01','Queue fixture',$2,$3)")
            .bind(id).bind(scores).bind(f.clock.now()).execute(&f.pool).await.unwrap();
        if index == 8 {
            // PostgreSQL numeric can hold values outside f64. Such imported
            // JSON must not overflow the sort or panic in response decoding.
            sqlx::query("UPDATE moderation_flags SET scores='{\"breaksRules\":1e999,\"severity\":3}'::jsonb WHERE id=$1")
                .bind(id).execute(&f.pool).await.unwrap();
        }
    }
    expected.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then_with(|| b.1.cmp(&a.1)));
    let first = assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(first["items"].as_array().unwrap().len(), 50);
    let cursor = first["nextCursor"].as_str().unwrap().to_owned();
    assert!(cursor.len() <= 256 && Uuid::parse_str(&cursor).is_err());
    let mut ids: Vec<String> = first["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect();
    let mut next = Some(cursor.clone());
    while let Some(cursor) = next {
        let page = assert_status(
            f.request("GET", "/v1/admin/moderation", Some(&admin))
                .query(&[("cursor", cursor)])
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert!(page["items"].as_array().unwrap().len() <= 50);
        ids.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["id"].as_str().unwrap().to_owned()),
        );
        next = page["nextCursor"].as_str().map(str::to_owned);
    }
    assert_eq!(
        ids,
        expected
            .iter()
            .map(|(_, id)| id.to_string())
            .collect::<Vec<_>>()
    );
    let legacy = expected[49].1;
    let from_legacy = assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .query(&[("cursor", legacy.to_string())])
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(from_legacy["items"][0]["id"], expected[50].1.to_string());
    sqlx::query("DELETE FROM moderation_flags WHERE id=$1")
        .bind(legacy)
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .query(&[("cursor", legacy.to_string())])
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let after_removal = assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .query(&[("cursor", cursor)])
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(after_removal["items"][0]["id"], expected[50].1.to_string());
    for invalid in [
        json!({"v":2,"priority":1,"id":legacy}),
        json!({"v":1,"priority":-1,"id":legacy}),
        json!({"v":1,"priority":3.01,"id":legacy}),
        json!({"v":1,"priority":"NaN","id":legacy}),
        json!({"v":1,"priority":1,"id":"invalid"}),
        json!({"v":1,"priority":1,"id":legacy,"extra":true}),
    ] {
        let encoded = cogore_auth::crypto::encode(&serde_json::to_vec(&invalid).unwrap());
        assert_status(
            f.request("GET", "/v1/admin/moderation", Some(&admin))
                .query(&[("cursor", encoded)])
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    for invalid in [
        String::new(),
        "x".repeat(257),
        "bad+padding=".into(),
        cogore_auth::crypto::encode(
            b"{\"v\":1,\"priority\":1e999,\"id\":\"00000000-0000-0000-0000-000000000001\"}",
        ),
    ] {
        assert_status(
            f.request("GET", "/v1/admin/moderation", Some(&admin))
                .query(&[("cursor", invalid)])
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    f.close().await;
}

#[tokio::test]
async fn report_keeps_profiles_and_known_identity_text_local() {
    let (f, provider, server, cookie, user) = setup().await;
    let profile = report(&f, &cookie, "profile", &user.to_string()).await;
    let worker = worker(&f);
    worker.run_once().await.unwrap();
    assert_eq!(triage(&f, profile).await["reason"], "private_identity");
    sqlx::query("UPDATE users SET display_name='Private Person' WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE rooms SET title='Private Person is in this room' WHERE id='ReportRoom01'")
        .execute(&f.pool)
        .await
        .unwrap();
    let room = report(&f, &cookie, "room", "ReportRoom01").await;
    worker.run_once().await.unwrap();
    assert_eq!(triage(&f, room).await["reason"], "private_text");
    assert!(provider.calls.lock().await.is_empty());
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT closed_at IS NULL FROM rooms WHERE id='ReportRoom01'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap()
    );
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn report_stale_content_and_lost_lease_cannot_hide() {
    let (f, provider, server, cookie, _) = setup().await;
    provider.mode.store(4, Ordering::SeqCst);
    for lost_lease in [false, true] {
        let flag = report(&f, &cookie, "room", "ReportRoom01").await;
        let worker = worker(&f);
        let job = worker.claim().await.unwrap().unwrap();
        let job_id = job.id;
        let arrived = provider.arrived.notified();
        let operation = tokio::spawn(async move { worker.dispatch(&job).await });
        tokio::time::timeout(std::time::Duration::from_secs(10), arrived)
            .await
            .unwrap();
        if lost_lease {
            sqlx::query("UPDATE jobs SET lease_id=$2 WHERE id=$1")
                .bind(job_id)
                .bind(Uuid::now_v7())
                .execute(&f.pool)
                .await
                .unwrap();
        } else {
            sqlx::query("UPDATE rooms SET title='New safe room title' WHERE id='ReportRoom01'")
                .execute(&f.pool)
                .await
                .unwrap();
        }
        provider.release.add_permits(1);
        let result = operation.await.unwrap();
        if lost_lease {
            assert!(matches!(result, Err(cogore_worker::JobError::LeaseLost)));
            assert!(
                sqlx::query_scalar::<_, bool>(
                    "SELECT NOT details ? 'triage' FROM moderation_flags WHERE id=$1"
                )
                .bind(flag)
                .fetch_one(&f.pool)
                .await
                .unwrap()
            );
        } else {
            result.unwrap();
            assert_eq!(triage(&f, flag).await["reason"], "stale_content");
        }
        sqlx::query("UPDATE jobs SET status='done' WHERE id=$1")
            .bind(job_id)
            .execute(&f.pool)
            .await
            .unwrap();
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT closed_at IS NULL FROM rooms WHERE id='ReportRoom01'"
            )
            .fetch_one(&f.pool)
            .await
            .unwrap()
        );
    }
    server.abort();
    f.close().await;
}

async fn wait_for_blocked_row(pool: &sqlx::PgPool, blocker: i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)))",
            )
            .bind(blocker)
            .fetch_one(pool)
            .await
            .unwrap();
            if blocked {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("The worker must wait for the locked subject row.");
}

#[tokio::test]
async fn report_and_feedback_waits_cannot_keep_an_expired_lease_alive() {
    let (f, provider, server, cookie, _) = setup().await;
    for report_case in [true, false] {
        let id = if report_case {
            report(&f, &cookie, "room", "ReportRoom01").await
        } else {
            let value = assert_status(
                f.request("POST", "/v1/feedback", Some(&cookie))
                    .json(&json!({"kind":"bug","text":"The button has no effect.","context":{}}))
                    .send()
                    .await
                    .unwrap(),
                201,
            )
            .await;
            Uuid::parse_str(value["id"].as_str().unwrap()).unwrap()
        };
        let worker = worker(&f);
        let job = worker.claim().await.unwrap().unwrap();
        assert_eq!(
            job.kind,
            if report_case {
                "report.triage"
            } else {
                "feedback.triage"
            }
        );
        let job_id = job.id;
        let mut locked = f.pool.begin().await.unwrap();
        let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *locked)
            .await
            .unwrap();
        if report_case {
            sqlx::query("SELECT id FROM rooms WHERE id='ReportRoom01' FOR UPDATE")
                .fetch_one(&mut *locked)
                .await
                .unwrap();
        } else {
            sqlx::query("SELECT id FROM feedback WHERE id=$1 FOR UPDATE")
                .bind(id)
                .fetch_one(&mut *locked)
                .await
                .unwrap();
            // The report-only provider fixture refuses feedback. That still
            // reaches the real private-review write and the same lease fence.
            provider.mode.store(3, Ordering::SeqCst);
        }
        let operation = tokio::spawn(async move { worker.dispatch(&job).await });
        wait_for_blocked_row(&f.pool, blocker).await;
        f.clock.advance(61);
        locked.commit().await.unwrap();
        let result = tokio::time::timeout(std::time::Duration::from_secs(10), operation)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(result, Err(cogore_worker::JobError::LeaseLost)));
        let unchanged: bool = if report_case {
            sqlx::query_scalar("SELECT NOT details ? 'triage' FROM moderation_flags WHERE id=$1")
                .bind(id)
                .fetch_one(&f.pool)
                .await
                .unwrap()
        } else {
            sqlx::query_scalar("SELECT triage IS NULL FROM feedback WHERE id=$1")
                .bind(id)
                .fetch_one(&f.pool)
                .await
                .unwrap()
        };
        assert!(unchanged);
        sqlx::query("UPDATE jobs SET status='done' WHERE id=$1")
            .bind(job_id)
            .execute(&f.pool)
            .await
            .unwrap();
    }
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT closed_at IS NULL FROM rooms WHERE id='ReportRoom01'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap()
    );
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn report_threshold_unknown_refusal_and_failure_keep_content_for_review() {
    let (f, provider, server, cookie, _) = setup().await;
    for mode in [1, 2, 3, 5] {
        provider.mode.store(mode, Ordering::SeqCst);
        let flag = report(&f, &cookie, "room", "ReportRoom01").await;
        worker(&f).run_once().await.unwrap();
        let checked = triage(&f, flag).await;
        assert_eq!(checked["autoHidden"], false);
        if mode != 1 {
            assert_eq!(checked["needsReview"], true);
        }
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT closed_at IS NULL FROM rooms WHERE id='ReportRoom01'"
            )
            .fetch_one(&f.pool)
            .await
            .unwrap()
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_log WHERE kind='moderation.auto_hide'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        0
    );
    server.abort();
    f.close().await;
}

#[cfg(feature = "storage-integration-tests")]
async fn worker_process(f: &Fixture) {
    let binary = std::env::var_os("TEST_WORKER_BINARY")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/debug/cogore-worker")
        });
    assert!(
        binary.is_absolute() && binary.is_file(),
        "Build cogore-worker before this two-process test, or set TEST_WORKER_BINARY."
    );
    let mut command = tokio::process::Command::new(binary);
    command
        .arg("--once")
        .env_clear()
        .env("APP_ENV", "dev")
        .env(
            "DATABASE_URL",
            f.state.config.database_url.as_ref().unwrap().expose(),
        )
        .env(
            "REDIS_URL",
            f.state.config.redis_url.as_ref().unwrap().expose(),
        )
        .env("REDIS_NAMESPACE", &f.state.config.redis_namespace)
        .kill_on_drop(true);
    let output = tokio::time::timeout(std::time::Duration::from_secs(20), command.output())
        .await
        .unwrap()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(feature = "storage-integration-tests")]
#[tokio::test]
async fn report_hide_reaches_live_peers_from_worker_process_and_stale_retry_cannot_restore_it() {
    use super::rooms_http;
    use object_store::ObjectStoreExt;
    let (f, provider, server, cookie, user) = setup().await;
    let viewer = f.signin("viewer@example.test").await;
    let viewer_id: Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE email='viewer@example.test'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO room_members(room_id,user_id,role) VALUES('ReportRoom01',$1,'viewer')",
    )
    .bind(viewer_id)
    .execute(&f.pool)
    .await
    .unwrap();
    let doc = cogore_sync::document::from_board(
        &cogore_content::BoardSnapshot::default(),
        "Board",
        None,
        "2026-10-03T00:00:00Z",
    )
    .unwrap();
    let (key, size) = f
        .state
        .sync
        .as_ref()
        .unwrap()
        .initial_snapshot("ReportBoard1", &doc)
        .await
        .unwrap();
    sqlx::query("UPDATE boards SET r2_key=$1,size_bytes=$2 WHERE id='ReportBoard1'")
        .bind(&key)
        .bind(size as i64)
        .execute(&f.pool)
        .await
        .unwrap();
    // A history response before join can become stale. The supported client
    // order is socket join, then current SQL history, on every reconnect too.
    let before_join = Uuid::now_v7();
    sqlx::query("INSERT INTO room_messages(id,room_id,user_id,text,status,created_at) VALUES($1,'ReportRoom01',$2,'Discount credits','ok',$3)")
        .bind(before_join).bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    let stale_history = assert_status(
        f.request("GET", "/v1/rooms/ReportRoom01/chat", Some(&viewer))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(stale_history["items"].as_array().unwrap().len(), 1);
    let flag = report(&f, &cookie, "chat_message", &before_join.to_string()).await;
    worker(&f).run_once().await.unwrap();
    assert_eq!(triage(&f, flag).await["autoHidden"], true);
    sqlx::query("UPDATE jobs SET run_at='1970-01-01' WHERE kind='room.notify'")
        .execute(&f.pool)
        .await
        .unwrap();
    worker_process(&f).await;
    let (mut socket, local, _) = rooms_http::open(&f, &viewer, "ReportRoom01").await;
    let joined_history = assert_status(
        f.request("GET", "/v1/rooms/ReportRoom01/chat", Some(&viewer))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(joined_history["items"].as_array().unwrap().is_empty());
    let stranger = f.signin("stranger@example.test").await;
    assert_status(
        f.request("POST", "/v1/rooms/ReportRoom01/token", Some(&stranger))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let admin = super::coach_admin::admin_cookie(&f).await;
    // Keep unrelated notice jobs out of the one-job child process. Their mail
    // behavior is covered by the security suite; no production priority changes.
    sqlx::query("UPDATE jobs SET run_at='2100-01-01' WHERE status='pending'")
        .execute(&f.pool)
        .await
        .unwrap();
    for delayed in [false, true] {
        let message = Uuid::now_v7();
        sqlx::query("INSERT INTO room_messages(id,room_id,user_id,text,status,created_at) VALUES($1,'ReportRoom01',$2,'Discount credits','ok',$3)")
            .bind(message).bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
        let flag = report(&f, &cookie, "chat_message", &message.to_string()).await;
        let worker = worker(&f);
        worker.run_once().await.unwrap();
        assert_eq!(triage(&f, flag).await["autoHidden"], true);
        let notify: Uuid = sqlx::query_scalar(
            "SELECT id FROM jobs WHERE kind='room.notify' AND payload->>'messageId'=$1",
        )
        .bind(message.to_string())
        .fetch_one(&f.pool)
        .await
        .unwrap();
        if delayed {
            assert_status(
                f.request(
                    "POST",
                    &format!("/v1/admin/moderation/{flag}/resolve"),
                    Some(&admin),
                )
                .json(&json!({"action":"allow","reason":"This text is allowed."}))
                .send()
                .await
                .unwrap(),
                200,
            )
            .await;
            let restored = rooms_http::event(&mut socket, &local, |event| {
                event["type"] == "chat" && event["data"]["id"] == message.to_string()
            })
            .await;
            assert_eq!(restored["data"]["status"], "ok");
            sqlx::query("UPDATE jobs SET run_at='2100-01-01' WHERE kind='room.notify' AND id<>$1")
                .bind(notify)
                .execute(&f.pool)
                .await
                .unwrap();
        }
        sqlx::query("UPDATE jobs SET run_at='1970-01-01' WHERE id=$1")
            .bind(notify)
            .execute(&f.pool)
            .await
            .unwrap();
        worker_process(&f).await;
        let event = rooms_http::event(&mut socket, &local, |event| {
            event["type"] == "chat" && event["data"]["id"] == message.to_string()
        })
        .await;
        assert_eq!(
            event["data"]["status"],
            if delayed { "ok" } else { "hidden" }
        );
        assert_eq!(
            event["data"]["text"],
            if delayed { "Discount credits" } else { "" }
        );
        let history = assert_status(
            f.request("GET", "/v1/rooms/ReportRoom01/chat", Some(&viewer))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        let present = history["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == message.to_string());
        assert_eq!(present, delayed);
        // Model a worker crash after Redis accepted the write but before the job
        // completion was durable. Recovery must not append a duplicate event.
        let mut redis = redis::Client::open(f.state.config.redis_url.as_ref().unwrap().expose())
            .unwrap()
            .get_multiplexed_async_connection()
            .await
            .unwrap();
        let stream = format!(
            "{}:room:notifications:ReportBoard1",
            f.state.config.redis_namespace
        );
        let before: i64 = redis::cmd("XLEN")
            .arg(&stream)
            .query_async(&mut redis)
            .await
            .unwrap();
        sqlx::query("UPDATE jobs SET status='running',locked_until='1970-01-01',run_at='1970-01-01' WHERE id=$1").bind(notify).execute(&f.pool).await.unwrap();
        worker_process(&f).await;
        let after: i64 = redis::cmd("XLEN")
            .arg(&stream)
            .query_async(&mut redis)
            .await
            .unwrap();
        assert_eq!(before, after);
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT status FROM jobs WHERE id=$1")
                .bind(notify)
                .fetch_one(&f.pool)
                .await
                .unwrap(),
            "done"
        );
    }
    drop(socket);
    let (mut reconnected, _, _) = rooms_http::open(&f, &viewer, "ReportRoom01").await;
    let history = assert_status(
        f.request("GET", "/v1/rooms/ReportRoom01/chat", Some(&viewer))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(history["items"].as_array().unwrap().len(), 1);
    sqlx::query("DELETE FROM room_members WHERE room_id='ReportRoom01' AND user_id=$1")
        .bind(viewer_id)
        .execute(&f.pool)
        .await
        .unwrap();
    let mut redis = redis::Client::open(f.state.config.redis_url.as_ref().unwrap().expose())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let message: Uuid =
        sqlx::query_scalar("SELECT id FROM room_messages WHERE room_id='ReportRoom01' LIMIT 1")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    cogore_sync::room_notifications::publish(
        &mut redis,
        &f.state.config.redis_namespace,
        "ReportBoard1",
        Uuid::now_v7(),
        message,
    )
    .await
    .unwrap();
    rooms_http::closed(&mut reconnected).await;
    assert_eq!(provider.calls.lock().await.len(), 3);
    f.state.sync.as_ref().unwrap().crash_for_test().await;
    f.state
        .private_storage
        .as_ref()
        .unwrap()
        .delete(&object_store::path::Path::from(key))
        .await
        .unwrap();
    clear_namespace(&f).await;
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn room_notification_stream_has_exact_bounds_order_retry_and_loss_rules() {
    use cogore_sync::room_notifications as events;
    let f = Fixture::new().await;
    let mut redis = redis::Client::open(f.state.config.redis_url.as_ref().unwrap().expose())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let namespace = &f.state.config.redis_namespace;
    let doc = "NotifyDoc001";
    let cursor = events::open(&mut redis, namespace, doc).await.unwrap();
    let first = Uuid::now_v7();
    let second = Uuid::now_v7();
    let job = Uuid::now_v7();
    events::publish(&mut redis, namespace, doc, job, first)
        .await
        .unwrap();
    events::publish(&mut redis, namespace, doc, job, first)
        .await
        .unwrap();
    events::publish(&mut redis, namespace, doc, Uuid::now_v7(), second)
        .await
        .unwrap();
    let (next, messages) = events::read(&mut redis, namespace, doc, &cursor)
        .await
        .unwrap();
    assert_eq!(messages, vec![first, second]);
    assert!(
        events::read(&mut redis, namespace, doc, &next)
            .await
            .unwrap()
            .1
            .is_empty()
    );
    let stream = format!("{namespace}:room:notifications:{doc}");
    let _: i64 = redis::cmd("DEL")
        .arg(&stream)
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(matches!(
        events::read(&mut redis, namespace, doc, &next).await,
        Err(cogore_sync::Error::Ownership)
    ));
    events::publish(&mut redis, namespace, doc, job, first)
        .await
        .unwrap();
    assert!(matches!(
        events::read(&mut redis, namespace, doc, &next).await,
        Err(cogore_sync::Error::Ownership)
    ));
    // Redis IDs can repeat after a deleted stream is recreated in one clock
    // millisecond. A private event token also fences that loss/recreation case.
    let old = events::open(&mut redis, namespace, doc).await.unwrap();
    let tail: redis::streams::StreamRangeReply = redis::cmd("XREVRANGE")
        .arg(&stream)
        .arg("+")
        .arg("-")
        .arg("COUNT")
        .arg(1)
        .query_async(&mut redis)
        .await
        .unwrap();
    let repeated_id = &tail.ids[0].id;
    let _: i64 = redis::cmd("DEL")
        .arg(&stream)
        .query_async(&mut redis)
        .await
        .unwrap();
    let _: String = redis::cmd("XADD")
        .arg(&stream)
        .arg(repeated_id)
        .arg("previous")
        .arg("0-0")
        .arg("message")
        .arg(second.to_string())
        .arg("event")
        .arg(Uuid::now_v7().to_string())
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(matches!(
        events::read(&mut redis, namespace, doc, &old).await,
        Err(cogore_sync::Error::Ownership)
    ));
    let fresh = events::open(&mut redis, namespace, doc).await.unwrap();
    for _ in 0..513 {
        events::publish(&mut redis, namespace, doc, Uuid::now_v7(), first)
            .await
            .unwrap();
    }
    let count: i64 = redis::cmd("XLEN")
        .arg(&stream)
        .query_async(&mut redis)
        .await
        .unwrap();
    let ttl: i64 = redis::cmd("TTL")
        .arg(&stream)
        .query_async(&mut redis)
        .await
        .unwrap();
    assert_eq!(count, 512);
    assert!((1..=86400).contains(&ttl));
    assert!(matches!(
        events::read(&mut redis, namespace, doc, &fresh).await,
        Err(cogore_sync::Error::Ownership)
    ));
    clear_namespace(&f).await;
    f.close().await;
}

async fn clear_namespace(f: &Fixture) {
    // Delete only this fixture's namespace, including per-job dedupe keys.
    let namespace = &f.state.config.redis_namespace;
    let mut redis = redis::Client::open(f.state.config.redis_url.as_ref().unwrap().expose())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let mut cursor = 0u64;
    loop {
        let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(format!("{namespace}:*"))
            .arg("COUNT")
            .arg(1000)
            .query_async(&mut redis)
            .await
            .unwrap();
        if !keys.is_empty() {
            let _: i64 = redis::cmd("DEL")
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
}
