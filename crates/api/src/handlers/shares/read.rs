use super::*;

pub async fn passed(
    state: &AppState,
    user: Option<Uuid>,
    level: &str,
    version: Option<&str>,
    id: &RequestId,
) -> Result<bool, Failure> {
    let (Some(user), Some(version)) = (user, version) else {
        return Ok(false);
    };
    if let Some(pack) = state
        .path_content
        .get(level)
        .map(|path| &path.core)
        .or(state.content.as_ref())
        && version == pack.content_version
        && let Some(built) = pack.levels.get(level)
    {
        return sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM campaign_run_results($1,$2,$3,$4) c JOIN runs r ON r.id=c.run_id WHERE r.user_id=$5)")
            .bind(level).bind(built.spec.seed.to_string()).bind(&pack.sim_version).bind(version).bind(user)
            .fetch_one(pool(state,id)?).await.map_err(|_|unavailable(id));
    }
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM runs WHERE user_id=$1 AND level_ref=$2 AND content_version=$3 AND verified AND report->>'pass'='true')")
        .bind(user).bind(level).bind(version).fetch_one(pool(state,id)?).await.map_err(|_|unavailable(id))
}
/// Full reports contain design details. Use this for both report and replay routes.
pub(crate) async fn full_run_access(
    state: &AppState,
    run: Uuid,
    user: Option<Uuid>,
    id: &RequestId,
) -> Result<(), Failure> {
    let row = sqlx::query("SELECT user_id,level_ref,content_version FROM runs WHERE id=$1")
        .bind(run)
        .fetch_optional(pool(state, id)?)
        .await
        .map_err(|_| unavailable(id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
    if user.is_some() && row.get::<Option<Uuid>, _>("user_id") == user {
        return Ok(());
    }
    let shares = sqlx::query(
        "SELECT daily_closes_at FROM shares WHERE kind IN ('run','daily') AND ref_id=$1",
    )
    .bind(run.to_string())
    .fetch_all(pool(state, id)?)
    .await
    .map_err(|_| unavailable(id))?;
    if shares.is_empty() {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    if shares.iter().any(|share| {
        share
            .get::<Option<time::OffsetDateTime>, _>("daily_closes_at")
            .is_some_and(|close| state.clock.now() >= close)
    }) || passed(
        state,
        user,
        row.get("level_ref"),
        row.get("content_version"),
        id,
    )
    .await?
    {
        return Ok(());
    }
    Err(Failure::new(ApiError::Forbidden, id))
}
pub async fn load(
    state: &AppState,
    share: &str,
    viewer: Option<Uuid>,
    id: &RequestId,
) -> Result<Share, Failure> {
    if share.len() != 12 || !share.bytes().all(|value| value.is_ascii_alphanumeric()) {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    let row = sqlx::query("SELECT * FROM shares WHERE id=$1")
        .bind(share)
        .fetch_optional(pool(state, id)?)
        .await
        .map_err(|_| unavailable(id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
    let snapshot: Stored = serde_json::from_value(row.get("snapshot"))
        .map_err(|_| Failure::new(ApiError::NotFound, id))?;
    let kind: ShareKind = parse(row.get::<&str, _>("kind"), id)?;
    let version: Option<String> = row.get("content_version");
    let close: Option<time::OffsetDateTime> = row.get("daily_closes_at");
    let owner = viewer.is_some() && viewer == row.get::<Option<Uuid>, _>("owner_id");
    let mut profile_image = None;
    let payload = match kind {
        ShareKind::Run | ShareKind::Daily => {
            let level: String = row
                .get::<Option<String>, _>("level_ref")
                .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
            let available = owner
                || close.is_some_and(|close| state.clock.now() >= close)
                || passed(state, viewer, &level, version.as_deref(), id).await?;
            let report: Option<cogore_sim::TestReport> = row
                .get::<Option<Value>, _>("report")
                .map(serde_json::from_value)
                .transpose()
                .map_err(|_| Failure::new(ApiError::Internal, id))?;
            let design = SharedRunDesign {
                run_id: snapshot.run_id,
                level_ref: level,
                preview_board: snapshot.preview,
                snapshot: available.then_some(snapshot.board),
                report: if available { report } else { None },
                answer: if available { snapshot.answer } else { None },
                seed: if available { row.get("seed") } else { None },
                hint_tier: if available { snapshot.hint_tier } else { None },
                path_selection: if available {
                    snapshot.path_selection
                } else {
                    None
                },
                design_access: if available {
                    DesignAccess::Available
                } else if close.is_some() {
                    DesignAccess::DailyOpen
                } else {
                    DesignAccess::PassRequired
                },
            };
            if matches!(kind, ShareKind::Daily) {
                SharePayload::Daily {
                    daily_number: row
                        .get::<Option<i32>, _>("daily_number")
                        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?
                        as u32,
                    closes_at: http::time(
                        close.ok_or_else(|| Failure::new(ApiError::NotFound, id))?,
                    ),
                    design,
                }
            } else {
                SharePayload::Run { design }
            }
        }
        ShareKind::Board => SharePayload::Board {
            title: row
                .get::<Option<String>, _>("title")
                .unwrap_or_else(|| "Cogore sandbox".into()),
            level_ref: None,
            snapshot: snapshot.board,
        },
        ShareKind::Profile => {
            // Removing public profile access also closes previously shared profile cards.
            let profile: Uuid = row
                .get::<Option<Uuid>, _>("owner_id")
                .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
            let handle: String = sqlx::query_scalar("SELECT handle::text FROM users WHERE id=$1 AND public_profile AND deleted_at IS NULL AND (banned_until IS NULL OR banned_until<=$2)").bind(profile).bind(state.clock.now()).fetch_optional(pool(state,id)?).await.map_err(|_|unavailable(id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
            let checked =
                super::super::learning::public_profile_for_user(state, &handle, profile, id)
                    .await?;
            let card = super::super::profile_html::card(&checked.value, row.get("theme"));
            profile_image = Some(super::super::profile_html::image_url(state, &card, id)?);
            SharePayload::Profile {
                user_id: profile.to_string(),
                handle,
            }
        }
    };
    let og: Option<String> = row.get("og_key");
    Ok(Share {
        id: share.into(),
        kind,
        ref_id: row.get("ref_id"),
        url: format!(
            "{}/s/{share}",
            state.config.public_site_url.trim_end_matches('/')
        ),
        og_url: profile_image.or_else(|| {
            og.map(|key| {
                format!(
                    "{}/{}",
                    state.config.public_cdn_url.trim_end_matches('/'),
                    key
                )
            })
        }),
        created_at: http::time(row.get("created_at")),
        public: row.get("public"),
        locale: parse(row.get::<&str, _>("locale"), id)?,
        title: row
            .get::<Option<String>, _>("title")
            .ok_or_else(|| Failure::new(ApiError::NotFound, id))?,
        title_status: parse(row.get::<&str, _>("title_status"), id)?,
        content_version: version,
        result: snapshot.result,
        payload,
    })
}
