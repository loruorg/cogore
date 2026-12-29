use cogore_common::redis_conn::Redis;
use redis::AsyncCommands;
use reqwest::{Client, StatusCode, header};
use std::time::Duration;

const REPOSITORY: &str = "https://api.github.com/repos/loruorg/cogore";

fn key(namespace: &str) -> String {
    format!("{namespace}:github:stars")
}

pub async fn count(cache: &Redis, namespace: &str) -> redis::RedisResult<Option<u32>> {
    cache.clone().hget(key(namespace), "count").await
}

/// The poll key also limits retries after a network error or a worker restart.
pub async fn refresh(cache: &Redis, namespace: &str) {
    if let Err(reason) = poll(cache.clone(), &key(namespace), REPOSITORY).await {
        tracing::warn!(
            reason,
            "Cannot refresh the star count. Check Redis and GitHub availability."
        );
    }
}

async fn poll(mut cache: Redis, key: &str, url: &str) -> Result<(), &'static str> {
    let claimed: Option<String> = redis::cmd("SET")
        .arg(format!("{key}:poll"))
        .arg(1)
        .arg("NX")
        .arg("EX")
        .arg(3600)
        .query_async(&mut cache)
        .await
        .map_err(|_| "Redis poll key")?;
    if claimed.is_none() {
        return Ok(());
    }
    let etag: Option<String> = cache.hget(key, "etag").await.map_err(|_| "Redis ETag")?;
    if let Some((stars, tag)) = fetch(url, etag.as_deref()).await? {
        // Replace both fields at once. A failed request never expires the last good count.
        cache
            .hset_multiple::<_, _, _, ()>(key, &[("count", stars.to_string()), ("etag", tag)])
            .await
            .map_err(|_| "Redis write")?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct Repository {
    stargazers_count: u32,
}

async fn fetch(url: &str, etag: Option<&str>) -> Result<Option<(u32, String)>, &'static str> {
    let client = Client::builder()
        .user_agent("Cogore")
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "HTTP client")?;
    let mut request = client
        .get(url)
        .header(header::ACCEPT, "application/vnd.github+json");
    if let Some(tag) = etag.filter(|value| !value.is_empty()) {
        request = request.header(header::IF_NONE_MATCH, tag);
    }
    let response = request.send().await.map_err(|_| "GitHub request")?;
    match response.status() {
        StatusCode::NOT_MODIFIED => return Ok(None),
        StatusCode::OK => {}
        _ => return Err("GitHub response status"),
    }
    let tag = response
        .headers()
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let body = response
        .json::<Repository>()
        .await
        .map_err(|_| "GitHub response body")?;
    Ok(Some((body.stargazers_count, tag)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, http::HeaderMap, routing::get};

    async fn server() -> (String, tokio::task::JoinHandle<()>) {
        let app = Router::new()
            .route(
                "/",
                get(|headers: HeaderMap| async move {
                    assert!(!headers.contains_key(header::AUTHORIZATION));
                    assert_eq!(headers[header::USER_AGENT], "Cogore");
                    let status = match headers.get(header::IF_NONE_MATCH) {
                        None => StatusCode::OK,
                        Some(tag) if tag == r#"W/"first""# => StatusCode::NOT_MODIFIED,
                        Some(_) => StatusCode::BAD_REQUEST,
                    };
                    (
                        status,
                        [(header::ETAG, r#"W/"first""#)],
                        r#"{"stargazers_count":1234}"#,
                    )
                }),
            )
            .route("/missing", get(|| async { "{}" }))
            .route("/invalid", get(|| async { r#"{"stargazers_count":-1}"# }))
            .route(
                "/limit",
                get(|| async { (StatusCode::TOO_MANY_REQUESTS, r#"{"stargazers_count":0}"#) }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let handle = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, handle)
    }

    #[tokio::test]
    async fn revalidates_the_exact_tag_and_rejects_bad_counts() {
        let (url, handle) = server().await;
        let (count, tag) = fetch(&url, None).await.unwrap().unwrap();
        assert_eq!(count, 1234);
        assert_eq!(tag, r#"W/"first""#);
        assert_eq!(fetch(&url, Some(&tag)).await.unwrap(), None);
        for path in ["missing", "invalid", "limit"] {
            assert!(fetch(&format!("{url}/{path}"), None).await.is_err());
        }
        handle.abort();
    }

    #[cfg(feature = "integration-tests")]
    #[tokio::test]
    async fn one_poll_per_hour_keeps_the_last_count_on_failure() {
        let connection =
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
        let mut cache = Redis::open(&connection).await.unwrap();
        let namespace = uuid::Uuid::now_v7().to_string();
        let key = key(&namespace);
        let lock = format!("{key}:poll");
        let (url, handle) = server().await;
        assert_eq!(count(&cache, &namespace).await.unwrap(), None);
        poll(cache.clone(), &key, &url).await.unwrap();
        let ttl: i64 = cache.ttl(&lock).await.unwrap();
        assert!((3590..=3600).contains(&ttl));
        let failing = format!("{url}/limit");
        poll(cache.clone(), &key, &failing).await.unwrap();
        cache.del::<_, ()>(&lock).await.unwrap();
        assert!(poll(cache.clone(), &key, &failing).await.is_err());
        assert_eq!(count(&cache, &namespace).await.unwrap(), Some(1234));
        assert_eq!(
            cache.hget::<_, _, String>(&key, "etag").await.unwrap(),
            r#"W/"first""#
        );
        cache.del::<_, ()>(&[key, lock]).await.unwrap();
        handle.abort();
    }
}
