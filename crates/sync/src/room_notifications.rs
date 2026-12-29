//! Internal room invalidations. SQL remains the source of the message state.
use crate::Error;
use redis::{aio::ConnectionLike, streams::StreamRangeReply};
use uuid::Uuid;

const MAX_EVENTS: usize = 512;
const TTL_SECONDS: usize = 86_400;
#[derive(Clone)]
pub struct Cursor {
    id: String,
    event: String,
}
fn key(namespace: &str, doc: &str) -> String {
    format!("{namespace}:room:notifications:{doc}")
}

/// Each open actor has a nonzero cursor, even before the first notification.
/// Missing or trimmed history thus forces a reconnect and a fresh SQL history.
pub async fn open(
    redis: &mut (impl ConnectionLike + Send),
    namespace: &str,
    doc: &str,
) -> Result<Cursor, Error> {
    let entries: StreamRangeReply = redis::Script::new("local tail=redis.call('XREVRANGE',KEYS[1],'+','-','COUNT',1); if #tail>0 then return tail end; local id=redis.call('XADD',KEYS[1],'*','previous','0-0','message','','event',ARGV[2]); redis.call('EXPIRE',KEYS[1],ARGV[1]); return redis.call('XRANGE',KEYS[1],id,id)")
        .key(key(namespace,doc)).arg(TTL_SECONDS).arg(Uuid::now_v7().to_string()).invoke_async(redis).await.map_err(|_|Error::Storage)?;
    let entry = entries.ids.into_iter().next().ok_or(Error::Storage)?;
    Ok(Cursor {
        event: entry.get("event").ok_or(Error::Storage)?,
        id: entry.id,
    })
}

pub async fn publish(
    redis: &mut (impl ConnectionLike + Send),
    namespace: &str,
    doc: &str,
    event: Uuid,
    message: Uuid,
) -> Result<(), Error> {
    if !crate::token::valid_id(doc) {
        return Err(Error::Invalid);
    }
    // Reusing a completed job cannot append twice. If the whole stream was lost,
    // a retry restores it; existing readers detect the broken previous-id chain.
    let _: String = redis::Script::new("local done=redis.call('GET',KEYS[2]); if done and redis.call('EXISTS',KEYS[1])==1 then return done end; local tail=redis.call('XREVRANGE',KEYS[1],'+','-','COUNT',1); local previous='0-0'; if #tail>0 then previous=tail[1][1] end; local id=redis.call('XADD',KEYS[1],'MAXLEN','=',ARGV[1],'*','previous',previous,'message',ARGV[2],'event',ARGV[4]); redis.call('EXPIRE',KEYS[1],ARGV[3]); redis.call('SET',KEYS[2],id,'EX',ARGV[3]); return id")
        .key(key(namespace,doc)).key(format!("{namespace}:room:notification:{event}"))
        .arg(MAX_EVENTS).arg(message.to_string()).arg(TTL_SECONDS).arg(event.to_string()).invoke_async(redis).await.map_err(|_|Error::Storage)?;
    Ok(())
}

pub async fn read(
    redis: &mut (impl ConnectionLike + Send),
    namespace: &str,
    doc: &str,
    cursor: &Cursor,
) -> Result<(Cursor, Vec<Uuid>), Error> {
    let (current, entries): (StreamRangeReply, StreamRangeReply) = redis::pipe()
        .atomic()
        .cmd("XRANGE")
        .arg(key(namespace, doc))
        .arg(&cursor.id)
        .arg(&cursor.id)
        .cmd("XRANGE")
        .arg(key(namespace, doc))
        .arg(format!("({}", cursor.id))
        .arg("+")
        .arg("COUNT")
        .arg(64)
        .query_async(redis)
        .await
        .map_err(|_| Error::Storage)?;
    if current
        .ids
        .first()
        .and_then(|entry| entry.get::<String>("event"))
        != Some(cursor.event.clone())
    {
        return Err(Error::Ownership);
    }
    let mut next = cursor.clone();
    let mut messages = vec![];
    for entry in entries.ids {
        if entry.get::<String>("previous").as_deref() != Some(next.id.as_str()) {
            return Err(Error::Ownership);
        }
        let message = entry
            .get::<String>("message")
            .and_then(|value| Uuid::parse_str(&value).ok())
            .ok_or(Error::Invalid)?;
        if !messages.contains(&message) {
            messages.push(message);
        }
        next.event = entry.get("event").ok_or(Error::Invalid)?;
        next.id = entry.id;
    }
    Ok((next, messages))
}
