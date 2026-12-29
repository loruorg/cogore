use crate::{
    AppState, RequestId,
    http::{self, Failure},
    models,
};
use axum::{Extension, Json, extract::State, http::HeaderMap};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cogore_common::error::ApiError;
use object_store::{
    Attribute, Attributes, ObjectStore, PutOptions,
    path::Path,
    signer::{SignedUrlOptions, Signer},
};
use serde_json::{Value, json};
use time::Duration;
use uuid::Uuid;

pub async fn export(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::Export>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    // The file holds every personal field, so it needs a fresh sign-in proof.
    auth.require_step_up(&actor)
        .map_err(|error| Failure::auth(error, &id))?;
    auth.rate_limit("account.export", actor.user_id.as_bytes(), 3, 86400)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let storage = state
        .private_storage
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let pool = state.pool.as_ref().expect("database exists");
    let mut data = collect(&state, pool, actor.user_id, &id).await?;
    data["exportedAt"] = json!(http::time(state.clock.now()));
    let export_id = Uuid::now_v7();
    // The key holds no account id. account_exports links it to the account.
    let key = format!("exports/{export_id}.json");
    let path = Path::from(key.clone());
    let payload = serde_json::to_vec(&data).map_err(|_| Failure::new(ApiError::Internal, &id))?;
    let mut attributes = Attributes::new();
    attributes.insert(Attribute::ContentType, "application/json".into());
    attributes.insert(
        Attribute::ContentDisposition,
        "attachment; filename=\"cogore-export.json\"".into(),
    );
    attributes.insert(Attribute::CacheControl, "private, no-store".into());
    let now = state.clock.now();
    let expires = now + Duration::hours(24);
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    sqlx::query("INSERT INTO account_exports(id,user_id,object_key,created_at,expires_at) VALUES($1,$2,$3,$4,$5)").bind(export_id).bind(actor.user_id).bind(&key).bind(now).bind(expires).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    sqlx::query(
        "INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete',$2,$3,$4)",
    )
    .bind(Uuid::now_v7())
    .bind(json!({"bucket":"private","key":key}))
    .bind(expires)
    .bind(format!("export.delete:{export_id}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    storage
        .put_opts(
            &path,
            payload.into(),
            PutOptions {
                attributes,
                ..Default::default()
            },
        )
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let options = SignedUrlOptions::new().with_query([
        ("response-content-type", "application/json"),
        (
            "response-content-disposition",
            "attachment; filename=\"cogore-export.json\"",
        ),
        ("response-cache-control", "private, no-store"),
    ]);
    let url = storage
        .signed_url_opts(
            axum::http::Method::GET,
            &path,
            std::time::Duration::from_secs(86400),
            &options,
        )
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(models::Export {
        url: url.to_string(),
        expires_at: http::time(expires),
    }))
}

/// Read every export section in one consistent snapshot, then add the stored
/// objects: run boards, board documents and share image links.
pub(crate) async fn collect(
    state: &AppState,
    pool: &sqlx::PgPool,
    user: Uuid,
    id: &RequestId,
) -> Result<Value, Failure> {
    let unavailable = |_| Failure::new(ApiError::NotReady, id);
    let mut tx = pool.begin().await.map_err(unavailable)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    let mut data = json!({
        "schemaVersion": 2,
        "about": "Cogore account export. Each section holds the rows of one table that belong to this account. Sign-in secrets are not in this file.",
    });
    for section in super::privacy::SECTIONS {
        let query = super::privacy::section_query(section);
        // Fixed table and column names only. The account id is bound.
        let rows: Vec<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .bind(user)
            .fetch_all(&mut *tx)
            .await
            .map_err(unavailable)?;
        data[section.name] = Value::Array(rows);
    }
    let run_keys: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id,board_key FROM runs WHERE user_id=$1 AND board IS NULL AND board_key IS NOT NULL",
    )
    .bind(user)
    .fetch_all(&mut *tx)
    .await
    .map_err(unavailable)?;
    let documents: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM boards WHERE owner_id=$1 AND deleted_at IS NULL AND r2_key IS NOT NULL",
    )
    .bind(user)
    .fetch_all(&mut *tx)
    .await
    .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    if let Some(runs) = data["runs"].as_array_mut() {
        for run in runs {
            let Some(key) = run["id"]
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .and_then(|run_id| run_keys.iter().find(|(id, _)| *id == run_id))
                .map(|(_, key)| key.clone())
            else {
                continue;
            };
            let board = super::runs::load_board(state, None, Some(key), id).await?;
            run["board"] =
                serde_json::to_value(board).map_err(|_| Failure::new(ApiError::Internal, id))?;
        }
    }
    if let Some(boards) = data["boards"].as_array_mut() {
        for board in boards {
            let Some(doc_id) = board["id"]
                .as_str()
                .filter(|doc| documents.iter().any(|known| known == doc))
                .map(str::to_owned)
            else {
                continue;
            };
            let service = state
                .sync
                .as_ref()
                .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
            let bytes = service
                .export_document(&doc_id)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, id))?;
            board["document"] = cogore_sync::document::snapshot_json(&bytes)
                .map_err(|_| Failure::new(ApiError::Internal, id))?;
            board["syncUpdateV2"] = json!(URL_SAFE_NO_PAD.encode(bytes));
        }
    }
    if let Some(shares) = data["shares"].as_array_mut() {
        let cdn = state.config.public_cdn_url.trim_end_matches('/');
        for share in shares {
            if let Some(key) = share["og_key"].as_str() {
                share["imageUrl"] = json!(format!("{cdn}/{key}"));
            }
        }
    }
    Ok(data)
}
