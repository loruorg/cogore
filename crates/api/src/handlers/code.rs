//! Code practice sessions. The browser starts a session, the player's
//! own machine uploads the code with the upload token, the browser sends the
//! debrief answers and reads the feedback. The model calls run in the worker
//! (`code.debrief`, `code.grade`).
use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, header},
};
use cogore_common::error::{ApiError, Problem};
use cogore_llm::code_review::{self as review, Answer, Feedback, Level, Question, SourceFile};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use std::{collections::BTreeSet, net::SocketAddr};
use utoipa::ToSchema;
use uuid::Uuid;

/// Guests send their local guest id in this header. It is never stored; the
/// session keeps its SHA-256 only.
pub const GUEST_HEADER: &str = "x-cogore-guest";
const SESSION_HOURS: i64 = 24;
/// A review job that has not ended after this time has failed.
const STALE_MINUTES: i64 = 30;
const CREATES_PER_DAY_ACCOUNT: u64 = 10;
const CREATES_PER_DAY_GUEST: u64 = 3;

// Markers for the shared code review types. `openapi.rs` fills them from the
// schemars schemas in `cogore_llm::code_review`.
#[derive(ToSchema)]
#[schema(as = CodeLevel)]
pub struct CodeLevelSchema {}
#[derive(ToSchema)]
#[schema(as = CodeFile)]
pub struct CodeFileSchema {}
#[derive(ToSchema)]
#[schema(as = CodeQuestion)]
pub struct CodeQuestionSchema {}
#[derive(ToSchema)]
#[schema(as = CodeAnswer)]
pub struct CodeAnswerSchema {}
#[derive(ToSchema)]
#[schema(as = CodeFeedback)]
pub struct CodeFeedbackSchema {}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeSessionCreate {
    #[schema(pattern = "^[a-z0-9][a-z0-9-]{0,63}$")]
    pub problem_id: String,
    #[schema(value_type = CodeLevelSchema)]
    pub level: Level,
    /// 1 to 32 characters: letters, digits, spaces and `+#._-`.
    pub language: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeSessionCreated {
    pub session_id: String,
    /// Shown once. The upload command sends it as `Authorization: Bearer`.
    pub upload_token: String,
    /// The upload must arrive before this time.
    pub expires_at: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeBundleUpload {
    #[schema(value_type = Vec<CodeFileSchema>)]
    pub files: Vec<SourceFile>,
    /// At most 2000 characters.
    #[serde(default)]
    #[schema(required = false)]
    pub notes: Option<String>,
    /// Must be true. The player agrees that the filtered code goes to the review model.
    pub consent: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeDebriefAnswers {
    /// One answer for each debrief question, 1 to 1500 characters.
    #[schema(value_type = Vec<CodeAnswerSchema>)]
    pub answers: Vec<Answer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum CodeStatus {
    Open,
    Received,
    Debrief,
    Grading,
    Done,
    Failed,
    Expired,
}

/// Why a session failed. The web shows the offline self-review for each.
/// `budget`: the daily review budget is used up. `limit`: the player used
/// today's graded sessions. `provider`: the model did not give a valid review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum CodeFailure {
    Budget,
    Limit,
    Provider,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CodeStatusReply {
    pub status: CodeStatus,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeSession {
    pub status: CodeStatus,
    pub problem_id: String,
    #[schema(value_type = CodeLevelSchema)]
    pub level: Level,
    pub language: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Vec<CodeQuestionSchema>>, required = false)]
    pub debrief: Option<Vec<Question>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<CodeFeedbackSchema>, required = false)]
    pub feedback: Option<Feedback>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub error: Option<CodeFailure>,
}

/// The caller of a browser route: an account, a guest id, or both.
struct Viewer {
    user: Option<Uuid>,
    guest: Option<Vec<u8>>,
}

fn guest_hash(headers: &HeaderMap) -> Option<Vec<u8>> {
    if headers.get_all(GUEST_HEADER).iter().count() != 1 {
        return None;
    }
    let id = Uuid::parse_str(headers.get(GUEST_HEADER)?.to_str().ok()?.trim()).ok()?;
    Some(cogore_auth::crypto::digest(
        format!("code-guest:{}", id.hyphenated()).as_bytes(),
    ))
}

/// A cookie that does not sign in is an error only when no guest id is sent.
async fn viewer(state: &AppState, headers: &HeaderMap, id: &RequestId) -> Result<Viewer, Failure> {
    let guest = guest_hash(headers);
    let user = if http::cookie(headers).is_some() {
        match http::session(state, headers, id).await {
            Ok(session) => Some(session.user_id),
            Err(error) if guest.is_none() => return Err(error),
            Err(_) => None,
        }
    } else {
        None
    };
    if user.is_none() && guest.is_none() {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    Ok(Viewer { user, guest })
}

fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}

fn session_id(raw: &str, id: &RequestId) -> Result<Uuid, Failure> {
    Uuid::parse_str(raw).map_err(|_| Failure::new(ApiError::NotFound, id))
}

fn invalid(message: &str, id: &RequestId) -> Failure {
    Failure::new(ApiError::Validation(message.into()), id)
}

fn storage(id: &RequestId) -> impl Fn(sqlx::Error) -> Failure + '_ {
    move |_| Failure::new(ApiError::NotReady, id)
}

fn valid_language(language: &str) -> bool {
    let count = language.chars().count();
    (1..=32).contains(&count)
        && language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " +#._-".contains(c))
        && language.trim() == language
}

/// The owner's own handle, display name and email. The filter removes them.
async fn identity(
    pool: &sqlx::PgPool,
    user: Option<Uuid>,
    id: &RequestId,
) -> Result<Vec<String>, Failure> {
    let Some(user) = user else {
        return Ok(Vec::new());
    };
    let row = sqlx::query(
        "SELECT handle::text AS handle,display_name,email::text AS email FROM users WHERE id=$1",
    )
    .bind(user)
    .fetch_optional(pool)
    .await
    .map_err(storage(id))?;
    Ok(row
        .map(|row| {
            ["handle", "display_name", "email"]
                .iter()
                .filter_map(|column| row.get::<Option<String>, _>(*column))
                .collect()
        })
        .unwrap_or_default())
}

fn review_configured(state: &AppState) -> bool {
    state
        .llm
        .as_ref()
        .is_some_and(|clients| clients.code_review.is_some())
}

/// The daily review slice can still pay for one full session.
async fn budget_open(
    state: &AppState,
    pool: &sqlx::PgPool,
    id: &RequestId,
) -> Result<bool, Failure> {
    cogore_llm::ledger::slice_open(
        pool,
        state.clock.now().date(),
        state.config.llm_daily_budget_usd,
        review::SLICE,
        review::session_ceiling_micro_usd(),
    )
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, id))
}

#[utoipa::path(
    post, path = "/v1/code/sessions", operation_id = "code_session_create",
    tag = "game",
    description = "Authorization: optional. A signed-in player, or a guest with X-Cogore-Guest. Starts a code practice session that expires 24 hours later without an upload. 503 means that review is not available now (no model, or the daily review budget is used up): show the offline self-review. Limit: 10 per account or 3 per guest IP per UTC day.",
    request_body = CodeSessionCreate,
    params(
        ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site."),
        ("X-Cogore-Guest" = Option<String>, Header, description = "Guests only: the local guest id (a UUID). It must be the same on every read."),
    ),
    responses((status = 201, description = "Session created", body = CodeSessionCreated), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in or send a guest id", body = Problem), (status = 429, description = "Rate limit", body = Problem), (status = 503, description = "Review is not available now", body = Problem, content_type = "application/problem+json"))
)]
pub async fn create(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<CodeSessionCreate>,
) -> Result<(StatusCode, Json<CodeSessionCreated>), Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let pool = pool(&state, &id)?;
    let viewer = viewer(&state, &headers, &id).await?;
    if review::problem(&body.problem_id).is_none() {
        return Err(invalid("This problem does not exist.", &id));
    }
    if !valid_language(&body.language) {
        return Err(invalid(
            "The language must have 1 to 32 letters, digits, spaces or +#._- characters.",
            &id,
        ));
    }
    if !review_configured(&state) {
        return Err(Failure::new(ApiError::NotConfigured, &id));
    }
    if !budget_open(&state, pool, &id).await? {
        return Err(Failure::new(ApiError::NotReady, &id));
    }
    let now = state.clock.now();
    let (subject, limit) = match viewer.user {
        Some(user) => (user.as_bytes().to_vec(), CREATES_PER_DAY_ACCOUNT),
        None => (
            auth.ip_hash(&http::meta(&state, &headers, peer).ip),
            CREATES_PER_DAY_GUEST,
        ),
    };
    auth.rate_limit(
        &format!("code.create:{}", now.date()),
        &subject,
        limit,
        172_800,
    )
    .await
    .map_err(|error| Failure::auth(error, &id))?;
    let token = cogore_auth::crypto::token().map_err(|error| Failure::auth(error, &id))?;
    let session = Uuid::now_v7();
    let expires_at = now + time::Duration::hours(SESSION_HOURS);
    sqlx::query("INSERT INTO code_sessions(id,user_id,guest_hash,problem_id,level,language,upload_token_hash,created_at,expires_at,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$8)")
        .bind(session)
        .bind(viewer.user)
        .bind(if viewer.user.is_some() { None } else { viewer.guest })
        .bind(&body.problem_id)
        .bind(body.level.as_str())
        .bind(&body.language)
        .bind(cogore_auth::crypto::digest(token.as_bytes()))
        .bind(now)
        .bind(expires_at)
        .execute(pool)
        .await
        .map_err(storage(&id))?;
    Ok((
        StatusCode::CREATED,
        Json(CodeSessionCreated {
            session_id: session.to_string(),
            upload_token: token,
            expires_at: http::time(expires_at),
        }),
    ))
}

fn bearer(headers: &HeaderMap) -> Option<Vec<u8>> {
    if headers.get_all(header::AUTHORIZATION).iter().count() != 1 {
        return None;
    }
    let token = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?
        .trim();
    (token.len() == 43
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| cogore_auth::crypto::digest(token.as_bytes()))
}

async fn fail(
    pool: &sqlx::PgPool,
    session: Uuid,
    error: CodeFailure,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    let code = serde_json::to_value(error).expect("a failure is JSON");
    sqlx::query("UPDATE code_sessions SET status='failed',error=$2,updated_at=$3 WHERE id=$1 AND status='open'")
        .bind(session)
        .bind(code.as_str())
        .bind(now)
        .execute(pool)
        .await
        .map_err(storage(id))?;
    Ok(())
}

#[utoipa::path(
    post, path = "/v1/code/sessions/{id}/bundle", operation_id = "code_bundle",
    tag = "game",
    description = "Authorization: upload_token. The upload command calls this route; it needs no Origin or CSRF header. The server keeps text source files only (no lockfiles, dependencies, build output, generated, minified or binary files), removes personal data, and stores the result. Limits: 200 KB of file text and about 40000 tokens after the filter; the body is at most 300 KB. Errors have a plain detail. Guests get 1 and accounts 3 graded sessions per UTC day; past the limit the reply is 429 and the session fails with limit. When the review budget is used up, the session fails with budget.",
    request_body = CodeBundleUpload,
    params(
        ("id" = String, Path, description = "Session id"),
        ("Authorization" = String, Header, description = "Bearer and the upload token of this session"),
    ),
    responses((status = 200, description = "Received, or failed with budget", body = CodeStatusReply), (status = 400, description = "Invalid upload, with a plain detail", body = Problem), (status = 401, description = "The upload token is not valid for this session", body = Problem), (status = 404, description = "Not found", body = Problem), (status = 413, description = "The body is larger than 300 KB", body = Problem), (status = 429, description = "Daily graded sessions used", body = Problem))
)]
pub async fn bundle(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(raw): Path<String>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<CodeBundleUpload>,
) -> Result<Json<CodeStatusReply>, Failure> {
    let session = session_id(&raw, &id)?;
    let token = bearer(&headers).ok_or_else(|| Failure::new(ApiError::Unauthorized, &id))?;
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let pool = pool(&state, &id)?;
    let row = sqlx::query(
        "SELECT user_id,status,expires_at FROM code_sessions WHERE id=$1 AND upload_token_hash=$2",
    )
    .bind(session)
    .bind(&token)
    .fetch_optional(pool)
    .await
    .map_err(storage(&id))?
    .ok_or_else(|| Failure::new(ApiError::Unauthorized, &id))?;
    let now = state.clock.now();
    let user: Option<Uuid> = row.get("user_id");
    if row.get::<&str, _>("status") != "open" {
        return Err(invalid(
            "This session already has an upload. Start a new session to send again.",
            &id,
        ));
    }
    if row.get::<time::OffsetDateTime, _>("expires_at") <= now {
        return Err(invalid(
            "This session expired. Start a new session in the browser.",
            &id,
        ));
    }
    if !body.consent {
        return Err(invalid(
            "Send consent: true to agree that the filtered code goes to the review model.",
            &id,
        ));
    }
    let terms = identity(pool, user, &id).await?;
    let terms: Vec<&str> = terms.iter().map(String::as_str).collect();
    let filtered = review::filter(body.files, body.notes, &terms)
        .map_err(|error| invalid(&error.to_string(), &id))?;
    // Code that no model will read is not stored.
    if !review_configured(&state) {
        fail(pool, session, CodeFailure::Provider, now, &id).await?;
        return Ok(Json(CodeStatusReply {
            status: CodeStatus::Failed,
        }));
    }
    if !budget_open(&state, pool, &id).await? {
        fail(pool, session, CodeFailure::Budget, now, &id).await?;
        return Ok(Json(CodeStatusReply {
            status: CodeStatus::Failed,
        }));
    }
    let (subject, limit) = match user {
        Some(user) => (user.as_bytes().to_vec(), review::ACCOUNT_DAILY),
        None => (
            auth.ip_hash(&http::meta(&state, &headers, peer).ip),
            review::GUEST_DAILY,
        ),
    };
    match auth
        .rate_limit(
            &format!("code.grade:{}", now.date()),
            &subject,
            limit,
            172_800,
        )
        .await
    {
        Ok(()) => {}
        Err(cogore_auth::AuthError::RateLimited) => {
            fail(pool, session, CodeFailure::Limit, now, &id).await?;
            return Err(Failure::new(ApiError::RateLimited, &id));
        }
        Err(error) => return Err(Failure::auth(error, &id)),
    }
    let mut tx = pool.begin().await.map_err(storage(&id))?;
    let changed = sqlx::query("UPDATE code_sessions SET status='received',bundle=$2,uploaded_at=$3,updated_at=$3 WHERE id=$1 AND status='open'")
        .bind(session)
        .bind(json!(filtered))
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(storage(&id))?
        .rows_affected();
    if changed != 1 {
        return Err(invalid("This session already has an upload.", &id));
    }
    enqueue(&mut tx, "code.debrief", session, now, &id).await?;
    tx.commit().await.map_err(storage(&id))?;
    Ok(Json(CodeStatusReply {
        status: CodeStatus::Received,
    }))
}

async fn enqueue(
    tx: &mut sqlx::PgConnection,
    kind: &str,
    session: Uuid,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    // One attempt: the job writes a result for every model failure.
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key,max_attempts) VALUES($1,$2,$3,$4,$5,1) ON CONFLICT(dedupe_key) DO NOTHING")
        .bind(Uuid::now_v7())
        .bind(kind)
        .bind(json!({"sessionId":session}))
        .bind(now)
        .bind(format!("{kind}:{session}"))
        .execute(tx)
        .await
        .map_err(storage(id))?;
    Ok(())
}

/// The session row if the viewer owns it. Other callers get 404.
async fn owned(
    executor: impl sqlx::PgExecutor<'_>,
    session: Uuid,
    viewer: &Viewer,
    lock: bool,
    id: &RequestId,
) -> Result<sqlx::postgres::PgRow, Failure> {
    let query = if lock {
        "SELECT * FROM code_sessions WHERE id=$1 FOR UPDATE"
    } else {
        "SELECT * FROM code_sessions WHERE id=$1"
    };
    let row = sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(session)
        .fetch_optional(executor)
        .await
        .map_err(storage(id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
    let user: Option<Uuid> = row.get("user_id");
    let guest: Option<Vec<u8>> = row.get("guest_hash");
    let mine =
        (user.is_some() && user == viewer.user) || (guest.is_some() && guest == viewer.guest);
    if mine {
        Ok(row)
    } else {
        Err(Failure::new(ApiError::NotFound, id))
    }
}

/// The status and the error that the browser sees. Work that the worker did
/// not finish in `STALE_MINUTES` failed; the job never retries a model call.
fn status(
    row: &sqlx::postgres::PgRow,
    now: time::OffsetDateTime,
) -> (CodeStatus, Option<CodeFailure>) {
    let stored = row.get::<&str, _>("status");
    let updated: time::OffsetDateTime = row.get("updated_at");
    let error = row
        .get::<Option<String>, _>("error")
        .and_then(|code| serde_json::from_value(Value::String(code)).ok());
    match stored {
        "open" if row.get::<time::OffsetDateTime, _>("expires_at") <= now => {
            (CodeStatus::Expired, None)
        }
        "received" | "grading" if updated + time::Duration::minutes(STALE_MINUTES) <= now => {
            (CodeStatus::Failed, Some(CodeFailure::Provider))
        }
        other => (
            serde_json::from_value(Value::String(other.into())).unwrap_or(CodeStatus::Failed),
            error,
        ),
    }
}

fn questions(row: &sqlx::postgres::PgRow) -> Option<Vec<Question>> {
    row.get::<Option<Value>, _>("debrief")
        .and_then(|value| serde_json::from_value(value).ok())
}

#[utoipa::path(
    get, path = "/v1/code/sessions/{id}", operation_id = "code_session",
    tag = "game",
    description = "Authorization: owner. The account or the guest id that started the session. Other callers get 404. Poll while the status is received or grading. Review work that does not end in 30 minutes reports failed with provider. Status expired means no upload came in 24 hours. Status failed has an error: budget, limit or provider; show the offline self-review.",
    params(
        ("id" = String, Path, description = "Session id"),
        ("X-Cogore-Guest" = Option<String>, Header, description = "Guests only: the guest id that started the session."),
    ),
    responses((status = 200, description = "Session state", body = CodeSession), (status = 401, description = "Sign in or send a guest id", body = Problem), (status = 404, description = "Not found or not the owner", body = Problem))
)]
pub async fn read(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(raw): Path<String>,
    headers: HeaderMap,
) -> Result<Json<CodeSession>, Failure> {
    let session = session_id(&raw, &id)?;
    let viewer = viewer(&state, &headers, &id).await?;
    let row = owned(pool(&state, &id)?, session, &viewer, false, &id).await?;
    let (status, error) = status(&row, state.clock.now());
    Ok(Json(CodeSession {
        status,
        problem_id: row.get("problem_id"),
        level: Level::parse(row.get("level")).unwrap_or(Level::Mid),
        language: row.get("language"),
        debrief: questions(&row),
        feedback: (status == CodeStatus::Done)
            .then(|| row.get::<Option<Value>, _>("feedback"))
            .flatten()
            .and_then(|value| serde_json::from_value(value).ok()),
        error,
    }))
}

#[utoipa::path(
    post, path = "/v1/code/sessions/{id}/debrief", operation_id = "code_debrief",
    tag = "game",
    description = "Authorization: owner. Send one answer for each debrief question while the status is debrief. Answers are 1 to 1500 characters. Personal data is removed before storage. The status becomes grading.",
    request_body = CodeDebriefAnswers,
    params(
        ("id" = String, Path, description = "Session id"),
        ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site."),
        ("X-Cogore-Guest" = Option<String>, Header, description = "Guests only: the guest id that started the session."),
    ),
    responses((status = 200, description = "Grading started", body = CodeStatusReply), (status = 400, description = "Invalid answers or wrong status", body = Problem), (status = 401, description = "Sign in or send a guest id", body = Problem), (status = 404, description = "Not found or not the owner", body = Problem))
)]
pub async fn debrief(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(raw): Path<String>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CodeDebriefAnswers>,
) -> Result<Json<CodeStatusReply>, Failure> {
    let session = session_id(&raw, &id)?;
    let viewer = viewer(&state, &headers, &id).await?;
    let pool = pool(&state, &id)?;
    let mut tx = pool.begin().await.map_err(storage(&id))?;
    let row = owned(&mut *tx, session, &viewer, true, &id).await?;
    if row.get::<&str, _>("status") != "debrief" {
        return Err(invalid(
            "This session does not wait for debrief answers.",
            &id,
        ));
    }
    let asked = questions(&row).unwrap_or_default();
    let answers = check_answers(&asked, body.answers).map_err(|message| invalid(message, &id))?;
    let terms = identity(pool, row.get("user_id"), &id).await?;
    let terms: Vec<&str> = terms.iter().map(String::as_str).collect();
    let answers: Vec<Answer> = answers
        .into_iter()
        .map(|answer| Answer {
            answer: review::scrub_text(&answer.answer, &terms).0,
            id: answer.id,
        })
        .collect();
    let now = state.clock.now();
    sqlx::query("UPDATE code_sessions SET status='grading',answers=$2,updated_at=$3 WHERE id=$1 AND status='debrief'")
        .bind(session)
        .bind(json!(answers))
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(storage(&id))?;
    enqueue(&mut tx, "code.grade", session, now, &id).await?;
    tx.commit().await.map_err(storage(&id))?;
    Ok(Json(CodeStatusReply {
        status: CodeStatus::Grading,
    }))
}

#[utoipa::path(
    delete, path = "/v1/code/sessions/{id}", operation_id = "code_session_delete",
    tag = "game",
    description = "Authorization: owner. Withdraws consent: deletes the session with its upload, answers and feedback at once. A queued review finds nothing and stops. Cost records keep no link to the session.",
    params(
        ("id" = String, Path, description = "Session id"),
        ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site."),
        ("X-Cogore-Guest" = Option<String>, Header, description = "Guests only: the guest id that started the session."),
    ),
    responses((status = 204, description = "Deleted"), (status = 401, description = "Sign in or send a guest id", body = Problem), (status = 404, description = "Not found or not the owner", body = Problem))
)]
pub async fn remove(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(raw): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let session = session_id(&raw, &id)?;
    let viewer = viewer(&state, &headers, &id).await?;
    let pool = pool(&state, &id)?;
    let mut tx = pool.begin().await.map_err(storage(&id))?;
    owned(&mut *tx, session, &viewer, true, &id).await?;
    sqlx::query("DELETE FROM code_sessions WHERE id=$1")
        .bind(session)
        .execute(&mut *tx)
        .await
        .map_err(storage(&id))?;
    tx.commit().await.map_err(storage(&id))?;
    Ok(StatusCode::NO_CONTENT)
}

/// One trimmed answer of 1 to 1500 characters for each question, in question order.
fn check_answers(asked: &[Question], answers: Vec<Answer>) -> Result<Vec<Answer>, &'static str> {
    let ids: BTreeSet<&str> = answers.iter().map(|answer| answer.id.as_str()).collect();
    if asked.is_empty()
        || answers.len() != asked.len()
        || ids.len() != answers.len()
        || asked
            .iter()
            .any(|question| !ids.contains(question.id.as_str()))
    {
        return Err("Send one answer for each debrief question.");
    }
    let mut ordered = Vec::with_capacity(asked.len());
    for question in asked {
        let answer = answers
            .iter()
            .find(|answer| answer.id == question.id)
            .map(|answer| answer.answer.trim())
            .unwrap_or_default();
        let count = answer.chars().count();
        if count == 0 || count > review::MAX_ANSWER_CHARS {
            return Err("Each answer must have 1 to 1500 characters.");
        }
        if answer.chars().any(|c| c.is_control() && !c.is_whitespace()) {
            return Err("An answer has a control character.");
        }
        ordered.push(Answer {
            id: question.id.clone(),
            answer: answer.to_owned(),
        });
    }
    Ok(ordered)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> Vec<Question> {
        ["q1", "q2", "q3"]
            .iter()
            .map(|id| Question {
                id: (*id).into(),
                question: "Why?".into(),
            })
            .collect()
    }

    fn answer(id: &str, text: &str) -> Answer {
        Answer {
            id: id.into(),
            answer: text.into(),
        }
    }

    #[test]
    fn answers_match_the_questions_and_the_length_cap() {
        let ok = check_answers(
            &asked(),
            vec![answer("q3", " c "), answer("q1", "a"), answer("q2", "b")],
        )
        .unwrap();
        assert_eq!(
            ok.iter().map(|a| a.answer.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        for wrong in [
            vec![answer("q1", "a"), answer("q2", "b")],
            vec![answer("q1", "a"), answer("q1", "b"), answer("q3", "c")],
            vec![answer("q1", "a"), answer("q2", "b"), answer("q4", "c")],
            vec![answer("q1", "a"), answer("q2", " "), answer("q3", "c")],
            vec![
                answer("q1", "a"),
                answer("q2", &"x".repeat(review::MAX_ANSWER_CHARS + 1)),
                answer("q3", "c"),
            ],
        ] {
            assert!(check_answers(&asked(), wrong).is_err());
        }
        assert!(check_answers(&[], vec![]).is_err());
    }

    #[test]
    fn upload_tokens_and_guest_ids_are_read_strictly() {
        let token = cogore_auth::crypto::token().unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            format!("Bearer {token}").parse().unwrap(),
        );
        assert_eq!(
            bearer(&headers),
            Some(cogore_auth::crypto::digest(token.as_bytes()))
        );
        headers.insert(header::AUTHORIZATION, "Bearer short".parse().unwrap());
        assert_eq!(bearer(&headers), None);
        headers.insert(
            header::AUTHORIZATION,
            format!("Basic {token}").parse().unwrap(),
        );
        assert_eq!(bearer(&headers), None);
        let mut headers = HeaderMap::new();
        assert_eq!(guest_hash(&headers), None);
        headers.insert(GUEST_HEADER, "not-a-uuid".parse().unwrap());
        assert_eq!(guest_hash(&headers), None);
        let guest = Uuid::now_v7();
        headers.insert(GUEST_HEADER, guest.to_string().parse().unwrap());
        assert_eq!(guest_hash(&headers).map(|hash| hash.len()), Some(32));
        assert!(valid_language("C++"));
        assert!(valid_language("Objective-C"));
        assert!(!valid_language(""));
        assert!(!valid_language(" Rust"));
        assert!(!valid_language("Rust<script>"));
    }
}
