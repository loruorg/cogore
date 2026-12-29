//! Prometheus text metrics. The API serves them only on `METRICS_BIND`,
//! a private port that the public proxy does not route.

use axum::{
    Router,
    extract::State,
    http::{HeaderValue, Method, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::{LazyLock, Mutex},
    time::Duration,
};

use crate::AppState;

const BUCKETS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 15.0, 30.0, 60.0,
];

#[derive(Default)]
struct Histogram {
    counts: [u64; BUCKETS.len()],
    sum: f64,
    count: u64,
}

#[derive(Default)]
struct Registry {
    requests: BTreeMap<(&'static str, String, &'static str), u64>,
    durations: BTreeMap<String, Histogram>,
}

static REGISTRY: LazyLock<Mutex<Registry>> = LazyLock::new(Default::default);
static STARTED: LazyLock<f64> = LazyLock::new(|| {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_secs_f64())
        .unwrap_or_default()
});

fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::OPTIONS => "OPTIONS",
        _ => "OTHER",
    }
}

fn status_class(status: u16) -> &'static str {
    match status {
        100..=199 => "1xx",
        200..=299 => "2xx",
        300..=399 => "3xx",
        400..=499 => "4xx",
        _ => "5xx",
    }
}

/// Records one finished request. The route is the route template, never the raw path.
pub fn record(method: &Method, route: &str, status: u16, elapsed: Duration) {
    LazyLock::force(&STARTED);
    let seconds = elapsed.as_secs_f64();
    let mut registry = REGISTRY.lock().unwrap_or_else(|error| error.into_inner());
    *registry
        .requests
        .entry((method_label(method), route.to_owned(), status_class(status)))
        .or_default() += 1;
    let histogram = registry.durations.entry(route.to_owned()).or_default();
    for (index, bound) in BUCKETS.iter().enumerate() {
        if seconds <= *bound {
            histogram.counts[index] += 1;
        }
    }
    histogram.sum += seconds;
    histogram.count += 1;
}

fn label(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

/// Renders the process metrics in the Prometheus text format.
pub fn render_process() -> String {
    let mut out = String::new();
    let registry = REGISTRY.lock().unwrap_or_else(|error| error.into_inner());
    let _ = writeln!(
        out,
        "# HELP cogore_build_info Build version and Git revision.\n# TYPE cogore_build_info gauge\ncogore_build_info{{version=\"{}\",revision=\"{}\"}} 1",
        label(crate::VERSION),
        label(crate::revision())
    );
    let _ = writeln!(
        out,
        "# HELP cogore_process_start_time_seconds Process start time.\n# TYPE cogore_process_start_time_seconds gauge\ncogore_process_start_time_seconds {}",
        *STARTED
    );
    out.push_str("# HELP cogore_http_requests_total Finished HTTP requests.\n# TYPE cogore_http_requests_total counter\n");
    for ((method, route, class), count) in &registry.requests {
        let _ = writeln!(
            out,
            "cogore_http_requests_total{{method=\"{method}\",route=\"{}\",status=\"{class}\"}} {count}",
            label(route)
        );
    }
    out.push_str("# HELP cogore_http_request_duration_seconds Request duration.\n# TYPE cogore_http_request_duration_seconds histogram\n");
    for (route, histogram) in &registry.durations {
        let route = label(route);
        for (index, bound) in BUCKETS.iter().enumerate() {
            let _ = writeln!(
                out,
                "cogore_http_request_duration_seconds_bucket{{route=\"{route}\",le=\"{bound}\"}} {}",
                histogram.counts[index]
            );
        }
        let _ = writeln!(
            out,
            "cogore_http_request_duration_seconds_bucket{{route=\"{route}\",le=\"+Inf\"}} {}\ncogore_http_request_duration_seconds_sum{{route=\"{route}\"}} {}\ncogore_http_request_duration_seconds_count{{route=\"{route}\"}} {}",
            histogram.count, histogram.sum, histogram.count
        );
    }
    out
}

async fn render_storage(state: &AppState) -> String {
    let mut out = String::new();
    let Some(pool) = state.pool.as_ref() else {
        out.push_str("# HELP cogore_database_up Postgres answers a query.\n# TYPE cogore_database_up gauge\ncogore_database_up 0\n");
        return out;
    };
    let query = async {
        let jobs: (i64, i64, Option<f64>) = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE status='pending' AND run_at<=now()), count(*) FILTER (WHERE status='running'), EXTRACT(EPOCH FROM now()-min(run_at) FILTER (WHERE status='pending' AND run_at<=now()))::float8 FROM jobs WHERE status IN ('pending','running')",
        )
        .fetch_one(pool)
        .await?;
        let spent: Option<i64> = sqlx::query_scalar(
            "SELECT spent_micro_usd FROM llm_daily_budget WHERE date=(now() AT TIME ZONE 'UTC')::date",
        )
        .fetch_optional(pool)
        .await?;
        let daily: Vec<(String, String)> = sqlx::query_as(
            "SELECT CASE WHEN date=(now() AT TIME ZONE 'UTC')::date THEN 'today' ELSE 'tomorrow' END, status FROM daily_levels WHERE date IN ((now() AT TIME ZONE 'UTC')::date, (now() AT TIME ZONE 'UTC')::date + 1)",
        )
        .fetch_all(pool)
        .await?;
        let bytes: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
            .fetch_one(pool)
            .await?;
        Ok::<_, sqlx::Error>((jobs, spent, daily, bytes))
    };
    match tokio::time::timeout(Duration::from_secs(3), query).await {
        Ok(Ok(((due, running, oldest), spent, daily, bytes))) => {
            let _ = writeln!(
                out,
                "# HELP cogore_database_up Postgres answers a query.\n# TYPE cogore_database_up gauge\ncogore_database_up 1"
            );
            let _ = writeln!(
                out,
                "# HELP cogore_jobs Durable jobs by state.\n# TYPE cogore_jobs gauge\ncogore_jobs{{state=\"due\"}} {due}\ncogore_jobs{{state=\"running\"}} {running}"
            );
            let _ = writeln!(
                out,
                "# HELP cogore_jobs_oldest_due_seconds Age of the oldest due job.\n# TYPE cogore_jobs_oldest_due_seconds gauge\ncogore_jobs_oldest_due_seconds {}",
                oldest.unwrap_or_default()
            );
            let _ = writeln!(
                out,
                "# HELP cogore_llm_spent_usd Model spend for the current UTC day.\n# TYPE cogore_llm_spent_usd gauge\ncogore_llm_spent_usd {}\n# HELP cogore_llm_budget_usd Daily model budget.\n# TYPE cogore_llm_budget_usd gauge\ncogore_llm_budget_usd {}",
                spent.unwrap_or_default() as f64 / 1_000_000.0,
                state.config.llm_daily_budget_usd
            );
            out.push_str("# HELP cogore_daily_ready The daily level for the day is ready or published.\n# TYPE cogore_daily_ready gauge\n");
            for day in ["today", "tomorrow"] {
                let ready = daily
                    .iter()
                    .any(|(name, status)| name == day && matches!(status.as_str(), "ready" | "published"));
                let _ = writeln!(out, "cogore_daily_ready{{day=\"{day}\"}} {}", u8::from(ready));
            }
            let _ = writeln!(
                out,
                "# HELP cogore_database_bytes Size of the application database.\n# TYPE cogore_database_bytes gauge\ncogore_database_bytes {bytes}"
            );
        }
        _ => out.push_str("# HELP cogore_database_up Postgres answers a query.\n# TYPE cogore_database_up gauge\ncogore_database_up 0\n"),
    }
    out
}

async fn metrics(State(state): State<AppState>) -> Response {
    let mut body = render_process();
    body.push_str(&render_storage(&state).await);
    let mut response = body.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The private metrics router. Do not merge it into the public router.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/metrics", get(metrics))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_route_templates_and_status_classes() {
        record(
            &Method::GET,
            "/v1/test-metrics/{id}",
            200,
            Duration::from_millis(30),
        );
        record(
            &Method::GET,
            "/v1/test-metrics/{id}",
            503,
            Duration::from_secs(20),
        );
        let text = render_process();
        assert!(text.contains(
            "cogore_http_requests_total{method=\"GET\",route=\"/v1/test-metrics/{id}\",status=\"2xx\"} 1"
        ));
        assert!(text.contains(
            "cogore_http_requests_total{method=\"GET\",route=\"/v1/test-metrics/{id}\",status=\"5xx\"} 1"
        ));
        assert!(text.contains(
            "cogore_http_request_duration_seconds_bucket{route=\"/v1/test-metrics/{id}\",le=\"0.05\"} 1"
        ));
        assert!(text.contains(
            "cogore_http_request_duration_seconds_bucket{route=\"/v1/test-metrics/{id}\",le=\"+Inf\"} 2"
        ));
        assert!(text.contains("cogore_build_info{version=\""));
        assert_eq!(label("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }
}
