//! Ordered room controls. Level inputs come from the server content pack.
use crate::{AppState, RequestId, http, models::RoomEvent};
use cogore_content::{BoardCheckpoint, BoardSnapshot, LevelType, PlayerAnswer};
use cogore_sim::{SimInput, SimOptions, Simulator};
use cogore_sync::{
    Error,
    room::{RoomCommand, RoomFuture, RoomHandler, RoomRunState, RoomRunStatus, RoomState},
    token::{Claims, Role},
};
use serde_json::Value;
use sqlx::{Row, postgres::PgRow};
use time::OffsetDateTime;
use uuid::Uuid;

pub struct Control {
    state: AppState,
}
impl Control {
    pub fn new(mut state: AppState) -> Self {
        // Do not retain the sync actor through its own callback.
        state.sync = None;
        Self { state }
    }
    fn pool(&self) -> Result<&sqlx::PgPool, Error> {
        self.state.pool.as_ref().ok_or(Error::Storage)
    }
    fn simulator(&self, input: &SimInput) -> Result<Simulator, Error> {
        let pack = self.state.content.as_ref().ok_or(Error::Storage)?;
        let prices = pack
            .prices
            .get(&input.level.price_table)
            .ok_or(Error::Invalid)?;
        Ok(Simulator::new(
            pack.catalog.clone(),
            pack.protocols.clone(),
            pack.network.clone(),
            prices.clone(),
        ))
    }
    async fn check_input(&self, input: SimInput) -> Result<(), Error> {
        let simulator = self.simulator(&input)?;
        let permit = self
            .state
            .simulations
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Busy)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            if input.level.lab.is_some() || input.lab.is_some() {
                simulator.run(&input).map(|_| ())
            } else {
                simulator.engine(&input).map(|_| ())
            }
        })
        .await
        .map_err(|_| Error::Storage)?
        .map_err(|_| Error::Invalid)
    }
    async fn finish(&self, run: &mut Run) -> Result<(), Error> {
        if run.tick < run.input.level.time.ticks {
            return Ok(());
        }
        if run.report.is_none() {
            let simulator = self.simulator(&run.input)?;
            let input = run.input.clone();
            let permit = self
                .state
                .simulations
                .clone()
                .try_acquire_owned()
                .map_err(|_| Error::Busy)?;
            let report = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                simulator.run(&input).map(|out| out.report)
            })
            .await
            .map_err(|_| Error::Storage)?
            .map_err(|_| Error::Invalid)?;
            run.report = Some(report);
        }
        run.status = "complete".into();
        Ok(())
    }
    async fn command_inner(
        &self,
        claims: &Claims,
        command: RoomCommand,
        board: BoardSnapshot,
    ) -> Result<Vec<Value>, Error> {
        if claims.role != Role::Editor {
            return Err(Error::Permission);
        }
        let mut tx = self.pool()?.begin().await.map_err(storage)?;
        let room=sqlx::query("SELECT r.*,m.role AS member_role FROM rooms r JOIN room_members m ON m.room_id=r.id AND m.user_id=$2 WHERE r.board_id=$1 AND r.closed_at IS NULL FOR UPDATE OF r").bind(&claims.doc_id).bind(claims.user_id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::Permission)?;
        if room.get::<&str, _>("member_role") == "viewer" {
            return Err(Error::Permission);
        }
        let room_id: String = room.get("id");
        let old_driver: Option<Uuid> = room.get("driver_id");
        let mut driver = old_driver;
        let now = self.state.clock.now();
        let mut run = read_run(&mut tx, &room_id).await?;
        if let Some(run) = &mut run {
            run.advance(now);
            run.capture(&board)?;
        }
        let mut events = vec![];
        match &command {
            RoomCommand::TakeControl => {
                if driver.is_some_and(|user| user != claims.user_id) {
                    return Err(Error::Permission);
                }
                driver = Some(claims.user_id);
            }
            RoomCommand::ReleaseControl => {
                if driver != Some(claims.user_id) {
                    return Err(Error::Permission);
                }
                driver = None;
                if let Some(run) = &mut run
                    && run.status == "running"
                {
                    run.status = "paused".into();
                }
            }
            _ => {
                if driver != Some(claims.user_id) {
                    return Err(Error::Permission);
                }
                match &command {
                    RoomCommand::Start {
                        level_ref,
                        answer,
                        lab,
                    } => {
                        if level_ref.len() > 128 {
                            return Err(Error::Invalid);
                        }
                        self.state
                            .auth
                            .as_ref()
                            .ok_or(Error::Storage)?
                            .rate_limit("room.start", claims.user_id.as_bytes(), 30, 60)
                            .await
                            .map_err(|_| Error::Limit)?;
                        let pack = self.state.content.as_ref().ok_or(Error::Storage)?;
                        let (built, _) = super::runs::resolve_level(
                            &self.state,
                            pack,
                            level_ref,
                            &RequestId(Uuid::now_v7().to_string()),
                        )
                        .await
                        .map_err(|_| Error::Invalid)?;
                        let answer_valid = matches!(
                            (built.spec.level_type, answer),
                            (LevelType::Estimate, Some(PlayerAnswer::Estimate { .. }))
                                | (LevelType::Order, Some(PlayerAnswer::Order { .. }))
                                | (LevelType::Choose, Some(PlayerAnswer::Choose { .. }))
                                | (
                                    LevelType::Build
                                        | LevelType::Fix
                                        | LevelType::Tune
                                        | LevelType::Survive,
                                    None
                                )
                        );
                        if !answer_valid || lab.is_some() && built.spec.lab.is_none() {
                            return Err(Error::Invalid);
                        }
                        let canonical = cogore_content::canonical_json(&board, &pack.catalog)
                            .map_err(|_| Error::Invalid)?;
                        let hash = blake3::hash(canonical.as_bytes()).to_hex().to_string();
                        let resume = run.as_ref().is_some_and(|run| {
                            run.status == "paused"
                                && run.level_ref == *level_ref
                                && run.board_hash == hash
                                && serde_json::to_value(&run.input.answer).ok()
                                    == serde_json::to_value(answer).ok()
                                && serde_json::to_value(&run.input.lab).ok()
                                    == serde_json::to_value(lab).ok()
                        });
                        if resume {
                            run.as_mut().unwrap().status = "running".into();
                        } else {
                            let input = SimInput {
                                seed: built.spec.seed,
                                level: built.spec,
                                board,
                                options: SimOptions {
                                    sandbox: false,
                                    timeline: false,
                                    visual: false,
                                    ..Default::default()
                                },
                                answer: answer.clone(),
                                lab: lab.clone(),
                                checkpoints: vec![],
                                par: Some(built.par),
                            };
                            self.check_input(input.clone()).await?;
                            let next = Run {
                                run_id: Uuid::now_v7(),
                                level_ref: level_ref.clone(),
                                input,
                                board_hash: hash,
                                tick: 0,
                                max_tick: 0,
                                speed: 1.0,
                                status: "running".into(),
                                started_at: now,
                                updated_at: now,
                                report: None,
                                revision: run.as_ref().map_or(0, |run| run.revision + 1),
                            };
                            events.push(value(RoomEvent::RunStarted {
                                run_id: next.run_id.to_string(),
                                started_at: http::time(now),
                            }));
                            run = Some(next);
                        }
                    }
                    RoomCommand::Pause => {
                        let run = run.as_mut().ok_or(Error::Invalid)?;
                        if run.status == "running" {
                            run.status = "paused".into();
                        }
                    }
                    RoomCommand::Step { ticks } => {
                        if *ticks == 0 || *ticks > 1200 {
                            return Err(Error::Invalid);
                        }
                        let run = run.as_mut().ok_or(Error::Invalid)?;
                        run.status = "paused".into();
                        run.tick = run
                            .tick
                            .saturating_add(*ticks)
                            .min(run.input.level.time.ticks);
                        run.max_tick = run.max_tick.max(run.tick);
                    }
                    RoomCommand::Speed { multiplier } => {
                        if !multiplier.is_finite() || !(0.25..=8.0).contains(multiplier) {
                            return Err(Error::Invalid);
                        }
                        run.as_mut().ok_or(Error::Invalid)?.speed = *multiplier;
                    }
                    RoomCommand::Scrub { tick } => {
                        let run = run.as_mut().ok_or(Error::Invalid)?;
                        if run.status == "running" || *tick > run.max_tick {
                            return Err(Error::Invalid);
                        }
                        run.tick = *tick;
                        run.status = "paused".into();
                    }
                    _ => unreachable!(),
                }
            }
        }
        if driver != old_driver {
            sqlx::query("UPDATE rooms SET driver_id=$2 WHERE id=$1")
                .bind(&room_id)
                .bind(driver)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            events.push(value(RoomEvent::DriverChanged {
                user_id: driver.map(|id| id.to_string()),
            }));
        }
        if let Some(run) = &mut run {
            self.finish(run).await?;
            run.revision += 1;
            run.updated_at = now;
            save_run(&mut tx, &room_id, run).await?;
        }
        tx.commit().await.map_err(storage)?;
        events.push(value(RoomEvent::RunControl {
            actor_id: claims.user_id.to_string(),
            command,
        }));
        events.push(state_value(&room_id, driver, now, run));
        Ok(events)
    }
    async fn tick_inner(
        &self,
        doc: &str,
        connected: Vec<Uuid>,
        board: BoardSnapshot,
    ) -> Result<Vec<Value>, Error> {
        let mut tx = self.pool()?.begin().await.map_err(storage)?;
        let Some(room) = sqlx::query(
            "SELECT id,driver_id FROM rooms WHERE board_id=$1 AND closed_at IS NULL FOR UPDATE",
        )
        .bind(doc)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        else {
            return Ok(vec![]);
        };
        let room_id: String = room.get("id");
        let old_driver: Option<Uuid> = room.get("driver_id");
        let driver = old_driver.filter(|id| connected.contains(id));
        let now = self.state.clock.now();
        let mut events = vec![];
        if driver != old_driver {
            sqlx::query("UPDATE rooms SET driver_id=$2 WHERE id=$1")
                .bind(&room_id)
                .bind(driver)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            events.push(value(RoomEvent::DriverChanged {
                user_id: driver.map(|id| id.to_string()),
            }));
        }
        let mut run = read_run(&mut tx, &room_id).await?;
        let mut changed = driver != old_driver;
        if let Some(run) = &mut run {
            let old = (run.tick, run.status.clone(), run.input.checkpoints.len());
            run.advance(now);
            run.capture(&board)?;
            if driver.is_none() && run.status == "running" {
                run.status = "paused".into();
            }
            self.finish(run).await?;
            if old != (run.tick, run.status.clone(), run.input.checkpoints.len()) {
                run.revision += 1;
                save_run(&mut tx, &room_id, run).await?;
                changed = true;
            }
        }
        tx.commit().await.map_err(storage)?;
        if changed {
            events.push(state_value(&room_id, driver, now, run));
        }
        Ok(events)
    }
}
impl RoomHandler for Control {
    fn notifications<'a>(
        &'a self,
        doc: &'a str,
        messages: Vec<Uuid>,
    ) -> RoomFuture<'a, Vec<Value>> {
        Box::pin(async move {
            if messages.len() > 64 {
                return Err(Error::Limit);
            }
            let rows = sqlx::query("SELECT m.* FROM room_messages m JOIN rooms r ON r.id=m.room_id WHERE r.board_id=$1 AND r.closed_at IS NULL AND m.id=ANY($2)")
                .bind(doc).bind(&messages).fetch_all(self.pool()?).await.map_err(storage)?;
            let mut events = Vec::with_capacity(rows.len());
            for id in messages {
                if let Some(row) = rows.iter().find(|row| row.get::<Uuid, _>("id") == id) {
                    let mut message = super::rooms::chat(row);
                    if matches!(message.status, crate::models::ChatStatus::Hidden) {
                        message.text.clear();
                    }
                    events.push(value(RoomEvent::Chat(message)));
                }
            }
            Ok(events)
        })
    }
    fn command<'a>(
        &'a self,
        claims: &'a Claims,
        command: RoomCommand,
        board: BoardSnapshot,
    ) -> RoomFuture<'a, Vec<Value>> {
        Box::pin(self.command_inner(claims, command, board))
    }
    fn tick<'a>(
        &'a self,
        doc: &'a str,
        connected: Vec<Uuid>,
        board: BoardSnapshot,
    ) -> RoomFuture<'a, Vec<Value>> {
        Box::pin(self.tick_inner(doc, connected, board))
    }
    fn state<'a>(&'a self, doc: &'a str) -> RoomFuture<'a, Option<Value>> {
        Box::pin(async move {
            let mut tx = self.pool()?.begin().await.map_err(storage)?;
            let Some(row) = sqlx::query(
                "SELECT id,driver_id FROM rooms WHERE board_id=$1 AND closed_at IS NULL FOR UPDATE",
            )
            .bind(doc)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            else {
                return Ok(None);
            };
            let room: String = row.get("id");
            let run = read_run(&mut tx, &room).await?;
            tx.commit().await.map_err(storage)?;
            Ok(Some(state_value(
                &room,
                row.get("driver_id"),
                self.state.clock.now(),
                run,
            )))
        })
    }
}
struct Run {
    run_id: Uuid,
    level_ref: String,
    input: SimInput,
    board_hash: String,
    tick: u32,
    max_tick: u32,
    speed: f64,
    status: String,
    started_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    report: Option<cogore_sim::TestReport>,
    revision: i64,
}
impl Run {
    fn advance(&mut self, now: OffsetDateTime) {
        if self.status == "running" {
            let elapsed = (now - self.updated_at).as_seconds_f64().max(0.0);
            let ticks = (elapsed * self.speed / self.input.level.time.tick_seconds).floor() as u32;
            self.tick = self
                .tick
                .saturating_add(ticks)
                .min(self.input.level.time.ticks);
            self.max_tick = self.max_tick.max(self.tick);
            // Retain fractional tick time when no command changes the clock anchor.
            if ticks > 0 {
                self.updated_at += time::Duration::seconds_f64(
                    f64::from(ticks) * self.input.level.time.tick_seconds / self.speed,
                );
            }
        }
    }
    fn capture(&mut self, board: &BoardSnapshot) -> Result<(), Error> {
        if self.status != "running"
            || self.input.level.level_type != LevelType::Survive
            || self.tick >= self.input.level.time.ticks
        {
            return Ok(());
        }
        let previous = self
            .input
            .checkpoints
            .last()
            .map_or(&self.input.board, |checkpoint| &checkpoint.board);
        if serde_json::to_value(previous).map_err(|_| Error::Invalid)?
            != serde_json::to_value(board).map_err(|_| Error::Invalid)?
        {
            if self.input.checkpoints.len() >= 500 {
                return Err(Error::Limit);
            }
            // An accepted edit takes effect after the ticks already observed by all peers.
            let tick = self.tick.max(1);
            if self
                .input
                .checkpoints
                .last()
                .is_some_and(|last| last.tick == tick)
            {
                self.input.checkpoints.pop();
            }
            self.input.checkpoints.push(BoardCheckpoint {
                tick,
                board: board.clone(),
            });
            self.report = None;
        }
        Ok(())
    }
    fn wire(self) -> RoomRunState {
        RoomRunState {
            run_id: self.run_id.to_string(),
            level_ref: self.level_ref,
            board_hash: self.board_hash,
            tick: self.tick,
            speed: self.speed,
            status: match self.status.as_str() {
                "running" => RoomRunStatus::Running,
                "complete" => RoomRunStatus::Complete,
                _ => RoomRunStatus::Paused,
            },
            started_at: http::time(self.started_at),
            updated_at: http::time(self.updated_at),
            revision: self.revision.max(0) as u64,
            input: self.input,
            report: self.report,
        }
    }
}
async fn read_run(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    room: &str,
) -> Result<Option<Run>, Error> {
    sqlx::query("SELECT * FROM room_runs WHERE room_id=$1")
        .bind(room)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .map(|row: PgRow| {
            Ok(Run {
                run_id: row.get("run_id"),
                level_ref: row.get("level_ref"),
                input: serde_json::from_value(row.get("input")).map_err(|_| Error::Storage)?,
                board_hash: row.get("board_hash"),
                tick: row.get::<i32, _>("tick") as u32,
                max_tick: row.get::<i32, _>("max_tick") as u32,
                speed: row.get("speed"),
                status: row.get("status"),
                started_at: row.get("started_at"),
                updated_at: row.get("updated_at"),
                report: row
                    .get::<Option<Value>, _>("report")
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| Error::Storage)?,
                revision: row.get("revision"),
            })
        })
        .transpose()
}
async fn save_run(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    room: &str,
    run: &Run,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO room_runs(room_id,run_id,level_ref,input,board_hash,tick,max_tick,speed,status,started_at,updated_at,report,revision) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) ON CONFLICT(room_id) DO UPDATE SET run_id=EXCLUDED.run_id,level_ref=EXCLUDED.level_ref,input=EXCLUDED.input,board_hash=EXCLUDED.board_hash,tick=EXCLUDED.tick,max_tick=EXCLUDED.max_tick,speed=EXCLUDED.speed,status=EXCLUDED.status,started_at=EXCLUDED.started_at,updated_at=EXCLUDED.updated_at,report=EXCLUDED.report,revision=EXCLUDED.revision").bind(room).bind(run.run_id).bind(&run.level_ref).bind(serde_json::to_value(&run.input).map_err(|_|Error::Invalid)?).bind(&run.board_hash).bind(run.tick as i32).bind(run.max_tick as i32).bind(run.speed).bind(&run.status).bind(run.started_at).bind(run.updated_at).bind(run.report.as_ref().map(serde_json::to_value).transpose().map_err(|_|Error::Invalid)?).bind(run.revision).execute(&mut **tx).await.map_err(storage)?;
    Ok(())
}
fn state_value(room: &str, driver: Option<Uuid>, now: OffsetDateTime, run: Option<Run>) -> Value {
    value(RoomEvent::State {
        state: Box::new(RoomState {
            room_id: room.into(),
            driver_id: driver.map(|id| id.to_string()),
            server_time: http::time(now),
            run: run.map(Run::wire),
        }),
    })
}
fn value(event: RoomEvent) -> Value {
    serde_json::to_value(event).expect("room event serializes")
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
