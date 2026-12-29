//! Explicit, bounded smoke test. It never runs in normal test or CI jobs.
use cogore_common::clock::{Clock, SystemClock};
use cogore_llm::{ChatClient, ChatRequest, JevClient, Ledger, Transport, chat::TokenPrices};
use serde_json::{Value, json};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("COGORE_LIVE_SMOKE").as_deref() != Ok("1") {
        return Err("Set COGORE_LIVE_SMOKE=1 only after explicit authorization".into());
    }
    let endpoint = std::env::var("LLM_API_ENDPOINT")?;
    let base = endpoint
        .trim_end_matches('/')
        .trim_end_matches("/chat/completions");
    let url = reqwest::Url::parse(base)?;
    let expected = std::env::var("COGORE_LIVE_HOST")?;
    if url.scheme() != "https"
        || url.host_str() != Some(expected.as_str())
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("The gateway URL does not match the approved host".into());
    }
    let database = std::env::var("COGORE_LIVE_DATABASE_URL")?;
    if !database
        .rsplit('/')
        .next()
        .is_some_and(|name| name.starts_with("cogore_live_smoke_"))
    {
        return Err("A separate smoke-test database is required".into());
    }
    let pool = cogore_db::connect(&database).await?;
    cogore_db::migrate(&pool).await?;
    // One process owns this total budget, including retries on another UTC day.
    let mut lock = pool.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock(791000002)")
        .execute(&mut *lock)
        .await?;
    let spent:i64=sqlx::query_scalar("SELECT COALESCE(sum(CASE WHEN completed_at IS NULL THEN reservation_micro_usd ELSE ceil(cost_usd*1000000)::bigint END),0)::bigint FROM llm_calls").fetch_one(&pool).await?;
    if spent >= 20_000 {
        return Err("The authorized total smoke budget is exhausted".into());
    }
    let clock = Arc::new(SystemClock);
    let used_today:i64=sqlx::query_scalar("SELECT COALESCE((SELECT spent_micro_usd+reserved_micro_usd FROM llm_daily_budget WHERE date=$1),0)").bind(clock.now().date()).fetch_one(&pool).await?;
    let redis = cogore_common::redis_conn::Redis::connect(redis::Client::open(
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
    )?)
    .await?;
    let ledger = Ledger::new(
        pool.clone(),
        redis,
        "cogore-live-smoke".into(),
        clock,
        (used_today + 20_000 - spent) as f64 / 1_000_000.,
    )?;
    let transport = Transport::new(std::env::var("LLM_API_KEY")?, ledger)?;
    let chat_model = std::env::var("COGORE_LIVE_CHAT_MODEL")?;
    let jev_model = std::env::var("COGORE_LIVE_JEV_MODEL")?;
    let chat = ChatClient::new(
        transport.clone(),
        base,
        vec![chat_model.clone()],
        TokenPrices {
            input: 0.15,
            output: 0.60,
        },
    )?;
    let result=chat.complete::<Value>(ChatRequest{
        purpose:"smoke.chat",schema_name:"SmokeResult",schema:json!({"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"],"additionalProperties":false}),
        instructions:"Return a JSON object with ok set to true.",input:json!({"synthetic":true}),max_output_tokens:32,
    }).await;
    println!(
        "{}",
        json!({"kind":"chat","requestedModel":chat_model,"valid":result.as_ref().is_ok_and(|value|value==&json!({"ok":true})),"error":result.err().map(|error|error.to_string())})
    );
    let root = url.origin().ascii_serialization();
    let jev = JevClient::new(
        transport,
        &format!("{root}/v1/systemone"),
        jev_model.clone(),
        0.042,
    )?;
    let result=jev.decide(json!({"synthetic":true,"service":"cache","healthy":true,"queueDepth":0}),serde_json::from_value(json!({
        "healthy":{"type":"noul","instructions":"Is the service healthy?","criteria":null},
        "state":{"type":"choice","instructions":"Select the service state.","criteria":{"healthy":"The service is healthy.","failed":"The service has failed."}},
        "load":{"type":"score","instructions":"Rate the queue load.","criteria":["Empty","Some work","Full"]}
    }))?).await;
    println!(
        "{}",
        json!({"kind":"jev","requestedModel":jev_model,"valid":result.is_ok(),"error":result.err().map(|error|error.to_string())})
    );
    let rows: Vec<(String, String, String, bool, i32)> = sqlx::query_as(
        "SELECT purpose,model,cost_usd::text,ok,latency_ms FROM llm_calls ORDER BY id",
    )
    .fetch_all(&pool)
    .await?;
    for (purpose, model, cost, ok, latency_ms) in rows {
        println!(
            "{}",
            json!({"purpose":purpose,"model":model,"costUsd":cost,"ok":ok,"latencyMs":latency_ms})
        );
    }
    let total:String=sqlx::query_scalar("SELECT COALESCE(sum(CASE WHEN completed_at IS NULL THEN reservation_micro_usd::numeric/1000000 ELSE cost_usd END),0)::text FROM llm_calls").fetch_one(&pool).await?;
    println!("{}", json!({"totalRecordedUsd":total,"capUsd":"0.02"}));
    sqlx::query("SELECT pg_advisory_unlock(791000002)")
        .execute(&mut *lock)
        .await?;
    drop(lock);
    pool.close().await;
    Ok(())
}
