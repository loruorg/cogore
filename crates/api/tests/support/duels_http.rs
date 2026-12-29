use super::*;
#[path = "duel_notice_history.rs"]
mod notice_history;
#[path = "duel_rewards.rs"]
mod rewards;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{Message as Ws, client::IntoClientRequest},
};
use yrs::{
    Any, Map, MapPrelim, ReadTxn, TextPrelim, Transact,
    sync::{Message, SyncMessage},
    updates::encoder::Encode,
};
type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;
async fn setup() -> Fixture {
    setup_pool(&["signal-01", "signal-10", "wire-21", "wire-04"]).await
}
async fn setup_pool(levels: &[&str]) -> Fixture {
    setup_time(levels, None).await
}
async fn setup_time(levels: &[&str], tick_seconds: Option<f64>) -> Fixture {
    setup_prior(levels, tick_seconds, None).await
}
async fn setup_prior(
    levels: &[&str],
    tick_seconds: Option<f64>,
    prior: Option<PriorFixture>,
) -> Fixture {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::env::var_os("TEST_CONTENT_MANIFEST")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("apps/web/public/packs/manifest.json"));
    let mut pack =
        (*cogore_common::content::load(&manifest, cogore_sim::SIM_VERSION).unwrap()).clone();
    pack.duel_pool = levels.iter().map(|level| (*level).to_owned()).collect();
    if let Some(tick) = tick_seconds {
        for level in pack.levels.values_mut() {
            level.spec.time.tick_seconds = tick;
        }
    }
    let file = root.join(format!(".local/duel-test-{}.json", Uuid::now_v7()));
    write_single_file_pack(&file, &pack);
    let f = Fixture::with_prior(
        vec![("CONTENT_PACK_PATH".into(), file.to_str().unwrap().into())],
        prior,
    )
    .await;
    std::fs::remove_file(file).unwrap();
    let activated: time::OffsetDateTime =
        sqlx::query_scalar("SELECT activated_at FROM duel_reward_policy")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.clock
        .advance(activated.unix_timestamp() + 1 - f.clock.unix_seconds());
    f
}
async fn queue(f: &Fixture, cookie: &str) -> Value {
    queue_mode(f, cookie, "live").await
}
async fn queue_mode(f: &Fixture, cookie: &str, mode: &str) -> Value {
    assert_status(
        f.request("POST", "/v1/duels/queue", Some(cookie))
            .json(&json!({"mode":mode}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await
}
async fn socket(f: &Fixture, cookie: &str, ticket: &Value) -> Socket {
    let mut request = format!(
        "{}?ticket={}",
        ticket["url"].as_str().unwrap(),
        ticket["ticket"].as_str().unwrap()
    )
    .into_client_request()
    .unwrap();
    request
        .headers_mut()
        .insert("origin", "http://localhost:4321".parse().unwrap());
    request
        .headers_mut()
        .insert("cookie", cookie.parse().unwrap());
    let (socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let _ = f;
    socket
}
async fn event(socket: &mut Socket, kind: &str) -> Value {
    for _ in 0..30 {
        let message = tokio::time::timeout(std::time::Duration::from_secs(10), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Ws::Text(text) = message {
            let event: Value = serde_json::from_str(&text).unwrap();
            assert_ne!(event["type"], "error", "{event}");
            if event["type"] == kind {
                return event["data"].clone();
            }
        }
    }
    panic!("Missing {kind}")
}
async fn me(f: &Fixture, cookie: &str) -> Uuid {
    Uuid::parse_str(
        assert_status(
            f.request("GET", "/v1/me", Some(cookie))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await["id"]
            .as_str()
            .unwrap(),
    )
    .unwrap()
}
async fn matched(f: &Fixture, a: &str, b: &str) -> (Socket, Socket, Value, Value) {
    let at = queue(f, a).await;
    let mut aw = socket(f, a, &at).await;
    let bt = queue(f, b).await;
    let mut bw = socket(f, b, &bt).await;
    let ad = event(&mut aw, "matched").await;
    let bd = event(&mut bw, "matched").await;
    assert_eq!(ad["id"], bd["id"]);
    (aw, bw, ad, bd)
}
#[tokio::test]
async fn duel_matches_private_boards_and_judges_once_from_server_proof() {
    let f = setup().await;
    let a = f.signin("duel-a@example.test").await;
    let b = f.signin("duel-b@example.test").await;
    let other = f.signin("duel-other@example.test").await;
    let (mut aw, mut bw, ad, bd) = matched(&f, &a, &b).await;
    let duel = Uuid::parse_str(ad["id"].as_str().unwrap()).unwrap();
    let board = ad["myBoardId"].as_str().unwrap();
    let opponent = bd["myBoardId"].as_str().unwrap();
    assert_ne!(board, opponent);
    assert!(!ad.to_string().contains(opponent));
    assert!(!ad.to_string().contains("seed"));
    assert_status(
        f.request("GET", &format!("/v1/duels/{duel}"), Some(&other))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    assert_status(
        f.request("POST", &format!("/v1/boards/{opponent}/token"), Some(&a))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_status(
        f.request("DELETE", "/v1/duels/queue", Some(&a))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let ticket = queue(&f, &a).await;
    let mut resumed = socket(&f, &a, &ticket).await;
    let state = event(&mut resumed, "state").await;
    assert_eq!(state["duel"]["id"], ad["id"]);
    f.clock.advance(6);
    let user = me(&f, &a).await;
    let token = super::sync_http::token(&f, &a, board).await;
    let (mut edits, doc) = super::sync_http::connect(&token).await;
    let bytes = cogore_sync::document::encode(&doc);
    let vector = doc.transact().state_vector();
    doc.get_or_insert_map("meta")
        .insert(&mut doc.transact_mut(), "title", "My duel edit");
    let update = doc.transact().encode_state_as_update_v1(&vector);
    let before = cogore_sync::document::decode(&bytes).unwrap();
    edits
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(update.clone()))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
    super::sync_http::read(&mut edits, &doc).await;
    edits
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(update.clone()))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
    super::sync_http::read(&mut edits, &doc).await;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM duel_updates WHERE duel_id=$1 AND update_hash=$2")
            .bind(duel)
            .bind(cogore_auth::crypto::digest(&update))
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    f.state.sync.as_ref().unwrap().crash_for_test().await;
    let loaded = f
        .state
        .sync
        .as_ref()
        .unwrap()
        .export_document(board)
        .await
        .unwrap();
    assert_eq!(
        cogore_sync::document::title(&cogore_sync::document::decode(&loaded).unwrap()).unwrap(),
        "My duel edit"
    );
    f.clock.advance(235);
    assert!(matches!(
        cogore_sync::duel::record(
            &f.pool,
            f.clock.as_ref(),
            board,
            user,
            &update,
            &before,
            &doc
        )
        .await,
        Err(cogore_sync::Error::Permission)
    ));
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let job = worker.claim().await.unwrap().unwrap();
    assert_eq!(job.kind, "duel.judge");
    worker.dispatch(&job).await.unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    let finished = assert_status(
        f.request("GET", &format!("/v1/duels/{duel}"), Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(finished["status"], "finished");
    let games: Vec<i32> = sqlx::query_scalar("SELECT games FROM ratings ORDER BY user_id")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    assert_eq!(games, vec![1, 1]);
    let xp:Vec<i64>=sqlx::query_scalar("SELECT xp FROM users WHERE id IN (SELECT user_id FROM duel_players WHERE duel_id=$1) ORDER BY xp").bind(duel).fetch_all(&f.pool).await.unwrap();
    assert_eq!(xp, vec![10, 10]);
    let replay = assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(replay["players"].as_array().unwrap().len(), 2);
    assert!(replay["burnInSeed"].is_string());
    assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&other))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    let _ = resumed.close(None).await;
    f.close().await;
}

async fn solve(
    f: &Fixture,
    cookie: &str,
    duel: &Value,
) -> (Socket, yrs::Doc, cogore_content::BoardSnapshot) {
    let board = duel["myBoardId"].as_str().unwrap();
    let level = duel["levelRef"].as_str().unwrap();
    let token = super::sync_http::token(f, cookie, board).await;
    let (mut socket, doc) = super::sync_http::connect(&token).await;
    let reference: cogore_content::BoardSnapshot = serde_json::from_slice(
        &std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../packages/content/levels/{}/{level}.ref.json",
                level.split('-').next().unwrap()
            )),
        )
        .unwrap(),
    )
    .unwrap();
    let vector = doc.transact().state_vector();
    {
        let nodes = doc.get_or_insert_map("nodes");
        let links = doc.get_or_insert_map("links");
        let mut txn = doc.transact_mut();
        nodes.clear(&mut txn);
        links.clear(&mut txn);
        let value = json!(reference);
        for (kind, field) in [("part", "parts"), ("zone", "zones")] {
            for (index, node) in value[field].as_array().unwrap().iter().enumerate() {
                let map =
                    nodes.insert(&mut txn, node["id"].as_str().unwrap(), MapPrelim::default());
                for (key, value) in node.as_object().unwrap() {
                    if !matches!(key.as_str(), "id" | "props") {
                        map.insert(
                            &mut txn,
                            key.as_str(),
                            Any::from_json(&value.to_string()).unwrap(),
                        );
                    }
                }
                map.insert(&mut txn, "kind", kind);
                map.insert(&mut txn, "v", 1);
                map.insert(&mut txn, "z", format!("{index:08}"));
                if map.get(&txn, "parent").is_none() {
                    map.insert(&mut txn, "parent", Any::Null);
                }
                if map.get(&txn, "locked").is_none() {
                    map.insert(&mut txn, "locked", false);
                }
                map.insert(&mut txn, "label", TextPrelim::new(""));
                let props = map.insert(&mut txn, "props", MapPrelim::default());
                for (key, value) in node["props"].as_object().unwrap() {
                    props.insert(
                        &mut txn,
                        key.as_str(),
                        Any::from_json(&value.to_string()).unwrap(),
                    );
                }
            }
        }
        for link in value["connections"].as_array().unwrap() {
            let map = links.insert(&mut txn, link["id"].as_str().unwrap(), MapPrelim::default());
            for (key, value) in link.as_object().unwrap() {
                if key != "id" {
                    map.insert(
                        &mut txn,
                        key.as_str(),
                        Any::from_json(&value.to_string()).unwrap(),
                    );
                }
            }
        }
    }
    let update = doc.transact().encode_state_as_update_v1(&vector);
    socket
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(update.clone()))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
    for _ in 0..10 {
        super::sync_http::read(&mut socket, &doc).await;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM duel_updates WHERE board_id=$1 AND update_hash=$2)",
        )
        .bind(board)
        .bind(cogore_auth::crypto::digest(&update))
        .fetch_one(&f.pool)
        .await
        .unwrap();
        if exists {
            break;
        }
    }
    let snapshot = cogore_sync::document::simulation_snapshot(&doc).unwrap();
    (socket, doc, snapshot)
}
fn run_body(f: &Fixture, duel: &Value, board: &cogore_content::BoardSnapshot) -> Value {
    let pack = f.state.content.as_ref().unwrap();
    let level = pack.levels.get(duel["levelRef"].as_str().unwrap()).unwrap();
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&level.spec.price_table].clone(),
    );
    let output = simulator
        .run(&cogore_sim::SimInput {
            level: level.spec.clone(),
            board: board.clone(),
            seed: level.spec.seed,
            par: Some(level.par.clone()),
            options: cogore_sim::SimOptions {
                timeline: false,
                visual: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
        })
        .unwrap();
    assert!(output.report.pass, "{:?}", output.report);
    json!({"levelRef":level.spec.id,"mode":"duel","seed":level.spec.seed.to_string(),"board":board,"clientReport":output.report,"durationMs":6000,"hintTier":0})
}
async fn judge(f: &Fixture) {
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let job = worker.claim().await.unwrap().unwrap();
    assert_eq!(job.kind, "duel.judge");
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
}
#[tokio::test]
async fn duel_run_rejects_imports_and_ghost_uses_real_recording_at_half_weight() {
    let f = setup().await;
    let a = f.signin("duel-run-a@example.test").await;
    let b = f.signin("duel-run-b@example.test").await;
    let c = f.signin("duel-ghost@example.test").await;
    let (mut aw, mut bw, ad, _) = matched(&f, &a, &b).await;
    f.clock.advance(6);
    let (mut edits, _, board) = solve(&f, &a, &ad).await;
    let body = run_body(&f, &ad, &board);
    let mut bypass = body.clone();
    bypass["sandbox"] = json!(true);
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&bypass)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut forged = body.clone();
    forged["board"]["parts"].as_array_mut().unwrap().pop();
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&forged)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut lie = body.clone();
    lie["clientReport"]["p99Ms"] = json!(0);
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&lie)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let key = Uuid::now_v7().to_string();
    let response = assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .header("Idempotency-Key", &key)
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let again = assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .header("Idempotency-Key", &key)
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(response, again);
    aw.send(Ws::Text(
        json!({"type":"submit","data":{"run_id":response["id"]}})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let duel = ad["id"].as_str().unwrap();
    assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&a))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.clock.advance(234);
    judge(&f).await;
    let user = me(&f, &a).await;
    let before: f64 = sqlx::query_scalar("SELECT rating FROM ratings WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(before > 1500.0);
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE duels SET content_version='older-content' WHERE id=$1")
        .bind(Uuid::parse_str(duel).unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    let ticket = queue(&f, &c).await;
    let mut cw = socket(&f, &c, &ticket).await;
    let initial = event(&mut cw, "state").await;
    assert!(initial["ghostOffer"].is_null());
    f.clock.advance(24);
    let before_deadline = event(&mut cw, "state").await;
    assert!(before_deadline["ghostOffer"].is_null());
    f.clock.advance(1);
    let old_content = event(&mut cw, "state").await;
    assert!(old_content["ghostOffer"].is_null());
    sqlx::query("UPDATE duels SET content_version=$2 WHERE id=$1")
        .bind(Uuid::parse_str(duel).unwrap())
        .bind(&f.state.content.as_ref().unwrap().content_version)
        .execute(&f.pool)
        .await
        .unwrap();
    let offer = loop {
        let state = event(&mut cw, "state").await;
        if !state["ghostOffer"].is_null() {
            break state["ghostOffer"].clone();
        }
    };
    sqlx::query("UPDATE duels SET content_version='older-content' WHERE id=$1")
        .bind(Uuid::parse_str(duel).unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    cw.send(Ws::Text(
        json!({"type":"accept_ghost","data":{"ghost_id":offer["id"]}})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    loop {
        let message = tokio::time::timeout(std::time::Duration::from_secs(5), cw.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Ws::Text(text) = message {
            let event: Value = serde_json::from_str(&text).unwrap();
            if event["type"] == "error" {
                assert_eq!(event["data"]["status"], 403);
                break;
            }
        }
    }
    sqlx::query("UPDATE duels SET content_version=$2 WHERE id=$1")
        .bind(Uuid::parse_str(duel).unwrap())
        .bind(&f.state.content.as_ref().unwrap().content_version)
        .execute(&f.pool)
        .await
        .unwrap();
    let ticket = queue(&f, &c).await;
    cw = socket(&f, &c, &ticket).await;
    let offer = loop {
        let state = event(&mut cw, "state").await;
        if !state["ghostOffer"].is_null() {
            break state["ghostOffer"].clone();
        }
    };
    cw.send(Ws::Text(
        json!({"type":"accept_ghost","data":{"ghost_id":offer["id"]}})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let ghost = event(&mut cw, "matched").await;
    assert_eq!(ghost["isGhost"], true);
    assert_eq!(ghost["levelRef"], ad["levelRef"]);
    assert!(
        ghost["players"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["handle"] == "Ghost")
    );
    f.clock.advance(240);
    judge(&f).await;
    let ghost_id = Uuid::parse_str(ghost["id"].as_str().unwrap()).unwrap();
    let player = sqlx::query("SELECT * FROM duel_players WHERE duel_id=$1 AND NOT is_ghost")
        .bind(ghost_id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let recorded = sqlx::query("SELECT * FROM duel_players WHERE duel_id=$1 AND is_ghost")
        .bind(ghost_id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let source_edits: i64 =
        sqlx::query_scalar("SELECT (report->>'edits')::bigint FROM runs WHERE id=$1")
            .bind(recorded.get::<Uuid, _>("ghost_run_id"))
            .fetch_one(&f.pool)
            .await
            .unwrap();
    let ghost_edits: i64 =
        sqlx::query_scalar("SELECT (report->>'edits')::bigint FROM runs WHERE id=$1")
            .bind(recorded.get::<Uuid, _>("run_id"))
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert!(source_edits > 0);
    assert_eq!(source_edits, ghost_edits);
    let live = cogore_common::rating::Rating {
        rating: player.get("rating_before"),
        deviation: player.get("rd_before"),
        volatility: player.get("vol_before"),
    };
    let opponent = cogore_common::rating::Rating {
        rating: recorded.get("rating_before"),
        deviation: recorded.get("rd_before"),
        volatility: recorded.get("vol_before"),
    };
    let normal = live.duel(opponent, 0.0, false).unwrap();
    assert!(
        (player.get::<f64, _>("rating_after")
            - (live.rating + (normal.rating - live.rating) / 2.0))
            .abs()
            < 1e-8
    );
    let after: f64 = sqlx::query_scalar("SELECT rating FROM ratings WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(after, before);
    let replay = assert_status(
        f.request("GET", &format!("/v1/duels/{ghost_id}/replay"), Some(&c))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(
        replay["players"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["replay"]["frames"].as_array().unwrap().len() > 1)
    );
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    let _ = cw.close(None).await;
    let _ = edits.close(None).await;
    f.close().await;
}

#[tokio::test]
async fn duel_queue_windows_tickets_opt_out_and_previous_level_rules() {
    let f = setup().await;
    let a = f.signin("duel-window-a@example.test").await;
    let b = f.signin("duel-window-b@example.test").await;
    let uid = me(&f, &b).await;
    sqlx::query("INSERT INTO ratings(user_id,rating,updated_at) VALUES($1,1800,$2)")
        .bind(uid)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    let at = queue(&f, &a).await;
    let mut stolen = format!(
        "{}?ticket={}",
        at["url"].as_str().unwrap(),
        at["ticket"].as_str().unwrap()
    )
    .into_client_request()
    .unwrap();
    stolen
        .headers_mut()
        .insert("origin", "http://localhost:4321".parse().unwrap());
    stolen.headers_mut().insert("cookie", b.parse().unwrap());
    let error = tokio_tungstenite::connect_async(stolen).await.unwrap_err();
    assert!(
        matches!(error,tokio_tungstenite::tungstenite::Error::Http(response) if response.status().as_u16()==401)
    );
    let mut aw = socket(&f, &a, &at).await;
    let bt = queue(&f, &b).await;
    let mut bw = socket(&f, &b, &bt).await;
    let initial = event(&mut aw, "state").await;
    assert_eq!(initial["ratingWindow"], 100);
    assert!(initial["duel"].is_null());
    f.clock.advance(5);
    let widened = loop {
        let state = event(&mut aw, "state").await;
        if state["ratingWindow"] == 200 {
            break state;
        }
    };
    assert!(widened["duel"].is_null());
    f.clock.advance(5);
    let first = event(&mut aw, "matched").await;
    let second = event(&mut bw, "matched").await;
    assert_eq!(first["id"], second["id"]);
    f.clock.advance(240);
    judge(&f).await;
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    let at = queue(&f, &a).await;
    let mut aw = socket(&f, &a, &at).await;
    let bt = queue(&f, &b).await;
    let mut bw = socket(&f, &b, &bt).await;
    f.clock.advance(10);
    let again = event(&mut aw, "matched").await;
    assert_ne!(again["levelRef"], first["levelRef"]);
    f.clock.advance(240);
    judge(&f).await;
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    let mut account = assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    account["prefs"]["duelMatchmaking"] = json!(false);
    assert_status(
        f.request("PATCH", "/v1/me", Some(&a))
            .json(&json!({"prefs":account["prefs"]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/duels/queue", Some(&a))
            .json(&json!({"mode":"live"}))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    queue(&f, &b).await;
    assert_eq!(
        f.request("DELETE", "/v1/duels/queue", Some(&b))
            .send()
            .await
            .unwrap()
            .status(),
        204
    );
    f.close().await;
}

#[tokio::test]
async fn duel_early_bulk_update_holds_rating_and_preserves_evidence() {
    duel_review("allow").await
}
#[tokio::test]
async fn duel_admin_hide_keeps_ratings_and_experience_unchanged() {
    duel_review("hide").await
}
async fn duel_review(action: &str) {
    let f = setup().await;
    let a = f.signin("duel-review-a@example.test").await;
    let b = f.signin("duel-review-b@example.test").await;
    let (mut aw, mut bw, ad, _) = matched(&f, &a, &b).await;
    let board = ad["myBoardId"].as_str().unwrap();
    let token = super::sync_http::token(&f, &a, board).await;
    let (mut edit, doc) = super::sync_http::connect(&token).await;
    let vector = doc.transact().state_vector();
    let nodes = doc.get_or_insert_map("nodes");
    {
        let mut txn = doc.transact_mut();
        for n in 0..3 {
            let map = nodes.insert(&mut txn, format!("bulk{n}"), MapPrelim::default());
            for (key, value) in [("kind", "part"), ("type", "unknown.part"), ("z", "0")] {
                map.insert(&mut txn, key, value);
            }
            map.insert(&mut txn, "x", 0);
            map.insert(&mut txn, "y", 0);
            map.insert(&mut txn, "parent", Any::Null);
            map.insert(&mut txn, "locked", false);
            map.insert(&mut txn, "v", 1);
            map.insert(&mut txn, "label", TextPrelim::new(""));
            map.insert(&mut txn, "props", MapPrelim::default());
        }
    }
    let update = doc.transact().encode_state_as_update_v1(&vector);
    edit.send(Ws::Binary(
        Message::Sync(SyncMessage::Update(update.clone()))
            .encode_v1()
            .into(),
    ))
    .await
    .unwrap();
    for _ in 0..10 {
        super::sync_http::read(&mut edit, &doc).await;
        let flagged: bool =
            sqlx::query_scalar("SELECT review_required FROM duel_players WHERE board_id=$1")
                .bind(board)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        if flagged {
            break;
        }
    }
    f.clock.advance(240);
    judge(&f).await;
    let duel = ad["id"].as_str().unwrap();
    let replay = assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let user = me(&f, &a).await;
    let own = replay["players"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["userId"] == user.to_string())
        .unwrap();
    assert!(
        own["replay"]["frames"].as_array().unwrap().last().unwrap()["board"]["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "bulk0")
    );
    assert!(own["replay"]["report"].is_null());
    assert_eq!(own["replay"]["invalidInput"]["code"], "invalid_board");
    let run_path = format!("/v1/runs/{}", own["replay"]["runId"].as_str().unwrap());
    let invalid = assert_status(
        f.request("GET", &run_path, Some(&a)).send().await.unwrap(),
        400,
    )
    .await;
    assert_eq!(invalid["code"], "request.invalid");
    let games: i64 = sqlx::query_scalar("SELECT sum(games)::bigint FROM ratings")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(games, 0);
    let flags: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM moderation_flags WHERE subject_kind='duel' AND subject_id=$1",
    )
    .bind(duel)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(flags, 1);
    let view = assert_status(
        f.request("GET", &format!("/v1/duels/{duel}"), Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(view["ratingStatus"], "review");
    let admin = super::coach_admin::admin_cookie(&f).await;
    let flag: Uuid = sqlx::query_scalar(
        "SELECT id FROM moderation_flags WHERE subject_kind='duel' AND subject_id=$1",
    )
    .bind(duel)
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
            .json(&json!({"action":action,"reason":"The recorded input has been reviewed."}))
            .send()
            .await
            .unwrap(),
            200,
        )
        .await;
    }
    if action == "hide" {
        let view = assert_status(
            f.request("GET", &format!("/v1/duels/{duel}"), Some(&a))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(view["ratingStatus"], "unranked");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT sum(games)::bigint FROM ratings")
                .fetch_one(&f.pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT sum(xp)::bigint FROM users")
                .fetch_one(&f.pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='duel.settle'")
                .fetch_one(&f.pool)
                .await
                .unwrap(),
            0
        );
        f.close().await;
        return;
    }
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let mut job = worker.claim().await.unwrap().unwrap();
    if job.kind == "account.security_notice" {
        let result = worker.dispatch(&job).await;
        worker.finish(&job, result).await.unwrap();
        job = worker.claim().await.unwrap().unwrap();
    }
    assert_eq!(job.kind, "duel.settle");
    worker.dispatch(&job).await.unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    let view = assert_status(
        f.request("GET", &format!("/v1/duels/{duel}"), Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(view["ratingStatus"], "rated");
    let games: i64 = sqlx::query_scalar("SELECT sum(games)::bigint FROM ratings")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(games, 2);
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    let _ = edit.close(None).await;
    f.close().await;
}

async fn chaos_state(socket: &mut Socket) -> Value {
    for _ in 0..10 {
        let state = event(socket, "state").await;
        if state["chaos"].is_object() {
            return state;
        }
    }
    panic!("Chaos state is missing")
}
async fn socket_error(socket: &mut Socket) -> Value {
    for _ in 0..30 {
        if let Ws::Text(text) =
            tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap()
        {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["type"] == "error" {
                return value["data"].clone();
            }
        }
    }
    panic!("Missing socket error")
}
async fn command(socket: &mut Socket, value: Value) {
    socket
        .send(Ws::Text(value.to_string().into()))
        .await
        .unwrap();
}
#[tokio::test]
async fn chaos_freezes_swaps_cards_and_replays_the_native_slo_result() {
    let f = setup_pool(&["signal-01"]).await;
    let a = f.signin("chaos-a@example.test").await;
    let b = f.signin("chaos-b@example.test").await;
    let at = queue_mode(&f, &a, "chaos").await;
    let mut aw = socket(&f, &a, &at).await;
    event(&mut aw, "state").await;
    f.clock.advance(26);
    let waiting = event(&mut aw, "state").await;
    assert!(waiting["ghostOffer"].is_null());
    let bt = queue_mode(&f, &b, "chaos").await;
    let mut bw = socket(&f, &b, &bt).await;
    let ad = event(&mut aw, "matched").await;
    let bd = event(&mut bw, "matched").await;
    assert_eq!(ad["mode"], "chaos");
    assert_eq!(ad["phase"], "building");
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/boards/{}", ad["myBoardId"].as_str().unwrap()),
            Some(&a),
        )
        .send()
        .await
        .unwrap(),
        400,
    )
    .await;
    let duel = Uuid::parse_str(ad["id"].as_str().unwrap()).unwrap();
    let au = me(&f, &a).await;
    let bu = me(&f, &b).await;
    assert_status(
        f.request(
            "POST",
            &format!("/v1/boards/{}/token", bd["myBoardId"].as_str().unwrap()),
            Some(&a),
        )
        .send()
        .await
        .unwrap(),
        403,
    )
    .await;
    f.clock.advance(6);
    let (_as, _, ab) = solve(&f, &a, &ad).await;
    let (_bs, _, bb) = solve(&f, &b, &bd).await;
    let mut ranked = run_body(&f, &ad, &ab);
    ranked["mode"] = json!("ranked");
    let saved = assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&ranked)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let run_path = format!("/v1/runs/{}", saved["id"].as_str().unwrap());
    let read = assert_status(
        f.request("GET", &run_path, Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(read["report"], saved["report"]);
    assert_eq!(read["boardHash"], saved["boardHash"]);
    assert!(read.get("board").is_none());
    assert_status(
        f.request("GET", &run_path, Some(&b)).send().await.unwrap(),
        404,
    )
    .await;
    assert_status(f.request("GET", &run_path, None).send().await.unwrap(), 404).await;
    let share = cogore_auth::crypto::public_id().unwrap();
    sqlx::query("INSERT INTO shares(id,kind,ref_id,owner_id,created_at) VALUES($1,'run',$2,$3,$4)")
        .bind(share)
        .bind(saved["id"].as_str().unwrap())
        .bind(au)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(f.request("GET", &run_path, None).send().await.unwrap(), 403).await;
    sqlx::query("UPDATE users SET xp=240,rev='A' WHERE id=$1")
        .bind(au)
        .execute(&f.pool)
        .await
        .unwrap();
    f.clock.advance(235);
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    // A passing run also queued a friend record notice source. It waits here:
    // this test claims the judge.
    sqlx::query("UPDATE jobs SET run_at=run_at+interval '1 day' WHERE kind='notice.record.source'")
        .execute(&f.pool)
        .await
        .unwrap();
    let start = worker.claim().await.unwrap().unwrap();
    assert_eq!(start.kind, "duel.judge");
    worker.dispatch(&start).await.unwrap();
    worker.dispatch(&start).await.unwrap();
    worker.finish(&start, Ok(())).await.unwrap();
    let state = chaos_state(&mut aw).await;
    assert_eq!(state["duel"]["phase"], "chaos");
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/boards/{}", ad["myBoardId"].as_str().unwrap()),
            Some(&a),
        )
        .send()
        .await
        .unwrap(),
        400,
    )
    .await;
    let chaos = &state["chaos"];
    assert_eq!(chaos["swappedBoardId"], bd["myBoardId"]);
    assert_eq!(chaos["cards"].as_array().unwrap().len(), 3);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duel_chaos_cards WHERE duel_id=$1")
            .bind(duel)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        6
    );
    let token = super::sync_http::token(&f, &a, bd["myBoardId"].as_str().unwrap()).await;
    assert_eq!(token["role"], "viewer");
    let (mut swapped, doc) = super::sync_http::connect(&token).await;
    assert_eq!(
        cogore_sync::document::simulation_snapshot(&doc).unwrap(),
        bb
    );
    let vector = doc.transact().state_vector();
    doc.get_or_insert_map("meta")
        .insert(&mut doc.transact_mut(), "title", "Forbidden change");
    swapped
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(
                doc.transact().encode_state_as_update_v1(&vector),
            ))
            .encode_v1()
            .into(),
        ))
        .await
        .unwrap();
    let foreign = chaos["cards"][0]["id"].as_str().unwrap();
    let invalid_ticket = queue_mode(&f, &a, "chaos").await;
    let mut invalid_socket = socket(&f, &a, &invalid_ticket).await;
    command(
        &mut invalid_socket,
        json!({"type":"chaos","data":{"card_id":foreign,"target_id":"not-on-this-board"}}),
    )
    .await;
    assert_eq!(
        socket_error(&mut invalid_socket).await["code"],
        "request.invalid"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM duel_chaos_cards WHERE duel_id=$1 AND used_at IS NOT NULL"
        )
        .bind(duel)
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        0
    );

    command(
        &mut bw,
        json!({"type":"chaos","data":{"card_id":foreign,"target_id":"box-a"}}),
    )
    .await;
    assert_eq!(socket_error(&mut bw).await["code"], "auth.forbidden");
    for card in chaos["cards"].as_array().unwrap() {
        let target = card["allowedTargetIds"][0].as_str().unwrap();
        let cmd = json!({"type":"chaos","data":{"card_id":card["id"],"target_id":target}});
        command(&mut aw, cmd.clone()).await;
        command(&mut aw, cmd).await;
    }
    for _ in 0..10 {
        let next = chaos_state(&mut aw).await;
        if next["chaos"]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .all(|card| card["usedAt"].is_string())
        {
            break;
        }
    }
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM duel_chaos_cards WHERE duel_id=$1 AND user_id=$2 AND used_at IS NOT NULL").bind(duel).bind(au).fetch_one(&f.pool).await.unwrap(),3);
    command(
        &mut aw,
        json!({"type":"chaos","data":{"card_id":foreign,"target_id":"another-target"}}),
    )
    .await;
    assert_eq!(socket_error(&mut aw).await["code"], "request.invalid");
    let at = queue_mode(&f, &a, "chaos").await;
    let mut resumed = socket(&f, &a, &at).await;
    let resumed_state = chaos_state(&mut resumed).await;
    assert_eq!(resumed_state["chaos"]["startsAt"], chaos["startsAt"]);
    assert!(
        resumed_state["chaos"]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .all(|card| card["usedAt"].is_string())
    );
    assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&a))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.clock.advance(10);
    let tick = worker.claim().await.unwrap().unwrap();
    assert_eq!(tick.kind, "duel.chaos.tick");
    worker.dispatch(&tick).await.unwrap();
    worker.dispatch(&tick).await.unwrap();
    worker.finish(&tick, Ok(())).await.unwrap();
    let interim = chaos_state(&mut resumed).await;
    assert!(interim["chaos"]["mySloSeconds"].as_f64().unwrap() > 0.0);
    f.clock.advance(50);
    let late_ticket = queue_mode(&f, &b, "chaos").await;
    let mut late = socket(&f, &b, &late_ticket).await;
    let late_state = chaos_state(&mut late).await;
    let late_card = late_state["chaos"]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["kind"] == "spike_traffic")
        .unwrap();
    command(&mut late,json!({"type":"chaos","data":{"card_id":late_card["id"],"target_id":late_card["allowedTargetIds"][0]}})).await;
    assert_eq!(socket_error(&mut late).await["code"], "request.invalid");
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM duel_chaos_cards WHERE duel_id=$1 AND user_id=$2 AND used_at IS NOT NULL").bind(duel).bind(bu).fetch_one(&f.pool).await.unwrap(),0);
    // A new worker restores state only from the frozen proof and card ledger.
    let restarted =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let final_job = restarted.claim().await.unwrap().unwrap();
    restarted.dispatch(&final_job).await.unwrap();
    restarted.dispatch(&final_job).await.unwrap();
    restarted.finish(&final_job, Ok(())).await.unwrap();
    let finished = event(&mut resumed, "finished").await;
    assert_eq!(finished["phase"], "finished");
    assert_eq!(finished["winnerId"], au.to_string());
    assert_eq!(finished["ratingStatus"], "rated");
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(me["xp"], 280);
    assert_eq!(me["rev"], "B");
    let replay = assert_status(
        f.request("GET", &format!("/v1/duels/{duel}/replay"), Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let pack = f.state.content.as_ref().unwrap();
    let built = &pack.levels["signal-01"];
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    for (user, board) in [(au, ab), (bu, bb)] {
        let view = &replay["players"]
            .as_array()
            .unwrap()
            .iter()
            .find(|player| player["userId"] == user.to_string())
            .unwrap()["replay"];
        assert_eq!(view["simulationSeconds"], 60.0);
        let events: Vec<cogore_content::Event> =
            serde_json::from_value(view["injectedEvents"].clone()).unwrap();
        assert_eq!(events.len(), if user == au { 0 } else { 3 });
        let mut level = built.spec.clone();
        level.time.ticks = (60.0 / level.time.tick_seconds).ceil() as u32;
        let input = cogore_sim::SimInput {
            level: level.clone(),
            board,
            seed: view["seed"].as_str().unwrap().parse().unwrap(),
            options: cogore_sim::SimOptions {
                sandbox: false,
                edits: Some(1),
                visual: false,
                timeline: false,
                ..Default::default()
            },
            par: Some(built.par.clone()),
            answer: None,
            checkpoints: vec![],
            lab: None,
        };
        let mut engine = simulator.engine(&input).unwrap();
        for event in events {
            engine.inject(event).unwrap();
        }
        let mut slo = 0.0;
        for tick in 0..level.time.ticks {
            engine.step(1).unwrap();
            if engine.frame().targets.iter().all(|target| target.pass) {
                slo += (60.0 - f64::from(tick) * level.time.tick_seconds)
                    .clamp(0.0, level.time.tick_seconds);
            }
        }
        assert_eq!(json!(engine.output().report), view["report"]);
        let stored: f64 = sqlx::query_scalar(
            "SELECT slo_seconds FROM duel_players WHERE duel_id=$1 AND user_id=$2",
        )
        .bind(duel)
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
        assert!((stored - slo).abs() < 1e-8);
    }
    f.close().await;
}

#[tokio::test]
async fn chaos_queue_rejects_a_pool_with_only_time_lapse_levels() {
    let f = setup_time(&["signal-01"], Some(60.0)).await;
    let cookie = f.signin("coarse-chaos@example.test").await;
    let response = f
        .request("POST", "/v1/duels/queue", Some(&cookie))
        .json(&json!({"mode":"chaos"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 503);
    assert_eq!(
        response.json::<Value>().await.unwrap()["code"],
        "service.not_configured"
    );
    queue_mode(&f, &cookie, "live").await;
    f.close().await;
}

#[tokio::test]
async fn hundred_win_mark_waits_for_accepted_rating_and_keeps_its_real_settlement_time() {
    let legacy_user = Uuid::now_v7();
    let legacy_other = Uuid::now_v7();
    let prior: PriorFixture = Box::new(move |pool| {
        Box::pin(async move {
            for (user, email, handle) in [
                (legacy_user, "mark-duel-a@example.test", "mark-duel-a"),
                (legacy_other, "mark-duel-b@example.test", "mark-duel-b"),
            ] {
                sqlx::query("INSERT INTO users(id,email,handle,created_at) VALUES($1,$2,$3,NOW())")
                    .bind(user)
                    .bind(email)
                    .bind(handle)
                    .execute(&pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO ratings(user_id,updated_at) VALUES($1,NOW())")
                    .bind(user)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            let user = legacy_user;
            let other = legacy_other;
            // Saved accepted history is a trusted fixture; legacy settlement times stay unknown.
            for index in 0..104 {
                let id = Uuid::now_v7();
                let rating = match index {
                    99 => "review",
                    100 => "unranked",
                    101 => "pending",
                    _ => "rated",
                };
                let ghost = index == 102;
                let winner = (index != 103).then_some(user);
                sqlx::query("INSERT INTO duels(id,level_ref,seed,status,winner_id,is_ghost,rating_status,mode) VALUES($1,'signal-01','1','finished',$2,$3,$4,$5)")
            .bind(id).bind(winner).bind(ghost).bind(rating).bind(if index % 2 == 0 { "chaos" } else { "live" }).execute(&pool).await.unwrap();
                for player in [user, other] {
                    sqlx::query(
                "INSERT INTO duel_players(duel_id,user_id,rating_before) VALUES($1,$2,1500)",
            )
            .bind(id)
            .bind(player)
            .execute(&pool)
            .await
            .unwrap();
                }
            }
        })
    });
    let f = setup_prior(
        &["signal-01", "signal-10", "wire-21", "wire-04"],
        None,
        Some(prior),
    )
    .await;
    let a = f.signin("mark-duel-a@example.test").await;
    let b = f.signin("mark-duel-b@example.test").await;
    let user = me(&f, &a).await;
    let other = me(&f, &b).await;
    assert_eq!(user, legacy_user);
    assert_eq!(other, legacy_other);
    let (mut aw, mut bw, matched, _) = matched(&f, &a, &b).await;
    let current = Uuid::parse_str(matched["id"].as_str().unwrap()).unwrap();
    f.clock.advance(300);
    // This is the persisted judged result before private review is accepted.
    sqlx::query("UPDATE duels SET status='finished',winner_id=$2,judged_at=$3,rating_status='review',review_required=true WHERE id=$1")
        .bind(current).bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    let get = || f.request("GET", "/v1/me/progression", Some(&a)).send();
    let before = assert_status(get().await.unwrap(), 200).await;
    assert_eq!(before["stats"]["duelWins"], 99);
    assert_eq!(before["marks"], json!([]));
    sqlx::query("UPDATE jobs SET status='done' WHERE status='pending'")
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,'duel.settle',$2,$3)")
        .bind(Uuid::now_v7())
        .bind(json!({"duelId":current}))
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let job = worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        worker.dispatch(&job).await,
        Err(cogore_worker::JobError::Invalid)
    ));
    let unknown: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT settled_at FROM duels WHERE id=$1")
            .bind(current)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert!(unknown.is_none());
    sqlx::query("UPDATE duels SET review_required=false,rating_status='pending' WHERE id=$1")
        .bind(current)
        .execute(&f.pool)
        .await
        .unwrap();
    let stale = cogore_worker::Job {
        id: job.id,
        kind: job.kind.clone(),
        payload: job.payload.clone(),
        attempt: job.attempt,
        max_attempts: job.max_attempts,
        lease: Uuid::now_v7(),
    };
    assert!(matches!(
        worker.dispatch(&stale).await,
        Err(cogore_worker::JobError::LeaseLost)
    ));
    assert_eq!(
        assert_status(get().await.unwrap(), 200).await["marks"],
        json!([])
    );
    worker.dispatch(&job).await.unwrap();
    let after = assert_status(get().await.unwrap(), 200).await;
    assert_eq!(after["stats"]["duelWins"], 100);
    assert_eq!(after["marks"].as_array().unwrap().len(), 1);
    assert_eq!(after["marks"][0]["id"], "hundred-duel-wins");
    // Unknown old times block only XP. The accepted rating and old mark rule still run.
    let reward = sqlx::query("SELECT daily_ordinal,xp_delta,reason FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2")
        .bind(current).bind(user).fetch_one(&f.pool).await.unwrap();
    assert_eq!(reward.get::<Option<i64>, _>("daily_ordinal"), None);
    assert_eq!(reward.get::<i16, _>("xp_delta"), 0);
    assert_eq!(reward.get::<&str, _>("reason"), "evidenceMissing");
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT games FROM ratings WHERE user_id=$1")
            .bind(user)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        1
    );
    let row = sqlx::query("SELECT m.earned_at,d.settled_at,d.ends_at,m.evidence FROM user_marks m JOIN duels d ON d.id=$2 WHERE m.user_id=$1 AND m.mark_id='hundred-duel-wins'")
        .bind(user).bind(current).fetch_one(&f.pool).await.unwrap();
    assert_eq!(
        row.get::<time::OffsetDateTime, _>("earned_at"),
        f.clock.now()
    );
    assert_eq!(
        row.get::<time::OffsetDateTime, _>("settled_at"),
        f.clock.now()
    );
    assert!(row.get::<time::OffsetDateTime, _>("ends_at") < f.clock.now());
    assert_eq!(
        row.get::<Value, _>("evidence")["wins"]
            .as_array()
            .unwrap()
            .len(),
        100
    );
    f.clock.advance(1);
    worker.dispatch(&job).await.unwrap();
    assert_eq!(
        assert_status(get().await.unwrap(), 200).await["marks"],
        after["marks"]
    );
    let unknown: i64 =
        sqlx::query_scalar("SELECT count(*) FROM duels WHERE id<>$1 AND settled_at IS NULL")
            .bind(current)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(unknown, 104);
    let _ = aw.close(None).await;
    let _ = bw.close(None).await;
    f.close().await;
}
