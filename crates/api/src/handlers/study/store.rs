//! Study items in Postgres. The lock on the `study_state` row orders the writes of one
//! account. Revisions therefore commit in order, and a cursor never skips a change.
use super::{
    cursor::Cursor,
    item::{Id, Kind, Version},
};
use cogore_common::error::ApiError;
use serde_json::{Map, Value};
use sqlx::{PgConnection, PgPool, Row, postgres::PgRow, types::Json};
use std::collections::BTreeMap;
use time::OffsetDateTime;
use uuid::Uuid;

const PAGE: usize = 500;
const MAX_LIVE: i32 = 50_000;
/// All live values of one account.
const MAX_BYTES: i32 = 20 * 1024 * 1024;
const MAX_DELETED: i64 = 50_000;

pub struct Page {
    pub cursor: Cursor,
    pub items: Vec<(Id, Version)>,
    pub more: bool,
    /// True when this sync stored a lesson that the account did not have.
    pub new_lesson: bool,
}

/// An account with no row has no study data yet.
#[derive(Default)]
struct State {
    rev: i64,
    live: i32,
    bytes: i32,
    wiped_rev: i64,
    wiped_at: Option<i64>,
}

struct Stored {
    rev: i64,
    version: Version,
}

fn unavailable(_: sqlx::Error) -> ApiError {
    ApiError::NotReady
}

pub fn instant(ms: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .expect("a time between 1970 and now is valid")
}

fn millis(at: OffsetDateTime) -> i64 {
    (at.unix_timestamp_nanos() / 1_000_000) as i64
}

fn read(row: &PgRow) -> Result<(Id, Stored), ApiError> {
    let kind = Kind::parse(row.get("kind")).ok_or(ApiError::Internal)?;
    let value: Option<Json<Map<String, Value>>> = row.get("value");
    Ok((
        (kind, row.get("key")),
        Stored {
            rev: row.get("rev"),
            version: Version {
                value: value.map(|value| value.0),
                bytes: row.get("value_bytes"),
                at: millis(row.get("updated_at")),
                hash: row.get("value_hash"),
            },
        },
    ))
}

async fn lock(tx: &mut PgConnection, user: Uuid) -> Result<State, ApiError> {
    let row = sqlx::query(
        "SELECT rev,live,bytes,wiped_rev,wiped_at FROM study_state WHERE user_id=$1 FOR UPDATE",
    )
    .bind(user)
    .fetch_optional(tx)
    .await
    .map_err(unavailable)?;
    Ok(row
        .map(|row| State {
            rev: row.get("rev"),
            live: row.get("live"),
            bytes: row.get("bytes"),
            wiped_rev: row.get("wiped_rev"),
            wiped_at: row.get::<Option<OffsetDateTime>, _>("wiped_at").map(millis),
        })
        .unwrap_or_default())
}

/// Merges the sent items, then reads the changes after the cursor. The page also has the
/// stored version of each sent item that lost, so the device always ends with that version.
pub async fn sync(
    pool: &PgPool,
    user: Uuid,
    cursor: Option<Cursor>,
    sent: BTreeMap<Id, Version>,
    now: i64,
) -> Result<Page, ApiError> {
    let mut tx = pool.begin().await.map_err(unavailable)?;
    if !sent.is_empty() {
        sqlx::query("INSERT INTO study_state(user_id) VALUES($1) ON CONFLICT DO NOTHING")
            .bind(user)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
    }
    let mut state = lock(&mut tx, user).await?;
    if cursor.is_some_and(|cursor| {
        cursor.owner != user
            || cursor.rev < state.wiped_rev
            || cursor.rev > state.rev
            || cursor.is_old(now)
    }) {
        return Err(ApiError::StudyCursor);
    }
    let from = cursor.map_or(0, |cursor| cursor.rev);
    let (mut items, new_lesson) = if sent.is_empty() {
        (Vec::new(), false)
    } else {
        merge(&mut tx, user, &mut state, sent, from, now).await?
    };
    let rows = sqlx::query("SELECT kind,key,value,value_bytes,updated_at,value_hash,rev FROM study_items WHERE user_id=$1 AND rev>$2 ORDER BY rev LIMIT $3")
        .bind(user)
        .bind(from)
        .bind(PAGE as i64 + 1)
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let more = rows.len() > PAGE;
    let mut rev = state.rev;
    for row in rows.iter().take(PAGE) {
        let (id, stored) = read(row)?;
        if more {
            rev = stored.rev;
        }
        items.push((id, stored.version));
    }
    Ok(Page {
        cursor: Cursor {
            owner: user,
            rev,
            // The later pages still have changes from the time of the first page.
            since: cursor.filter(|_| more).map_or(now, |cursor| cursor.since),
        },
        items,
        more,
        new_lesson,
    })
}

/// Writes each sent item that wins. Gives the stored version of the others, when the page
/// after `from` does not have it, and if a new lesson is one of the items that won.
async fn merge(
    tx: &mut PgConnection,
    user: Uuid,
    state: &mut State,
    sent: BTreeMap<Id, Version>,
    from: i64,
    now: i64,
) -> Result<(Vec<(Id, Version)>, bool), ApiError> {
    let (kinds, keys): (Vec<&str>, Vec<&str>) = sent
        .keys()
        .map(|(kind, key)| (kind.as_str(), key.as_str()))
        .unzip();
    let mut stored = sqlx::query("SELECT kind,key,value,value_bytes,updated_at,value_hash,rev FROM study_items WHERE user_id=$1 AND (kind,key) IN (SELECT * FROM unnest($2::text[],$3::text[]))")
        .bind(user)
        .bind(&kinds)
        .bind(&keys)
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable)?
        .iter()
        .map(read)
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let (live, bytes) = (state.live, state.bytes);
    let mut deletes = false;
    let mut new_lesson = false;
    let mut lost = Vec::new();
    let mut won: Vec<(Id, Version, i64)> = Vec::new();
    for (id, version) in sent {
        // "Delete all" is a deletion of every key at that time.
        let current = stored.remove(&id).or_else(|| {
            state.wiped_at.map(|at| Stored {
                rev: 0,
                version: Version::deleted(at),
            })
        });
        let (was_live, old_bytes) = current.as_ref().map_or((false, 0), |current| {
            (current.version.value.is_some(), current.version.bytes)
        });
        match current {
            Some(current) if !version.beats(&current.version) => {
                if current.rev <= from {
                    lost.push((id, current.version));
                }
            }
            _ => {
                state.rev += 1;
                state.live += i32::from(version.value.is_some()) - i32::from(was_live);
                state.bytes += version.bytes - old_bytes;
                deletes |= version.value.is_none();
                new_lesson |= id.0 == Kind::Lesson && !was_live && version.value.is_some();
                won.push((id, version, state.rev));
            }
        }
    }
    if won.is_empty() {
        return Ok((lost, false));
    }
    if (state.live > MAX_LIVE && state.live > live)
        || (state.bytes > MAX_BYTES && state.bytes > bytes)
    {
        return Err(ApiError::StudyFull);
    }
    let kinds: Vec<&str> = won.iter().map(|((kind, _), ..)| kind.as_str()).collect();
    let keys: Vec<&str> = won.iter().map(|((_, key), ..)| key.as_str()).collect();
    let values: Vec<Option<Json<&Map<String, Value>>>> = won
        .iter()
        .map(|(_, version, _)| version.value.as_ref().map(Json))
        .collect();
    let sizes: Vec<i32> = won.iter().map(|(_, version, _)| version.bytes).collect();
    let times: Vec<OffsetDateTime> = won
        .iter()
        .map(|(_, version, _)| instant(version.at))
        .collect();
    let hashes: Vec<&[u8]> = won
        .iter()
        .map(|(_, version, _)| version.hash.as_slice())
        .collect();
    let revs: Vec<i64> = won.iter().map(|(.., rev)| *rev).collect();
    sqlx::query("INSERT INTO study_items(user_id,kind,key,value,value_bytes,updated_at,value_hash,rev,changed_at) SELECT $1,s.*,$9 FROM unnest($2::text[],$3::text[],$4::jsonb[],$5::integer[],$6::timestamptz[],$7::bytea[],$8::bigint[]) s ON CONFLICT(user_id,kind,key) DO UPDATE SET value=EXCLUDED.value,value_bytes=EXCLUDED.value_bytes,updated_at=EXCLUDED.updated_at,value_hash=EXCLUDED.value_hash,rev=EXCLUDED.rev,changed_at=EXCLUDED.changed_at")
        .bind(user)
        .bind(kinds)
        .bind(keys)
        .bind(values)
        .bind(sizes)
        .bind(times)
        .bind(hashes)
        .bind(revs)
        .bind(instant(now))
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    sqlx::query("UPDATE study_state SET rev=$2,live=$3,bytes=$4 WHERE user_id=$1")
        .bind(user)
        .bind(state.rev)
        .bind(state.live)
        .bind(state.bytes)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    if deletes {
        let deleted: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM study_items WHERE user_id=$1 AND value IS NULL",
        )
        .bind(user)
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        if deleted > MAX_DELETED {
            return Err(ApiError::StudyFull);
        }
    }
    Ok((lost, new_lesson))
}

/// Deletes every item. The state row stays, so an old device cannot bring the data back.
pub async fn wipe(pool: &PgPool, user: Uuid, now: i64) -> Result<(), ApiError> {
    let mut tx = pool.begin().await.map_err(unavailable)?;
    sqlx::query("INSERT INTO study_state AS s(user_id,rev,wiped_rev,wiped_at) VALUES($1,1,1,$2) ON CONFLICT(user_id) DO UPDATE SET rev=s.rev+1,live=0,bytes=0,wiped_rev=s.rev+1,wiped_at=GREATEST(s.wiped_at,$2)")
        .bind(user)
        .bind(instant(now))
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    sqlx::query("DELETE FROM study_items WHERE user_id=$1")
        .bind(user)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)
}
