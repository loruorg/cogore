use crate::{
    Error, MAX_DOCUMENT_BYTES, MAX_UPDATE_BYTES,
    affinity::{Affinity, Owner},
    document,
    token::{Claims, Role},
};
use cogore_common::clock::Clock;
use object_store::{ObjectStoreExt, path::Path};
use sqlx::Row;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, mpsc, oneshot};
use uuid::Uuid;
use yrs::{
    ClientID, Doc, ReadTxn, Transact, Update,
    encoding::read::Cursor,
    sync::{Awareness, Message, SyncMessage, protocol::MessageReader},
    updates::{
        decoder::{Decode, DecoderV1},
        encoder::Encode,
    },
};

#[derive(Debug)]
pub enum Event {
    Binary(Vec<u8>),
    Close(u16, &'static str),
}
pub enum Route {
    Local(Connection),
    Remote(Owner),
}

pub struct Connection {
    pub id: Uuid,
    pub events: mpsc::Receiver<Event>,
    sender: mpsc::Sender<Command>,
}
impl Connection {
    pub async fn send(&self, bytes: Vec<u8>) -> Result<(), Error> {
        self.sender
            .send(Command::Message(self.id, bytes, Instant::now()))
            .await
            .map_err(|_| Error::Storage)
    }
    pub async fn leave(&self) {
        let _ = self.sender.send(Command::Leave(self.id)).await;
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.sender.try_send(Command::Leave(self.id));
    }
}
enum Command {
    Join(
        Claims,
        mpsc::Sender<Event>,
        oneshot::Sender<Result<Uuid, Error>>,
    ),
    Message(Uuid, Vec<u8>, Instant),
    Leave(Uuid),
    Export(oneshot::Sender<Vec<u8>>),
    Stop(oneshot::Sender<()>),
    RoomEvent(serde_json::Value),
    RoomNotification(Uuid),
    #[cfg(feature = "test-support")]
    Snapshot(oneshot::Sender<Result<(), Error>>),
}
#[derive(Clone)]
pub struct Service {
    inner: Arc<Inner>,
}
struct Inner {
    pool: sqlx::PgPool,
    redis: cogore_common::redis_conn::Redis,
    store: Arc<object_store::aws::AmazonS3>,
    clock: Arc<dyn Clock>,
    namespace: String,
    actors: Mutex<HashMap<String, ActorHandle>>,
    opening: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    affinity: Affinity,
    room_handler: tokio::sync::RwLock<Option<Arc<dyn crate::room::RoomHandler>>>,
}
struct ActorHandle {
    sender: mpsc::Sender<Command>,
    #[allow(dead_code)]
    abort: tokio::task::AbortHandle,
}
struct Peer {
    claims: Claims,
    sender: mpsc::Sender<Event>,
    rate: MessageRate,
    awareness: HashSet<ClientID>,
    causal_gap: bool,
}
/// The receive time is captured before the bounded actor queue can wait.
/// Storage latency must not reset a burst's budget while it is processed.
struct MessageRate {
    window: Instant,
    count: u32,
}
impl MessageRate {
    fn new(window: Instant) -> Self {
        Self { window, count: 0 }
    }
    fn add(&mut self, received: Instant, count: u32) -> Result<(), Error> {
        if received.saturating_duration_since(self.window) >= Duration::from_secs(1) {
            self.window = received;
            self.count = 0;
        }
        self.count = self.count.saturating_add(count);
        if self.count > 50 {
            Err(Error::Limit)
        } else {
            Ok(())
        }
    }
}
struct Actor {
    service: Service,
    id: String,
    awareness: Awareness,
    peers: HashMap<Uuid, Peer>,
    updates: u32,
    last_change: Instant,
    last_peer: Instant,
    max_peers: usize,
    is_room: bool,
    room_notification_cursor: Option<crate::room_notifications::Cursor>,
    metadata_dirty: bool,
    owner: Owner,
    last_renew: Instant,
}
impl Service {
    pub fn new(
        pool: sqlx::PgPool,
        redis: cogore_common::redis_conn::Redis,
        store: Arc<object_store::aws::AmazonS3>,
        clock: Arc<dyn Clock>,
        namespace: String,
        url: Option<String>,
        peers: Vec<String>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                affinity: Affinity {
                    instance: Uuid::now_v7(),
                    url,
                    peers,
                    namespace: namespace.clone(),
                    redis: redis.clone(),
                },
                opening: Mutex::new(HashMap::new()),
                pool,
                redis,
                store,
                clock,
                namespace,
                actors: Mutex::new(HashMap::new()),
                room_handler: tokio::sync::RwLock::new(None),
            }),
        }
    }
    pub async fn accept_proxy(&self, doc: &str, epoch: Uuid) -> Result<(), Error> {
        let value: Option<String> = redis::cmd("GET")
            .arg(self.inner.affinity.key(doc))
            .query_async(&mut self.inner.redis.clone())
            .await
            .map_err(|_| Error::Storage)?;
        let owner: Owner =
            serde_json::from_str(&value.ok_or(Error::Ownership)?).map_err(|_| Error::Storage)?;
        if owner.instance != self.inner.affinity.instance || owner.epoch != epoch {
            return Err(Error::Ownership);
        }
        Ok(())
    }
    pub async fn set_room_handler(&self, handler: Arc<dyn crate::room::RoomHandler>) {
        *self.inner.room_handler.write().await = Some(handler);
    }
    pub async fn room_event(&self, doc: &str, event: serde_json::Value) -> Result<(), Error> {
        let sender = self
            .inner
            .actors
            .lock()
            .await
            .get(doc)
            .map(|actor| actor.sender.clone());
        if let Some(sender) = sender {
            sender
                .send(Command::RoomEvent(event))
                .await
                .map_err(|_| Error::Storage)?;
        }
        Ok(())
    }
    /// Queue a local invalidation. Resolve SQL only when the actor consumes it.
    pub async fn room_notification(&self, doc: &str, message: Uuid) -> Result<(), Error> {
        let sender = self
            .inner
            .actors
            .lock()
            .await
            .get(doc)
            .map(|actor| actor.sender.clone());
        if let Some(sender) = sender {
            sender
                .send(Command::RoomNotification(message))
                .await
                .map_err(|_| Error::Storage)?;
        }
        Ok(())
    }
    #[cfg(feature = "test-support")]
    pub async fn snapshot_for_test(&self, doc: &str) -> Result<(), Error> {
        let sender = self
            .inner
            .actors
            .lock()
            .await
            .get(doc)
            .ok_or(Error::Missing)?
            .sender
            .clone();
        let (tx, rx) = oneshot::channel();
        sender
            .send(Command::Snapshot(tx))
            .await
            .map_err(|_| Error::Storage)?;
        rx.await.map_err(|_| Error::Storage)?
    }
    /// Drop in-memory actors without a snapshot. This is a local failure test interface.
    #[cfg(feature = "test-support")]
    pub async fn crash_for_test(&self) {
        let mut actors = self.inner.actors.lock().await;
        for (_, handle) in actors.drain() {
            handle.abort.abort();
        }
    }
    fn stream(&self, id: &str) -> String {
        format!("{}:ydoc:log:{id}", self.inner.namespace)
    }
    pub async fn role(&self, doc: &str, user: Uuid, session: Uuid) -> Result<Role, Error> {
        let role:Option<String>=sqlx::query_scalar("SELECT CASE WHEN b.kind='duel' AND EXISTS(SELECT 1 FROM duel_players dp JOIN duels d ON d.id=dp.duel_id WHERE dp.board_id=b.id AND (d.status<>'building' OR $4<d.started_at OR $4>=d.ends_at)) THEN 'viewer' WHEN b.owner_id=$2 THEN 'editor' ELSE m.role END FROM boards b JOIN users u ON u.id=$2 JOIN sessions s ON s.id=$3 AND s.user_id=u.id LEFT JOIN rooms r ON r.board_id=b.id AND r.closed_at IS NULL LEFT JOIN room_members m ON m.room_id=r.id AND m.user_id=u.id WHERE b.id=$1 AND b.deleted_at IS NULL AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$4) AND s.expires_at>$4 AND s.idle_expires_at>$4 AND (b.owner_id=u.id OR m.user_id=u.id OR EXISTS(SELECT 1 FROM duel_players opponent JOIN duel_players mine ON mine.duel_id=opponent.duel_id AND mine.user_id=u.id JOIN duels d ON d.id=opponent.duel_id WHERE opponent.board_id=b.id AND opponent.user_id<>u.id AND d.mode='chaos' AND d.chaos_started_at IS NOT NULL)) AND NOT EXISTS(SELECT 1 FROM rooms closed WHERE closed.board_id=b.id AND closed.closed_at IS NOT NULL) LIMIT 1")
            .bind(doc).bind(user).bind(session).bind(self.inner.clock.now()).fetch_optional(&self.inner.pool).await.map_err(|_|Error::Storage)?;
        match role.as_deref() {
            Some("owner" | "editor") => Ok(Role::Editor),
            Some("viewer") => Ok(Role::Viewer),
            _ => Err(Error::Permission),
        }
    }
    async fn authorized(&self, claims: &Claims) -> Result<(), Error> {
        if claims.exp <= self.inner.clock.now().unix_timestamp() {
            return Err(Error::Permission);
        }
        let role = self
            .role(&claims.doc_id, claims.user_id, claims.session_id)
            .await?;
        if claims.role == Role::Editor && role != Role::Editor {
            return Err(Error::Permission);
        }
        Ok(())
    }
    pub async fn route(&self, claims: Claims) -> Result<Route, Error> {
        self.authorized(&claims).await?;
        let opening = self
            .inner
            .opening
            .lock()
            .await
            .entry(claims.doc_id.clone())
            .or_default()
            .clone();
        let _opening = opening.lock().await;
        let owner = self.inner.affinity.claim(&claims.doc_id).await?;
        if owner.instance != self.inner.affinity.instance {
            if owner
                .url
                .as_ref()
                .is_none_or(|url| !self.inner.affinity.peers.contains(url))
            {
                return Err(Error::Ownership);
            }
            return Ok(Route::Remote(owner));
        }
        let mut actors = self.inner.actors.lock().await;
        actors.retain(|_, handle| !handle.sender.is_closed());
        let sender = if let Some(sender) = actors.get(&claims.doc_id) {
            sender.sender.clone()
        } else {
            drop(actors);
            // A new owner changes the SQL fence before it reads durable state.
            let changed =
                sqlx::query("UPDATE boards SET sync_epoch=$2 WHERE id=$1 AND deleted_at IS NULL")
                    .bind(&claims.doc_id)
                    .bind(owner.epoch)
                    .execute(&self.inner.pool)
                    .await
                    .map_err(|_| Error::Storage)?;
            if changed.rows_affected() != 1 {
                self.inner.affinity.release(&claims.doc_id, &owner).await?;
                return Err(Error::Missing);
            }
            let doc = match self.load(&claims.doc_id).await {
                Ok(doc) => doc,
                Err(error) => {
                    let _ = self.inner.affinity.release(&claims.doc_id, &owner).await;
                    return Err(error);
                }
            };
            self.inner
                .affinity
                .check(&claims.doc_id, &owner, true)
                .await?;
            let (tx, rx) = mpsc::channel(256);
            let max_peers: Option<i16> = sqlx::query_scalar(
                "SELECT max_members FROM rooms WHERE board_id=$1 AND closed_at IS NULL LIMIT 1",
            )
            .bind(&claims.doc_id)
            .fetch_optional(&self.inner.pool)
            .await
            .map_err(|_| Error::Storage)?;
            let actor = Actor {
                room_notification_cursor: if max_peers.is_some() {
                    Some(
                        crate::room_notifications::open(
                            &mut self.inner.redis.clone(),
                            &self.inner.namespace,
                            &claims.doc_id,
                        )
                        .await?,
                    )
                } else {
                    None
                },
                owner,
                last_renew: Instant::now(),
                max_peers: max_peers.unwrap_or(64) as usize,
                is_room: max_peers.is_some(),
                // Redis can contain a title accepted before an interrupted SQL write.
                metadata_dirty: true,
                service: self.clone(),
                id: claims.doc_id.clone(),
                awareness: Awareness::new(doc),
                peers: HashMap::new(),
                updates: 0,
                last_change: Instant::now(),
                last_peer: Instant::now(),
            };
            let task = tokio::spawn(actor.run(rx));
            actors = self.inner.actors.lock().await;
            actors.insert(
                claims.doc_id.clone(),
                ActorHandle {
                    sender: tx.clone(),
                    abort: task.abort_handle(),
                },
            );
            tx
        };
        drop(actors);
        let (events_tx, events) = mpsc::channel(64);
        let (reply, ready) = oneshot::channel();
        sender
            .send(Command::Join(claims, events_tx, reply))
            .await
            .map_err(|_| Error::Storage)?;
        let id = ready.await.map_err(|_| Error::Storage)??;
        Ok(Route::Local(Connection { id, events, sender }))
    }
    pub async fn delete_document(&self, id: &str) -> Result<(), Error> {
        let sender = self
            .inner
            .actors
            .lock()
            .await
            .get(id)
            .map(|handle| handle.sender.clone());
        if let Some(sender) = sender {
            let (reply, ready) = oneshot::channel();
            if sender.send(Command::Stop(reply)).await.is_ok() {
                let _ = ready.await;
            }
        }
        let _: i64 = redis::Script::new(
            "redis.call('SET',KEYS[1],'1','EX',86400);return redis.call('DEL',KEYS[2])",
        )
        .key(format!("{}:ydoc:deleted:{id}", self.inner.namespace))
        .key(self.stream(id))
        .invoke_async(&mut self.inner.redis.clone())
        .await
        .map_err(|_| Error::Storage)?;
        Ok(())
    }
    /// Caller must check the board owner before it exports private data.
    pub async fn export_document(&self, id: &str) -> Result<Vec<u8>, Error> {
        let actors = self.inner.actors.lock().await;
        if let Some(handle) = actors.get(id).filter(|handle| !handle.sender.is_closed()) {
            let sender = handle.sender.clone();
            drop(actors);
            let (reply, ready) = oneshot::channel();
            if sender.send(Command::Export(reply)).await.is_ok()
                && let Ok(bytes) = ready.await
            {
                return Ok(bytes);
            }
            // The actor can lose its lease while an export waits in its queue.
            Ok(document::encode(&self.load(id).await?))
        } else {
            Ok(document::encode(&self.load(id).await?))
        }
    }
    pub async fn initial_snapshot(&self, id: &str, doc: &Doc) -> Result<(String, usize), Error> {
        let bytes = document::encode(doc);
        if bytes.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Limit);
        }
        let key = format!("docs/{id}/{}.bin", Uuid::now_v7());
        // The guard removes an uploaded object if the following board write fails.
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete_unclaimed',$2,$3,$4)")
            .bind(Uuid::now_v7()).bind(serde_json::json!({"bucket":"private","key":key})).bind(self.inner.clock.now()+time::Duration::hours(1)).bind(format!("upload:{key}")).execute(&self.inner.pool).await.map_err(|_|Error::Storage)?;
        let size = bytes.len();
        self.inner
            .store
            .put(&Path::from(key.clone()), bytes.into())
            .await
            .map_err(|_| Error::Storage)?;
        Ok((key, size))
    }
    async fn load(&self, id: &str) -> Result<Doc, Error> {
        if let Some(doc) = crate::duel::load(&self.inner.pool, id).await? {
            return Ok(doc);
        }
        let mut read = self.inner.pool.begin().await.map_err(|_| Error::Storage)?;
        let row =
            sqlx::query("SELECT r2_key FROM boards WHERE id=$1 AND deleted_at IS NULL FOR SHARE")
                .bind(id)
                .fetch_optional(&mut *read)
                .await
                .map_err(|_| Error::Storage)?
                .ok_or(Error::Missing)?;
        let key: String = row.try_get("r2_key").map_err(|_| Error::Missing)?;
        let result = self
            .inner
            .store
            .get(&Path::from(key))
            .await
            .map_err(|_| Error::Storage)?;
        if result.meta.size > MAX_DOCUMENT_BYTES as u64 {
            return Err(Error::Limit);
        }
        let mut doc = document::decode(&result.bytes().await.map_err(|_| Error::Storage)?)?;
        let stream: redis::streams::StreamRangeReply = redis::cmd("XRANGE")
            .arg(self.stream(id))
            .arg("-")
            .arg("+")
            .query_async(&mut self.inner.redis.clone())
            .await
            .map_err(|_| Error::Storage)?;
        for item in stream.ids {
            let update: Vec<u8> = item.get("update").ok_or(Error::Storage)?;
            doc = document::candidate(&doc, &update)?;
        }
        read.commit().await.map_err(|_| Error::Storage)?;
        Ok(doc)
    }
}
impl Actor {
    async fn run(mut self, mut receiver: mpsc::Receiver<Command>) {
        let mut timer = tokio::time::interval(Duration::from_secs(1));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                command=receiver.recv()=>match command {
                    Some(Command::Join(claims,sender,reply))=>{
                        if let Err(error)=self.lease().await {let _=reply.send(Err(error));break}
                        if let Err(error)=self.flush_metadata().await {let _=reply.send(Err(error));continue}
                        if self.peers.len()>=self.max_peers {let _=reply.send(Err(Error::Busy));continue}
                        let id=Uuid::now_v7();
                        let start=Message::Sync(SyncMessage::SyncStep1(self.awareness.doc().transact().state_vector())).encode_v1();
                        let _=sender.try_send(Event::Binary(start));
                        if let Ok(update)=self.awareness.update(){let _=sender.try_send(Event::Binary(Message::Awareness(update).encode_v1()));}
                        self.peers.insert(id,Peer{claims,sender,rate:MessageRate::new(Instant::now()),awareness:HashSet::new(),causal_gap:false});
                        let handler=self.service.inner.room_handler.read().await.clone();
                        if let Some(handler)=handler.filter(|_|self.is_room) && let Ok(Some(event))=handler.state(&self.id).await {self.room_send(Some(id),event);}
                        let _=reply.send(Ok(id));
                    },
                    Some(Command::Message(id,bytes,received))=>{if let Err(error)=self.message(id,&bytes,received).await{let(code,reason)=match error{Error::Storage=>(1011,"Document storage is not available."),Error::Ownership=>(1012,"Document owner changed. Reconnect."),Error::Limit=>(1008,"Document limit reached."),Error::Permission=>(1008,"Document permission expired."),_=>(1008,"Invalid document update.")};self.close(id,code,reason);}},
                    Some(Command::Leave(id))=>self.remove(id),
                    #[cfg(feature="test-support")]
                    Some(Command::Snapshot(reply))=>{let _=reply.send(self.snapshot().await);},
                    Some(Command::RoomEvent(event))=>{if self.lease().await.is_err(){break}self.recheck_peers().await;self.room_send(None,event);},
                    Some(Command::RoomNotification(message))=>{if self.lease().await.is_err(){break}self.recheck_peers().await;if self.resolve_room_notifications(vec![message]).await.is_err(){break}},
                    Some(Command::Export(reply))=>{if self.lease().await.is_err(){break}let _=reply.send(document::encode(self.awareness.doc()));},
                    Some(Command::Stop(reply))=>{let ids:Vec<_>=self.peers.keys().copied().collect();for id in ids{self.close(id,1008,"Document is closed.");}let _=reply.send(());break},None=>break,
                },
                _=timer.tick()=>{
                    if self.lease().await.is_err(){break}
                    if let Err(error)=self.flush_metadata().await {if matches!(error,Error::Missing){break}tracing::warn!("Document metadata write failed; Redis log remains.");continue}
                    self.recheck_peers().await;
                    if self.room_notifications().await.is_err(){break}
                    let handler=self.service.inner.room_handler.read().await.clone();
                    if let Some(handler)=handler.filter(|_|self.is_room) && let Ok(board)=document::simulation_snapshot(self.awareness.doc()) {
                        let users=self.peers.values().map(|peer|peer.claims.user_id).collect();
                        if let Ok(events)=handler.tick(&self.id,users,board).await {for event in events {self.room_send(None,event);}}
                    }
                    if self.updates>0 && (self.updates>=200||self.last_change.elapsed()>=Duration::from_secs(30)||self.peers.is_empty()&&self.last_peer.elapsed()>=Duration::from_secs(60)) {
                        match self.snapshot().await {Err(Error::Missing)=>break,Err(_)=>tracing::warn!("Document snapshot failed; Redis log remains."),Ok(())=>{}}
                    }
                    if self.peers.is_empty()&&self.last_peer.elapsed()>=Duration::from_secs(60)&&self.updates==0{break}
                }
            }
        }
        let ids: Vec<_> = self.peers.keys().copied().collect();
        for id in ids {
            self.close(id, 1012, "Document owner changed. Reconnect.");
        }
        let _ = self
            .service
            .inner
            .affinity
            .release(&self.id, &self.owner)
            .await;
        // No other actor can open until this receiver is closed under the registry lock.
        let mut actors = self.service.inner.actors.lock().await;
        receiver.close();
        actors.remove(&self.id);
    }
    async fn lease(&mut self) -> Result<(), Error> {
        let renew = self.last_renew.elapsed() >= Duration::from_secs(10);
        self.service
            .inner
            .affinity
            .check(&self.id, &self.owner, renew)
            .await?;
        if renew {
            self.last_renew = Instant::now();
        }
        Ok(())
    }
    async fn room_notifications(&mut self) -> Result<(), Error> {
        let Some(cursor) = &self.room_notification_cursor else {
            return Ok(());
        };
        let (next, messages) = crate::room_notifications::read(
            &mut self.service.inner.redis.clone(),
            &self.service.inner.namespace,
            &self.id,
            cursor,
        )
        .await?;
        if !messages.is_empty() {
            self.resolve_room_notifications(messages).await?;
        }
        self.room_notification_cursor = Some(next);
        Ok(())
    }
    async fn resolve_room_notifications(&mut self, messages: Vec<Uuid>) -> Result<(), Error> {
        let handler = self
            .service
            .inner
            .room_handler
            .read()
            .await
            .clone()
            .ok_or(Error::Storage)?;
        let events = handler.notifications(&self.id, messages).await?;
        for event in events {
            self.room_send(None, event);
        }
        Ok(())
    }
    async fn recheck_peers(&mut self) {
        let ids: Vec<_> = self.peers.keys().copied().collect();
        for id in ids {
            let claims = self.peers[&id].claims.clone();
            if self.service.authorized(&claims).await.is_err() {
                self.close(id, 1008, "Document permission expired.");
            }
        }
    }
    fn room_send(&mut self, only: Option<Uuid>, event: serde_json::Value) {
        let Ok(value) = serde_json::to_vec(&event) else {
            return;
        };
        let mut bytes = Vec::with_capacity(value.len() + 1);
        bytes.push(4);
        bytes.extend(value);
        let failed: Vec<_> = self
            .peers
            .iter()
            .filter(|(id, _)| only.is_none_or(|target| target == **id))
            .filter_map(|(id, peer)| {
                peer.sender
                    .try_send(Event::Binary(bytes.clone()))
                    .is_err()
                    .then_some(*id)
            })
            .collect();
        for id in failed {
            self.remove(id);
        }
    }
    fn send(&mut self, id: Uuid, message: Message) {
        if self.peers.get(&id).is_some_and(|p| {
            p.sender
                .try_send(Event::Binary(message.encode_v1()))
                .is_err()
        }) {
            self.remove(id)
        }
    }
    fn broadcast(&mut self, message: Message) {
        let data = message.encode_v1();
        let failed: Vec<_> = self
            .peers
            .iter()
            .filter_map(|(id, p)| {
                p.sender
                    .try_send(Event::Binary(data.clone()))
                    .is_err()
                    .then_some(*id)
            })
            .collect();
        for id in failed {
            self.remove(id)
        }
    }
    fn close(&mut self, id: Uuid, code: u16, reason: &'static str) {
        if let Some(peer) = self.peers.get(&id) {
            let _ = peer.sender.try_send(Event::Close(code, reason));
        }
        self.remove(id)
    }
    fn remove(&mut self, id: Uuid) {
        if let Some(peer) = self.peers.remove(&id) {
            for client in &peer.awareness {
                self.awareness.remove_state(*client);
            }
            if !peer.awareness.is_empty()
                && let Ok(update) = self.awareness.update_with_clients(peer.awareness)
            {
                self.broadcast(Message::Awareness(update));
            }
        }
        if self.peers.is_empty() {
            self.last_peer = Instant::now();
        }
    }
    async fn message(&mut self, id: Uuid, bytes: &[u8], received: Instant) -> Result<(), Error> {
        self.lease().await?;
        if bytes.len() > MAX_UPDATE_BYTES + 16 {
            return Err(Error::Limit);
        }
        let Some(peer) = self.peers.get_mut(&id) else {
            return Ok(());
        };
        peer.rate.add(received, 1)?;
        let claims = peer.claims.clone();
        self.service.authorized(&claims).await?;
        self.flush_metadata().await?;
        if bytes.first() == Some(&crate::flush::REQUEST) {
            if claims.role != Role::Editor {
                return Err(Error::Permission);
            }
            let request = crate::flush::FlushRequest::decode(bytes)?;
            self.lease().await?;
            let peer = self.peers.get(&id).ok_or(Error::Missing)?;
            let result = if peer.causal_gap {
                crate::flush::FlushResult::CausalGap
            } else {
                crate::flush::FlushResult::Stored
            };
            peer.sender
                .try_send(Event::Binary(
                    crate::flush::FlushAck {
                        request_id: request.request_id,
                        result,
                    }
                    .encode(),
                ))
                .map_err(|_| Error::Busy)?;
            return Ok(());
        }
        if bytes.first() == Some(&5) {
            if !self.is_room {
                return Err(Error::Permission);
            }
            if bytes.len() > 16384 {
                return Err(Error::Limit);
            }
            let command: crate::room::RoomCommand =
                serde_json::from_slice(&bytes[1..]).map_err(|_| Error::Invalid)?;
            let handler = self
                .service
                .inner
                .room_handler
                .read()
                .await
                .clone()
                .ok_or(Error::Permission)?;
            let board = document::simulation_snapshot(self.awareness.doc())?;
            let events = handler.command(&claims, command, board).await?;
            for event in events {
                self.room_send(None, event);
            }
            return Ok(());
        }
        let mut decoder = DecoderV1::new(Cursor::new(bytes));
        let messages: Vec<_> = MessageReader::new(&mut decoder)
            .take(9)
            .collect::<Result<_, _>>()
            .map_err(|_| Error::Invalid)?;
        if messages.is_empty() || messages.len() > 8 {
            return Err(Error::Invalid);
        }
        let peer = self.peers.get_mut(&id).ok_or(Error::Missing)?;
        peer.rate
            .add(received, messages.len().saturating_sub(1) as u32)?;
        for message in messages {
            match message {
                Message::Sync(SyncMessage::SyncStep1(vector)) => {
                    let update = self
                        .awareness
                        .doc()
                        .transact()
                        .encode_state_as_update_v1(&vector);
                    self.send(id, Message::Sync(SyncMessage::SyncStep2(update)));
                }
                Message::Sync(SyncMessage::SyncStep2(update) | SyncMessage::Update(update)) => {
                    if claims.role == Role::Viewer {
                        continue;
                    }
                    let next = match document::candidate(self.awareness.doc(), &update) {
                        Ok(next) => next,
                        Err(Error::Causal) => {
                            // A fresh connection is required for a new barrier after a gap.
                            self.peers.get_mut(&id).ok_or(Error::Missing)?.causal_gap = true;
                            let vector = self.awareness.doc().transact().state_vector();
                            self.send(id, Message::Sync(SyncMessage::SyncStep1(vector)));
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                    let title_changed =
                        document::title(&next)? != document::title(self.awareness.doc())?;
                    // Duel proof commits in SQL before its echo. Other boards use Redis.
                    let duel = crate::duel::record_fenced(
                        &self.service.inner.pool,
                        self.service.inner.clock.as_ref(),
                        &self.id,
                        claims.user_id,
                        &update,
                        self.awareness.doc(),
                        &next,
                        Some(self.owner.epoch),
                    )
                    .await?;
                    let appended: Option<String> = if duel {
                        Some(String::new())
                    } else {
                        redis::Script::new("if redis.call('EXISTS',KEYS[1])==1 or redis.call('GET',KEYS[3])~=ARGV[2] then return false end; return redis.call('XADD',KEYS[2],'*','update',ARGV[1])")
                        .key(format!("{}:ydoc:deleted:{}",self.service.inner.namespace,self.id)).key(self.service.stream(&self.id)).key(self.service.inner.affinity.key(&self.id)).arg(&update).arg(self.owner.value()?).invoke_async(&mut self.service.inner.redis.clone()).await.map_err(|_|Error::Storage)?
                    };
                    if appended.is_none() {
                        return Err(Error::Permission);
                    }
                    // Keep the awareness instance. It contains connection-owned presence state.
                    self.awareness
                        .doc()
                        .transact_mut()
                        .apply_update(
                            Update::decode_v2(&document::encode(&next))
                                .map_err(|_| Error::Invalid)?,
                        )
                        .map_err(|_| Error::Invalid)?;
                    self.updates += 1;
                    self.last_change = Instant::now();
                    self.metadata_dirty |= title_changed;
                    // Commit list metadata before the durable echo reaches any client.
                    self.flush_metadata().await?;
                    self.lease().await?;
                    self.broadcast(Message::Sync(SyncMessage::Update(update)));
                    if self.is_room {
                        let handler = self.service.inner.room_handler.read().await.clone();
                        if let Some(handler) = handler {
                            let board = document::simulation_snapshot(self.awareness.doc())?;
                            let users = self
                                .peers
                                .values()
                                .map(|peer| peer.claims.user_id)
                                .collect();
                            for event in handler.tick(&self.id, users, board).await? {
                                self.room_send(None, event);
                            }
                        }
                    }
                    if self.updates >= 200 {
                        self.snapshot().await?;
                    }
                }
                Message::Awareness(update) => {
                    if update.clients.len() > 1 {
                        return Err(Error::Limit);
                    }
                    for (client, state) in &update.clients {
                        if state.json.len() > 8192
                            || self
                                .peers
                                .iter()
                                .any(|(other, p)| *other != id && p.awareness.contains(client))
                        {
                            return Err(Error::Invalid);
                        }
                        let value = serde_json::from_str::<serde_json::Value>(&state.json)
                            .map_err(|_| Error::Invalid)?;
                        let peer = self.peers.get_mut(&id).ok_or(Error::Missing)?;
                        // COL-01: presence names only this connection's account.
                        if !crate::presence::allowed(&value, peer.claims.user_id) {
                            return Err(Error::Invalid);
                        }
                        if !peer.awareness.contains(client) && !peer.awareness.is_empty() {
                            return Err(Error::Limit);
                        }
                        peer.awareness.insert(*client);
                    }
                    self.awareness
                        .apply_update(update.clone())
                        .map_err(|_| Error::Invalid)?;
                    self.broadcast(Message::Awareness(update));
                }
                Message::AwarenessQuery => {
                    let update = self.awareness.update().map_err(|_| Error::Invalid)?;
                    self.send(id, Message::Awareness(update));
                }
                _ => return Err(Error::Invalid),
            }
        }
        Ok(())
    }
    async fn flush_metadata(&mut self) -> Result<(), Error> {
        if !self.metadata_dirty {
            return Ok(());
        }
        let result = sqlx::query("UPDATE boards SET updated_at=CASE WHEN title IS DISTINCT FROM $2 THEN $3 ELSE updated_at END,title=$2 WHERE id=$1 AND deleted_at IS NULL AND sync_epoch=$4")
            .bind(&self.id)
            .bind(document::title(self.awareness.doc())?)
            .bind(self.service.inner.clock.now())
            .bind(self.owner.epoch)
            .execute(&self.service.inner.pool)
            .await
            .map_err(|_| Error::Storage)?;
        if result.rows_affected() != 1 {
            return Err(Error::Missing);
        }
        self.metadata_dirty = false;
        Ok(())
    }
    async fn snapshot(&mut self) -> Result<(), Error> {
        self.lease().await?;
        let (key, size) = self
            .service
            .initial_snapshot(&self.id, self.awareness.doc())
            .await?;
        let mut tx = self
            .service
            .inner
            .pool
            .begin()
            .await
            .map_err(|_| Error::Storage)?;
        let old: Option<String> = sqlx::query_scalar(
            "SELECT r2_key FROM boards WHERE id=$1 AND deleted_at IS NULL AND sync_epoch=$2 FOR UPDATE",
        )
        .bind(&self.id)
        .bind(self.owner.epoch)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
        let Some(old) = old else {
            return Err(Error::Missing);
        };
        sqlx::query("UPDATE boards SET r2_key=$2,size_bytes=$3,updated_at=$4,title=$5 WHERE id=$1")
            .bind(&self.id)
            .bind(&key)
            .bind(size as i64)
            .bind(self.service.inner.clock.now())
            .bind(document::title(self.awareness.doc())?)
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(serde_json::json!({"bucket":"private","key":old})).bind(self.service.inner.clock.now()).bind(format!("snapshot:{old}")).execute(&mut *tx).await.map_err(|_|Error::Storage)?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        let _: i64 = redis::Script::new("if redis.call('GET',KEYS[1])==ARGV[1] then return redis.call('DEL',KEYS[2]) end;return 0")
            .key(self.service.inner.affinity.key(&self.id)).key(self.service.stream(&self.id)).arg(self.owner.value()?)
            .invoke_async(&mut self.service.inner.redis.clone())
            .await
            .map_err(|_| Error::Storage)?;
        self.updates = 0;
        Ok(())
    }
}

#[cfg(test)]
mod rate_tests {
    use super::*;
    #[test]
    fn delayed_actor_work_does_not_reset_the_receive_time_budget() {
        let received = Instant::now();
        let mut rate = MessageRate::new(received);
        rate.add(received, 30).unwrap();
        // The actor can spend more than a window on storage or validation.
        std::thread::sleep(Duration::from_millis(1050));
        rate.add(received + Duration::from_millis(5), 20).unwrap();
        assert!(matches!(
            rate.add(received + Duration::from_millis(6), 1),
            Err(Error::Limit)
        ));
        rate.add(received + Duration::from_secs(1), 50).unwrap();
        assert!(matches!(
            rate.add(received + Duration::from_secs(1), 1),
            Err(Error::Limit)
        ));
    }
    #[test]
    fn bundled_messages_and_late_older_timestamps_keep_the_same_bound() {
        let now = Instant::now();
        let mut rate = MessageRate::new(now);
        rate.add(now, 1).unwrap();
        rate.add(now, 7).unwrap();
        rate.add(now, 42).unwrap();
        assert!(matches!(rate.add(now, 1), Err(Error::Limit)));
        let later = now + Duration::from_secs(2);
        rate.add(later, 50).unwrap();
        assert!(matches!(rate.add(now, 1), Err(Error::Limit)));
    }
}
