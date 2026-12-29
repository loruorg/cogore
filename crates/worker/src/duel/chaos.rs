use super::*;
use cogore_content::Event;

pub(super) const SECONDS: f64 = 60.0;

pub(super) fn evaluate(
    simulator: &Simulator,
    input: &SimInput,
    events: &[Event],
    elapsed: f64,
) -> Result<(cogore_sim::SimOutput, f64), cogore_sim::SimError> {
    let mut input = input.clone();
    let dt = input.level.time.tick_seconds;
    if dt > 1.0 {
        return Err(cogore_sim::SimError::Unsupported(
            "Chaos needs ticks of at most one second".into(),
        ));
    }
    let full_ticks = (SECONDS / dt).ceil() as u32;
    input.level.time.ticks = input.level.time.ticks.max(full_ticks);
    input.options.stop_on_fail = false;
    input.options.sandbox = false;
    let ticks = if elapsed >= SECONDS {
        full_ticks
    } else {
        (elapsed.max(0.0) / dt).floor() as u32
    };
    let mut engine = simulator.engine(&input)?;
    for event in events {
        engine.inject(event.clone())?;
    }
    let mut slo = 0.0;
    for tick in 0..ticks {
        engine.step(1)?;
        if engine.frame().targets.iter().all(|target| target.pass) {
            slo += (SECONDS - f64::from(tick) * dt).clamp(0.0, dt);
        }
    }
    let output = engine.output();
    if output.report.limits.iter().any(|limit| !limit.pass) {
        slo = 0.0;
    }
    Ok((output, slo.min(SECONDS)))
}

pub(super) async fn events(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    duel: Uuid,
    user: Uuid,
) -> Result<Vec<Event>, JobError> {
    let values:Vec<serde_json::Value>=sqlx::query_scalar("SELECT event FROM duel_chaos_cards WHERE duel_id=$1 AND target_user_id=$2 AND used_at IS NOT NULL ORDER BY used_at,id").bind(duel).bind(user).fetch_all(&mut **tx).await?;
    values
        .into_iter()
        .map(|value| serde_json::from_value(value).map_err(|_| JobError::Invalid))
        .collect()
}

impl Worker {
    pub(super) async fn start_chaos(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        duel: Uuid,
        level: &LevelSpec,
        players: &[Player],
    ) -> Result<(), JobError> {
        if players.len() != 2 {
            return Err(JobError::Invalid);
        }
        let starts = self.clock.now();
        let ends = starts + time::Duration::seconds(60);
        for player in players {
            sqlx::query("UPDATE duel_players SET final_board=$3,chaos_edits=$4 WHERE duel_id=$1 AND user_id=$2").bind(duel).bind(player.user).bind(json!(player.board)).bind(player.edits as i32).execute(&mut **tx).await?;
            let opponent = players
                .iter()
                .find(|other| other.user != player.user)
                .ok_or(JobError::Invalid)?;
            let kinds = [
                (
                    "kill_zone",
                    opponent
                        .board
                        .zones
                        .iter()
                        .map(|zone| zone.id.clone())
                        .collect::<Vec<_>>(),
                ),
                (
                    "spike_traffic",
                    level
                        .traffic
                        .classes
                        .iter()
                        .map(|class| class.id.clone())
                        .collect(),
                ),
                (
                    "link_latency200ms",
                    opponent
                        .board
                        .connections
                        .iter()
                        .map(|link| link.id.clone())
                        .collect(),
                ),
            ];
            for (kind, targets) in kinds {
                sqlx::query("INSERT INTO duel_chaos_cards(id,duel_id,user_id,target_user_id,kind,allowed_targets) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(duel_id,user_id,kind) DO NOTHING").bind(Uuid::now_v7()).bind(duel).bind(player.user).bind(opponent.user).bind(kind).bind(json!(targets)).execute(&mut **tx).await?;
            }
        }
        sqlx::query(
            "UPDATE duels SET status='judging',chaos_started_at=$2,chaos_ends_at=$3 WHERE id=$1",
        )
        .bind(duel)
        .bind(starts)
        .bind(ends)
        .execute(&mut **tx)
        .await?;
        schedule(tx, duel, starts + time::Duration::seconds(1), 1).await
    }

    pub(crate) async fn tick_chaos(&self, job: &Job) -> Result<(), JobError> {
        let duel: Uuid = serde_json::from_value(
            job.payload
                .get("duelId")
                .cloned()
                .ok_or(JobError::Invalid)?,
        )
        .map_err(|_| JobError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("SELECT * FROM duels WHERE id=$1 FOR UPDATE")
            .bind(duel)
            .fetch_one(&mut *tx)
            .await?;
        if matches!(row.get::<&str, _>("status"), "finished" | "cancelled") {
            return Ok(());
        }
        let starts: time::OffsetDateTime = row
            .try_get("chaos_started_at")
            .map_err(|_| JobError::Invalid)?;
        let ends: time::OffsetDateTime = row
            .try_get("chaos_ends_at")
            .map_err(|_| JobError::Invalid)?;
        let now = self.clock.now();
        if now >= ends {
            tx.rollback().await?;
            return self.judge_duel(job).await;
        }
        if now < starts {
            return Err(JobError::Invalid);
        }
        let pack = self.duel_pack(&row).await?;
        let level: LevelSpec =
            serde_json::from_value(row.get("level_spec")).map_err(|_| JobError::Invalid)?;
        let par: ParValues =
            serde_json::from_value(row.get("par")).map_err(|_| JobError::Invalid)?;
        let simulator = Simulator::new(
            pack.catalog,
            pack.protocols,
            pack.network,
            pack.prices
                .get(&level.price_table)
                .cloned()
                .ok_or(JobError::NotConfigured)?,
        );
        let seed: u64 = row
            .get::<String, _>("seed")
            .parse()
            .map_err(|_| JobError::Invalid)?;
        let rows=sqlx::query("SELECT user_id,final_board,chaos_edits FROM duel_players WHERE duel_id=$1 ORDER BY user_id").bind(duel).fetch_all(&mut *tx).await?;
        let mut inputs = Vec::new();
        for player in rows {
            let user: Uuid = player.get("user_id");
            let input = SimInput {
                level: level.clone(),
                board: serde_json::from_value(player.get("final_board"))
                    .map_err(|_| JobError::Invalid)?,
                seed,
                options: SimOptions {
                    sandbox: false,
                    edits: Some(player.get::<i32, _>("chaos_edits") as u32),
                    visual: false,
                    timeline: false,
                    ..Default::default()
                },
                answer: None,
                checkpoints: vec![],
                lab: None,
                par: Some(par.clone()),
            };
            inputs.push((user, input, events(&mut tx, duel, user).await?));
        }
        let elapsed = (now - starts).as_seconds_f64();
        let results = tokio::task::spawn_blocking(move || {
            inputs
                .into_iter()
                .map(|(user, input, events)| (user, evaluate(&simulator, &input, &events, elapsed)))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|_| JobError::Invalid)?;
        for (user, result) in results {
            let slo = match result {
                Ok((_, slo)) => slo,
                Err(cogore_sim::SimError::Invalid(_)) => 0.0,
                Err(cogore_sim::SimError::Unsupported(_)) => return Err(JobError::NotConfigured),
            };
            sqlx::query("UPDATE duel_players SET slo_seconds=$3 WHERE duel_id=$1 AND user_id=$2")
                .bind(duel)
                .bind(user)
                .bind(slo)
                .execute(&mut *tx)
                .await?;
        }
        let next = (elapsed.floor() as i64 + 1).min(60);
        schedule(&mut tx, duel, starts + time::Duration::seconds(next), next).await?;
        tx.commit().await?;
        Ok(())
    }
}
async fn schedule(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    duel: Uuid,
    at: time::OffsetDateTime,
    second: i64,
) -> Result<(), JobError> {
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'duel.chaos.tick',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(json!({"duelId":duel})).bind(at).bind(format!("duel.chaos.tick:{duel}:{second}")).execute(&mut **tx).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_chaos_time_recovers_after_cards_and_respects_hard_limits() {
        // Source content only: the test must not need a built development pack.
        let level: cogore_content::LevelSpec = serde_json::from_str(include_str!(
            "../../../../packages/content/levels/signal/signal-01.json"
        ))
        .unwrap();
        let board: BoardSnapshot = serde_json::from_str(include_str!(
            "../../../../packages/content/levels/signal/signal-01.ref.json"
        ))
        .unwrap();
        let resources = cogore_sim::resources::Resources::builtin();
        assert_eq!(resources.prices.version, level.price_table);
        let simulator = Simulator::new(
            resources.catalog.clone(),
            resources.protocols.clone(),
            resources.network.clone(),
            resources.prices.clone(),
        );
        let mut input = SimInput {
            level,
            board,
            seed: 313,
            options: SimOptions {
                sandbox: false,
                edits: Some(1),
                timeline: false,
                visual: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        let (_, clear) = evaluate(&simulator, &input, &[], SECONDS).unwrap();
        assert!((clear - SECONDS).abs() < 1e-8);
        let events = [Event::Fail {
            at: 0.0,
            part: None,
            zone: Some("box-a".into()),
            duration: Some(20.0),
        }];
        let (_, attack) = evaluate(&simulator, &input, &events, SECONDS).unwrap();
        assert!(attack > 0.0 && attack < clear, "{attack}");
        let (_, during) = evaluate(&simulator, &input, &events, 10.0).unwrap();
        assert!(during < attack);
        input.level.time.ticks = 1200;
        input.level.events.push(Event::Fail {
            at: 90.0,
            part: None,
            zone: Some("box-a".into()),
            duration: Some(1.0),
        });
        let (_, long_level) = evaluate(&simulator, &input, &[], SECONDS).unwrap();
        assert!((long_level - clear).abs() < 1e-8);
        let mut coarse = input.clone();
        coarse.level.time.tick_seconds = 60.0;
        assert!(matches!(
            evaluate(
                &simulator,
                &coarse,
                &[Event::Fail {
                    at: 10.0,
                    part: None,
                    zone: Some("box-a".into()),
                    duration: Some(20.0)
                }],
                SECONDS
            ),
            Err(cogore_sim::SimError::Unsupported(_))
        ));
        input.level.limits.budget_usd_per_month = Some(0.01);
        let (output, over_budget) = evaluate(&simulator, &input, &[], SECONDS).unwrap();
        assert!(output.report.limits.iter().any(|limit| !limit.pass));
        assert_eq!(over_budget, 0.0);
    }
}
