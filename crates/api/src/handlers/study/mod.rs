//! Study data of an account on more than one device: lessons, cards, answers,
//! settings, notes and rounds. Cards and notes hold player text. They go to the owner only:
//! never to a log, a model, moderation or another player.
mod cursor;
mod item;
mod store;

use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure, visits::Event},
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
};
use cogore_common::error::{ApiError, Problem};
use cursor::Cursor;
use item::{Id, Kind, Version};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, net::SocketAddr};
use utoipa::ToSchema;

const MAX_ITEMS: usize = 500;

/// One item of the study data. (kind, key) names it.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StudyItem {
    pub kind: Kind,
    /// An id of 1 to 160 characters. Never text that the player wrote.
    #[schema(pattern = "^[A-Za-z0-9][A-Za-z0-9._:/-]{0,159}$")]
    pub key: String,
    /// At most 4096 bytes of JSON for a card or a note, 1024 for the others. Null when deleted.
    #[schema(value_type = Option<BTreeMap<String, Value>>, required = true)]
    pub value: Option<Map<String, Value>>,
    /// The time of the change on the device. A reply always has UTC with milliseconds.
    #[serde(with = "stamp")]
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: i64,
    pub deleted: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct StudySync {
    /// The cursor of the last reply, or null for all data.
    #[schema(required = true)]
    pub cursor: Option<String>,
    /// The changes of this device, at most 500. Empty to read only.
    pub items: Vec<StudyItem>,
}

#[derive(Serialize, ToSchema)]
pub struct StudyChanges {
    /// Send it with the next request. It is for this account only.
    pub cursor: String,
    pub items: Vec<StudyItem>,
    /// True when more changes wait. Send the next request at once.
    pub more: bool,
}

mod stamp {
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};
    use std::borrow::Cow;
    use time::{
        OffsetDateTime,
        format_description::{BorrowedFormatItem, well_known::Rfc3339},
        macros::format_description,
    };

    /// The form of `Date.toISOString()`, so that text order is time order.
    const MILLIS: &[BorrowedFormatItem<'_>] =
        format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z");

    pub fn serialize<S: Serializer>(at: &i64, serializer: S) -> Result<S::Ok, S::Error> {
        let text = super::store::instant(*at)
            .format(MILLIS)
            .map_err(S::Error::custom)?;
        serializer.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
        let text = Cow::<str>::deserialize(deserializer)?;
        let at = OffsetDateTime::parse(&text, &Rfc3339).map_err(D::Error::custom)?;
        Ok(at.unix_timestamp_nanos().div_euclid(1_000_000) as i64)
    }
}

impl StudyItem {
    fn check(self, now: i64) -> Result<(Id, Version), String> {
        if !item::valid_key(&self.key) {
            return Err("the key is invalid".into());
        }
        // A device clock can be wrong. A time in the future would win for ever.
        let at = self.updated_at.clamp(0, now);
        let version = match (self.deleted, self.value) {
            (true, _) => Version::deleted(at),
            (false, Some(value)) => Version::live(self.kind, value, at)?,
            (false, None) => return Err("the value is missing".into()),
        };
        Ok(((self.kind, self.key), version))
    }
}

impl From<(Id, Version)> for StudyItem {
    fn from(((kind, key), version): (Id, Version)) -> Self {
        Self {
            kind,
            key,
            updated_at: version.at,
            deleted: version.value.is_none(),
            value: version.value,
        }
    }
}

fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}

#[utoipa::path(
    post, path = "/v1/me/study", operation_id = "study_sync",
    tag = "game",
    description = "Authorization: session. Merges the changes of this device and returns the changes since the cursor, up to 500, oldest first. Last write wins by updatedAt for each (kind, key); at the same time the larger hash wins. A time in the future becomes the server time. The reply also has the stored version of each sent item that lost: put each item of the reply in place of the local one, unless the player changed it after the request. A new edit needs a later updatedAt than the version it replaces. An invalid item refuses the full request, and the detail names it as items[n]. 409 study.cursor_expired (after 89 days, or after all study data was deleted): send null, then drop each local item that was synced before and is not in the full answer. 409 study.full: the account has 50,000 items, 20 MB of values, or 50,000 deleted items in 90 days; nothing of the request is stored. A full account can still read, delete, and make items smaller. The body is at most 256 KB.",
    request_body = StudySync,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "The changes since the cursor", body = StudyChanges), (status = 400, description = "Invalid request, with a plain detail", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 409, description = "The cursor is too old, or the study data is full", body = Problem), (status = 413, description = "The body is larger than 256 KB", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn sync(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<StudySync>,
) -> Result<Json<StudyChanges>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let invalid = |detail: String| Failure::new(ApiError::Validation(detail), &id);
    if body.items.len() > MAX_ITEMS {
        return Err(invalid(format!("Send at most {MAX_ITEMS} items.")));
    }
    let cursor = body
        .cursor
        .map(|raw| Cursor::parse(&raw).ok_or_else(|| invalid("The cursor is invalid.".into())))
        .transpose()?;
    let now = state.clock.unix_millis();
    let mut sent = BTreeMap::<Id, Version>::new();
    for (index, item) in body.items.into_iter().enumerate() {
        let (key, version) = item
            .check(now)
            .map_err(|problem| invalid(format!("items[{index}]: {problem}.")))?;
        let version = match sent.remove(&key) {
            Some(other) => version.newest(other),
            None => version,
        };
        sent.insert(key, version);
    }
    let page = store::sync(pool(&state, &id)?, actor.user_id, cursor, sent, now)
        .await
        .map_err(|error| Failure::new(error, &id))?;
    if page.new_lesson {
        state.count(Event::LessonSaved, &headers, peer);
    }
    Ok(Json(StudyChanges {
        cursor: page.cursor.encode(),
        items: page.items.into_iter().map(StudyItem::from).collect(),
        more: page.more,
    }))
}

#[utoipa::path(
    delete, path = "/v1/me/study", operation_id = "study_delete",
    tag = "game",
    description = "Authorization: session. Deletes all study data of the account at once. It counts as a deletion of every item at this time: the next sync of another device gets 409 study.cursor_expired, and a change that is older than the deletion comes back as deleted.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Deleted"), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn remove(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    store::wipe(pool(&state, &id)?, actor.user_id, state.clock.unix_millis())
        .await
        .map_err(|error| Failure::new(error, &id))?;
    Ok(StatusCode::NO_CONTENT)
}
