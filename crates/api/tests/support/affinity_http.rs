use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message as Ws;

fn title(doc: &yrs::Doc) -> String {
    cogore_sync::document::title(doc).unwrap()
}
async fn barrier(socket: &mut super::sync_http::Socket, id: u32) {
    let mut bytes = vec![6];
    bytes.extend_from_slice(&id.to_be_bytes());
    socket.send(Ws::Binary(bytes.into())).await.unwrap();
    loop {
        let event = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Ws::Binary(bytes) = event
            && bytes.first() == Some(&7)
        {
            assert_eq!(bytes.as_ref(), [7, 0, 0, 0, id as u8, 0]);
            break;
        }
    }
}
#[tokio::test]
async fn affinity_proxies_fences_old_writes_and_recovers_after_lease_loss() {
    let f = Fixture::new().await;
    let cookie = f.signin("affinity@example.test").await;
    let board=assert_status(f.request("POST","/v1/boards",Some(&cookie)).json(&json!({"title":"Replica board","kind":"sandbox","snapshot":{"parts":[],"zones":[],"connections":[]}})).send().await.unwrap(),201).await;
    let id = board["id"].as_str().unwrap();
    let a = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let b = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let peers = vec![
        format!("ws://{}", a.local_addr().unwrap()),
        format!("ws://{}", b.local_addr().unwrap()),
    ];
    let mut states = Vec::new();
    let mut servers = Vec::new();
    for (i, listener) in [a, b].into_iter().enumerate() {
        let mut config = (*f.state.config).clone();
        config.sync_internal_url = Some(peers[i].clone());
        config.sync_internal_peers = peers.clone();
        let state = cogore_api::AppState::connect(config, f.clock.clone())
            .await
            .unwrap();
        states.push(state.clone());
        servers.push(tokio::spawn(async move {
            axum::serve(
                listener,
                cogore_api::app_with_state(state)
                    .unwrap()
                    .into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        }));
    }
    let mut token = super::sync_http::token(&f, &cookie, id).await;
    token["url"] = json!(format!("{}/v1/sync/{id}", peers[0]));
    let (mut local, local_doc) = super::sync_http::connect(&token).await;
    token["url"] = json!(format!("{}/v1/sync/{id}", peers[1]));
    let (mut proxy, proxy_doc) = super::sync_http::connect(&token).await;
    super::sync_http::edit(&mut proxy, &proxy_doc, "title", "Stored through replica B").await;
    barrier(&mut proxy, 1).await;
    for _ in 0..10 {
        if title(&local_doc) == "Stored through replica B" {
            break;
        }
        assert!(super::sync_http::read(&mut local, &local_doc).await)
    }
    assert_eq!(title(&local_doc), "Stored through replica B");
    let mut redis = f.state.redis.clone().unwrap();
    let key = format!("{}:ydoc:owner:{id}", f.database);
    let ttl: i64 = redis::cmd("TTL")
        .arg(&key)
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!((25..=30).contains(&ttl));
    let value: String = redis::cmd("GET")
        .arg(&key)
        .query_async(&mut redis)
        .await
        .unwrap();
    let owner: cogore_sync::affinity::Owner = serde_json::from_str(&value).unwrap();
    assert_eq!(owner.url, Some(peers[0].clone()));
    let original: String = sqlx::query_scalar("SELECT r2_key FROM boards WHERE id=$1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    // A delayed old owner cannot replace the snapshot or append a proof after the SQL fence moves.
    sqlx::query("UPDATE boards SET sync_epoch=$2 WHERE id=$1")
        .bind(id)
        .bind(Uuid::now_v7())
        .execute(&f.pool)
        .await
        .unwrap();
    assert!(
        states[0]
            .sync
            .as_ref()
            .unwrap()
            .snapshot_for_test(id)
            .await
            .is_err()
    );
    let after: String = sqlx::query_scalar("SELECT r2_key FROM boards WHERE id=$1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(after, original);
    let claims = cogore_sync::token::verify(
        token["token"].as_str().unwrap(),
        f.state
            .config
            .doc_token_key
            .as_ref()
            .unwrap()
            .expose()
            .as_bytes(),
        f.clock.now().unix_timestamp(),
    )
    .unwrap();
    assert!(matches!(
        cogore_sync::duel::record_fenced(
            &f.pool,
            f.clock.as_ref(),
            id,
            claims.user_id,
            &[],
            &local_doc,
            &local_doc,
            Some(owner.epoch)
        )
        .await,
        Err(cogore_sync::Error::Ownership)
    ));
    sqlx::query("UPDATE boards SET sync_epoch=$2 WHERE id=$1")
        .bind(id)
        .bind(owner.epoch)
        .execute(&f.pool)
        .await
        .unwrap();
    // Expire the real key; do not use a new namespace or a mocked owner.
    let _: i64 = redis::cmd("PEXPIRE")
        .arg(&key)
        .arg(1)
        .query_async(&mut redis)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let (mut recovered, recovered_doc) = super::sync_http::connect(&token).await;
    assert_eq!(title(&recovered_doc), "Stored through replica B");
    super::sync_http::edit(&mut recovered, &recovered_doc, "title", "New owner B").await;
    barrier(&mut recovered, 2).await;
    let current: String = redis::cmd("GET")
        .arg(&key)
        .query_async(&mut redis)
        .await
        .unwrap();
    let current: cogore_sync::affinity::Owner = serde_json::from_str(&current).unwrap();
    assert_eq!(current.url, Some(peers[1].clone()));
    assert_ne!(current.epoch, owner.epoch);
    // The old connection can never return a stored barrier acknowledgement after lease loss.
    let _ = proxy.send(Ws::Binary(vec![6, 0, 0, 0, 3].into())).await;
    loop {
        let event = tokio::time::timeout(std::time::Duration::from_secs(3), proxy.next())
            .await
            .unwrap();
        match event {
            Some(Ok(Ws::Close(_))) | None | Some(Err(_)) => break,
            Some(Ok(Ws::Binary(bytes))) => assert_ne!(bytes.as_ref(), [7, 0, 0, 0, 3, 0]),
            _ => {}
        }
    }
    token["url"] = json!(format!("{}/v1/sync/{id}", peers[0]));
    let (mut back, back_doc) = super::sync_http::connect(&token).await;
    assert_eq!(title(&back_doc), "New owner B");
    barrier(&mut back, 4).await;
    // Export through a replica without the actor reads a coherent snapshot plus durable stream.
    let exported = states[0]
        .sync
        .as_ref()
        .unwrap()
        .export_document(id)
        .await
        .unwrap();
    assert_eq!(
        title(&cogore_sync::document::decode(&exported).unwrap()),
        "New owner B"
    );
    for state in states {
        state.sync.as_ref().unwrap().crash_for_test().await;
        state.pool.unwrap().close().await
    }
    for server in servers {
        server.abort()
    }
    f.close().await;
}
