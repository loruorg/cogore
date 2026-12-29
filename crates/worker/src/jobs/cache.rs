use crate::JobError;

/// Fixed-width ASCII preserves bigint order without a lossy Lua number conversion.
pub(crate) fn generation_text(generation: i64) -> Result<String, JobError> {
    if generation <= 0 {
        return Err(JobError::Invalid);
    }
    Ok(format!("{generation:019}"))
}

pub(crate) async fn next_generation(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<String, JobError> {
    generation_text(
        sqlx::query_scalar("SELECT nextval('worker_cache_generation')")
            .fetch_one(&mut **tx)
            .await?,
    )
}

// Never expire the generation separately from its data. A full cache loss is
// rebuilt from Postgres. All delayed writes after that rebuild must lose.
pub(crate) const HISTOGRAM_REPLACE: &str = r#"
local generation = ARGV[1]
if #generation ~= 19 or not string.match(generation, '^%d+$') or generation == '0000000000000000000' or generation > '9223372036854775807' then
  return redis.error_reply('Invalid cache generation')
end
local current = redis.call('GET', KEYS[1])
if current then
  if #current ~= 19 or not string.match(current, '^%d+$') then
    return redis.error_reply('Invalid stored cache generation')
  end
  if current >= generation then return 0 end
end
redis.call('DEL', KEYS[3], KEYS[4], KEYS[5])
for i = 3, #ARGV, 3 do
  redis.call('HSET', KEYS[tonumber(ARGV[i])], ARGV[i+1], ARGV[i+2])
end
redis.call('SET', KEYS[2], ARGV[2])
redis.call('SET', KEYS[1], generation)
return 1
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_covers_exact_positive_bigint_range() {
        assert_eq!(generation_text(1).unwrap(), "0000000000000000001");
        assert_eq!(generation_text(i64::MAX).unwrap(), "9223372036854775807");
        assert!(generation_text(9).unwrap() < generation_text(10).unwrap());
        assert!(generation_text(i64::MAX - 1).unwrap() < generation_text(i64::MAX).unwrap());
        assert!(generation_text(0).is_err());
        assert!(generation_text(-1).is_err());
        assert!(generation_text(i64::MIN).is_err());
    }

    #[cfg(feature = "integration-tests")]
    #[tokio::test]
    async fn real_redis_rejects_delayed_generations_after_rebuild_and_preserves_exact_bigints() {
        use redis::AsyncCommands;
        let mut redis = redis::Client::open(
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
        )
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
        let prefix = format!("worker-cache-test:{}", uuid::Uuid::now_v7());
        let keys: Vec<_> = ["generation", "json", "cost", "p99", "parts"]
            .map(|suffix| format!("{prefix}:{suffix}"))
            .into();
        let script = redis::Script::new(HISTOGRAM_REPLACE);
        for (generation, expected) in [
            (1, 1),
            (1, 0),
            (10, 1),
            (9, 0),
            (i64::MAX - 1, 1),
            (i64::MAX, 1),
            (i64::MAX - 1, 0),
        ] {
            let body = format!(
                "{{\"generation\":\"{}\"}}",
                generation_text(generation).unwrap()
            );
            let changed: i64 = script
                .key(&keys)
                .arg(generation_text(generation).unwrap())
                .arg(&body)
                .arg(3)
                .arg(2)
                .arg(generation)
                .invoke_async(&mut redis)
                .await
                .unwrap();
            assert_eq!(changed, expected);
        }
        assert_eq!(
            redis.hget::<_, _, i64>(&keys[2], 2).await.unwrap(),
            i64::MAX
        );
        for bad in [
            "0000000000000000000",
            "9223372036854775808",
            "-000000000000000001",
            "1",
            "000000000000000000a",
        ] {
            assert!(
                script
                    .key(&keys)
                    .arg(bad)
                    .arg("{}")
                    .invoke_async::<i64>(&mut redis)
                    .await
                    .is_err()
            );
        }
        let _: i64 = redis.del(&keys).await.unwrap();
        assert_eq!(
            script
                .key(&keys)
                .arg(generation_text(100).unwrap())
                .arg("new")
                .invoke_async::<i64>(&mut redis)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            script
                .key(&keys)
                .arg(generation_text(99).unwrap())
                .arg("old")
                .invoke_async::<i64>(&mut redis)
                .await
                .unwrap(),
            0
        );
        assert_eq!(redis.get::<_, String>(&keys[1]).await.unwrap(), "new");
        let _: i64 = redis.del(&keys).await.unwrap();
    }
}
