use crate::AppState;
use axum::{Json, extract::State, http::header, response::IntoResponse};

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct GitHubStars {
    /// Null until the worker has a count.
    #[schema(required = true)]
    stars: Option<u32>,
}

#[utoipa::path(
    get, path = "/v1/github/stars", tag = "project",
    description = "Authorization: public. Last known star count for the Cogore repository.",
    responses((status = 200, description = "Cached count or null", body = GitHubStars))
)]
pub async fn github_stars(State(state): State<AppState>) -> impl IntoResponse {
    let stars = match &state.redis {
        Some(cache) => {
            match cogore_worker::stars::count(cache, &state.config.redis_namespace).await {
                Ok(value) => value,
                Err(_) => {
                    tracing::warn!("Cannot read the star count. Check Redis.");
                    None
                }
            }
        }
        None => None,
    };
    reply(stars)
}

fn reply(stars: Option<u32>) -> impl IntoResponse {
    let policy = if stars.is_some() {
        "public, max-age=3600, stale-while-revalidate=86400, stale-if-error=604800"
    } else {
        "public, max-age=60"
    };
    (
        [(header::CACHE_CONTROL, policy)],
        Json(GitHubStars { stars }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unknown_is_distinct_from_zero_and_expires_soon() {
        for (stars, json, age) in [
            (None, r#"{"stars":null}"#, "max-age=60"),
            (Some(0), r#"{"stars":0}"#, "max-age=3600"),
            (Some(987), r#"{"stars":987}"#, "max-age=3600"),
        ] {
            let response = reply(stars).into_response();
            let cache = response.headers()[header::CACHE_CONTROL].to_str().unwrap();
            assert!(cache.starts_with("public, "));
            assert!(cache.contains(age));
            assert_eq!(
                axum::body::to_bytes(response.into_body(), 128)
                    .await
                    .unwrap(),
                json
            );
        }
    }
}
