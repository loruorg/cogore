use super::*;
use cogore_content::{BoardSnapshot, CorePack};
use cogore_sim::{SimInput, SimOptions, Simulator, TestReport};

pub struct Source {
    pub kind: ShareKind,
    pub ref_id: String,
    pub board: BoardSnapshot,
    pub preview: BoardSnapshot,
    pub pack: std::sync::Arc<CorePack>,
    pub catalog: cogore_content::PartCatalog,
    pub path_selection: Option<cogore_content::path::PathSelection>,
    pub answer: Option<cogore_content::PlayerAnswer>,
    pub hint_tier: u8,
    pub level_ref: Option<String>,
    pub seed: Option<u64>,
    pub daily: Option<(i32, time::OffsetDateTime)>,
    pub report: Option<TestReport>,
    pub result: Option<ShareResult>,
    pub run_id: Option<String>,
    pub handle: Option<String>,
    pub fallback_title: String,
}
pub struct RunInput<'a> {
    pub source: RunShareSource,
    pub raw_board: Option<&'a serde_json::value::RawValue>,
}
pub async fn run(
    state: &AppState,
    source: RunInput<'_>,
    user: Option<Uuid>,
    daily_number: Option<u32>,
    locale: cogore_content::Locale,
    id: &RequestId,
) -> Result<Source, Failure> {
    let RunInput { source, raw_board } = source;
    let mut pack = state
        .content
        .clone()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let requested_level = match &source {
        RunShareSource::Snapshot { level_ref, .. } => Some(level_ref.as_str()),
        _ => None,
    };
    if requested_level.is_some_and(|level| level.starts_with("challenge:")) {
        return Err(invalid("Challenge sharing is unavailable.", id));
    }
    if let Some(number) = requested_level
        .and_then(|level| level.strip_prefix("daily:"))
        .and_then(|number| number.parse::<i32>().ok())
    {
        let version: Option<String> = sqlx::query_scalar("SELECT gen_meta->>'contentVersion' FROM daily_levels WHERE n=$1 AND date<=$2 AND (status='published' OR (status='ready' AND date=$2))").bind(number).bind(state.clock.now().date()).fetch_optional(pool(state,id)?).await.map_err(|_|unavailable(id))?.flatten();
        if version.as_deref() != Some(pack.content_version.as_str()) {
            return Err(invalid(
                "The exact content version for this daily is unavailable.",
                id,
            ));
        }
    }
    let (level_ref, board, seed, report, run_id, path_selection, answer, hint_tier) = match source {
        RunShareSource::Saved { run_id } => {
            let user = user.ok_or_else(|| Failure::new(ApiError::Unauthorized, id))?;
            let run = Uuid::parse_str(&run_id).map_err(|_| Failure::new(ApiError::NotFound, id))?;
            let row = sqlx::query("SELECT r.*,d.status AS duel_status FROM runs r LEFT JOIN duels d ON d.id=r.duel_id WHERE r.id=$1 AND r.user_id=$2 AND r.verified")
                .bind(run).bind(user).fetch_optional(pool(state,id)?).await.map_err(|_|unavailable(id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
            if row.get::<&str, _>("mode") == "challenge" {
                return Err(invalid("Challenge sharing is unavailable.", id));
            }
            if row.get::<Option<Uuid>, _>("duel_id").is_some()
                && row.get::<Option<&str>, _>("duel_status") != Some("finished")
            {
                return Err(invalid("The duel result is not ready.", id));
            }
            let level_ref: String = row.get("level_ref");
            let path = state.path_content.get(&level_ref);
            if let Some(path) = path {
                pack = std::sync::Arc::clone(&path.core);
            }
            let path_selection = if path.is_some() {
                let value: Option<Value> =
                    sqlx::query_scalar("SELECT selection FROM run_path_inputs WHERE run_id=$1")
                        .bind(run)
                        .fetch_optional(pool(state, id)?)
                        .await
                        .map_err(|_| unavailable(id))?;
                value
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| invalid("This run has invalid Path controls.", id))?
            } else {
                None
            };
            if row.get::<Option<&str>, _>("content_version") != Some(pack.content_version.as_str())
            {
                return Err(invalid(
                    "The exact content version for this run is unavailable.",
                    id,
                ));
            }
            let board =
                super::super::runs::load_board(state, row.get("board"), row.get("board_key"), id)
                    .await?;
            let report: TestReport = serde_json::from_value(row.get("report"))
                .map_err(|_| invalid("This run has no valid report.", id))?;
            (
                row.get::<String, _>("level_ref"),
                board,
                row.get::<String, _>("seed")
                    .parse::<u64>()
                    .map_err(|_| Failure::new(ApiError::Internal, id))?,
                Some(report),
                Some(run_id),
                path_selection,
                serde_json::from_value(
                    row.get::<Option<Value>, _>("answer").unwrap_or(Value::Null),
                )
                .map_err(|_| invalid("This run has an invalid answer.", id))?,
                u8::try_from(row.get::<i16, _>("hint_tier"))
                    .ok()
                    .filter(|value| *value <= 3)
                    .ok_or_else(|| invalid("This run has an invalid hint tier.", id))?,
            )
        }
        RunShareSource::Snapshot {
            level_ref,
            board,
            seed,
            answer,
            hint_tier,
            checkpoints,
            lab,
            path_selection,
        } => {
            if hint_tier > 3 {
                return Err(invalid("The hint tier is invalid.", id));
            }
            let path = state.path_content.get(&level_ref).cloned();
            if let Some(path) = &path {
                pack = std::sync::Arc::clone(&path.core);
            }
            if path.is_none() && path_selection.is_some() {
                return Err(invalid(
                    "Path controls require a configured Path level.",
                    id,
                ));
            }
            let (built, daily) =
                super::super::runs::resolve_level(state, &pack, &level_ref, id).await?;
            if daily.is_some() && seed != built.spec.seed {
                return Err(invalid("A daily share requires its fixed seed.", id));
            }
            let catalog = path.as_ref().map_or(&pack.catalog, |path| path.catalog());
            let board = cogore_content::canonicalize(&board, catalog)
                .map_err(|_| invalid("The board is invalid.", id))?;
            let simulator = Simulator::new(
                pack.catalog.clone(),
                pack.protocols.clone(),
                pack.network.clone(),
                pack.prices
                    .get(&built.spec.price_table)
                    .cloned()
                    .ok_or_else(|| unavailable(id))?,
            );
            let input = SimInput {
                level: built.spec,
                board: board.clone(),
                seed,
                answer: answer.clone(),
                checkpoints,
                lab: lab.map(|value| *value),
                par: Some(built.par),
                options: SimOptions {
                    sandbox: false,
                    timeline: false,
                    visual: false,
                    hint_tier,
                    ..Default::default()
                },
            };
            let permit = state
                .simulations
                .clone()
                .try_acquire_owned()
                .map_err(|_| Failure::new(ApiError::RateLimited, id))?;
            let selection = path_selection.clone();
            let raw = raw_board.map(ToOwned::to_owned);
            let report = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                if let Some(path) = path {
                    path.grade(&input, selection.as_ref(), raw.as_deref())
                        .map(|grade| grade.report().clone())
                } else {
                    simulator.run(&input).map(|output| output.report)
                }
            })
            .await
            .map_err(|_| Failure::new(ApiError::Internal, id))?
            .map_err(|error| invalid(&error.to_string(), id))?;
            (
                level_ref,
                board,
                seed,
                Some(report),
                None,
                path_selection,
                answer,
                hint_tier,
            )
        }
    };
    let (built, daily) = super::super::runs::resolve_level(state, &pack, &level_ref, id).await?;
    if daily_number.is_some_and(|number| {
        daily
            .as_ref()
            .is_none_or(|(n, _)| u32::try_from(*n).ok() != Some(number))
    }) {
        return Err(invalid("The daily number and level do not match.", id));
    }
    let day = daily.as_ref().map(|(_, date)| *date);
    let daily = daily.map(|(number, date)| {
        (
            number,
            (date.next_day().expect("valid daily date"))
                .midnight()
                .assume_utc(),
        )
    });
    let fallback_title = if let Some(date) = day {
        format!("Cogore Daily, {date}")
    } else {
        state
            .path_content
            .get(&level_ref)
            .and_then(|path| path.title(locale, &level_ref))
            .or_else(|| {
                state
                    .texts
                    .get(&locale)
                    .or_else(|| state.texts.get(&cogore_content::Locale::En))
                    .and_then(|text| text.levels.get(&level_ref))
                    .map(|text| text.title.as_str())
            })
            .unwrap_or("Cogore level")
            .to_owned()
    };
    let report_value = report.as_ref().expect("run report exists");
    let mut connection = pool(state, id)?
        .acquire()
        .await
        .map_err(|_| unavailable(id))?;
    let percentiles = super::super::runs::percentiles(
        &mut connection,
        &level_ref,
        report_value,
        user.is_none(),
        id,
    )
    .await?;
    let rank: Option<i64> = if let Some(run) = run_id.as_deref() {
        sqlx::query_scalar("SELECT (SELECT count(*)+1 FROM daily_results other WHERE other.n=current.n AND (other.score>current.score OR (other.score=current.score AND other.created_at<current.created_at))) FROM daily_results current WHERE current.run_id=$1")
        .bind(Uuid::parse_str(run).map_err(|_|Failure::new(ApiError::Internal,id))?).fetch_optional(&mut *connection).await.map_err(|_|unavailable(id))?
    } else {
        None
    };
    let result = Some(ShareResult {
        pass: report_value.pass,
        stars: report_value.stars,
        cost_usd_month: report_value.cost_usd_month,
        p99_ms: report_value.p99_ms,
        parts: report_value.parts,
        percentiles,
        rank: rank.map(|rank| rank as u32),
    });
    Ok(Source {
        kind: if daily_number.is_some() {
            ShareKind::Daily
        } else {
            ShareKind::Run
        },
        ref_id: run_id.clone().unwrap_or_else(|| level_ref.clone()),
        board,
        preview: built.spec.given,
        catalog: state
            .path_content
            .get(&level_ref)
            .map_or_else(|| pack.catalog.clone(), |path| path.catalog().clone()),
        path_selection,
        answer,
        hint_tier,
        pack,
        level_ref: Some(level_ref),
        seed: Some(seed),
        daily,
        report,
        result,
        run_id,
        handle: None,
        fallback_title,
    })
}
pub async fn board(
    state: &AppState,
    source: BoardShareSource,
    user: Option<Uuid>,
    id: &RequestId,
) -> Result<Source, Failure> {
    let pack = state
        .content
        .clone()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let (board, reference) = match source {
        BoardShareSource::Snapshot {
            title,
            level_ref,
            snapshot,
        } => {
            if level_ref.is_some() {
                return Err(invalid("Use a run share for a level board.", id));
            }
            if title.chars().count() > 60 || title.chars().any(char::is_control) {
                return Err(invalid("Board title is invalid.", id));
            }
            (snapshot, String::new())
        }
        BoardShareSource::Saved { board_id } => {
            let owner = user.ok_or_else(|| Failure::new(ApiError::Unauthorized, id))?;
            let row=sqlx::query("SELECT level_ref,kind FROM boards WHERE id=$1 AND owner_id=$2 AND deleted_at IS NULL").bind(&board_id).bind(owner).fetch_optional(pool(state,id)?).await.map_err(|_|unavailable(id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
            if row.get::<Option<String>, _>("level_ref").is_some()
                || row.get::<&str, _>("kind") != "sandbox"
            {
                return Err(invalid("Use a run share for a level board.", id));
            }
            let bytes = state
                .sync
                .as_ref()
                .ok_or_else(|| unavailable(id))?
                .export_document(&board_id)
                .await
                .map_err(|_| unavailable(id))?;
            let doc = cogore_sync::document::decode(&bytes).map_err(|_| unavailable(id))?;
            (
                cogore_sync::document::simulation_snapshot(&doc)
                    .map_err(|_| invalid("The board is invalid.", id))?,
                board_id,
            )
        }
    };
    let board = cogore_content::canonicalize(&board, &pack.catalog)
        .map_err(|_| invalid("The board is invalid.", id))?;
    Ok(Source {
        kind: ShareKind::Board,
        catalog: pack.catalog.clone(),
        path_selection: None,
        answer: None,
        hint_tier: 0,
        ref_id: reference,
        preview: board.clone(),
        board,
        pack,
        level_ref: None,
        seed: None,
        daily: None,
        report: None,
        result: None,
        run_id: None,
        handle: None,
        fallback_title: "Cogore sandbox".into(),
    })
}
pub async fn profile(
    state: &AppState,
    profile: String,
    user: Option<Uuid>,
    id: &RequestId,
) -> Result<Source, Failure> {
    let user = user.ok_or_else(|| Failure::new(ApiError::Unauthorized, id))?;
    if Uuid::parse_str(&profile).ok() != Some(user) {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    let handle: String = sqlx::query_scalar(
        "SELECT handle FROM users WHERE id=$1 AND public_profile AND deleted_at IS NULL AND (banned_until IS NULL OR banned_until<=$2)",
    )
    .bind(user)
    .bind(state.clock.now())
    .fetch_optional(pool(state, id)?)
    .await
    .map_err(|_| unavailable(id))?
    .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
    Ok(Source {
        kind: ShareKind::Profile,
        catalog: state
            .content
            .as_ref()
            .ok_or_else(|| unavailable(id))?
            .catalog
            .clone(),
        path_selection: None,
        answer: None,
        hint_tier: 0,
        ref_id: profile,
        board: Default::default(),
        preview: Default::default(),
        pack: state.content.clone().ok_or_else(|| unavailable(id))?,
        level_ref: None,
        seed: None,
        daily: None,
        report: None,
        result: None,
        run_id: None,
        handle: Some(handle),
        fallback_title: "Cogore profile".into(),
    })
}
