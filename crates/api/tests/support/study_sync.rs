//! Study data sync over real HTTP and Postgres.
use super::*;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const PATH: &str = "/v1/me/study";
const NOW: i64 = 1_791_000_000_000;

fn at(ms: i64) -> String {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .unwrap()
        .format(&Rfc3339)
        .unwrap()
}

fn ms(text: &Value) -> i64 {
    let text = text.as_str().unwrap();
    assert_eq!(text.len(), 24, "{text} has milliseconds and Z");
    (OffsetDateTime::parse(text, &Rfc3339)
        .unwrap()
        .unix_timestamp_nanos()
        / 1_000_000) as i64
}

fn put(kind: &str, key: &str, value: Value, ms: i64) -> Value {
    json!({"kind":kind,"key":key,"value":value,"updatedAt":at(ms),"deleted":false})
}

fn gone(kind: &str, key: &str, ms: i64) -> Value {
    json!({"kind":kind,"key":key,"value":null,"updatedAt":at(ms),"deleted":true})
}

/// An account with a session, without the mail limits of the sign-in routes.
async fn player(f: &Fixture, handle: &str) -> (Uuid, String) {
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,$2,$3)")
        .bind(user)
        .bind(handle)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    let meta = cogore_auth::RequestMeta {
        ip: "127.0.0.1".into(),
        device_label: "test".into(),
        country: None,
    };
    let auth = f.state.auth.as_ref().unwrap();
    let cogore_auth::SignIn::Session { token, .. } =
        auth.create_session(user, false, &meta).await.unwrap()
    else {
        panic!("session expected")
    };
    (user, format!("cg_session={token}"))
}

/// Keep sessions inside their idle limit after the clock moves.
async fn touch(f: &Fixture) {
    sqlx::query("UPDATE sessions SET last_seen_at=$1,idle_expires_at=$1+interval '30 days'")
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
}

/// One device: its cursor and its copy of the items.
#[derive(Default)]
struct Device {
    cookie: String,
    cursor: Option<String>,
    items: BTreeMap<(String, String), Value>,
}

impl Device {
    fn new(cookie: &str) -> Self {
        Self {
            cookie: cookie.into(),
            ..Self::default()
        }
    }

    async fn send(&self, f: &Fixture, items: &[Value], status: u16) -> Value {
        assert_status(
            f.request("POST", PATH, Some(&self.cookie))
                .json(&json!({"cursor":self.cursor,"items":items}))
                .send()
                .await
                .unwrap(),
            status,
        )
        .await
    }

    /// One request. The reply replaces the local items. Returns `more`.
    async fn step(&mut self, f: &Fixture, items: &[Value]) -> bool {
        let reply = self.send(f, items, 200).await;
        for item in reply["items"].as_array().unwrap() {
            let id = |name: &str| item[name].as_str().unwrap().to_owned();
            assert_eq!(item["deleted"], item["value"].is_null());
            self.items.insert((id("kind"), id("key")), item.clone());
        }
        self.cursor = Some(reply["cursor"].as_str().unwrap().to_owned());
        reply["more"].as_bool().unwrap()
    }

    async fn sync(&mut self, f: &Fixture, items: &[Value]) {
        let mut more = self.step(f, items).await;
        while more {
            more = self.step(f, &[]).await;
        }
    }

    fn get(&self, kind: &str, key: &str) -> &Value {
        &self.items[&(kind.to_owned(), key.to_owned())]
    }
}

async fn revision(f: &Fixture, user: Uuid) -> i64 {
    sqlx::query_scalar("SELECT rev FROM study_state WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}

async fn rows(f: &Fixture, user: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM study_items WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}

/// The kept totals are equal to the rows. Returns the size of the live values.
async fn totals_are_right(f: &Fixture, user: Uuid) -> i64 {
    let (live, bytes, rows, size): (i32, i32, i64, i64) = sqlx::query_as("SELECT s.live,s.bytes,count(i.value),coalesce(sum(i.value_bytes),0) FROM study_state s LEFT JOIN study_items i USING(user_id) WHERE s.user_id=$1 GROUP BY s.live,s.bytes")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!((i64::from(live), i64::from(bytes)), (rows, size));
    size
}

#[tokio::test]
async fn two_devices_get_the_same_study_data() {
    let f = Fixture::new().await;
    let (user, cookie) = player(&f, "study-owner").await;
    let (mut a, mut b) = (Device::new(&cookie), Device::new(&cookie));

    // An account with no data: an empty answer and a cursor that works later.
    assert!(!a.step(&f, &[]).await);
    assert!(a.items.is_empty());

    let lesson = json!({"status":"done","at":at(NOW - 5_000)});
    a.sync(
        &f,
        &[
            put("lesson", "attention-1", lesson.clone(), NOW - 5_000),
            put("card", "question:ring/q1", json!({"n":1}), NOW - 5_000),
        ],
    )
    .await;
    b.sync(&f, &[]).await;
    assert_eq!(b.items, a.items);
    assert_eq!(b.get("lesson", "attention-1")["value"], lesson);
    assert_eq!(
        ms(&b.get("lesson", "attention-1")["updatedAt"]),
        NOW - 5_000
    );

    // The later change wins. The device that sends the older one gets the winner back.
    b.sync(
        &f,
        &[put("card", "question:ring/q1", json!({"n":2}), NOW - 3_000)],
    )
    .await;
    a.sync(
        &f,
        &[put("card", "question:ring/q1", json!({"n":3}), NOW - 4_000)],
    )
    .await;
    assert_eq!(a.get("card", "question:ring/q1")["value"], json!({"n":2}));
    // Also when the cursor is already past the winner.
    a.sync(
        &f,
        &[put("card", "question:ring/q1", json!({"n":4}), NOW - 4_000)],
    )
    .await;
    assert_eq!(a.get("card", "question:ring/q1")["value"], json!({"n":2}));

    // The same request again changes nothing.
    let before = revision(&f, user).await;
    b.sync(
        &f,
        &[put("card", "question:ring/q1", json!({"n":2}), NOW - 3_000)],
    )
    .await;
    assert_eq!(revision(&f, user).await, before);

    // Two changes at the same time: both orders give the same winner.
    for (key, order) in [("tie-1", [1, 2]), ("tie-2", [2, 1])] {
        for n in order {
            a.sync(&f, &[put("round", key, json!({"n":n}), NOW - 100)])
                .await;
        }
    }
    assert_eq!(
        a.get("round", "tie-1")["value"],
        a.get("round", "tie-2")["value"]
    );

    // A clock in the future becomes the server time. The device learns it.
    a.sync(
        &f,
        &[put(
            "setting",
            "retention",
            json!({"target":0.9}),
            NOW + 9_000_000,
        )],
    )
    .await;
    assert_eq!(ms(&a.get("setting", "retention")["updatedAt"]), NOW);
    // The same key twice in one request: the later one.
    a.sync(
        &f,
        &[
            put("note", "n1", json!({"text":"later"}), NOW - 1),
            put("note", "n1", json!({"text":"earlier"}), NOW - 2),
        ],
    )
    .await;
    assert_eq!(a.get("note", "n1")["value"], json!({"text":"later"}));

    // A deletion reaches the other device and keeps no value.
    let mut deletion = gone("note", "n1", NOW);
    deletion["value"] = json!({"text":"later"});
    a.sync(&f, &[deletion]).await;
    b.sync(&f, &[]).await;
    assert_eq!(b.get("note", "n1")["deleted"], true);
    assert_eq!(b.items, a.items);
    let kept: i64 =
        sqlx::query_scalar("SELECT count(*) FROM study_items WHERE key='n1' AND value IS NOT NULL")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(kept, 0);
    // An older edit does not bring it back. A later one does.
    b.sync(&f, &[put("note", "n1", json!({"text":"old"}), NOW - 1)])
        .await;
    assert_eq!(b.get("note", "n1")["deleted"], true);
    f.clock.advance(60);
    b.sync(
        &f,
        &[put("note", "n1", json!({"text":"new"}), NOW + 60_000)],
    )
    .await;
    a.sync(&f, &[]).await;
    assert_eq!(a.get("note", "n1")["value"], json!({"text":"new"}));
    let live: i32 = sqlx::query_scalar("SELECT live FROM study_state WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(live, 6);
    f.close().await;
}

#[tokio::test]
async fn study_data_is_private_to_the_account_and_stays_out_of_logs_and_models() {
    let f = Fixture::new().await;
    let (user, cookie) = player(&f, "study-first").await;
    let (_, other_cookie) = player(&f, "study-second").await;
    let body = json!({"cursor":null,"items":[]});
    for method in ["POST", "DELETE"] {
        let anonymous = f.request(method, PATH, None).json(&body).send();
        assert_status(anonymous.await.unwrap(), 401).await;
        let no_csrf = f
            .client
            .request(method.parse().unwrap(), format!("{}{PATH}", f.base))
            .header("Origin", "http://localhost:4321")
            .header("Cookie", &cookie)
            .json(&body)
            .send();
        let refused = assert_status(no_csrf.await.unwrap(), 403).await;
        assert_eq!(refused["code"], "auth.csrf_invalid");
    }

    #[derive(Clone, Default)]
    struct Log(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    // The server runs on this thread, so its lines come here too.
    let guard = tracing::subscriber::set_default(subscriber);
    let text = "my-private-words";
    let mut owner = Device::new(&cookie);
    owner
        .sync(
            &f,
            &[
                put("note", "n1", json!({"text":text}), NOW),
                put("card", "own:c1", json!({"front":text,"back":text}), NOW),
            ],
        )
        .await;
    for bad in [
        json!({"text":format!("{text}\0")}),
        json!({"text":text.repeat(500)}),
        json!(text),
    ] {
        let problem = owner.send(&f, &[put("note", "n2", bad, NOW)], 400).await;
        assert!(!problem.to_string().contains(text));
    }
    drop(guard);
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains(PATH), "the request line is in the log");
    assert!(!log.contains(text), "player text is in the log");

    let mut other = Device::new(&other_cookie);
    other.sync(&f, &[]).await;
    assert!(other.items.is_empty());
    // A device that changes the account cannot use the old cursor.
    other.cursor = owner.cursor.clone();
    let refused = other.send(&f, &[], 409).await;
    assert_eq!(refused["code"], "study.cursor_expired");
    assert_status(
        f.request("DELETE", PATH, Some(&other_cookie))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    assert_eq!(rows(&f, user).await, 2);
    // No job, review or model call starts.
    let started: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM jobs)+(SELECT count(*) FROM moderation_flags)+(SELECT count(*) FROM llm_calls)")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(started, 0);
    f.close().await;
}

#[tokio::test]
async fn study_limits_refuse_the_full_request() {
    let f = Fixture::new().await;
    let (user, cookie) = player(&f, "study-limits").await;
    let device = Device::new(&cookie);
    let good = put("lesson", "good", json!({"status":"done"}), NOW);
    let sized = |bytes: usize| json!({"t":"x".repeat(bytes - 8)});
    let mut unknown = good.clone();
    unknown["kind"] = json!("board");
    let mut no_time = good.clone();
    no_time["updatedAt"] = json!("yesterday");
    let mut no_value = good.clone();
    no_value["value"] = Value::Null;
    for bad in [
        unknown,
        no_time,
        no_value,
        put("lesson", "", json!({}), NOW),
        put("lesson", "two words", json!({}), NOW),
        put("lesson", &"k".repeat(161), json!({}), NOW),
        put("answer", "a", sized(1025), NOW),
        put("card", "c", sized(4097), NOW),
        put("card", "c", json!({"n":1e200}), NOW),
        put("card", "c", json!([1]), NOW),
    ] {
        let problem = device.send(&f, &[good.clone(), bad], 400).await;
        assert_eq!(problem["code"], "request.invalid");
    }
    let named = device
        .send(&f, &[good.clone(), put("card", "c", sized(4097), NOW)], 400)
        .await;
    assert!(named["detail"].as_str().unwrap().contains("items[1]"));
    let many: Vec<Value> = (0..501)
        .map(|n| put("answer", &format!("a{n}"), json!({}), NOW))
        .collect();
    device.send(&f, &many, 400).await;
    let heavy: Vec<Value> = (0..70)
        .map(|n| put("note", &format!("n{n}"), sized(4096), NOW))
        .collect();
    let large = device.send(&f, &heavy, 413).await;
    assert_eq!(large["code"], "request.too_large");
    for cursor in ["", "12", "not a cursor"] {
        let mut device = Device::new(&cookie);
        device.cursor = Some(cursor.into());
        device.send(&f, &[], 400).await;
    }
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM study_items")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(stored, 0);
    device
        .send(
            &f,
            &[
                put("answer", "a", sized(1024), NOW),
                put("card", "c", sized(4096), NOW),
            ],
            200,
        )
        .await;
    device.send(&f, &many[..498], 200).await;

    // 50,000 live items: 500 are here, the others come from SQL.
    sqlx::query("INSERT INTO study_items(user_id,kind,key,value,value_bytes,updated_at,value_hash,rev,changed_at) SELECT $1,'round','r'||n,'{}',2,$2,$3,1000+n,$2 FROM generate_series(1,49499) n")
        .bind(user)
        .bind(f.clock.now())
        .bind(vec![0_u8; 32])
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE study_state SET rev=1000+49499,live=49999,bytes=bytes+2*49499 WHERE user_id=$1",
    )
    .bind(user)
    .execute(&f.pool)
    .await
    .unwrap();
    let new = |key: &str| put("note", key, json!({"text":"x"}), NOW);
    let full = device.send(&f, &[new("x1"), new("x2")], 409).await;
    assert_eq!(full["code"], "study.full");
    assert!(full["detail"].as_str().unwrap().contains("50,000"));
    assert_eq!(rows(&f, user).await, 49_999, "nothing is stored");
    device.send(&f, &[new("x1")], 200).await;
    device.send(&f, &[new("x2")], 409).await;
    // A full account can still read, change, and delete to make space.
    device
        .send(&f, &[put("note", "x1", json!({"text":"z"}), NOW)], 200)
        .await;
    device
        .send(&f, &[gone("answer", "a", NOW), new("x2")], 200)
        .await;

    // Deleted items also have a limit, so that new keys cannot fill the disk.
    sqlx::query(
        "UPDATE study_items SET value=NULL,value_bytes=0 WHERE user_id=$1 AND kind='round'",
    )
    .bind(user)
    .execute(&f.pool)
    .await
    .unwrap();
    let deletions = |from: usize, to: usize| -> Vec<Value> {
        (from..to)
            .map(|n| gone("card", &format!("d{n}"), NOW))
            .collect()
    };
    device.send(&f, &deletions(0, 500), 200).await;
    let full = device.send(&f, &deletions(500, 501), 409).await;
    assert_eq!(full["code"], "study.full");
    f.close().await;
}

#[tokio::test]
async fn study_data_has_a_total_size_limit() {
    const LIMIT: i64 = 20 * 1024 * 1024;
    let f = Fixture::new().await;
    let (user, cookie) = player(&f, "study-size").await;
    let mut device = Device::new(&cookie);
    let sized = |key: &str, bytes: usize, time: i64| {
        put("note", key, json!({"t":"x".repeat(bytes - 8)}), time)
    };
    device.sync(&f, &[sized("first", 4096, NOW - 9)]).await;
    // Notes of the largest size up to one below the limit.
    sqlx::query("INSERT INTO study_items(user_id,kind,key,value,value_bytes,updated_at,value_hash,rev,changed_at) SELECT $1,'note','n'||n,jsonb_build_object('t',repeat('x',4088)),4096,$2,$3,1000+n,$2 FROM generate_series(1,5118) n")
        .bind(user)
        .bind(f.clock.now())
        .bind(vec![0_u8; 32])
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE study_state SET rev=1000+5118,live=5119,bytes=4096*5119 WHERE user_id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    let full = device
        .send(&f, &[sized("a", 4096, NOW), sized("b", 9, NOW)], 409)
        .await;
    assert_eq!(full["code"], "study.full");
    assert!(full["detail"].as_str().unwrap().contains("20 MB"));
    assert_eq!(rows(&f, user).await, 5_119, "nothing is stored");
    device.send(&f, &[sized("a", 4096, NOW - 8)], 200).await;
    assert_eq!(totals_are_right(&f, user).await, LIMIT);
    device.send(&f, &[sized("b", 9, NOW)], 409).await;
    // A full account can read, change an item in the same size, and make space.
    let mut same = sized("a", 4096, NOW - 7);
    same["value"]["t"] = json!("y".repeat(4088));
    device.send(&f, &[same], 200).await;
    device
        .send(&f, &[sized("a", 4087, NOW - 6), sized("b", 9, NOW)], 200)
        .await;
    assert_eq!(totals_are_right(&f, user).await, LIMIT);
    device.send(&f, &[gone("note", "first", NOW)], 200).await;
    assert_eq!(totals_are_right(&f, user).await, LIMIT - 4096);
    device.sync(&f, &[sized("c", 4096, NOW)]).await;
    assert_eq!(device.items.len(), 5_122);
    assert_status(
        f.request("DELETE", PATH, Some(&cookie))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    assert_eq!(totals_are_right(&f, user).await, 0);
    f.close().await;
}

#[tokio::test]
async fn each_order_of_delivery_ends_with_the_same_study_data() {
    let f = Fixture::new().await;
    // Few keys and few times: many changes meet, and many have the same time.
    let changes: Vec<Value> = (0..60_i64)
        .map(|n| {
            let (key, time) = (format!("k{}", n % 7), NOW - (n * 5) % 4);
            if n % 5 == 0 {
                gone("card", &key, time)
            } else {
                put("card", &key, json!({"n":n}), time)
            }
        })
        .collect();
    let mut results = Vec::new();
    // Each step has no common factor with 60, so each order is a full permutation.
    for (account, step) in [1, 7, 11, 13, 17, 23, 29, 59].into_iter().enumerate() {
        let (_, cookie) = player(&f, &format!("study-order-{account}")).await;
        let mut devices = [Device::new(&cookie), Device::new(&cookie)];
        let order: Vec<Value> = (0..60)
            .map(|n| changes[(n * step + account) % 60].clone())
            .collect();
        for (turn, batch) in order.chunks(1 + account * 3).enumerate() {
            devices[turn % 2].sync(&f, batch).await;
        }
        let [mut a, mut b] = devices;
        a.sync(&f, &[]).await;
        b.sync(&f, &[]).await;
        assert_eq!(a.items, b.items);
        assert_eq!(a.items.len(), 7);
        results.push(a.items);
    }
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
    f.close().await;
}

#[tokio::test]
async fn a_cursor_misses_no_change_while_other_devices_write() {
    let f = Fixture::new().await;
    let (user, cookie) = player(&f, "study-busy").await;
    let writers = async {
        let writer = |device: i64| {
            let (f, cookie) = (&f, &cookie);
            async move {
                let device_state = Device::new(cookie);
                for round in 0..15_i64 {
                    let items: Vec<Value> = (0..60_i64)
                        .map(|n| {
                            let key = format!("k{}", (device * 401 + round * 97 + n) % 1_500);
                            let time = NOW - (round * 31 + device * 7 + n) % 500;
                            if (n + round) % 9 == 0 {
                                gone("answer", &key, time)
                            } else {
                                put("answer", &key, json!({"d":device,"r":round}), time)
                            }
                        })
                        .collect();
                    device_state.send(f, &items, 200).await;
                }
            }
        };
        tokio::join!(
            writer(0),
            writer(1),
            writer(2),
            writer(3),
            writer(4),
            writer(5)
        );
    };
    let mut reader = Device::new(&cookie);
    let mut during = 0;
    {
        tokio::pin!(writers);
        loop {
            tokio::select! {
                () = &mut writers => break,
                // The pause keeps the test inside the request limit of one IP address.
                () = async {
                    reader.step(&f, &[]).await;
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                } => during += 1,
            }
        }
    }
    assert!(
        during > 5,
        "the reader ran {during} times during the writes"
    );
    reader.sync(&f, &[]).await;
    // A new device reads everything in pages.
    let mut fresh = Device::new(&cookie);
    let mut pages = 1;
    while fresh.step(&f, &[]).await {
        pages += 1;
    }
    assert_eq!(fresh.items.len() as i64, rows(&f, user).await);
    assert_eq!(pages, fresh.items.len().div_ceil(500));
    assert!(pages >= 2);
    assert_eq!(reader.items, fresh.items);
    totals_are_right(&f, user).await;
    f.close().await;
}

#[tokio::test]
async fn delete_all_and_old_cursors_start_a_device_again() {
    let f = Fixture::new().await;
    let (user, cookie) = player(&f, "study-wipe").await;
    let (mut a, mut b) = (Device::new(&cookie), Device::new(&cookie));
    let note = |key: &str, time: i64| put("note", key, json!({"text":key}), time);
    a.sync(&f, &[note("n1", NOW - 10), note("n2", NOW - 10)])
        .await;
    b.sync(&f, &[]).await;
    f.clock.advance(10);
    // The second request has nothing left to delete. It gives the same answer.
    for _ in 0..2 {
        assert_status(
            f.request("DELETE", PATH, Some(&cookie))
                .send()
                .await
                .unwrap(),
            204,
        )
        .await;
        assert_eq!(rows(&f, user).await, 0);
    }
    let old = b.send(&f, &[note("n3", NOW + 5_000)], 409).await;
    assert_eq!(old["code"], "study.cursor_expired");
    assert_eq!(rows(&f, user).await, 0, "a refused request stores nothing");
    // Without a cursor: an older change stays deleted, a later one is new.
    b = Device::new(&cookie);
    b.sync(&f, &[note("n3", NOW + 5_000)]).await;
    assert_eq!(b.get("note", "n3")["deleted"], true);
    assert_eq!(rows(&f, user).await, 0);
    f.clock.advance(10);
    b.sync(&f, &[note("n4", NOW + 15_000)]).await;
    assert_eq!(b.get("note", "n4")["deleted"], false);
    a = Device::new(&cookie);
    a.sync(&f, &[]).await;
    assert_eq!(a.items.len(), 1);

    // A cursor lives 89 days. The retention job then removes the deletions.
    a.sync(&f, &[gone("note", "n4", NOW + 20_000)]).await;
    f.clock.advance(89 * 86_400);
    touch(&f).await;
    assert!(!a.step(&f, &[]).await);
    f.clock.advance(1);
    assert_eq!(b.send(&f, &[], 409).await["code"], "study.cursor_expired");
    f.clock.advance(86_400);
    touch(&f).await;
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    worker.schedule_privacy_retention().await.unwrap();
    while worker.run_once().await.unwrap() {}
    assert_eq!(rows(&f, user).await, 0);
    assert!(!a.step(&f, &[]).await, "a current device goes on");
    f.close().await;
}
