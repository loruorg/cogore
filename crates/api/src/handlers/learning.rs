use crate::{
    AppState, RequestId,
    http::{self, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::HeaderMap,
};
use cogore_common::{
    error::ApiError,
    progression::{ConceptMemory, FIRST_STABILITY_DAYS, due, mastery, review, revision},
};
use cogore_content::{BuiltLevel, CorePack, World};
use sqlx::Row;
use std::collections::{BTreeMap, BTreeSet};
use time::OffsetDateTime;
use uuid::Uuid;

pub async fn progression(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::Progression>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    Ok(Json(load(&state, actor.user_id, &id).await?))
}
pub async fn profile(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(handle): Path<String>,
) -> Result<Json<models::PublicProfile>, Failure> {
    let profile = public_profile(&state, &handle, &id).await?;
    Ok(Json(profile.value.clone()))
}

/// Hold the account row until the caller has prepared its response. Privacy writes
/// cannot pass a checked read while HTML or image rendering is in progress.
pub(crate) struct PublicProfileRead {
    pub value: models::PublicProfile,
    _guard: sqlx::Transaction<'static, sqlx::Postgres>,
}
pub(crate) async fn public_profile(
    state: &AppState,
    handle: &str,
    id: &RequestId,
) -> Result<PublicProfileRead, Failure> {
    checked_public_profile(state, handle, None, id).await
}
pub(crate) async fn public_profile_for_user(
    state: &AppState,
    handle: &str,
    user: Uuid,
    id: &RequestId,
) -> Result<PublicProfileRead, Failure> {
    checked_public_profile(state, handle, Some(user), id).await
}
async fn checked_public_profile(
    state: &AppState,
    handle: &str,
    expected: Option<Uuid>,
    id: &RequestId,
) -> Result<PublicProfileRead, Failure> {
    if handle.is_empty()
        || handle.len() > 32
        || !handle
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-' || ch == b'_')
    {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let mut guard = pool
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let row=sqlx::query("SELECT id,handle::text,display_name,country,avatar_url,created_at FROM users WHERE handle=$1 AND ($3::uuid IS NULL OR id=$3) AND public_profile AND deleted_at IS NULL AND (banned_until IS NULL OR banned_until<=$2) FOR SHARE").bind(handle).bind(state.clock.now()).bind(expected).fetch_optional(&mut *guard).await.map_err(|_|Failure::new(ApiError::NotReady,id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
    let user: Uuid = row.get("id");
    let progression = load_on(state, user, id, &mut guard, true).await?;
    let rows=sqlx::query("SELECT id,level_ref,report,score,created_at FROM runs WHERE user_id=$1 AND verified ORDER BY created_at DESC,id DESC LIMIT 10").bind(user).fetch_all(&mut *guard).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    let recent_runs = rows
        .iter()
        .map(|run| {
            let report: cogore_sim::TestReport = serde_json::from_value(run.get("report"))
                .map_err(|_| Failure::new(ApiError::Internal, id))?;
            Ok(models::RunSummary {
                id: run.get::<Uuid, _>("id").to_string(),
                level_ref: run.get("level_ref"),
                stars: report.stars,
                score: run.get::<i32, _>("score") as u32,
                cost_usd_month: report.cost_usd_month,
                p99_ms: report.p99_ms,
                parts: report.parts,
                created_at: http::time(run.get("created_at")),
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    Ok(PublicProfileRead {
        value: models::PublicProfile {
            id: user.to_string(),
            handle: row.get("handle"),
            display_name: row.get("display_name"),
            country: row.get("country"),
            avatar_url: row.get("avatar_url"),
            rev: progression.rev.clone(),
            created_at: http::time(row.get("created_at")),
            progression,
            recent_runs,
        },
        _guard: guard,
    })
}
fn world_id(world: World) -> &'static str {
    match world {
        World::Signal => "signal",
        World::Wire => "wire",
        World::Cache => "cache",
        World::Store => "store",
        World::Scale => "scale",
        World::Queue => "queue",
        World::Quorum => "quorum",
        World::Guard => "guard",
        World::Lock => "lock",
        World::Watch => "watch",
        World::Pixel => "pixel",
        World::Model => "model",
        World::Agent => "agent",
        World::Chain => "chain",
        World::Flow => "flow",
        World::Metal => "metal",
        World::Fabric => "fabric",
        World::Light => "light",
    }
}
type CampaignLevels<'a> = BTreeMap<&'a str, &'a BuiltLevel>;

// Read metadata only from the main pack and the configured, checked Path owners.
// Do not merge catalogs or admit other rows from a child CorePack.
fn campaign_levels<'a>(state: &'a AppState, pack: &'a CorePack) -> CampaignLevels<'a> {
    let mut levels: CampaignLevels<'a> = pack
        .levels
        .iter()
        .map(|(id, level)| (id.as_str(), level))
        .collect();
    for (id, path) in &state.path_content {
        if let Some(level) = path.core.levels.get(id) {
            levels.entry(id.as_str()).or_insert(level);
        }
    }
    levels
}

fn breadth<'a>(campaign: &CampaignLevels<'_>, levels: impl Iterator<Item = &'a str>) -> u8 {
    levels
        .filter_map(|level| campaign.get(level))
        .map(|level| world_id(level.spec.world))
        .collect::<BTreeSet<_>>()
        .len() as u8
}

pub(crate) async fn update_revision(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    id: &RequestId,
) -> Result<(), Failure> {
    let pack = state
        .content
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let xp: i64 = sqlx::query_scalar("SELECT xp FROM users WHERE id=$1")
        .bind(user)
        .fetch_one(&mut **tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let levels: Vec<String> =
        sqlx::query_scalar("SELECT level_ref FROM verified_level_bests WHERE user_id=$1")
            .bind(user)
            .fetch_all(&mut **tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let campaign = campaign_levels(state, pack);
    let rev = revision(
        xp as u64,
        breadth(&campaign, levels.iter().map(String::as_str)),
    )
    .to_string();
    sqlx::query("UPDATE users SET rev=$1 WHERE id=$2")
        .bind(rev)
        .bind(user)
        .execute(&mut **tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    Ok(())
}

fn valid_concept(concept: &str) -> bool {
    let bytes = concept.as_bytes();
    (1..=96).contains(&bytes.len())
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(b))
}

/// RET-04: one verified run updates the spaced review state of each concept of its level.
/// The caller holds the account row lock.
pub(crate) async fn record_concepts(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    concepts: &[String],
    pass: bool,
    now: OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    let concepts: BTreeSet<&str> = concepts
        .iter()
        .map(String::as_str)
        .filter(|concept| valid_concept(concept))
        .collect();
    for concept in concepts {
        let row = sqlx::query("SELECT stability_days,last_pass_at,reviews,lapses FROM concept_memory WHERE user_id=$1 AND concept_id=$2 FOR UPDATE")
            .bind(user).bind(concept).fetch_optional(&mut **tx).await
            .map_err(|_| Failure::new(ApiError::NotReady, id))?;
        let old_time: Option<OffsetDateTime> = row.as_ref().map(|row| row.get("last_pass_at"));
        let previous = row.map(|row| ConceptMemory {
            stability_days: row.get("stability_days"),
            last_pass: row
                .get::<OffsetDateTime, _>("last_pass_at")
                .unix_timestamp(),
            reviews: row.get::<i32, _>("reviews").max(0) as u32,
            lapses: row.get::<i32, _>("lapses").max(0) as u32,
        });
        let Some(next) = review(previous, pass, now.unix_timestamp()) else {
            continue;
        };
        let last = match (previous, old_time) {
            (Some(old), Some(time)) if old.last_pass == next.last_pass => time,
            _ => now,
        };
        sqlx::query("INSERT INTO concept_memory(user_id,concept_id,stability_days,last_pass_at,reviews,lapses,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(user_id,concept_id) DO UPDATE SET stability_days=EXCLUDED.stability_days,last_pass_at=EXCLUDED.last_pass_at,reviews=EXCLUDED.reviews,lapses=EXCLUDED.lapses,updated_at=EXCLUDED.updated_at")
            .bind(user).bind(concept).bind(next.stability_days).bind(last)
            .bind(next.reviews.min(i32::MAX as u32) as i32).bind(next.lapses.min(i32::MAX as u32) as i32).bind(now)
            .execute(&mut **tx).await.map_err(|_| Failure::new(ApiError::NotReady, id))?;
    }
    Ok(())
}

pub(crate) async fn load(
    state: &AppState,
    user: Uuid,
    id: &RequestId,
) -> Result<models::Progression, Failure> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let mut connection = pool
        .acquire()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    load_on(state, user, id, &mut connection, false).await
}
async fn load_on(
    state: &AppState,
    user: Uuid,
    id: &RequestId,
    connection: &mut sqlx::PgConnection,
    public: bool,
) -> Result<models::Progression, Failure> {
    let pack = state
        .content
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let row = sqlx::query("SELECT xp,created_at FROM users WHERE id=$1")
        .bind(user)
        .fetch_optional(&mut *connection)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
    let xp = row.get::<i64, _>("xp") as u64;
    let created: OffsetDateTime = row.get("created_at");
    let now = state.clock.now();
    let bests = sqlx::query("SELECT level_ref,stars FROM verified_level_bests WHERE user_id=$1")
        .bind(user)
        .fetch_all(&mut *connection)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let levels = campaign_levels(state, pack);
    let worlds = breadth(
        &levels,
        bests.iter().map(|row| row.get::<&str, _>("level_ref")),
    );
    let campaign: Vec<_> = bests
        .iter()
        .filter(|row| levels.contains_key(row.get::<&str, _>("level_ref")))
        .collect();
    let stars = campaign
        .iter()
        .map(|row| row.get::<i16, _>("stars") as u32)
        .sum();
    let passes=sqlx::query("SELECT level_ref,max(created_at) AS last_pass FROM runs WHERE user_id=$1 AND verified AND report->>'pass'='true' GROUP BY level_ref").bind(user).fetch_all(&mut *connection).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    let mut last_concept = BTreeMap::<String, OffsetDateTime>::new();
    for pass in passes {
        let level: String = pass.get("level_ref");
        let Some(built) = levels.get(level.as_str()) else {
            continue;
        };
        let last: OffsetDateTime = pass.get("last_pass");
        for concept in &built.spec.concepts {
            last_concept
                .entry(concept.clone())
                .and_modify(|time| *time = (*time).max(last))
                .or_insert(last);
        }
    }
    // RET-04: stability per concept. A concept passed before this rule has S = 3 days.
    let memory: BTreeMap<String, (f64, OffsetDateTime)> = sqlx::query(
        "SELECT concept_id,stability_days,last_pass_at FROM concept_memory WHERE user_id=$1",
    )
    .bind(user)
    .fetch_all(&mut *connection)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, id))?
    .iter()
    .map(|row| {
        (
            row.get("concept_id"),
            (row.get("stability_days"), row.get("last_pass_at")),
        )
    })
    .collect();
    for (concept, (_, last)) in &memory {
        last_concept
            .entry(concept.clone())
            .and_modify(|time| *time = (*time).max(*last))
            .or_insert(*last);
    }
    let mut concepts = Vec::new();
    let mut review_queue = Vec::new();
    let known_concepts: BTreeSet<String> = pack
        .concepts
        .keys()
        .cloned()
        .chain(
            levels
                .values()
                .flat_map(|level| level.spec.concepts.iter().cloned()),
        )
        .collect();
    for concept in &known_concepts {
        let last = last_concept.get(concept);
        let stability = memory
            .get(concept)
            .map(|(stability, _)| *stability)
            .unwrap_or(FIRST_STABILITY_DAYS);
        let elapsed = last.map(|last| (now - *last).whole_seconds());
        let score = elapsed
            .map(|elapsed| mastery(elapsed, stability))
            .unwrap_or(0.0);
        concepts.push(models::ConceptMastery {
            concept_id: concept.clone(),
            mastery: score,
            updated_at: http::time(last.copied().unwrap_or(created)),
        });
        if elapsed.is_some_and(|elapsed| due(elapsed, stability)) {
            let level = levels
                .values()
                .filter(|level| level.spec.concepts.contains(concept))
                .min_by_key(|level| {
                    (
                        level.spec.difficulty,
                        level.spec.time.ticks,
                        level.spec.order,
                    )
                });
            if let Some(level) = level {
                review_queue.push(models::ReviewItem {
                    concept_id: concept.clone(),
                    level_ref: level.spec.id.clone(),
                    mastery: score,
                });
            }
        }
    }
    review_queue.sort_by(|a, b| {
        a.mastery
            .total_cmp(&b.mastery)
            .then(a.concept_id.cmp(&b.concept_id))
    });
    review_queue.truncate(10);
    let daily_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM daily_results WHERE user_id=$1")
            .bind(user)
            .fetch_one(&mut *connection)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let streak=sqlx::query("SELECT current_streak,best_streak,last_pass_date,freezes,last_gap_freezes FROM daily_streaks WHERE user_id=$1").bind(user).fetch_optional(&mut *connection).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    let streak = if let Some(row) = streak {
        let last: Option<time::Date> = row.get("last_pass_date");
        let freezes = row.get::<i16, _>("freezes") as u8;
        let missed = last.map(|last| (now.date() - last).whole_days() - 1);
        let stale = missed.is_none_or(|missed| missed > i64::from(freezes));
        let stored = row.get::<i32, _>("current_streak").max(0) as u32;
        models::Streak {
            current: if stale { 0 } else { stored },
            longest: row.get::<i32, _>("best_streak") as u32,
            freezes,
            last_pass_date: last.map(|date| date.to_string()),
            // RET-02: the stored streak is the one that ended until the next pass.
            ended_at: (stale && stored > 0).then_some(stored),
            freeze_used: !stale
                && missed.is_some_and(|missed| {
                    missed > 0 || (missed >= -1 && row.get::<i16, _>("last_gap_freezes") > 0)
                }),
        }
    } else {
        models::Streak {
            current: 0,
            longest: 0,
            freezes: 0,
            last_pass_date: None,
            ended_at: None,
            freeze_used: false,
        }
    };
    let duels = sqlx::query("SELECT count(*) FILTER(WHERE d.winner_id=$1) AS wins,count(*) FILTER(WHERE d.winner_id IS NOT NULL AND d.winner_id<>$1) AS losses FROM duels d JOIN duel_players p ON p.duel_id=d.id WHERE p.user_id=$1 AND d.status='finished' AND NOT d.is_ghost AND d.rating_status='rated'")
        .bind(user).fetch_one(&mut *connection).await.map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let marks = sqlx::query("SELECT mark_id,earned_at FROM user_marks WHERE user_id=$1 ORDER BY earned_at,mark_id LIMIT 4")
        .bind(user).fetch_all(&mut *connection).await.map_err(|_| Failure::new(ApiError::NotReady, id))?
        .iter().map(|row| models::Mark { id:row.get("mark_id"), earned_at:http::time(row.get("earned_at")) }).collect();
    // RET-16: no public number falls over time, so a public profile shows final standings only.
    let season = sqlx::query("SELECT season,score,days,rank,players,final FROM season_standings WHERE user_id=$1 AND (final OR NOT $2) ORDER BY season DESC LIMIT 1")
        .bind(user).bind(public).fetch_optional(&mut *connection).await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?
        .and_then(|row| {
            let season = row.get::<i32, _>("season").max(1) as u32;
            let (starts, ends) = cogore_common::progression::season_days(season)?;
            let rank = row.get::<i32, _>("rank").max(1) as u32;
            let players = row.get::<i32, _>("players").max(1) as u32;
            Some(models::SeasonStanding {
                season,
                starts_on: starts.to_string(),
                ends_on: ends.to_string(),
                score: row.get("score"),
                rank,
                players,
                days: row.get::<i32, _>("days").max(0) as u32,
                top_percent: (u64::from(rank) * 100).div_ceil(u64::from(players)).max(1) as u32,
                final_standing: row.get("final"),
            })
        });
    Ok(models::Progression {
        season,
        xp,
        rev: revision(xp, worlds).to_string(),
        worlds_passed: worlds,
        concepts,
        review_queue,
        marks,
        streak,
        stats: models::PlayerStats {
            levels_passed: campaign.len() as u32,
            stars,
            daily_passes: daily_count as u32,
            duel_wins: duels.get::<i64, _>("wins") as u32,
            duel_losses: duels.get::<i64, _>("losses") as u32,
        },
    })
}
