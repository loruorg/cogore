use super::*;
use crate::models;
use cogore_content::{BuiltChallenge, BuiltLevel, CorePack};
use sqlx::PgConnection;
use std::sync::Arc;
use uuid::Uuid;

/// One immutable pack authority per state. Version strings are not cache keys.
#[derive(Default)]
pub(crate) struct SourceCache {
    prepared: tokio::sync::Mutex<Option<Arc<PreparedSource>>>,
}

pub(super) struct PreparedSource {
    // This strong reference also forces Arc::make_mut to use a new identity.
    pack: Arc<CorePack>,
    hash: Option<[u8; 32]>,
}

impl SourceCache {
    /// Call before any account or deployment transaction is opened.
    pub(super) async fn prepare(
        &self,
        pack: &Arc<CorePack>,
        id: &RequestId,
    ) -> Result<Arc<PreparedSource>, Error> {
        let mut entry = self.prepared.lock().await;
        if let Some(source) = entry.as_ref().filter(|source| source.matches(pack)) {
            return Ok(source.clone());
        }
        let pack = pack.clone();
        let id_for_hash = id.clone();
        let source = Arc::new(
            tokio::task::spawn_blocking(move || PreparedSource::compute(pack, &id_for_hash))
                .await
                .map_err(|_| unavailable(id))?,
        );
        *entry = Some(source.clone());
        Ok(source)
    }
}

impl PreparedSource {
    fn compute(pack: Arc<CorePack>, id: &RequestId) -> Self {
        let hash = pack
            .challenges
            .get("work-queue")
            .and_then(|challenge| source_hash(&pack, challenge, id).ok());
        Self { pack, hash }
    }

    pub(super) fn matches(&self, pack: &Arc<CorePack>) -> bool {
        Arc::ptr_eq(&self.pack, pack)
    }

    pub(super) fn resolve(&self, reference: &str, id: &RequestId) -> Result<Target, Error> {
        Target::resolve(&self.pack, reference, self.hash, id)
    }
}

pub(super) struct Metadata {
    pub attempt: Uuid,
    pub content: String,
    pub key: String,
    pub request_hash: [u8; 32],
}
impl Metadata {
    pub fn parse(
        headers: &HeaderMap,
        body: &models::RunRequest,
        id: &RequestId,
    ) -> Result<Self, Error> {
        let raw = header(headers, "challenge-attempt", id)?;
        let attempt =
            Uuid::parse_str(raw).map_err(|_| invalid(id, "Challenge attempt is invalid."))?;
        if attempt.to_string() != raw {
            return Err(invalid(id, "Challenge attempt is invalid."));
        }
        let content = header(headers, "content-version", id)?.to_owned();
        let key = header(headers, "idempotency-key", id)?.to_owned();
        if [&content, &key]
            .iter()
            .any(|v| v.is_empty() || v.len() > 128 || !v.bytes().all(|c| c.is_ascii_graphic()))
        {
            return Err(invalid(id, "Challenge headers are invalid."));
        }
        let encoded = serde_json::to_vec(&("challenge-submit-v1", attempt, &content, body))
            .map_err(|_| unavailable(id))?;
        Ok(Self {
            attempt,
            content,
            key,
            request_hash: *blake3::hash(&encoded).as_bytes(),
        })
    }
}

pub(super) struct Target {
    pub challenge: String,
    pub stage: String,
    pub ordinal: Option<i16>,
    pub count: i16,
    pub source_hash: [u8; 32],
    pub burn_seed: String,
    pub built: BuiltLevel,
}
fn segment(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && raw
            .bytes()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && raw
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
impl Target {
    fn resolve(
        pack: &CorePack,
        reference: &str,
        source_hash: Option<[u8; 32]>,
        id: &RequestId,
    ) -> Result<Self, Error> {
        let parts: Vec<_> = reference.split(':').collect();
        if parts.len() != 3 || parts[0] != "challenge" || !segment(parts[1]) || !segment(parts[2]) {
            return Err(invalid(id, "Challenge reference is invalid."));
        }
        let challenge = pack.challenges.get(parts[1]).ok_or_else(|| missing(id))?;
        if challenge.spec.id != parts[1] || !(4..=6).contains(&challenge.spec.stages.len()) {
            return Err(unavailable(id));
        }
        // This service currently accepts the checked named-job challenge only.
        if challenge.spec.id != "work-queue" {
            return Err(missing(id));
        }
        let final_run = parts[2] == "burn-in";
        let index = if final_run {
            challenge.spec.stages.len() - 1
        } else {
            challenge
                .spec
                .stages
                .iter()
                .position(|s| s.id == parts[2])
                .ok_or_else(|| missing(id))?
        };
        let stage = &challenge.spec.stages[index];
        let mut built = challenge
            .stages
            .get(&stage.id)
            .cloned()
            .ok_or_else(|| unavailable(id))?;
        if stage.id == "burn-in"
            || built.spec.id != format!("{}-{}", challenge.spec.id, stage.id)
            || serde_json::to_value(&built.spec).map_err(|_| unavailable(id))?
                != serde_json::to_value(&stage.level).map_err(|_| unavailable(id))?
            || !matches!(
                built.spec.lab,
                Some(
                    cogore_content::LabSpec::WorkQueue { .. }
                        | cogore_content::LabSpec::WorkQueueV2 { .. }
                )
            )
        {
            return Err(unavailable(id));
        }
        if final_run {
            built.spec.seed = challenge.spec.burn_in.seed;
            built
                .spec
                .events
                .extend(challenge.spec.burn_in.events.clone());
        }
        Ok(Self {
            challenge: parts[1].into(),
            stage: parts[2].into(),
            ordinal: (!final_run).then_some(index as i16 + 1),
            count: challenge.spec.stages.len() as i16,
            source_hash: source_hash.ok_or_else(|| unavailable(id))?,
            burn_seed: challenge.spec.burn_in.seed.to_string(),
            built,
        })
    }
    pub fn check_body(
        &self,
        pack: &CorePack,
        body: &models::RunRequest,
        meta: &Metadata,
        id: &RequestId,
    ) -> Result<(), Error> {
        if meta.content != pack.content_version
            || body.client_report.sim_version != pack.sim_version
            || pack.sim_version != cogore_sim::SIM_VERSION
            || self.built.spec.sim_version != pack.sim_version
        {
            return Err(Error::Version);
        }
        if !matches!(body.mode, models::RunMode::Challenge)
            || body.seed != self.built.spec.seed
            || body.lab.is_some()
            || body.answer.is_some()
            || !body.checkpoints.is_empty()
            || body.edits.is_some()
            || body.hint_tier > 3
            || (self.ordinal.is_none() && body.hint_tier != 0)
            || body.duration_ms > 7 * 86400 * 1000
            || body.edit_log.is_some()
        {
            return Err(invalid(id, "Challenge input is invalid."));
        }
        Ok(())
    }
}
fn source_hash(
    pack: &CorePack,
    challenge: &BuiltChallenge,
    id: &RequestId,
) -> Result<[u8; 32], Error> {
    if challenge.stages.values().any(|stage| {
        matches!(
            stage.spec.lab,
            Some(cogore_content::LabSpec::WorkQueueV2 { .. })
        )
    }) {
        let mut views = Vec::new();
        for stage in &challenge.spec.stages {
            if !matches!(
                stage.level.lab,
                Some(cogore_content::LabSpec::WorkQueueV2 { .. })
            ) {
                return Err(unavailable(id));
            }
            let resources = cogore_sim::resources::Resources::for_pack(pack, &stage.level)
                .map_err(|_| unavailable(id))?;
            views.push((
                stage.id.clone(),
                resources.catalog.clone(),
                resources.protocols.clone(),
                resources.network.clone(),
                resources.prices.clone(),
            ));
        }
        let raw = serde_json::to_vec(&(
            "challenge-source-v2",
            &pack.content_version,
            &pack.sim_version,
            challenge,
            views,
        ))
        .map_err(|_| unavailable(id))?;
        return Ok(*blake3::hash(&raw).as_bytes());
    }
    let raw = serde_json::to_vec(&(
        "challenge-source-v1",
        &pack.content_version,
        &pack.sim_version,
        challenge,
        &pack.catalog,
        &pack.protocols,
        &pack.network,
        &pack.prices,
    ))
    .map_err(|_| unavailable(id))?;
    Ok(*blake3::hash(&raw).as_bytes())
}

pub(super) async fn account(
    connection: &mut PgConnection,
    session: &cogore_auth::AuthSession,
    clock: &dyn cogore_common::clock::Clock,
    id: &RequestId,
) -> Result<(), Error> {
    let user = session.user_id;
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(user)
            .fetch_optional(&mut *connection)
            .await
            .map_err(|_| unavailable(id))?;
    if found.is_none() {
        return Err(Failure::new(ApiError::Unauthorized, id).into());
    }
    let active:bool=sqlx::query_scalar("SELECT deleted_at IS NULL AND (banned_until IS NULL OR banned_until<=$2) FROM users WHERE id=$1")
        .bind(user).bind(clock.now()).fetch_one(&mut *connection).await.map_err(|_|unavailable(id))?;
    if !active {
        return Err(Failure::new(ApiError::Unauthorized, id).into());
    }
    // Authentication can precede a lock wait. Recheck its exact session with
    // the fresh clock before a private read, saved response or mutation.
    let live: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sessions WHERE id=$1 AND user_id=$2 AND token_hash=$3 AND expires_at>$4 AND idle_expires_at>$4)")
        .bind(session.id).bind(user).bind(&session.token_hash).bind(clock.now())
        .fetch_one(connection).await.map_err(|_| unavailable(id))?;
    if !live {
        return Err(Failure::new(ApiError::Unauthorized, id).into());
    }
    Ok(())
}

pub(super) async fn current(
    connection: &mut PgConnection,
    pack: &CorePack,
    id: &RequestId,
) -> Result<(), Error> {
    // The existing deployment writer uses this same advisory lock exclusively.
    sqlx::query("SELECT pg_advisory_xact_lock_shared(72042)")
        .execute(&mut *connection)
        .await
        .map_err(|_| unavailable(id))?;
    let values:Vec<(String,serde_json::Value)>=sqlx::query_as("SELECT key,value FROM feature_flags WHERE key IN ('leaderboard.source_version','leaderboard.sim_version') ORDER BY key")
        .fetch_all(connection).await.map_err(|_|unavailable(id))?;
    if values.len() != 2
        || values.iter().any(|(key, value)| {
            value.as_str()
                != Some(if key == "leaderboard.source_version" {
                    &pack.content_version
                } else {
                    &pack.sim_version
                })
        })
    {
        return Err(Error::Version);
    }
    Ok(())
}

#[cfg(test)]
#[path = "context_resources_tests.rs"]
mod resource_tests;
