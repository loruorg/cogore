use super::*;
use futures_util::{SinkExt, StreamExt};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{Message as Ws, client::IntoClientRequest},
};
use yrs::{
    Doc, Map, ReadTxn, StateVector, Transact, Update,
    encoding::read::Cursor,
    sync::{Message, SyncMessage, protocol::MessageReader},
    updates::{
        decoder::{Decode, DecoderV1},
        encoder::Encode,
    },
};
pub(super) type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;
struct Provider {
    calls: Mutex<Vec<Value>>,
    mode: AtomicUsize,
}
async fn decisions(State(state): State<Arc<Provider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    if state.mode.load(Ordering::SeqCst) == 2 {
        return Json(json!({"answers":{}}));
    }
    let reject = state.mode.load(Ordering::SeqCst) == 1;
    let answers:serde_json::Map<String,Value>=body["questions"].as_object().unwrap().iter().map(|(key,question)|{
        let value=if question["type"]=="choice" {
            let choice=if reject{"high"}else{"none"};
            let probabilities:serde_json::Map<String,Value>=question["criteria"].as_object().unwrap().keys().map(|key|(key.clone(),json!(if key==choice{1.0}else{0.0}))).collect();
            json!({"type":"choice","choice":choice,"probabilities":probabilities,"confidence":1.0})
        }else{json!({"type":"noul","noul":if reject{0.95}else{0.1}})};
        (key.clone(),value)
    }).collect();
    Json(json!({"answers":answers,"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}))
}
async fn setup() -> (Fixture, Arc<Provider>, JoinHandle<()>) {
    let state = Arc::new(Provider {
        calls: Mutex::new(vec![]),
        mode: AtomicUsize::new(0),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/systemone", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/systemone", post(decisions))
        .with_state(state.clone());
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let f = Fixture::with_config(vec![
        ("OPENROUTER_API_KEY".into(), "fixture-key".into()),
        ("JEV_BASE_URL".into(), url),
    ])
    .await;
    (f, state, task)
}
async fn room(f: &Fixture, owner: &str, max: u8) -> Value {
    assert_status(
        f.request("POST", "/v1/rooms", Some(owner))
            .json(&json!({"title":"Team board","levelRef":"signal-01","maxMembers":max}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await
}
async fn invite(f: &Fixture, owner: &str, id: &str, role: &str) -> Value {
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/invite"), Some(owner))
            .json(&json!({"role":role}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await
}
async fn join(f: &Fixture, user: &str, id: &str, invite: &Value) -> Value {
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(user))
            .json(&json!({"inviteCode":invite["code"]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await
}
async fn read(ws: &mut Socket, doc: &Doc) -> Option<Value> {
    let message = tokio::time::timeout(std::time::Duration::from_secs(10), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let Ws::Binary(bytes) = message else {
        panic!("Expected a room packet, got {message:?}")
    };
    if bytes[0] == 4 {
        return Some(serde_json::from_slice(&bytes[1..]).unwrap());
    }
    let mut decoder = DecoderV1::new(Cursor::new(&bytes));
    for message in MessageReader::new(&mut decoder) {
        match message.unwrap() {
            Message::Sync(SyncMessage::SyncStep1(vector)) => {
                let update = doc.transact().encode_state_as_update_v1(&vector);
                ws.send(Ws::Binary(
                    Message::Sync(SyncMessage::SyncStep2(update))
                        .encode_v1()
                        .into(),
                ))
                .await
                .unwrap();
            }
            Message::Sync(SyncMessage::SyncStep2(update) | SyncMessage::Update(update)) => {
                doc.transact_mut()
                    .apply_update(Update::decode_v1(&update).unwrap())
                    .unwrap();
            }
            _ => {}
        }
    }
    None
}
pub(super) async fn open(f: &Fixture, user: &str, id: &str) -> (Socket, Doc, Value) {
    let token = assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/token"), Some(user))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let mut request = token["url"]
        .as_str()
        .unwrap()
        .to_owned()
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("origin", "http://localhost:4321".parse().unwrap());
    request.headers_mut().insert(
        "sec-websocket-protocol",
        format!("cogore.v1, {}", token["token"].as_str().unwrap())
            .parse()
            .unwrap(),
    );
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let doc = Doc::new();
    for root in ["meta", "nodes", "links"] {
        doc.get_or_insert_map(root);
    }
    socket
        .send(Ws::Binary(
            Message::Sync(SyncMessage::SyncStep1(StateVector::default()))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
    let mut state = None;
    while state.is_none()
        || doc
            .get_or_insert_map("meta")
            .get(&doc.transact(), "title")
            .is_none()
    {
        if let Some(value) = read(&mut socket, &doc).await
            && value["type"] == "state"
        {
            state = Some(value)
        }
    }
    (socket, doc, state.unwrap())
}
async fn command(socket: &mut Socket, value: Value) {
    let mut bytes = vec![5];
    bytes.extend(serde_json::to_vec(&value).unwrap());
    socket.send(Ws::Binary(bytes.into())).await.unwrap();
}
pub(super) async fn event(
    socket: &mut Socket,
    doc: &Doc,
    predicate: impl Fn(&Value) -> bool,
) -> Value {
    for _ in 0..100 {
        if let Some(value) = read(socket, doc).await
            && predicate(&value)
        {
            return value;
        }
    }
    panic!("Expected room event was not received")
}
pub(super) async fn closed(socket: &mut Socket) {
    for _ in 0..100 {
        if let Some(Ok(Ws::Close(frame))) =
            tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
                .await
                .unwrap()
        {
            assert_eq!(u16::from(frame.unwrap().code), 1008);
            return;
        }
    }
    panic!("Socket was not closed")
}

#[tokio::test]
async fn rooms_enforce_invites_roles_capacity_and_persist_shared_controls() {
    let (f, _, provider) = setup().await;
    let owner = f.signin("room-owner@example.test").await;
    let editor = f.signin("room-editor@example.test").await;
    let viewer = f.signin("room-viewer@example.test").await;
    let stranger = f.signin("room-stranger@example.test").await;
    let room = room(&f, &owner, 3).await;
    let id = room["id"].as_str().unwrap();
    assert_eq!(room["title"], "Team board");
    assert_status(
        f.request("GET", &format!("/v1/rooms/{id}"), Some(&stranger))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let edit = invite(&f, &owner, id, "editor").await;
    let view = invite(&f, &owner, id, "viewer").await;
    assert!(edit["url"].as_str().unwrap().contains("#invite="));
    let member = join(&f, &editor, id, &edit).await;
    let editor_id = member["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["role"] == "editor")
        .unwrap()["userId"]
        .as_str()
        .unwrap()
        .to_owned();
    join(&f, &viewer, id, &view).await;
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(&stranger))
            .json(&json!({"inviteCode":edit["code"]}))
            .send()
            .await
            .unwrap(),
        429,
    )
    .await;
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/invite"), Some(&editor))
            .json(&json!({"role":"editor"}))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/rooms/{id}/members/me"),
            Some(&owner),
        )
        .send()
        .await
        .unwrap(),
        400,
    )
    .await;
    let (mut a, da, initial) = open(&f, &owner, id).await;
    assert!(initial["data"]["run"].is_null());
    let (mut b, _db, _) = open(&f, &editor, id).await;
    let (mut v, _dv, _) = open(&f, &viewer, id).await;
    command(&mut v, json!({"type":"take_control"})).await;
    closed(&mut v).await;
    command(&mut a, json!({"type":"take_control"})).await;
    let driver = event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["driverId"].is_string()
    })
    .await;
    assert_eq!(driver["data"]["driverId"], room["ownerId"]);
    command(&mut b, json!({"type":"take_control"})).await;
    closed(&mut b).await;
    command(
        &mut a,
        json!({"type":"start","data":{"levelRef":"signal-01"}}),
    )
    .await;
    let started = event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["run"]["status"] == "running"
    })
    .await;
    let run_id = started["data"]["run"]["runId"].clone();
    assert!(started["data"]["run"]["input"]["par"].is_object());
    assert_eq!(
        started["data"]["run"]["input"]["seed"],
        f.state.content.as_ref().unwrap().levels["signal-01"]
            .spec
            .seed
            .to_string()
    );
    command(&mut a, json!({"type":"speed","data":{"multiplier":2.0}})).await;
    event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["run"]["speed"] == 2.0
    })
    .await;
    f.clock.advance(1);
    command(&mut a, json!({"type":"pause"})).await;
    let paused = event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["run"]["status"] == "paused"
    })
    .await;
    assert_eq!(paused["data"]["run"]["tick"], 20);
    command(&mut a, json!({"type":"step","data":{"ticks":10}})).await;
    event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["run"]["tick"] == 30
    })
    .await;
    command(&mut a, json!({"type":"scrub","data":{"tick":5}})).await;
    event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["run"]["tick"] == 5
    })
    .await;
    let (mut b, db, resumed) = open(&f, &editor, id).await;
    assert_eq!(resumed["data"]["run"]["runId"], run_id);
    assert_eq!(resumed["data"]["run"]["tick"], 5);
    assert_eq!(
        resumed["data"]["run"]["input"],
        started["data"]["run"]["input"]
    );
    command(&mut a, json!({"type":"step","data":{"ticks":1200}})).await;
    let done = event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["run"]["status"] == "complete"
    })
    .await;
    assert!(done["data"]["run"]["report"].is_object());
    command(&mut a, json!({"type":"release_control"})).await;
    event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["driverId"].is_null()
    })
    .await;
    command(&mut b, json!({"type":"take_control"})).await;
    event(&mut b, &db, |v| {
        v["type"] == "state" && v["data"]["driverId"] == editor_id
    })
    .await;
    b.close(None).await.unwrap();
    event(&mut a, &da, |v| {
        v["type"] == "state" && v["data"]["driverId"].is_null()
    })
    .await;
    let (mut b, db, _) = open(&f, &editor, id).await;
    command(&mut b, json!({"type":"take_control"})).await;
    event(&mut b, &db, |v| {
        v["type"] == "state" && v["data"]["driverId"] == editor_id
    })
    .await;
    assert_status(
        f.request(
            "PATCH",
            &format!("/v1/rooms/{id}/members/{editor_id}"),
            Some(&owner),
        )
        .json(&json!({"role":"viewer"}))
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    closed(&mut b).await;
    let saved = assert_status(
        f.request("GET", &format!("/v1/rooms/{id}"), Some(&owner))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(saved["driverId"].is_null());
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/rooms/{id}/members/{editor_id}"),
            Some(&owner),
        )
        .send()
        .await
        .unwrap(),
        204,
    )
    .await;
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/token"), Some(&editor))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_status(
        f.request("DELETE", &format!("/v1/rooms/{id}"), Some(&owner))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    closed(&mut a).await;
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(&stranger))
            .json(&json!({"inviteCode":edit["code"]}))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    f.close().await;
    provider.abort();
}

#[tokio::test]
async fn room_chat_is_private_before_review_and_repeat_rejects_mute() {
    let (f, provider, task) = setup().await;
    let owner = f.signin("chat-owner@example.test").await;
    let guest = f.signin("chat-guest@example.test").await;
    let room = room(&f, &owner, 3).await;
    let id = room["id"].as_str().unwrap();
    let invitation = invite(&f, &owner, id, "viewer").await;
    join(&f, &guest, id, &invitation).await;
    let (mut ws, doc, _) = open(&f, &owner, id).await;
    let good = assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&guest))
            .json(&json!({"text":"Check the queue depth."}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(good["status"], "ok");
    event(&mut ws, &doc, |v| {
        v["type"] == "chat" && v["data"]["id"] == good["id"]
    })
    .await;
    let before = provider.calls.lock().await.len();
    let private = assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&guest))
            .json(&json!({"text":"Contact chat-guest@example.test"}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(private["status"], "hidden");
    assert_eq!(provider.calls.lock().await.len(), before);
    let profile = assert_status(
        f.request("GET", "/v1/me", Some(&guest))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let handle = profile["handle"].as_str().unwrap();
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&guest))
            .json(&json!({"text":format!("Ask {handle} to help.")}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(provider.calls.lock().await.len(), before);
    provider.mode.store(2, Ordering::SeqCst);
    let held = assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&guest))
            .json(&json!({"text":"A malformed provider result must stay private."}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(held["status"], "hidden");
    let history = assert_status(
        f.request("GET", &format!("/v1/rooms/{id}/chat"), Some(&owner))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(history["items"].as_array().unwrap().len(), 1);
    let admin = super::coach_admin::admin_cookie(&f).await;
    let flag: Uuid = sqlx::query_scalar("SELECT id FROM moderation_flags WHERE subject_id=$1")
        .bind(held["id"].as_str().unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request(
            "POST",
            &format!("/v1/admin/moderation/{flag}/resolve"),
            Some(&admin),
        )
        .json(&json!({"action":"allow","reason":"Local review accepted this text."}))
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    event(&mut ws, &doc, |v| {
        v["type"] == "chat" && v["data"]["id"] == held["id"] && v["data"]["status"] == "ok"
    })
    .await;
    let removal = Uuid::now_v7();
    sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,created_at) VALUES($1,'chat_message',$2,'fixture_report',$3)").bind(removal).bind(good["id"].as_str().unwrap()).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    assert_status(
        f.request(
            "POST",
            &format!("/v1/admin/moderation/{removal}/resolve"),
            Some(&admin),
        )
        .json(&json!({"action":"hide","reason":"Local review removed this message."}))
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    let removed = event(&mut ws, &doc, |v| {
        v["type"] == "chat" && v["data"]["id"] == good["id"] && v["data"]["status"] == "hidden"
    })
    .await;
    assert_eq!(removed["data"]["text"], "");
    provider.mode.store(1, Ordering::SeqCst);
    for text in [
        "Rejected test alpha",
        "Rejected test beta",
        "Rejected test gamma",
    ] {
        let message = assert_status(
            f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&guest))
                .json(&json!({"text":text}))
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_eq!(message["status"], "hidden");
    }
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&guest))
            .json(&json!({"text":"Cannot send during mute"}))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    for body in provider.calls.lock().await.iter() {
        let state = body["state"].to_string();
        assert!(!state.contains("@example.test"));
        assert!(!state.contains(handle));
        assert!(!state.contains("userId"));
    }
    f.close().await;
    task.abort();
}

#[tokio::test]
async fn rooms_hold_names_without_provider_and_apply_real_chat_rate_limits() {
    let f = Fixture::new().await;
    let owner = f.signin("room-offline@example.test").await;
    let created = room(&f, &owner, 2).await;
    assert_eq!(created["title"], "Private room");
    let id = created["id"].as_str().unwrap();
    for i in 0..10 {
        let message = assert_status(
            f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&owner))
                .json(&json!({"text":format!("Local message {i}")}))
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_eq!(message["status"], "hidden");
    }
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&owner))
            .json(&json!({"text":"Excess message"}))
            .send()
            .await
            .unwrap(),
        429,
    )
    .await;
    let muted: bool = sqlx::query_scalar("SELECT muted_until IS NOT NULL FROM users WHERE id=$1")
        .bind(Uuid::parse_str(created["ownerId"].as_str().unwrap()).unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(!muted, "Provider failure must not count as confirmed abuse");
    f.clock.advance(9);
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&owner))
            .json(&json!({"text":"Still limited"}))
            .send()
            .await
            .unwrap(),
        429,
    )
    .await;
    f.clock.advance(1);
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(&owner))
            .json(&json!({"text":"The fixed window has ended."}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    f.close().await;
}

#[tokio::test]
async fn room_invite_capacity_is_atomic_and_tokens_expire_and_keep_existing_roles() {
    let (f, _, provider) = setup().await;
    let owner = f.signin("capacity-owner@example.test").await;
    let a = f.signin("capacity-a@example.test").await;
    let b = f.signin("capacity-b@example.test").await;
    let created = room(&f, &owner, 2).await;
    let id = created["id"].as_str().unwrap();
    let view = invite(&f, &owner, id, "viewer").await;
    let body = json!({"inviteCode":view["code"]});
    let (left, right) = tokio::join!(
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(&a))
            .json(&body)
            .send(),
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(&b))
            .json(&body)
            .send()
    );
    let statuses = [
        left.unwrap().status().as_u16(),
        right.unwrap().status().as_u16(),
    ];
    assert!(statuses == [200, 429] || statuses == [429, 200]);
    let winner = if statuses[0] == 200 { &a } else { &b };
    let loser = if statuses[0] == 200 { &b } else { &a };
    let edit = invite(&f, &owner, id, "editor").await;
    let again = join(&f, winner, id, &edit).await;
    assert_eq!(again["members"].as_array().unwrap().len(), 2);
    assert!(
        again["members"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["role"] == "viewer")
    );
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(loser))
            .json(&json!({"inviteCode":"A".repeat(43)}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    sqlx::query("UPDATE room_invites SET expires_at=$2 WHERE room_id=$1")
        .bind(id)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request("POST", &format!("/v1/rooms/{id}/join"), Some(winner))
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let lengths: Vec<i32> =
        sqlx::query_scalar("SELECT octet_length(token_hash) FROM room_invites WHERE room_id=$1")
            .bind(id)
            .fetch_all(&f.pool)
            .await
            .unwrap();
    assert!(lengths.iter().all(|length| *length == 32));
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/rooms/{id}/members/me"),
            Some(winner),
        )
        .send()
        .await
        .unwrap(),
        204,
    )
    .await;
    assert_status(
        f.request("GET", &format!("/v1/rooms/{id}"), Some(winner))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;

    f.close().await;
    provider.abort();
}

#[tokio::test]
async fn room_start_rejects_wrong_input_types_and_uses_the_server_level() {
    let (f, _, provider) = setup().await;
    let owner = f.signin("room-input@example.test").await;
    let created = room(&f, &owner, 3).await;
    let id = created["id"].as_str().unwrap();
    let (mut ws, doc, _) = open(&f, &owner, id).await;
    command(&mut ws, json!({"type":"take_control"})).await;
    event(&mut ws, &doc, |v| {
        v["type"] == "state" && v["data"]["driverId"].is_string()
    })
    .await;
    command(&mut ws,json!({"type":"start","data":{"levelRef":"signal-01","answer":{"type":"choose","option":"invalid"}}})).await;
    closed(&mut ws).await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM room_runs WHERE room_id=$1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let (mut ws, doc, _) = open(&f, &owner, id).await;
    command(&mut ws, json!({"type":"take_control"})).await;
    event(&mut ws, &doc, |v| {
        v["type"] == "state" && v["data"]["driverId"].is_string()
    })
    .await;
    let level = f
        .state
        .content
        .as_ref()
        .unwrap()
        .levels
        .values()
        .find(|level| level.spec.estimate.is_some())
        .expect("pack has an Estimate level");
    let puzzle = level.spec.estimate.as_ref().unwrap();
    command(&mut ws,json!({"type":"start","data":{"levelRef":level.spec.id,"answer":{"type":"estimate","value":puzzle.answer,"unit":puzzle.unit}}})).await;
    let running = event(&mut ws, &doc, |v| {
        v["type"] == "state" && v["data"]["run"]["status"] == "running"
    })
    .await;
    assert_eq!(
        running["data"]["run"]["input"]["answer"]["type"],
        "estimate"
    );
    assert_eq!(
        running["data"]["run"]["input"]["level"]["id"],
        level.spec.id
    );
    command(
        &mut ws,
        json!({"type":"start","data":{"levelRef":"signal-01","par":{"cost":0}}}),
    )
    .await;
    closed(&mut ws).await;
    f.close().await;
    provider.abort();
}
