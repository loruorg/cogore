//! Real inbox HTTP, native run verification, and bounded worker jobs. Old
//! display rows and copied sealed batches are explicit paging fixtures.
use super::*;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use cogore_db::notice_history;
use cogore_worker::{Job, Worker};
use futures_util::FutureExt;
use std::{future::Future, panic::AssertUnwindSafe, pin::Pin};
use time::{Duration, OffsetDateTime};

type Check<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

#[path = "notice_digest_settings.rs"]
mod digest_settings;
#[path = "notice_inbox_retention.rs"]
mod retention;

async fn fixture(test: impl for<'a> FnOnce(&'a Fixture) -> Check<'a>) {
    // The shared fixture creates its database before content validation. Check
    // this known setup failure before allocating a private database.
    let manifest = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&manifest)).unwrap();
    assert_eq!(
        pack.sim_version,
        cogore_sim::SIM_VERSION,
        "Set TEST_CONTENT_MANIFEST to the checked native simulator pack"
    );
    let f = Fixture::new().await;
    let database_time: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let start = database_time
        .max(f.clock.now())
        .date()
        .next_day()
        .unwrap()
        .with_hms(0, 0, 0)
        .unwrap()
        .assume_utc();
    f.clock.advance((start - f.clock.now()).whole_seconds());
    let outcome = AssertUnwindSafe(test(&f)).catch_unwind().await;
    let database = f.database.clone();
    f.close().await;
    eprintln!("notice_inbox removed private database and Redis prefix: {database}");
    if let Err(error) = outcome {
        std::panic::resume_unwind(error);
    }
}

async fn account(f: &Fixture, email: &str) -> (String, Uuid, String) {
    let cookie = f.signin(email).await;
    let me = assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"publicProfile":true,"showOnLeaderboards":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    (
        cookie,
        Uuid::parse_str(me["id"].as_str().unwrap()).unwrap(),
        me["handle"].as_str().unwrap().to_owned(),
    )
}

async fn page(f: &Fixture, cookie: &str, cursor: Option<&str>) -> Value {
    let mut request = f.request("GET", "/v1/me/notices", Some(cookie));
    if let Some(cursor) = cursor {
        request = request.query(&[("cursor", cursor)]);
    }
    let response = request.send().await.unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let body = assert_status(response, 200).await;
    assert_keys(&body, &["items", "nextCursor", "pending"]);
    assert!(body["pending"].is_boolean());
    assert!(body["items"].as_array().unwrap().len() <= 20);
    for item in body["items"].as_array().unwrap() {
        assert_keys(item, &["id", "kind", "createdAt", "readAt", "records"]);
        let _: cogore_api::models::Notice = serde_json::from_value(item.clone()).unwrap();
        for record in item["records"].as_array().unwrap() {
            assert_keys(record, &["peer", "levelId", "metrics"]);
            assert_keys(&record["peer"], &["userId", "handle", "displayName"]);
        }
    }
    body
}

fn assert_keys(value: &Value, expected: &[&str]) {
    let mut actual = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let mut expected = expected.to_vec();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "The public object has a closed shape");
}

async fn read(f: &Fixture, cookie: &str, id: Uuid, status: u16) -> Value {
    assert_status(
        f.request("POST", &format!("/v1/me/notices/{id}/read"), Some(cookie))
            .send()
            .await
            .unwrap(),
        status,
    )
    .await
}

async fn reminder(f: &Fixture, owner: Uuid, ordinal: i64, at: OffsetDateTime) -> Uuid {
    let id = Uuid::from_u128(ordinal as u128 + 1);
    // Distinct historical buckets permit a display window larger than90 rows.
    // This is old stored data, not a claim about the idle notice producer.
    sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,idle_epoch,created_at) VALUES($1,$2,'reminderPaused',$3,0,$4,$5)")
        .bind(id).bind(owner).bind(f.clock.now().date()-Duration::days(ordinal))
        .bind(ordinal+1).bind(at).execute(&f.pool).await.unwrap();
    id
}

async fn wait_lock(f: &Fixture, fragment: &str) {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND position($1 in query)>0)")
                .bind(fragment).fetch_one(&f.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }).await.expect("The real HTTP request must wait on the intended lock");
}

#[tokio::test]
async fn own_reminders_have_closed_output_idempotent_read_and_no_cross_owner_access() {
    fixture(|f| {
        Box::pin(async move {
            let (cookie, owner, _) = account(f, "inbox-owner@example.com").await;
            let (other, _, _) = account(f, "inbox-other@example.com").await;
            let id = reminder(f, owner, 0, f.clock.now()).await;
            for method in ["GET", "POST"] {
                let path = if method == "GET" {
                    "/v1/me/notices".into()
                } else {
                    format!("/v1/me/notices/{id}/read")
                };
                assert_status(f.request(method, &path, None).send().await.unwrap(), 401).await;
            }
            let first = page(f, &cookie, None).await;
            assert_eq!(first["items"].as_array().unwrap().len(), 1);
            assert_eq!(first["items"][0]["kind"], "reminderPaused");
            assert_eq!(first["items"][0]["records"], json!([]));
            assert_eq!(first["items"][0]["readAt"], Value::Null);
            assert_eq!(first["pending"], false);
            assert_eq!(page(f, &other, None).await["items"], json!([]));
            read(f, &other, id, 404).await;
            read(f, &cookie, Uuid::now_v7(), 404).await;
            read(f, &cookie, id, 204).await;
            let once = page(f, &cookie, None).await;
            assert!(once["items"][0]["readAt"].is_string());
            f.clock.advance(1);
            read(f, &cookie, id, 204).await;
            assert_eq!(page(f, &cookie, None).await, once);
        })
    })
    .await;
}

#[tokio::test]
async fn strict_cursor_query_and_read_body_use_the_owner_and_exact_raw_boundary() {
    fixture(|f| {
        Box::pin(async move {
            let (cookie, owner, _) = account(f, "cursor-owner@example.com").await;
            let (other, _, _) = account(f, "cursor-other@example.com").await;
            let mut ids = vec![];
            for ordinal in 0..33 {
                ids.push(reminder(f, owner, ordinal, f.clock.now()).await);
            }
            ids.reverse();
            let first = page(f, &cookie, None).await;
            assert_eq!(
                first["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v["id"].as_str().unwrap().to_owned())
                    .collect::<Vec<_>>(),
                ids[..20].iter().map(Uuid::to_string).collect::<Vec<_>>()
            );
            let cursor = first["nextCursor"].as_str().unwrap();
            let bytes = URL_SAFE_NO_PAD.decode(cursor).unwrap();
            let mut expected = vec![1];
            expected.extend_from_slice(owner.as_bytes());
            expected.extend_from_slice(ids[19].as_bytes());
            expected.extend_from_slice(&f.clock.now().unix_timestamp_nanos().to_be_bytes());
            assert_eq!(
                bytes, expected,
                "Literal version, owner, ID and full timestamp boundary"
            );
            let next = page(f, &cookie, Some(cursor)).await;
            assert_eq!(next["items"].as_array().unwrap().len(), 13);
            assert_eq!(next["nextCursor"], Value::Null);
            assert_status(
                f.request("GET", "/v1/me/notices", Some(&other))
                    .query(&[("cursor", cursor)])
                    .send()
                    .await
                    .unwrap(),
                400,
            )
            .await;
            let mut version = bytes.clone();
            version[0] = 2;
            let mut time = bytes.clone();
            time[33..].copy_from_slice(&i128::MAX.to_be_bytes());
            for raw in [
                String::new(),
                "é".into(),
                "A".repeat(257),
                format!("{cursor}="),
                format!(" {cursor}"),
                cursor[..65].into(),
                URL_SAFE_NO_PAD.encode(version),
                URL_SAFE_NO_PAD.encode(time),
            ] {
                assert_status(
                    f.request("GET", "/v1/me/notices", Some(&cookie))
                        .query(&[("cursor", raw)])
                        .send()
                        .await
                        .unwrap(),
                    400,
                )
                .await;
            }
            for suffix in ["?limit=1", "?offset=0", "?cursor=x&cursor=y"] {
                assert_status(
                    f.request("GET", &format!("/v1/me/notices{suffix}"), Some(&cookie))
                        .send()
                        .await
                        .unwrap(),
                    400,
                )
                .await;
            }
            let path = format!("/v1/me/notices/{}/read", ids[0]);
            for body in ["{}", "null", " ", "[]"] {
                assert_status(
                    f.request("POST", &path, Some(&cookie))
                        .body(body)
                        .send()
                        .await
                        .unwrap(),
                    400,
                )
                .await;
            }
            assert_status(
                f.request("POST", &format!("{path}?all=true"), Some(&cookie))
                    .send()
                    .await
                    .unwrap(),
                400,
            )
            .await;
            for raw in ["bad".to_owned(), ids[0].simple().to_string()] {
                assert_status(
                    f.request("POST", &format!("/v1/me/notices/{raw}/read"), Some(&cookie))
                        .send()
                        .await
                        .unwrap(),
                    400,
                )
                .await;
            }
        })
    })
    .await;
}

#[tokio::test]
async fn raw_top100_and_exact_90_day_bounds_apply_before_pending_prune() {
    fixture(|f| {
        Box::pin(async move {
            let (cookie, owner, _) = account(f, "bounded-owner@example.com").await;
            let mut ids = vec![];
            for ordinal in 0..125 {
                ids.push(
                    reminder(
                        f,
                        owner,
                        ordinal,
                        f.clock.now() - Duration::seconds(ordinal),
                    )
                    .await,
                );
            }
            let mut cursor = None;
            let mut seen = vec![];
            loop {
                let result = page(f, &cookie, cursor.as_deref()).await;
                seen.extend(
                    result["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v["id"].as_str().unwrap().to_owned()),
                );
                cursor = result["nextCursor"].as_str().map(str::to_owned);
                if cursor.is_none() {
                    break;
                }
                assert!(seen.len() < 100);
            }
            assert_eq!(
                seen,
                ids[..100].iter().map(Uuid::to_string).collect::<Vec<_>>()
            );
            read(f, &cookie, ids[100], 404).await;
            let count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM retention_notices WHERE user_id=$1")
                    .bind(owner)
                    .fetch_one(&f.pool)
                    .await
                    .unwrap();
            assert_eq!(
                count, 125,
                "Reading does not pretend the prune job has finished"
            );
            sqlx::query("DELETE FROM retention_notices WHERE user_id=$1")
                .bind(owner)
                .execute(&f.pool)
                .await
                .unwrap();
            let edge = reminder(f, owner, 0, f.clock.now() - Duration::days(90)).await;
            let old = reminder(
                f,
                owner,
                1,
                f.clock.now() - Duration::days(90) - Duration::microseconds(1),
            )
            .await;
            let future = reminder(f, owner, 2, f.clock.now() + Duration::microseconds(1)).await;
            let result = page(f, &cookie, None).await;
            assert_eq!(result["items"].as_array().unwrap().len(), 1);
            assert_eq!(result["items"][0]["id"], edge.to_string());
            read(f, &cookie, old, 404).await;
            read(f, &cookie, future, 404).await;
            read(f, &cookie, edge, 204).await;
        })
    })
    .await;
}

#[tokio::test]
async fn read_requires_csrf_and_has_the_exact_30_request_owner_limit() {
    fixture(|f| {
        Box::pin(async move {
            let (cookie, owner, _) = account(f, "rate-owner@example.com").await;
            let (other, _, _) = account(f, "rate-other@example.com").await;
            let id = reminder(f, owner, 0, f.clock.now()).await;
            let url = format!("{}/v1/me/notices/{id}/read", f.base);
            assert_status(
                f.client
                    .post(&url)
                    .header("Cookie", &cookie)
                    .send()
                    .await
                    .unwrap(),
                403,
            )
            .await;
            assert_status(
                f.client
                    .post(&url)
                    .header("Cookie", &cookie)
                    .header("Origin", "https://other.invalid")
                    .header("X-Cogore-CSRF", "1")
                    .send()
                    .await
                    .unwrap(),
                403,
            )
            .await;
            for _ in 0..30 {
                read(f, &cookie, id, 204).await;
            }
            read(f, &cookie, id, 429).await;
            read(f, &other, id, 404).await;
            assert_eq!(
                page(f, &cookie, None).await["items"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        })
    })
    .await;
}

#[tokio::test]
async fn account_lock_wait_rechecks_revoked_session_for_list_and_read() {
    for method in ["GET", "POST"] {
        fixture(|f| {
            Box::pin(async move {
                let (cookie, owner, _) = account(f, "wait-owner@example.com").await;
                let id = reminder(f, owner, 0, f.clock.now()).await;
                let mut tx = f.pool.begin().await.unwrap();
                sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
                    .bind(owner)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                let path = if method == "GET" {
                    "/v1/me/notices".into()
                } else {
                    format!("/v1/me/notices/{id}/read")
                };
                let request = f.request(method, &path, Some(&cookie));
                let pending = tokio::spawn(async move { request.send().await.unwrap() });
                wait_lock(f, "SELECT id FROM users WHERE id=ANY").await;
                sqlx::query("DELETE FROM sessions WHERE user_id=$1")
                    .bind(owner)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                tx.commit().await.unwrap();
                assert_status(pending.await.unwrap(), 401).await;
                let read_at: Option<OffsetDateTime> =
                    sqlx::query_scalar("SELECT read_at FROM retention_notices WHERE id=$1")
                        .bind(id)
                        .fetch_one(&f.pool)
                        .await
                        .unwrap();
                assert_eq!(read_at, None);
            })
        })
        .await;
    }
}

struct Crossing {
    owner: Uuid,
    cookie: String,
    peer: Uuid,
    peer_cookie: String,
    worker: Worker,
    source: Uuid,
    notice: Option<Uuid>,
}

fn native_variants(f: &Fixture) -> [Value; 2] {
    let pack = f.state.content.as_ref().unwrap();
    let built = &pack.levels["signal-01"];
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let mut passing = vec![];
    let original: Value = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    for latency in [0.0, 1.0, 5.0, 10.0, 20.0, 40.0, 80.0] {
        let mut board = original.clone();
        board["connections"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|link| link["id"] == "api-cache")
            .unwrap()["latency"] = json!(latency);
        let input = cogore_sim::SimInput {
            level: built.spec.clone(),
            board: serde_json::from_value(board.clone()).unwrap(),
            seed: built.spec.seed,
            options: cogore_sim::SimOptions {
                timeline: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: Some(built.par.clone()),
        };
        if let Ok(output) = simulator.run(&input)
            && output.report.pass
        {
            passing.push(json!({"levelRef":"signal-01","board":board,"seed":built.spec.seed.to_string(),"mode":"practice","clientReport":output.report,"durationMs":12000,"hintTier":0,"checkpoints":[]}));
        }
    }
    passing.sort_by(|a, b| {
        a["clientReport"]["p99Ms"]
            .as_f64()
            .unwrap()
            .total_cmp(&b["clientReport"]["p99Ms"].as_f64().unwrap())
    });
    let fast = passing.first().expect("a native passing board").clone();
    let slow = passing.last().unwrap().clone();
    assert!(
        fast["clientReport"]["p99Ms"].as_f64().unwrap()
            < slow["clientReport"]["p99Ms"].as_f64().unwrap(),
        "Native board changes must give a real p99 crossing"
    );
    eprintln!(
        "notice_inbox native passing p99: slow={} fast={}",
        slow["clientReport"]["p99Ms"], fast["clientReport"]["p99Ms"]
    );
    [slow, fast]
}

async fn submit(f: &Fixture, cookie: &str, body: &Value) -> Uuid {
    let reply = assert_status(
        f.request("POST", "/v1/runs", Some(cookie))
            .json(body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(reply["verified"], true);
    assert_eq!(reply["report"], body["clientReport"]);
    Uuid::parse_str(reply["id"].as_str().unwrap()).unwrap()
}

async fn job(f: &Fixture, worker: &Worker, kind: &str, source: Option<Uuid>) -> bool {
    let mut tx = f.pool.begin().await.unwrap();
    let row = sqlx::query("SELECT id,payload,attempts,max_attempts,run_at FROM jobs WHERE kind=$1 AND status='pending' AND ($2::text IS NULL OR payload->>'runId'=$2) ORDER BY run_at,id LIMIT 1 FOR UPDATE")
        .bind(kind).bind(source.map(|v|v.to_string())).fetch_optional(&mut *tx).await.unwrap();
    let Some(row) = row else {
        return false;
    };
    let at: OffsetDateTime = row.get("run_at");
    if at > f.clock.now() {
        f.clock.advance((at - f.clock.now()).whole_seconds() + 1);
    }
    let id = row.get("id");
    let lease = Uuid::now_v7();
    sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1")
        .bind(id).bind(lease).bind(f.clock.now()+Duration::seconds(60)).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let job = Job {
        id,
        kind: kind.to_owned(),
        payload: row.get("payload"),
        lease,
        attempt: row.get::<i32, _>("attempts") + 1,
        max_attempts: row.get("max_attempts"),
    };
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    true
}

async fn finish_source(f: &Fixture, worker: &Worker, source: Uuid) {
    for _ in 0..20 {
        let phase: String =
            sqlx::query_scalar("SELECT phase FROM notice_record_sources WHERE source_run_id=$1")
                .bind(source)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        if phase == "done" {
            return;
        }
        assert_ne!(phase, "skipped");
        assert!(job(f, worker, "notice.record.source", Some(source)).await);
    }
    panic!("The bounded source worker must finish");
}

async fn seal_fixture(f: &Fixture, owner: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1 AND purpose='friendRecordNotices'")
        .bind(owner).execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO retention_notices(id,user_id,kind,bucket,consent_generation,created_at,batch_purpose) SELECT $1,user_id,'friendRecordBeaten',bucket,generation,$2,purpose FROM notice_record_batches WHERE user_id=$3 AND purpose='friendRecordNotices'")
        .bind(id).bind(f.clock.now()).bind(owner).execute(&f.pool).await.unwrap();
    id
}

impl Crossing {
    async fn new(f: &Fixture, padding: usize, sealed_fixture: bool) -> Self {
        let worker = Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
        worker.set_leaderboard_source_version().await.unwrap();
        let (cookie, owner, handle) = account(f, "cross-owner@example.com").await;
        let (peer_cookie, peer, _) = account(f, "cross-peer@example.com").await;
        assert_status(
            f.request(
                "POST",
                "/v1/me/notices/friendRecordNotices/enable",
                Some(&cookie),
            )
            .json(&json!({"expectedGeneration":"0"}))
            .send()
            .await
            .unwrap(),
            200,
        )
        .await;
        let request = assert_status(
            f.request("POST", "/v1/me/friend-requests", Some(&peer_cookie))
                .json(&json!({"handle":handle}))
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_status(
            f.request(
                "POST",
                &format!(
                    "/v1/me/friend-requests/{}/accept",
                    request["id"].as_str().unwrap()
                ),
                Some(&cookie),
            )
            .send()
            .await
            .unwrap(),
            200,
        )
        .await;
        let [slow, fast] = native_variants(f);
        let target = submit(f, &cookie, &slow).await;
        // Each old row keeps the exact native board and report. These rows
        // supply a long history; only the three source plays use HTTP.
        for chunk in (0..padding).collect::<Vec<_>>().chunks(64) {
            let mut tx = f.pool.begin().await.unwrap();
            sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
                .bind(owner)
                .execute(&mut *tx)
                .await
                .unwrap();
            for _ in chunk {
                sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) SELECT $1,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at FROM runs WHERE id=$2")
                    .bind(Uuid::now_v7()).bind(target).execute(&mut *tx).await.unwrap();
            }
            notice_history::finalize(&mut tx, f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
        submit(f, &peer_cookie, &slow).await;
        let source = submit(f, &peer_cookie, &fast).await;
        finish_source(f, &worker, source).await;
        let refs: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_record_refs WHERE user_id=$1 AND purpose='friendRecordNotices'").bind(owner).fetch_one(&f.pool).await.unwrap();
        assert_eq!(refs, 1);
        let notice = if sealed_fixture {
            Some(seal_fixture(f, owner).await)
        } else {
            None
        };
        Self {
            owner,
            cookie,
            peer,
            peer_cookie,
            worker,
            source,
            notice,
        }
    }

    async fn snapshot(&self, f: &Fixture) -> Value {
        sqlx::query_scalar("SELECT jsonb_build_object('refs',(SELECT jsonb_agg(to_jsonb(r) ORDER BY bucket,slot) FROM notice_record_refs r WHERE user_id=$1),'batches',(SELECT jsonb_agg(to_jsonb(b) ORDER BY bucket,purpose) FROM notice_record_batches b WHERE user_id=$1),'notices',(SELECT jsonb_agg(to_jsonb(n) ORDER BY id) FROM retention_notices n WHERE user_id=$1))")
            .bind(self.owner).fetch_one(&f.pool).await.unwrap()
    }

    async fn refresh(&self, f: &Fixture) {
        for _ in 0..8 {
            if !job(f, &self.worker, "notice.current.refresh", None).await {
                return;
            }
        }
        panic!("The bounded current refresh must finish");
    }
}

#[tokio::test]
async fn native_crossing_pending_read_keeps_all_evidence_then_real_refresh_shows_peer() {
    fixture(|f| {
        Box::pin(async move {
            let c = Crossing::new(f, 300, true).await;
            let before = c.snapshot(f).await;
            for _ in 0..2 {
                let result = page(f, &c.cookie, None).await;
                assert_eq!(result, json!({"items":[],"nextCursor":null,"pending":true}));
                let pending = read(f, &c.cookie, c.notice.unwrap(), 409).await;
                assert_eq!(pending["code"], "notice.pending");
                assert_eq!(c.snapshot(f).await, before);
            }
            let queued: i64 =
                sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='notice.current.refresh'")
                    .fetch_one(&f.pool)
                    .await
                    .unwrap();
            assert_eq!(queued, 1, "Repeated reads commit one durable refresh");
            assert!(job(f, &c.worker, "notice.current.refresh", None).await);
            assert_eq!(page(f, &c.cookie, None).await["pending"], true);
            assert_eq!(c.snapshot(f).await, before);
            c.refresh(f).await;
            let result = page(f, &c.cookie, None).await;
            assert_eq!(result["pending"], false);
            assert_eq!(result["items"].as_array().unwrap().len(), 1);
            let record = &result["items"][0]["records"][0];
            assert_eq!(record["peer"]["userId"], c.peer.to_string());
            assert_eq!(record["levelId"], "signal-01");
            assert_eq!(record["metrics"], json!(["p99"]));
            assert_eq!(c.snapshot(f).await, before);
            read(f, &c.cookie, c.notice.unwrap(), 204).await;
            let once = page(f, &c.cookie, None).await;
            f.clock.advance(1);
            read(f, &c.cookie, c.notice.unwrap(), 204).await;
            assert_eq!(page(f, &c.cookie, None).await, once);
        })
    })
    .await;
}

#[tokio::test]
async fn raw20_pending_pages_keep_the_cursor_with_short_or_empty_public_items() {
    fixture(|f| Box::pin(async move {
        let c = Crossing::new(f, 0, true).await;
        let bucket: time::Date = sqlx::query_scalar("SELECT bucket FROM retention_notices WHERE id=$1").bind(c.notice.unwrap()).fetch_one(&f.pool).await.unwrap();
        for ordinal in 1..21 {
            let date = bucket-Duration::days(ordinal);
            sqlx::query("INSERT INTO notice_record_batches SELECT (jsonb_populate_record(NULL::notice_record_batches,to_jsonb(b)||jsonb_build_object('bucket',$2::date))).* FROM notice_record_batches b WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$3")
                .bind(c.owner).bind(date).bind(bucket).execute(&f.pool).await.unwrap();
            sqlx::query("INSERT INTO notice_record_refs SELECT (jsonb_populate_record(NULL::notice_record_refs,to_jsonb(r)||jsonb_build_object('bucket',$2::date))).* FROM notice_record_refs r WHERE user_id=$1 AND purpose='friendRecordNotices' AND bucket=$3")
                .bind(c.owner).bind(date).bind(bucket).execute(&f.pool).await.unwrap();
            sqlx::query("INSERT INTO retention_notices SELECT (jsonb_populate_record(NULL::retention_notices,to_jsonb(n)||jsonb_build_object('bucket',$2::date,'id',$3::uuid))).* FROM retention_notices n WHERE id=$1")
                .bind(c.notice.unwrap()).bind(date).bind(Uuid::now_v7()).execute(&f.pool).await.unwrap();
        }
        let before = c.snapshot(f).await;
        let first = page(f, &c.cookie, None).await;
        assert_eq!(first["items"], json!([]));
        assert_eq!(first["pending"], true);
        let cursor = first["nextCursor"].as_str().unwrap();
        let second = page(f, &c.cookie, Some(cursor)).await;
        assert_eq!(second, json!({"items":[],"nextCursor":null,"pending":true}));
        assert_eq!(c.snapshot(f).await, before);
        let reminder = reminder(f, c.owner, 100, f.clock.now()).await;
        let short = page(f, &c.cookie, None).await;
        // The fixture reminder has a smaller ID at the same instant, so it is
        // after the first raw20 friend rows. Move only its display timestamp.
        assert_eq!(short["items"], json!([]));
        sqlx::query("UPDATE retention_notices SET created_at=$2 WHERE id=$1").bind(reminder).bind(f.clock.now()+Duration::seconds(1)).execute(&f.pool).await.unwrap();
        f.clock.advance(1);
        let short = page(f, &c.cookie, None).await;
        assert_eq!(short["items"].as_array().unwrap().len(), 1);
        assert_eq!(short["items"][0]["id"], reminder.to_string());
        assert_eq!(short["pending"], true);
        assert!(short["nextCursor"].is_string());
        c.refresh(f).await;
        assert_eq!(page(f, &c.cookie, None).await["items"].as_array().unwrap().len(), 20);
        assert_status(f.request("PATCH", "/v1/me", Some(&c.peer_cookie)).json(&json!({"publicProfile":false})).send().await.unwrap(), 200).await;
        let hidden = page(f, &c.cookie, None).await;
        assert_eq!(hidden["items"].as_array().unwrap().len(), 1);
        assert_eq!(hidden["pending"], false);
        let last = page(f, &c.cookie, hidden["nextCursor"].as_str()).await;
        assert_eq!(last, json!({"items":[],"nextCursor":null,"pending":false}));
    })).await;
}

#[tokio::test]
async fn pending_preserves_hidden_references_until_the_whole_item_resolves() {
    fixture(|f| {
        Box::pin(async move {
            let mut c = Crossing::new(f, 0, false).await;
            let (hidden_cookie, hidden, _) = account(f, "hidden-ref@example.com").await;
            let handle: String = sqlx::query_scalar("SELECT handle::text FROM users WHERE id=$1")
                .bind(c.owner)
                .fetch_one(&f.pool)
                .await
                .unwrap();
            let request = assert_status(
                f.request("POST", "/v1/me/friend-requests", Some(&hidden_cookie))
                    .json(&json!({"handle":handle}))
                    .send()
                    .await
                    .unwrap(),
                201,
            )
            .await;
            assert_status(
                f.request(
                    "POST",
                    &format!(
                        "/v1/me/friend-requests/{}/accept",
                        request["id"].as_str().unwrap()
                    ),
                    Some(&c.cookie),
                )
                .send()
                .await
                .unwrap(),
                200,
            )
            .await;
            let [slow, fast] = native_variants(f);
            submit(f, &hidden_cookie, &slow).await;
            let source = submit(f, &hidden_cookie, &fast).await;
            finish_source(f, &c.worker, source).await;
            c.notice = Some(seal_fixture(f, c.owner).await);
            assert_status(
                f.request("PATCH", "/v1/me", Some(&hidden_cookie))
                    .json(&json!({"publicProfile":false}))
                    .send()
                    .await
                    .unwrap(),
                200,
            )
            .await;
            let hidden_refs: i64 =
                sqlx::query_scalar("SELECT count(*) FROM notice_record_refs WHERE peer_id=$1")
                    .bind(hidden)
                    .fetch_one(&f.pool)
                    .await
                    .unwrap();
            assert_eq!(hidden_refs, 1);
            let before = c.snapshot(f).await;
            assert_eq!(page(f, &c.cookie, None).await["pending"], true);
            read(f, &c.cookie, c.notice.unwrap(), 409).await;
            assert_eq!(c.snapshot(f).await, before);
            c.refresh(f).await;
            let result = page(f, &c.cookie, None).await;
            assert_eq!(result["items"][0]["records"].as_array().unwrap().len(), 1);
            let refs: i64 =
                sqlx::query_scalar("SELECT count(*) FROM notice_record_refs WHERE user_id=$1")
                    .bind(c.owner)
                    .fetch_one(&f.pool)
                    .await
                    .unwrap();
            assert_eq!(refs, 1);
            assert_eq!(result["items"][0]["readAt"], Value::Null);
        })
    })
    .await;
}

#[tokio::test]
async fn privacy_consent_and_deleted_peer_hide_without_refill_or_read_mutation() {
    for change in ["privacy", "consent", "delete"] {
        fixture(|f| {
            Box::pin(async move {
                let c = Crossing::new(f, 0, true).await;
                assert_eq!(page(f, &c.cookie, None).await["pending"], true);
                c.refresh(f).await;
                assert_eq!(
                    page(f, &c.cookie, None).await["items"]
                        .as_array()
                        .unwrap()
                        .len(),
                    1
                );
                match change {
                    "privacy" => {
                        assert_status(
                            f.request("PATCH", "/v1/me", Some(&c.peer_cookie))
                                .json(&json!({"publicProfile":false}))
                                .send()
                                .await
                                .unwrap(),
                            200,
                        )
                        .await;
                    }
                    "consent" => {
                        assert_status(
                            f.request("PATCH", "/v1/me", Some(&c.cookie))
                                .json(&json!({"prefs":{"friendRecordNotices":false}}))
                                .send()
                                .await
                                .unwrap(),
                            200,
                        )
                        .await;
                    }
                    _ => {
                        let mut tx = f.pool.begin().await.unwrap();
                        sqlx::query(
                            "SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE",
                        )
                        .bind(vec![c.owner, c.peer])
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                        notice_history::before_account_delete(&mut tx, c.peer)
                            .await
                            .unwrap();
                        sqlx::query("DELETE FROM users WHERE id=$1")
                            .bind(c.peer)
                            .execute(&mut *tx)
                            .await
                            .unwrap();
                        tx.commit().await.unwrap();
                    }
                }
                assert_eq!(
                    page(f, &c.cookie, None).await,
                    json!({"items":[],"nextCursor":null,"pending":false})
                );
                read(f, &c.cookie, c.notice.unwrap(), 404).await;
                let read_at: Option<OffsetDateTime> =
                    sqlx::query_scalar("SELECT read_at FROM retention_notices WHERE id=$1")
                        .bind(c.notice.unwrap())
                        .fetch_one(&f.pool)
                        .await
                        .unwrap();
                assert_eq!(read_at, None);
                let batches: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM notice_record_batches WHERE user_id=$1",
                )
                .bind(c.owner)
                .fetch_one(&f.pool)
                .await
                .unwrap();
                assert_eq!(
                    batches, 1,
                    "The daily decision remains after hiding an item"
                );
            })
        })
        .await;
    }
}

#[tokio::test]
async fn deployment_lock_and_source_flags_fail_closed_and_recheck_live_session() {
    for (change, method) in [
        ("source", "POST"),
        ("sim", "POST"),
        ("session", "POST"),
        ("session", "GET"),
    ] {
        fixture(|f| {
            Box::pin(async move {
                let c = Crossing::new(f, 0, true).await;
                assert_eq!(page(f, &c.cookie, None).await["pending"], true);
                c.refresh(f).await;
                let before = c.snapshot(f).await;
                let mut tx = f.pool.begin().await.unwrap();
                sqlx::query("SELECT pg_advisory_xact_lock(72042)")
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                let path = if method == "GET" {
                    "/v1/me/notices".into()
                } else {
                    format!("/v1/me/notices/{}/read", c.notice.unwrap())
                };
                let request = f.request(method, &path, Some(&c.cookie));
                let pending = tokio::spawn(async move { request.send().await.unwrap() });
                wait_lock(f, "pg_advisory_xact_lock_shared(72042)").await;
                if change == "session" {
                    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
                        .bind(c.owner)
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                } else {
                    let key = if change == "source" {
                        "leaderboard.source_version"
                    } else {
                        "leaderboard.sim_version"
                    };
                    sqlx::query(
                        "UPDATE feature_flags SET value='\"different-deployment\"' WHERE key=$1",
                    )
                    .bind(key)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                }
                tx.commit().await.unwrap();
                assert_status(
                    pending.await.unwrap(),
                    if change == "session" { 401 } else { 503 },
                )
                .await;
                assert_eq!(c.snapshot(f).await, before);
                if change != "session" {
                    // Undo only this fixture's bad flag under the deployment
                    // lock. The real writer must reject an invalid sim flag.
                    let pack = f.state.content.as_ref().unwrap();
                    let (key, expected) = if change == "source" {
                        ("leaderboard.source_version", &pack.content_version)
                    } else {
                        ("leaderboard.sim_version", &pack.sim_version)
                    };
                    let mut tx = f.pool.begin().await.unwrap();
                    sqlx::query("SELECT pg_advisory_xact_lock(72042)")
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                    sqlx::query("UPDATE feature_flags SET value=$2 WHERE key=$1")
                        .bind(key)
                        .bind(json!(expected))
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                    tx.commit().await.unwrap();
                    read(f, &c.cookie, c.notice.unwrap(), 204).await;
                }
            })
        })
        .await;
    }
}

#[tokio::test]
async fn changed_reference_set_after_account_lock_wait_is_read_again_without_refill() {
    fixture(|f| Box::pin(async move {
        let c = Crossing::new(f, 0, true).await;
        assert_eq!(page(f, &c.cookie, None).await["pending"], true);
        c.refresh(f).await;
        let mut tx = f.pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
            .bind(vec![c.owner,c.peer]).execute(&mut *tx).await.unwrap();
        let request = f.request("POST", &format!("/v1/me/notices/{}/read",c.notice.unwrap()), Some(&c.cookie));
        let pending = tokio::spawn(async move { request.send().await.unwrap() });
        wait_lock(f, "SELECT id FROM users WHERE id=ANY").await;
        sqlx::query("DELETE FROM notice_record_refs WHERE user_id=$1").bind(c.owner).execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        assert_status(pending.await.unwrap(),404).await;
        let stored: (String,Option<OffsetDateTime>) = sqlx::query_as("SELECT b.state,n.read_at FROM retention_notices n JOIN notice_record_batches b ON b.user_id=n.user_id AND b.purpose=n.batch_purpose AND b.bucket=n.bucket WHERE n.id=$1")
            .bind(c.notice.unwrap()).fetch_one(&f.pool).await.unwrap();
        assert_eq!(stored,("sealed".into(),None));
        assert_eq!(page(f, &c.cookie,None).await,json!({"items":[],"nextCursor":null,"pending":false}));
    })).await;
}

#[tokio::test]
async fn real_daily_scan_refresh_and_seal_publish_the_native_crossing_once() {
    fixture(|f| {
        Box::pin(async move {
            let c = Crossing::new(f, 0, false).await;
            assert_eq!(page(f, &c.cookie, None).await["items"], json!([]));
            f.clock.advance(86400);
            c.worker.schedule_record_seals().await.unwrap();
            for _ in 0..20 {
                let refresh = job(f, &c.worker, "notice.current.refresh", None).await;
                let seal = job(f, &c.worker, "notice.record.seal", None).await;
                if !refresh && !seal {
                    break;
                }
            }
            let result = page(f, &c.cookie, None).await;
            assert_eq!(result["pending"], false);
            assert_eq!(result["items"].as_array().unwrap().len(), 1);
            assert_eq!(result["items"][0]["kind"], "friendRecordBeaten");
            assert_eq!(
                result["items"][0]["records"][0]["peer"]["userId"],
                c.peer.to_string()
            );
            assert_eq!(result["items"][0]["records"][0]["metrics"], json!(["p99"]));
            let source: Uuid =
                sqlx::query_scalar("SELECT source_run_id FROM notice_record_refs WHERE user_id=$1")
                    .bind(c.owner)
                    .fetch_one(&f.pool)
                    .await
                    .unwrap();
            assert_eq!(source, c.source);
            c.worker.schedule_record_seals().await.unwrap();
            while job(f, &c.worker, "notice.record.seal", None).await {}
            assert_eq!(page(f, &c.cookie, None).await, result);
        })
    })
    .await;
}
