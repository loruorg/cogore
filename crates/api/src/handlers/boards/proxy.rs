//! Forward one authenticated sync connection to its document owner.
use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::{self, client::IntoClientRequest};

const HOP: &str = "x-cogore-sync-hop";
fn proof(token: &str, epoch: uuid::Uuid) -> String {
    format!("{epoch}:{token}")
}

pub async fn check_hop(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    token: &str,
    doc: &str,
) -> Result<bool, Failure> {
    let Some(value) = headers.get(HOP) else {
        return Ok(false);
    };
    let value = value
        .to_str()
        .map_err(|_| Failure::new(ApiError::Forbidden, id))?;
    let (epoch, mac) = value
        .split_once('.')
        .ok_or_else(|| Failure::new(ApiError::Forbidden, id))?;
    let epoch = uuid::Uuid::parse_str(epoch).map_err(|_| Failure::new(ApiError::Forbidden, id))?;
    let mac = URL_SAFE_NO_PAD
        .decode(mac)
        .map_err(|_| Failure::new(ApiError::Forbidden, id))?;
    if headers.get_all(HOP).iter().count() != 1
        || !cogore_auth::crypto::verify_mac(
            key(state, id)?,
            b"cogore.sync.proxy.v1:",
            proof(token, epoch).as_bytes(),
            &mac,
        )
    {
        return Err(Failure::new(ApiError::Forbidden, id));
    }
    service(state, id)?
        .accept_proxy(doc, epoch)
        .await
        .map_err(|error| fail(error, id))?;
    Ok(true)
}

pub async fn forward(
    state: &AppState,
    id: &RequestId,
    owner: cogore_sync::affinity::Owner,
    doc: &str,
    token: &str,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    let url = owner
        .url
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    // The Redis record cannot expand this operator-owned allowlist.
    if !state.config.sync_internal_peers.contains(&url) {
        return Err(Failure::new(ApiError::NotReady, id));
    }
    let mut request = format!("{url}/v1/sync/{doc}")
        .into_client_request()
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    request.headers_mut().insert(
        "sec-websocket-protocol",
        format!("cogore.v1, {token}")
            .parse()
            .map_err(|_| Failure::new(ApiError::Forbidden, id))?,
    );
    request.headers_mut().insert(
        "origin",
        state
            .config
            .public_site_url
            .trim_end_matches('/')
            .parse()
            .map_err(|_| Failure::new(ApiError::NotConfigured, id))?,
    );
    let mac = cogore_auth::crypto::mac(
        key(state, id)?,
        b"cogore.sync.proxy.v1:",
        proof(token, owner.epoch).as_bytes(),
    );
    request.headers_mut().insert(
        HOP,
        format!("{}.{}", owner.epoch, URL_SAFE_NO_PAD.encode(mac))
            .parse()
            .map_err(|_| Failure::new(ApiError::Internal, id))?,
    );
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(cogore_sync::MAX_DOCUMENT_BYTES + 16))
        .max_frame_size(Some(cogore_sync::MAX_DOCUMENT_BYTES + 16));
    let (mut upstream, _) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio_tungstenite::connect_async_with_config(request, Some(config), true),
    )
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, id))?
    .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    Ok(upgrade.max_message_size(cogore_sync::MAX_UPDATE_BYTES+16).max_frame_size(cogore_sync::MAX_UPDATE_BYTES+16).on_upgrade(move |mut client| async move {
        loop {
            tokio::select! {
                message=client.recv()=>match message {
                    Some(Ok(Message::Binary(bytes)))=>if upstream.send(tungstenite::Message::Binary(bytes)).await.is_err(){break},
                    Some(Ok(Message::Ping(bytes)))=>if client.send(Message::Pong(bytes)).await.is_err(){break},
                    Some(Ok(Message::Pong(_)))=>{},
                    _=>break,
                },
                message=upstream.next()=>match message {
                    Some(Ok(tungstenite::Message::Binary(bytes)))=>if client.send(Message::Binary(bytes)).await.is_err(){break},
                    Some(Ok(tungstenite::Message::Close(frame)))=>{let frame=frame.map(|frame|CloseFrame{code:frame.code.into(),reason:frame.reason.to_string().into()});let _=client.send(Message::Close(frame)).await;break},
                    Some(Ok(tungstenite::Message::Ping(bytes)))=>if upstream.send(tungstenite::Message::Pong(bytes)).await.is_err(){break},
                    Some(Ok(tungstenite::Message::Pong(_)))=>{},
                    _=>{let _=client.send(Message::Close(Some(CloseFrame{code:1012,reason:"Document owner is not available. Reconnect.".into()}))).await;break},
                }
            }
        }
        let _=upstream.close(None).await;
    }).into_response())
}
