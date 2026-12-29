use crate::{Job, JobError, Worker};
use cogore_common::rating::Rating;
use cogore_content::{BoardSnapshot, CorePack, LevelSpec, ParValues};
use cogore_sim::{SimInput, SimOptions, Simulator};
use object_store::{ObjectStoreExt, path::Path};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

mod chaos;
mod rewards;

struct Player {
    user: Uuid,
    ghost: bool,
    board: BoardSnapshot,
    proof: bool,
    review: bool,
    edits: u32,
}
impl Worker {
    async fn duel_pack(&self, row: &sqlx::postgres::PgRow) -> Result<CorePack, JobError> {
        let key: String = row.get("core_key");
        let store = self.private.as_ref().ok_or(JobError::NotConfigured)?;
        let object = store.get(&Path::from(key)).await?;
        if object.meta.size > 64 * 1024 * 1024 {
            return Err(JobError::Invalid);
        }
        let pack: CorePack =
            serde_json::from_slice(&object.bytes().await?).map_err(|_| JobError::Invalid)?;
        if pack.sim_version != cogore_sim::SIM_VERSION
            || pack.content_version != row.get::<String, _>("content_version")
        {
            return Err(JobError::NotConfigured);
        }
        Ok(pack)
    }

    pub(crate) async fn judge_duel(&self, job: &Job) -> Result<(), JobError> {
        let duel: Uuid = serde_json::from_value(
            job.payload
                .get("duelId")
                .cloned()
                .ok_or(JobError::Invalid)?,
        )
        .map_err(|_| JobError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        let guard = self.lock_duel_accounts(&mut tx, duel).await?;
        let row = sqlx::query("SELECT * FROM duels WHERE id=$1 FOR UPDATE")
            .bind(duel)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(JobError::Invalid)?;
        if matches!(row.get::<&str, _>("status"), "finished" | "cancelled") {
            return Ok(());
        }
        let ends: time::OffsetDateTime = row.get("ends_at");
        if self.clock.now() < ends {
            return Err(JobError::Invalid);
        }
        if !self.prepare_duel_rewards(&mut tx, duel, &guard).await? {
            self.check_duel_lease(job, &mut tx).await?;
            tx.commit().await?;
            return Err(JobError::Continue);
        }
        let pack = self.duel_pack(&row).await?;
        let chaos = row.get::<&str, _>("mode") == "chaos";
        let chaos_started: Option<time::OffsetDateTime> = row.get("chaos_started_at");
        if chaos_started.is_some()
            && self.clock.now() < row.get::<time::OffsetDateTime, _>("chaos_ends_at")
        {
            return Ok(());
        }
        let level: LevelSpec =
            serde_json::from_value(row.get("level_spec")).map_err(|_| JobError::Invalid)?;
        let par: ParValues =
            serde_json::from_value(row.get("par")).map_err(|_| JobError::Invalid)?;
        let seed: u64 = row
            .get::<String, _>("seed")
            .parse()
            .map_err(|_| JobError::Invalid)?;
        let started: time::OffsetDateTime = row.get("started_at");
        let price = pack
            .prices
            .get(&level.price_table)
            .cloned()
            .ok_or(JobError::NotConfigured)?;
        let simulator = Simulator::new(
            pack.catalog.clone(),
            pack.protocols.clone(),
            pack.network.clone(),
            price,
        );
        let rows =
            sqlx::query("SELECT * FROM duel_players WHERE duel_id=$1 ORDER BY user_id FOR UPDATE")
                .bind(duel)
                .fetch_all(&mut *tx)
                .await?;
        if rows.len() != 2 {
            return Err(JobError::Invalid);
        }
        let mut players = Vec::new();
        for row in rows {
            let user: Uuid = row.get("user_id");
            let ghost: bool = row.get("is_ghost");
            let mut doc = cogore_sync::document::decode(&row.get::<Vec<u8>, _>("initial_update"))
                .map_err(|_| JobError::Invalid)?;
            let updates=sqlx::query("SELECT update_data FROM duel_updates WHERE duel_id=$1 AND user_id=$2 AND received_at>=$3 AND received_at<$4 ORDER BY seq").bind(duel).bind(user).bind(started).bind(ends).fetch_all(&mut *tx).await?;
            let mut edits = 0;
            for update in &updates {
                let next = cogore_sync::document::candidate(
                    &doc,
                    &update.get::<Vec<u8>, _>("update_data"),
                )
                .map_err(|_| JobError::Invalid)?;
                if cogore_sync::document::simulation_snapshot(&doc)
                    .map_err(|_| JobError::Invalid)?
                    != cogore_sync::document::simulation_snapshot(&next)
                        .map_err(|_| JobError::Invalid)?
                {
                    edits += 1;
                }
                doc = next;
            }
            if ghost {
                let report: serde_json::Value =
                    sqlx::query_scalar("SELECT report FROM runs WHERE id=$1 AND verified")
                        .bind(row.get::<Uuid, _>("ghost_run_id"))
                        .fetch_one(&mut *tx)
                        .await?;
                edits = report
                    .get("edits")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or(JobError::Invalid)?;
            }
            let board = if ghost {
                serde_json::from_value(row.get("final_board")).map_err(|_| JobError::Invalid)?
            } else {
                cogore_sync::document::simulation_snapshot(&doc).map_err(|_| JobError::Invalid)?
            };
            players.push(Player {
                user,
                ghost,
                board,
                proof: ghost || edits > 0,
                review: row.get("review_required"),
                edits,
            });
        }
        if chaos && chaos_started.is_none() {
            self.start_chaos(&mut tx, duel, &level, &players).await?;
            tx.commit().await?;
            return Ok(());
        }
        let mut card_events = Vec::new();
        for player in &players {
            card_events.push(if chaos {
                chaos::events(&mut tx, duel, player.user).await?
            } else {
                vec![]
            });
        }
        // The locked duel row excludes late edits and duplicate judges through commit.
        sqlx::query("UPDATE duels SET status='judging' WHERE id=$1")
            .bind(duel)
            .execute(&mut *tx)
            .await?;
        let inputs: Vec<_> = players
            .iter()
            .map(|p| SimInput {
                level: level.clone(),
                board: p.board.clone(),
                seed,
                options: SimOptions {
                    sandbox: false,
                    edits: Some(p.edits),
                    timeline: false,
                    visual: false,
                    ..Default::default()
                },
                answer: None,
                checkpoints: Vec::new(),
                lab: None,
                par: Some(par.clone()),
            })
            .collect();
        let results = tokio::task::spawn_blocking(move || {
            inputs
                .iter()
                .zip(&card_events)
                .map(|(input, events)| {
                    if chaos {
                        chaos::evaluate(&simulator, input, events, chaos::SECONDS)
                    } else {
                        simulator.run(input).map(|output| (output, 0.0))
                    }
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|_| JobError::Invalid)?;
        let mut scores = Vec::new();
        for (player, result) in players.iter().zip(results) {
            let score = match result {
                Ok((output, slo)) => {
                    let run = Uuid::now_v7();
                    let canonical =
                        cogore_content::board::canonical_json(&player.board, &pack.catalog)
                            .map_err(|_| JobError::Invalid)?;
                    let hash = blake3::hash(canonical.as_bytes()).to_hex().to_string();
                    let score = if chaos {
                        (slo * 1000.0).round() as i32
                    } else if output.report.pass {
                        i32::from(output.report.composite_score)
                    } else {
                        0
                    };
                    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at,duel_id) VALUES($1,$2,$3,'duel',$4,$5,$6,$7,$8,'null',$9,$10,$11,$12,$13)").bind(run).bind(player.user).bind(&level.id).bind(hash).bind(json!(player.board)).bind(seed.to_string()).bind(&output.report.sim_version).bind(json!(output.report)).bind(score).bind(player.proof&&!player.review).bind((ends-started).whole_milliseconds() as i64).bind(self.clock.now()).bind(duel).execute(&mut *tx).await?;
                    sqlx::query("UPDATE duel_players SET run_id=$3,score=$4,final_board=$5,slo_seconds=$6 WHERE duel_id=$1 AND user_id=$2").bind(duel).bind(player.user).bind(run).bind(score).bind(json!(player.board)).bind(slo).execute(&mut *tx).await?;
                    score
                }
                Err(cogore_sim::SimError::Invalid(reason)) => {
                    let run = Uuid::now_v7();
                    let reason: String = reason.chars().take(300).collect();
                    let hash = blake3::hash(
                        &serde_json::to_vec(&player.board).map_err(|_| JobError::Invalid)?,
                    )
                    .to_hex()
                    .to_string();
                    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at,duel_id) VALUES($1,$2,$3,'duel',$4,$5,$6,$7,'null','null',0,false,$8,$9,$10)").bind(run).bind(player.user).bind(&level.id).bind(hash).bind(json!(player.board)).bind(seed.to_string()).bind(cogore_sim::SIM_VERSION).bind((ends-started).whole_milliseconds() as i64).bind(self.clock.now()).bind(duel).execute(&mut *tx).await?;
                    sqlx::query("UPDATE duel_players SET score=0,final_board=$3,run_id=$4,invalid_reason=$5 WHERE duel_id=$1 AND user_id=$2").bind(duel).bind(player.user).bind(json!(player.board)).bind(run).bind(reason).execute(&mut *tx).await?;
                    0
                }
                Err(cogore_sim::SimError::Unsupported(_)) => return Err(JobError::NotConfigured),
            };
            scores.push(score);
        }
        let winner = if scores[0] == scores[1] {
            None
        } else {
            Some(players[usize::from(scores[1] > scores[0])].user)
        };
        let review = players.iter().any(|p| p.review);
        self.check_duel_lease(job, &mut tx).await?;
        let settled = if !review {
            self.apply_duel_rating(&mut tx, duel, winner, &pack).await?
        } else {
            self.clock.now()
        };
        sqlx::query("UPDATE duels SET status='finished',winner_id=$2,judged_at=$3,review_required=$4,rating_status=CASE WHEN $4 THEN 'review' ELSE 'rated' END,settled_at=CASE WHEN $4 THEN NULL ELSE $3 END WHERE id=$1").bind(duel).bind(winner).bind(settled).bind(review).execute(&mut *tx).await?;
        if !review {
            self.award_duel_mark(&mut tx, duel, winner, settled).await?;
        }
        if review {
            sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,scores,status,created_at,details) VALUES($1,'duel',$2,'An early full-board update needs review.','{}','new',$3,$4)").bind(Uuid::now_v7()).bind(duel.to_string()).bind(self.clock.now()).bind(json!({"duelId":duel,"reason":"early_bulk_update"})).execute(&mut *tx).await?;
        }
        for player in players.iter().filter(|player| !player.ghost) {
            cogore_auth::notice_delivery::refresh(&mut tx, player.user, self.clock.now()).await?;
        }
        self.lock_stats_lease(job, &mut tx).await?;
        cogore_db::notice_history::finalize(&mut tx, self.clock.now()).await?;
        // The lease row is already held. A clock wait at the acceptance fence
        // must roll back a result whose lease has since ended.
        self.check_duel_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn settle_duel(&self, job: &Job) -> Result<(), JobError> {
        let duel: Uuid = serde_json::from_value(
            job.payload
                .get("duelId")
                .cloned()
                .ok_or(JobError::Invalid)?,
        )
        .map_err(|_| JobError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        let guard = self.lock_duel_accounts(&mut tx, duel).await?;
        let row = sqlx::query("SELECT * FROM duels WHERE id=$1 FOR UPDATE")
            .bind(duel)
            .fetch_one(&mut *tx)
            .await?;
        if matches!(row.get::<&str, _>("rating_status"), "rated" | "unranked") {
            return Ok(());
        }
        if row.get::<&str, _>("status") != "finished" || row.get::<bool, _>("review_required") {
            return Err(JobError::Invalid);
        }
        if !self.prepare_duel_rewards(&mut tx, duel, &guard).await? {
            self.check_duel_lease(job, &mut tx).await?;
            tx.commit().await?;
            return Err(JobError::Continue);
        }
        let pack = self.duel_pack(&row).await?;
        self.check_duel_lease(job, &mut tx).await?;
        let settled = self
            .apply_duel_rating(&mut tx, duel, row.get("winner_id"), &pack)
            .await?;
        sqlx::query("UPDATE duels SET rating_status='rated',settled_at=$2 WHERE id=$1")
            .bind(duel)
            .bind(settled)
            .execute(&mut *tx)
            .await?;
        self.award_duel_mark(&mut tx, duel, row.get("winner_id"), settled)
            .await?;
        self.check_duel_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
    async fn check_duel_lease(
        &self,
        job: &Job,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<(), JobError> {
        self.lock_stats_lease(job, tx).await?;
        // The row lock can wait. Use a new clock read after it is held.
        let live: bool = sqlx::query_scalar(
            "SELECT locked_until>$3 FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running'",
        )
        .bind(job.id)
        .bind(job.lease)
        .bind(self.clock.now())
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or(false);
        if !live {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
    async fn award_duel_mark(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        duel: Uuid,
        winner: Option<Uuid>,
        settled: time::OffsetDateTime,
    ) -> Result<(), JobError> {
        let Some(winner) = winner else {
            return Ok(());
        };
        // Rating settlement already holds the affected account lock. A legacy
        // win can support the count, but only this actual acceptance time earns
        // a new threshold award. Missing old timestamps are never invented.
        let wins: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM duels WHERE winner_id=$1 AND status='finished' AND rating_status='rated' AND NOT is_ghost ORDER BY id LIMIT 101")
            .bind(winner).fetch_all(&mut **tx).await?;
        if wins.len() == 100 && wins.contains(&duel) {
            cogore_db::marks::award(
                tx,
                winner,
                cogore_db::marks::Kind::Duel,
                settled,
                json!({"rule":1,"duelId":duel,"wins":wins,"source":"rated_live_duels"}),
            )
            .await?;
        }
        Ok(())
    }
    async fn apply_duel_rating(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        duel: Uuid,
        winner: Option<Uuid>,
        pack: &CorePack,
    ) -> Result<time::OffsetDateTime, JobError> {
        let rows=sqlx::query("SELECT p.*,r.rating,r.rd,r.vol,r.updated_at AS rating_updated_at FROM duel_players p JOIN ratings r ON r.user_id=p.user_id WHERE p.duel_id=$1 ORDER BY p.user_id FOR UPDATE OF r").bind(duel).fetch_all(&mut **tx).await?;
        if rows.len() != 2 {
            return Err(JobError::Invalid);
        }
        let settled = self.clock.now();
        let ratings: Vec<_> = rows
            .iter()
            .map(|row| {
                let ghost: bool = row.get("is_ghost");
                let rating = if ghost {
                    Rating {
                        rating: row.get("rating_before"),
                        deviation: row.get("rd_before"),
                        volatility: row.get("vol_before"),
                    }
                } else {
                    Rating {
                        rating: row.get("rating"),
                        deviation: row.get("rd"),
                        volatility: row.get("vol"),
                    }
                };
                let periods = if ghost {
                    0
                } else {
                    (settled - row.get::<time::OffsetDateTime, _>("rating_updated_at"))
                        .whole_days()
                        .clamp(0, 3650) as u32
                };
                rating.idle(periods).map_err(|_| JobError::Invalid)
            })
            .collect::<Result<_, _>>()?;
        for (index, row) in rows
            .iter()
            .enumerate()
            .filter(|(_, row)| !row.get::<bool, _>("is_ghost"))
        {
            let user: Uuid = row.get("user_id");
            let score = if winner.is_none() {
                0.5
            } else if winner == Some(user) {
                1.0
            } else {
                0.0
            };
            let next = ratings[index]
                .duel(ratings[1 - index], score, rows[1 - index].get("is_ghost"))
                .map_err(|_| JobError::Invalid)?;
            sqlx::query("UPDATE ratings SET rating=$2,rd=$3,vol=$4,games=games+1,updated_at=$5 WHERE user_id=$1").bind(user).bind(next.rating).bind(next.deviation).bind(next.volatility).bind(settled).execute(&mut **tx).await?;
            sqlx::query("UPDATE duel_players SET rating_after=$3 WHERE duel_id=$1 AND user_id=$2")
                .bind(duel)
                .bind(user)
                .bind(next.rating)
                .execute(&mut **tx)
                .await?;
            let delta = rewards::decide(
                tx,
                duel,
                user,
                rows[1 - index].get("user_id"),
                rows[1 - index].get("is_ghost"),
                winner,
                settled,
            )
            .await?;
            let xp: i64 = sqlx::query_scalar("UPDATE users SET xp=xp+$2 WHERE id=$1 RETURNING xp")
                .bind(user)
                .bind(delta)
                .fetch_one(&mut **tx)
                .await?;
            let levels: Vec<String> =
                sqlx::query_scalar("SELECT level_ref FROM verified_level_bests WHERE user_id=$1")
                    .bind(user)
                    .fetch_all(&mut **tx)
                    .await?;
            let worlds = levels
                .iter()
                .filter_map(|level| pack.levels.get(level))
                .map(|level| format!("{:?}", level.spec.world))
                .collect::<std::collections::BTreeSet<_>>()
                .len() as u8;
            let rev = cogore_common::progression::revision(xp as u64, worlds).to_string();
            // An archived pack can omit a world earned since the match started.
            sqlx::query("UPDATE users SET rev=GREATEST(rev,$2) WHERE id=$1")
                .bind(user)
                .bind(rev)
                .execute(&mut **tx)
                .await?;
        }
        Ok(settled)
    }
}
