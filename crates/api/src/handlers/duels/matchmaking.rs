use super::*;
use cogore_content::{BuiltLevel, LevelType};
use object_store::{ObjectStoreExt, path::Path as ObjectPath};
use time::{Duration, OffsetDateTime};

pub(super) fn allowed(
    state: &AppState,
    mode: DuelMode,
    id: &RequestId,
) -> Result<Vec<String>, Failure> {
    let pack = pack(state, id)?;
    Ok(pack
        .duel_pool
        .iter()
        .filter(|level| {
            pack.levels.get(*level).is_some_and(|level| {
                matches!(
                    level.spec.level_type,
                    LevelType::Build | LevelType::Fix | LevelType::Tune
                ) && (!matches!(mode, DuelMode::Chaos) || level.spec.time.tick_seconds <= 1.0)
            })
        })
        .cloned()
        .collect())
}
async fn last_level(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    id: &RequestId,
) -> Result<Option<String>, Failure> {
    sqlx::query_scalar("SELECT d.level_ref FROM duels d JOIN duel_players p ON p.duel_id=d.id WHERE p.user_id=$1 AND NOT p.is_ghost AND d.status<>'cancelled' ORDER BY d.started_at DESC,d.id DESC LIMIT 1").bind(user).fetch_optional(&mut **tx).await.map_err(|e|db(e,id))
}

pub(super) async fn advance(state: &AppState, user: Uuid, id: &RequestId) -> Result<(), Failure> {
    let mut tx = pool(state, id)?.begin().await.map_err(|e| db(e, id))?;
    // The lock prevents two API instances from matching the same queue row.
    let leader: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(753227119034)")
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    if !leader {
        return Ok(());
    }
    let now = state.clock.now();
    sqlx::query("DELETE FROM duel_queue q WHERE q.duel_id IS NULL AND (q.last_seen_at<$1 OR NOT EXISTS(SELECT 1 FROM users u JOIN sessions s ON s.user_id=u.id AND s.id=q.session_id WHERE u.id=q.user_id AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND s.expires_at>$2 AND s.idle_expires_at>$2 AND COALESCE((u.prefs->>'duelMatchmaking')::boolean,true)))").bind(now-Duration::seconds(90)).bind(now).execute(&mut *tx).await.map_err(|e|db(e,id))?;
    let Some(current) =
        sqlx::query("SELECT * FROM duel_queue WHERE user_id=$1 AND duel_id IS NULL FOR UPDATE")
            .bind(user)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| db(e, id))?
    else {
        return Ok(());
    };
    let queued: OffsetDateTime = current.get("queued_at");
    let rating: f64 = current.get("rating");
    let window = rating_window((now - queued).whole_seconds());
    let my_last = last_level(&mut tx, user, id).await?;
    let levels = allowed(state, mode(current.get("mode")), id)?;
    let candidates=sqlx::query("SELECT q.* FROM duel_queue q JOIN users u ON u.id=q.user_id JOIN sessions s ON s.id=q.session_id WHERE q.user_id<>$1 AND q.duel_id IS NULL AND q.mode=$2 AND abs(q.rating-$3)<=$4 AND q.last_seen_at>=$5 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$6) AND s.expires_at>$6 AND s.idle_expires_at>$6 AND COALESCE((u.prefs->>'duelMatchmaking')::boolean,true) ORDER BY q.queued_at,q.user_id LIMIT 100 FOR UPDATE OF q SKIP LOCKED").bind(user).bind(current.get::<&str,_>("mode")).bind(rating).bind(f64::from(window)).bind(now-Duration::seconds(5)).bind(now).fetch_all(&mut *tx).await.map_err(|e|db(e,id))?;
    for candidate in candidates {
        let other: Uuid = candidate.get("user_id");
        let other_wait = (now - candidate.get::<OffsetDateTime, _>("queued_at")).whole_seconds();
        if (rating - candidate.get::<f64, _>("rating")).abs() > f64::from(rating_window(other_wait))
        {
            continue;
        }
        let other_last = last_level(&mut tx, other, id).await?;
        let choices: Vec<_> = levels
            .iter()
            .filter(|level| {
                Some(level.as_str()) != my_last.as_deref()
                    && Some(level.as_str()) != other_last.as_deref()
            })
            .collect();
        if choices.is_empty() {
            continue;
        }
        let random = u64::from_le_bytes(
            cogore_auth::crypto::random_bytes::<8>().map_err(|e| Failure::auth(e, id))?,
        );
        let level = choices[(random % choices.len() as u64) as usize];
        create(state, &mut tx, user, Opponent::Live(other), level, now, id).await?;
        tx.commit().await.map_err(|e| db(e, id))?;
        mirror_queue(state).await;
        return Ok(());
    }
    if current.get::<&str, _>("mode") == "live" && (now - queued).whole_seconds() >= 25 {
        sqlx::query("DELETE FROM duel_ghost_offers o WHERE o.queue_id=$1 AND (o.expires_at<=$2 OR NOT EXISTS(SELECT 1 FROM duels d JOIN duel_players p ON p.duel_id=d.id AND p.user_id=o.source_user JOIN runs r ON r.id=o.run_id JOIN users u ON u.id=o.source_user WHERE d.id=o.source_duel AND d.content_version=$3 AND d.status='finished' AND NOT d.review_required AND NOT p.review_required AND r.verified AND r.report->>'pass'='true' AND u.public_profile AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND COALESCE((u.prefs->>'duelMatchmaking')::boolean,true)))").bind(current.get::<Uuid,_>("id")).bind(now).bind(&pack(state,id)?.content_version).execute(&mut *tx).await.map_err(|e|db(e,id))?;
        let existing: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM duel_ghost_offers WHERE queue_id=$1 AND expires_at>$2)",
        )
        .bind(current.get::<Uuid, _>("id"))
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
        if !existing {
            let source=sqlx::query("SELECT p.duel_id,p.user_id,p.run_id,p.rating_before FROM duel_players p JOIN duels d ON d.id=p.duel_id JOIN runs r ON r.id=p.run_id JOIN users u ON u.id=p.user_id WHERE NOT p.is_ghost AND p.user_id<>$1 AND d.status='finished' AND d.mode='live' AND d.content_version=$6 AND NOT d.review_required AND NOT p.review_required AND r.verified AND r.report->>'pass'='true' AND abs(p.rating_before-$2)<=400 AND ($3::text IS NULL OR d.level_ref<>$3) AND d.level_ref=ANY($4) AND p.final_board IS NOT NULL AND p.initial_update IS NOT NULL AND u.public_profile AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$5) AND COALESCE((u.prefs->>'duelMatchmaking')::boolean,true) AND EXISTS(SELECT 1 FROM duel_updates proof WHERE proof.duel_id=d.id AND proof.user_id=p.user_id) ORDER BY abs(p.rating_before-$2),d.started_at DESC LIMIT 1").bind(user).bind(rating).bind(&my_last).bind(&levels).bind(now).bind(&pack(state,id)?.content_version).fetch_optional(&mut *tx).await.map_err(|e|db(e,id))?;
            if let Some(source) = source {
                sqlx::query("INSERT INTO duel_ghost_offers(id,queue_id,source_duel,source_user,run_id,rating,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(queue_id) DO UPDATE SET id=EXCLUDED.id,source_duel=EXCLUDED.source_duel,source_user=EXCLUDED.source_user,run_id=EXCLUDED.run_id,rating=EXCLUDED.rating,expires_at=EXCLUDED.expires_at").bind(Uuid::now_v7()).bind(current.get::<Uuid,_>("id")).bind(source.get::<Uuid,_>("duel_id")).bind(source.get::<Uuid,_>("user_id")).bind(source.get::<Uuid,_>("run_id")).bind(source.get::<f64,_>("rating_before")).bind(now+Duration::minutes(5)).execute(&mut *tx).await.map_err(|e|db(e,id))?;
            }
        }
    }
    tx.commit().await.map_err(|e| db(e, id))?;
    Ok(())
}

pub(super) async fn accept_ghost(
    state: &AppState,
    user: Uuid,
    offer: Uuid,
    id: &RequestId,
) -> Result<(), Failure> {
    let now = state.clock.now();
    let mut tx = pool(state, id)?.begin().await.map_err(|e| db(e, id))?;
    sqlx::query("SELECT pg_advisory_xact_lock(753227119034)")
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    let row=sqlx::query("SELECT o.*,d.level_ref FROM duel_ghost_offers o JOIN duel_queue q ON q.id=o.queue_id JOIN duels d ON d.id=o.source_duel JOIN users u ON u.id=o.source_user JOIN runs r ON r.id=o.run_id JOIN duel_players p ON p.duel_id=o.source_duel AND p.user_id=o.source_user WHERE q.mode='live' AND d.mode='live' AND d.status='finished' AND d.content_version=$5 AND NOT d.review_required AND NOT p.review_required AND NOT p.is_ghost AND r.verified AND r.report->>'pass'='true' AND p.final_board IS NOT NULL AND o.id=$1 AND q.user_id=$2 AND q.duel_id IS NULL AND o.expires_at>$3 AND q.queued_at<=$4 AND u.public_profile AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$3) AND COALESCE((u.prefs->>'duelMatchmaking')::boolean,true) FOR UPDATE OF q").bind(offer).bind(user).bind(now).bind(now-Duration::seconds(25)).bind(&pack(state,id)?.content_version).fetch_optional(&mut *tx).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::Forbidden,id))?;
    let level: String = row.get("level_ref");
    if !allowed(state, DuelMode::Live, id)?.contains(&level)
        || last_level(&mut tx, user, id).await?.as_deref() == Some(&level)
    {
        return Err(Failure::new(
            ApiError::Validation("This ghost is no longer available.".into()),
            id,
        ));
    }
    create(
        state,
        &mut tx,
        user,
        Opponent::Ghost(
            row.get("source_duel"),
            row.get("source_user"),
            row.get("run_id"),
        ),
        &level,
        now,
        id,
    )
    .await?;
    tx.commit().await.map_err(|e| db(e, id))?;
    mirror_queue(state).await;
    Ok(())
}
enum Opponent {
    Live(Uuid),
    Ghost(Uuid, Uuid, Uuid),
}
async fn create(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    opponent: Opponent,
    level: &str,
    now: OffsetDateTime,
    id: &RequestId,
) -> Result<Uuid, Failure> {
    let (other, ghost) = match opponent {
        Opponent::Live(user) => (Some(user), None),
        Opponent::Ghost(duel, user, run) => (None, Some((duel, user, run))),
    };
    let pack = pack(state, id)?;
    let built: BuiltLevel = pack
        .levels
        .get(level)
        .cloned()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let mode: String = sqlx::query_scalar("SELECT mode FROM duel_queue WHERE user_id=$1")
        .bind(user)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| db(e, id))?;
    let duel = Uuid::now_v7();
    let seed = u64::from_le_bytes(
        cogore_auth::crypto::random_bytes::<8>().map_err(|e| Failure::auth(e, id))?,
    );
    let ends = now + Duration::seconds(BUILD_SECONDS);
    let core_key = format!("duels/{duel}/core.json");
    let store = state
        .private_storage
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete_unclaimed',$2,$3,$4)").bind(Uuid::now_v7()).bind(json!({"bucket":"private","key":core_key})).bind(now+Duration::hours(1)).bind(format!("upload:{core_key}")).execute(pool(state,id)?).await.map_err(|e|db(e,id))?;
    let bytes = serde_json::to_vec(pack).map_err(|_| Failure::new(ApiError::Internal, id))?;
    store
        .put(&ObjectPath::from(core_key.clone()), bytes.into())
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    sqlx::query("INSERT INTO duels(id,level_ref,seed,status,started_at,ends_at,is_ghost,mode,created_at,practice_seed,level_spec,par,content_version,core_key) VALUES($1,$2,$3,'building',$4,$5,$6,$12,$4,$7,$8,$9,$10,$11)").bind(duel).bind(level).bind(seed.to_string()).bind(now).bind(ends).bind(ghost.is_some()).bind(built.spec.seed.to_string()).bind(json!(built.spec)).bind(json!(built.par)).bind(&pack.content_version).bind(core_key).bind(mode).execute(&mut **tx).await.map_err(|e|db(e,id))?;
    let sync = state
        .sync
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let mut players: Vec<_> = std::iter::once(user).chain(other).collect();
    players.sort_unstable();
    for player in players {
        let board = cogore_auth::crypto::public_id().map_err(|e| Failure::auth(e, id))?;
        let document = cogore_sync::document::from_board(
            &built.spec.given,
            "Duel board",
            Some(level),
            &http::time(now),
        )
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
        sqlx::query("INSERT INTO board_ids(id) VALUES($1)")
            .bind(&board)
            .execute(&mut **tx)
            .await
            .map_err(|e| db(e, id))?;
        let (key, size) = sync
            .initial_snapshot(&board, &document)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, id))?;
        sqlx::query("INSERT INTO boards(id,owner_id,title,level_ref,kind,r2_key,size_bytes,updated_at) VALUES($1,$2,'Duel board',$3,'duel',$4,$5,$6)").bind(&board).bind(player).bind(level).bind(key).bind(size as i64).bind(now).execute(&mut **tx).await.map_err(|e|db(e,id))?;
        let rating = sqlx::query("SELECT * FROM ratings WHERE user_id=$1 FOR UPDATE")
            .bind(player)
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| db(e, id))?;
        let before = Rating {
            rating: rating.get("rating"),
            deviation: rating.get("rd"),
            volatility: rating.get("vol"),
        }
        .idle(
            (now - rating.get::<OffsetDateTime, _>("updated_at"))
                .whole_days()
                .clamp(0, 3650) as u32,
        )
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
        sqlx::query("INSERT INTO duel_players(duel_id,user_id,rating_before,rd_before,vol_before,board_id,initial_update) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(duel).bind(player).bind(before.rating).bind(before.deviation).bind(before.volatility).bind(&board).bind(cogore_sync::document::encode(&document)).execute(&mut **tx).await.map_err(|e|db(e,id))?;
        sqlx::query("UPDATE duel_queue SET duel_id=$2 WHERE user_id=$1")
            .bind(player)
            .bind(duel)
            .execute(&mut **tx)
            .await
            .map_err(|e| db(e, id))?;
        sqlx::query("DELETE FROM duel_ghost_offers WHERE queue_id=(SELECT id FROM duel_queue WHERE user_id=$1)").bind(player).execute(&mut **tx).await.map_err(|e|db(e,id))?;
    }
    if let Some((source, player, run)) = ghost {
        sqlx::query("INSERT INTO duel_players(duel_id,user_id,rating_before,rd_before,vol_before,is_ghost,ghost_run_id,initial_update,final_board) SELECT $1,user_id,rating_before,rd_before,vol_before,true,$4,initial_update,final_board FROM duel_players WHERE duel_id=$2 AND user_id=$3 AND NOT is_ghost").bind(duel).bind(source).bind(player).bind(run).execute(&mut **tx).await.map_err(|e|db(e,id))?;
    }
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'duel.judge',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(json!({"duelId":duel})).bind(ends).bind(format!("duel.judge:{duel}")).execute(&mut **tx).await.map_err(|e|db(e,id))?;
    Ok(duel)
}
