use super::*;
use cogore_content::Event;

pub(super) async fn state(
    state: &AppState,
    duel: Uuid,
    user: Uuid,
    id: &RequestId,
) -> Result<Option<DuelChaosState>, Failure> {
    let row=sqlx::query("SELECT d.chaos_started_at,d.chaos_ends_at,mine.slo_seconds AS mine,other.slo_seconds AS other,other.board_id FROM duels d JOIN duel_players mine ON mine.duel_id=d.id AND mine.user_id=$2 JOIN duel_players other ON other.duel_id=d.id AND other.user_id<>$2 WHERE d.id=$1 AND d.mode='chaos' AND d.chaos_started_at IS NOT NULL").bind(duel).bind(user).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?;
    let Some(row) = row else { return Ok(None) };
    let cards =
        sqlx::query("SELECT * FROM duel_chaos_cards WHERE duel_id=$1 AND user_id=$2 ORDER BY kind")
            .bind(duel)
            .bind(user)
            .fetch_all(pool(state, id)?)
            .await
            .map_err(|e| db(e, id))?
            .into_iter()
            .map(|card| {
                Ok(DuelChaosCard {
                    id: card.get::<Uuid, _>("id").to_string(),
                    kind: serde_json::from_value(json!(card.get::<String, _>("kind")))
                        .map_err(|_| Failure::new(ApiError::Internal, id))?,
                    allowed_target_ids: serde_json::from_value(card.get("allowed_targets"))
                        .map_err(|_| Failure::new(ApiError::Internal, id))?,
                    used_at: card
                        .get::<Option<time::OffsetDateTime>, _>("used_at")
                        .map(http::time),
                    target_id: card.get("target_id"),
                })
            })
            .collect::<Result<Vec<_>, Failure>>()?;
    Ok(Some(DuelChaosState {
        starts_at: http::time(row.get("chaos_started_at")),
        ends_at: http::time(row.get("chaos_ends_at")),
        swapped_board_id: row.get("board_id"),
        cards,
        my_slo_seconds: row.get("mine"),
        opponent_slo_seconds: row.get("other"),
    }))
}

pub(super) async fn play(
    state: &AppState,
    user: Uuid,
    card: &str,
    target: &str,
    id: &RequestId,
) -> Result<(), Failure> {
    let card = Uuid::parse_str(card)
        .map_err(|_| Failure::new(ApiError::Validation("The card ID is invalid.".into()), id))?;
    if target.is_empty() || target.len() > 128 {
        return Err(Failure::new(
            ApiError::Validation("The card target is invalid.".into()),
            id,
        ));
    }
    let mut tx = pool(state, id)?.begin().await.map_err(|e| db(e, id))?;
    // Lock the phase before reading the card. The worker uses the same lock order.
    let row=sqlx::query("SELECT d.* FROM duels d JOIN duel_chaos_cards c ON c.duel_id=d.id WHERE c.id=$1 AND c.user_id=$2 FOR UPDATE OF d").bind(card).bind(user).fetch_optional(&mut *tx).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::Forbidden,id))?;
    let current = sqlx::query("SELECT * FROM duel_chaos_cards WHERE id=$1 FOR UPDATE")
        .bind(card)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    if let Some(previous) = current.get::<Option<String>, _>("target_id") {
        return if previous == target {
            Ok(())
        } else {
            Err(Failure::new(
                ApiError::Validation("This card was used on another target.".into()),
                id,
            ))
        };
    }
    let now = state.clock.now();
    let starts: time::OffsetDateTime = row.get("chaos_started_at");
    let ends: time::OffsetDateTime = row.get("chaos_ends_at");
    if row.get::<&str, _>("status") != "judging" || now < starts || now >= ends {
        return Err(Failure::new(
            ApiError::Validation("The Chaos phase is not active.".into()),
            id,
        ));
    }
    let allowed: Vec<String> = serde_json::from_value(current.get("allowed_targets"))
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
    if !allowed.iter().any(|value| value == target) {
        return Err(Failure::new(
            ApiError::Validation("The card target is not on the assigned board.".into()),
            id,
        ));
    }
    let at = (now - starts).as_seconds_f64();
    let event = match current.get::<&str, _>("kind") {
        "kill_zone" => Event::Fail {
            at,
            part: None,
            zone: Some(target.into()),
            duration: Some(20.0),
        },
        "spike_traffic" => Event::Spike {
            at,
            class: target.into(),
            factor: 2.0,
            duration: 20.0,
        },
        "link_latency200ms" => Event::LinkLatency {
            at,
            connection: target.into(),
            ms: 200.0,
            duration: Some(20.0),
        },
        _ => return Err(Failure::new(ApiError::Internal, id)),
    };
    sqlx::query("UPDATE duel_chaos_cards SET used_at=$2,target_id=$3,event=$4 WHERE id=$1")
        .bind(card)
        .bind(now)
        .bind(target)
        .bind(json!(event))
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    tx.commit().await.map_err(|e| db(e, id))?;
    Ok(())
}
