use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message as Ws;
use yrs::{
    Map, MapPrelim, ReadTxn, StateVector, Transact,
    sync::{Message, SyncMessage},
    updates::encoder::Encode,
};
async fn ack(socket: &mut super::sync_http::Socket) -> Vec<u8> {
    loop {
        let message = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Ws::Binary(bytes) = message
            && bytes[0] == 7
        {
            return bytes.to_vec();
        }
    }
}
async fn barrier(socket: &mut super::sync_http::Socket, id: u32) {
    let mut bytes = vec![6];
    bytes.extend_from_slice(&id.to_be_bytes());
    socket.send(Ws::Binary(bytes.into())).await.unwrap();
}
#[tokio::test]
async fn flush_waits_for_storage_rejects_causal_gaps_and_never_reuses_an_old_ack() {
    let f = Fixture::new().await;
    let cookie = f.signin("flush@example.test").await;
    let board=assert_status(f.request("POST","/v1/boards",Some(&cookie)).json(&json!({"title":"Flush test","kind":"sandbox","snapshot":{"parts":[],"zones":[],"connections":[]}})).send().await.unwrap(),201).await;
    let id = board["id"].as_str().unwrap();
    let token = super::sync_http::token(&f, &cookie, id).await;
    let (mut socket, doc) = super::sync_http::connect(&token).await;
    super::sync_http::edit(&mut socket, &doc, "title", "Stored before ack").await;
    barrier(&mut socket, 42).await;
    assert_eq!(ack(&mut socket).await, [7, 0, 0, 0, 42, 0]);
    let title: String = sqlx::query_scalar("SELECT title FROM boards WHERE id=$1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(title, "Stored before ack");
    // Send a later update without its required earlier update.
    let gap =
        doc.get_or_insert_map("meta")
            .insert(&mut doc.transact_mut(), "gap", MapPrelim::default());
    let vector = doc.transact().state_vector();
    gap.insert(&mut doc.transact_mut(), "secondGap", "two");
    let later = doc.transact().encode_state_as_update_v1(&vector);
    socket
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(later)).encode_v1().into(),
        ))
        .await
        .unwrap();
    barrier(&mut socket, 43).await;
    assert_eq!(ack(&mut socket).await, [7, 0, 0, 0, 43, 1]);
    socket.close(None).await.unwrap();
    let token = super::sync_http::token(&f, &cookie, id).await;
    let (mut reconnect, _) = super::sync_http::connect(&token).await;
    let full = doc
        .transact()
        .encode_state_as_update_v1(&StateVector::default());
    reconnect
        .send(Ws::Binary(
            Message::Sync(SyncMessage::Update(full)).encode_v1().into(),
        ))
        .await
        .unwrap();
    barrier(&mut reconnect, 44).await;
    assert_eq!(ack(&mut reconnect).await, [7, 0, 0, 0, 44, 0]);
    let durable = f
        .state
        .sync
        .as_ref()
        .unwrap()
        .export_document(id)
        .await
        .unwrap();
    let durable = cogore_sync::document::decode(&durable).unwrap();
    let yrs::Out::YMap(gap) = durable
        .get_or_insert_map("meta")
        .get(&durable.transact(), "gap")
        .unwrap()
    else {
        panic!("The missing map was not stored")
    };
    assert_eq!(
        gap.get(&durable.transact(), "secondGap")
            .unwrap()
            .to_string(&durable.transact()),
        "two"
    );
    assert_eq!(
        f.request("POST", "/v1/auth/logout", Some(&cookie))
            .send()
            .await
            .unwrap()
            .status(),
        204
    );
    barrier(&mut reconnect, 45).await;
    loop {
        let message = tokio::time::timeout(std::time::Duration::from_secs(5), reconnect.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        match message {
            Ws::Close(_) => break,
            Ws::Binary(bytes) => assert_ne!(bytes.first(), Some(&7)),
            _ => {}
        }
    }
    f.close().await;
}
