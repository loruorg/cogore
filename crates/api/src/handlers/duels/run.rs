use super::*;
use cogore_content::BuiltLevel;

pub(crate) struct Context {
    pub duel: Uuid,
    pub last_seq: i64,
    pub built: BuiltLevel,
}
pub(crate) async fn context(
    state: &AppState,
    user: Uuid,
    body: &RunRequest,
    id: &RequestId,
) -> Result<Context, Failure> {
    let row=sqlx::query("SELECT d.*,p.board_id FROM duels d JOIN duel_players p ON p.duel_id=d.id WHERE p.user_id=$1 AND NOT p.is_ghost AND d.status='building' AND d.started_at<=$2 AND d.ends_at>$2 ORDER BY d.started_at DESC LIMIT 1").bind(user).bind(state.clock.now()).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::Validation("There is no active duel build.".into()),id))?;
    if body.level_ref != row.get::<String, _>("level_ref")
        || body.seed.to_string() != row.get::<String, _>("practice_seed")
        || body.hint_tier != 0
        || body.answer.is_some()
        || body.lab.is_some()
        || !body.checkpoints.is_empty()
    {
        return Err(Failure::new(
            ApiError::Validation(
                "Duel inputs must use the assigned level and practice seed.".into(),
            ),
            id,
        ));
    }
    let duel: Uuid = row.get("id");
    let mut tx = pool(state, id)?.begin().await.map_err(|e| db(e, id))?;
    sqlx::query("SELECT user_id FROM duel_players WHERE duel_id=$1 AND user_id=$2 FOR UPDATE")
        .bind(duel)
        .bind(user)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    let seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE(max(seq),0) FROM duel_updates WHERE duel_id=$1 AND user_id=$2",
    )
    .bind(duel)
    .bind(user)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db(e, id))?;
    let doc = cogore_sync::duel::load(pool(state, id)?, row.get("board_id"))
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let board = cogore_sync::document::simulation_snapshot(&doc)
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
    let catalog = &pack(state, id)?.catalog;
    let actual = cogore_content::board::canonical_json(&board, catalog)
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
    let claimed = cogore_content::board::canonical_json(&body.board, catalog)
        .map_err(|_| Failure::new(ApiError::Validation("Duel board is invalid.".into()), id))?;
    if actual != claimed {
        return Err(Failure::new(
            ApiError::Validation("Send board edits through the duel document before a run.".into()),
            id,
        ));
    }
    Ok(Context {
        duel,
        last_seq: seq,
        built: BuiltLevel {
            spec: serde_json::from_value(row.get("level_spec"))
                .map_err(|_| Failure::new(ApiError::Internal, id))?,
            par: serde_json::from_value(row.get("par"))
                .map_err(|_| Failure::new(ApiError::Internal, id))?,
            boards: BTreeMap::new(),
        },
    })
}
pub(crate) async fn commit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    context: &Context,
    user: Uuid,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    let active:Option<Uuid>=sqlx::query_scalar("SELECT id FROM duels WHERE id=$1 AND status='building' AND started_at<=$2 AND ends_at>$2 FOR SHARE").bind(context.duel).bind(now).fetch_optional(&mut **tx).await.map_err(|e|db(e,id))?;
    if active.is_none() {
        return Err(Failure::new(
            ApiError::Validation("The duel build window is closed.".into()),
            id,
        ));
    }
    sqlx::query("SELECT user_id FROM duel_players WHERE duel_id=$1 AND user_id=$2 FOR UPDATE")
        .bind(context.duel)
        .bind(user)
        .execute(&mut **tx)
        .await
        .map_err(|e| db(e, id))?;
    let seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE(max(seq),0) FROM duel_updates WHERE duel_id=$1 AND user_id=$2",
    )
    .bind(context.duel)
    .bind(user)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| db(e, id))?;
    if seq != context.last_seq {
        return Err(Failure::new(
            ApiError::Validation("The duel board changed during this run. Run it again.".into()),
            id,
        ));
    }
    Ok(())
}
