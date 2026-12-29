use crate::{Error, Usage};
use cogore_common::clock::Clock;
use cogore_common::redis_conn::Redis;
use sqlx::{PgPool, Row};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct Ledger {
    pool: PgPool,
    redis: Redis,
    namespace: String,
    clock: Arc<dyn Clock>,
    daily_limit: i64,
}
pub(crate) struct Reservation {
    id: Uuid,
    date: time::Date,
    amount: i64,
    slice: Option<&'static str>,
}

/// A part of the daily cap that one purpose may not exceed. Amounts are micro-USD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    pub name: &'static str,
    pub cap_micro_usd: i64,
}

/// Extra accounting for one call: an optional budget slice and the code
/// practice session that the call belongs to.
#[derive(Clone, Copy, Debug, Default)]
pub struct CallTag {
    pub slice: Option<Slice>,
    pub code_session: Option<Uuid>,
}
impl Ledger {
    pub fn new(
        pool: PgPool,
        redis: Redis,
        namespace: String,
        clock: Arc<dyn Clock>,
        daily_limit_usd: f64,
    ) -> Result<Self, Error> {
        if !daily_limit_usd.is_finite() || !(0.0..=10_000.).contains(&daily_limit_usd) {
            return Err(Error::Config);
        }
        Ok(Self {
            pool,
            redis,
            namespace,
            clock,
            daily_limit: (daily_limit_usd * 1_000_000.).floor() as i64,
        })
    }
    pub(crate) async fn reserve(
        &self,
        purpose: &str,
        model: &str,
        amount: i64,
        tag: CallTag,
    ) -> Result<Reservation, Error> {
        if !(1..=100_000_000).contains(&amount)
            || purpose.is_empty()
            || purpose.len() > 100
            || model.len() > 200
        {
            return Err(Error::Request);
        }
        let date = self.clock.now().date();
        let mut tx = self.pool.begin().await.map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO llm_daily_budget(date) VALUES($1) ON CONFLICT DO NOTHING")
            .bind(date)
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
        let changed=sqlx::query("UPDATE llm_daily_budget SET reserved_micro_usd=reserved_micro_usd+$2 WHERE date=$1 AND spent_micro_usd+reserved_micro_usd+$2<=$3")
            .bind(date).bind(amount).bind(self.daily_limit).execute(&mut *tx).await.map_err(|_|Error::Storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Budget);
        }
        if let Some(slice) = tag.slice {
            sqlx::query(
                "INSERT INTO llm_purpose_budget(date,purpose) VALUES($1,$2) ON CONFLICT DO NOTHING",
            )
            .bind(date)
            .bind(slice.name)
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
            let changed=sqlx::query("UPDATE llm_purpose_budget SET reserved_slice_micro_usd=reserved_slice_micro_usd+$3 WHERE date=$1 AND purpose=$2 AND spent_slice_micro_usd+reserved_slice_micro_usd+$3<=$4")
                .bind(date).bind(slice.name).bind(amount).bind(slice.cap_micro_usd).execute(&mut *tx).await.map_err(|_|Error::Storage)?.rows_affected();
            if changed != 1 {
                return Err(Error::Budget);
            }
        }
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO llm_calls(id,purpose,model,input_tokens,output_tokens,cost_usd,latency_ms,ok,created_at,budget_date,reservation_micro_usd,budget_purpose,reserved_slice_micro_usd,code_session_id) VALUES($1,$2,$3,0,0,0,0,false,$4,$5,$6,$7,$8,$9)")
            .bind(id).bind(purpose).bind(model).bind(self.clock.now()).bind(date).bind(amount)
            .bind(tag.slice.map(|slice| slice.name)).bind(if tag.slice.is_some() { amount } else { 0 }).bind(tag.code_session)
            .execute(&mut *tx).await.map_err(|_|Error::Storage)?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        Ok(Reservation {
            id,
            date,
            amount,
            slice: tag.slice.map(|slice| slice.name),
        })
    }
    /// Unknown provider charges use the reserved maximum. Do not guess zero cost.
    pub(crate) async fn complete(
        &self,
        reserve: Reservation,
        model: &str,
        usage: Option<&Usage>,
        ok: bool,
        latency_ms: i32,
    ) -> Result<(), Error> {
        let cost = usage
            .map(Usage::micro_usd)
            .transpose()?
            .unwrap_or(reserve.amount);
        let mut tx = self.pool.begin().await.map_err(|_| Error::Storage)?;
        let changed=sqlx::query("UPDATE llm_calls SET model=$2,input_tokens=$3,output_tokens=$4,cost_usd=$5::text::numeric,latency_ms=$6,ok=$7,completed_at=$8 WHERE id=$1 AND completed_at IS NULL")
            .bind(reserve.id).bind(model).bind(usage.map_or(0,|u|u.input_tokens as i64)).bind(usage.map_or(0,|u|u.output_tokens as i64)).bind(usage.and_then(|u|u.cost).unwrap_or(reserve.amount as f64/1_000_000.).to_string()).bind(latency_ms).bind(ok).bind(self.clock.now()).execute(&mut *tx).await.map_err(|_|Error::Storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Storage);
        }
        let row=sqlx::query("UPDATE llm_daily_budget SET reserved_micro_usd=reserved_micro_usd-$2,spent_micro_usd=spent_micro_usd+$3 WHERE date=$1 RETURNING spent_micro_usd")
            .bind(reserve.date).bind(reserve.amount).bind(cost).fetch_one(&mut *tx).await.map_err(|_|Error::Storage)?;
        let spent: i64 = row.get(0);
        if let Some(slice) = reserve.slice {
            sqlx::query("UPDATE llm_purpose_budget SET reserved_slice_micro_usd=GREATEST(reserved_slice_micro_usd-$3,0),spent_slice_micro_usd=spent_slice_micro_usd+$4 WHERE date=$1 AND purpose=$2")
                .bind(reserve.date).bind(slice).bind(reserve.amount).bind(cost).execute(&mut *tx).await.map_err(|_|Error::Storage)?;
        }
        tx.commit().await.map_err(|_| Error::Storage)?;
        // Redis is a cache. PostgreSQL is the authority if Redis is lost or stale.
        // MAX makes out-of-order completions safe. The cache stores cents as specified.
        let cached: Result<i64,_>=redis::Script::new("local n=tonumber(redis.call('GET',KEYS[1]) or '0'); local v=math.max(n,tonumber(ARGV[1])); redis.call('SET',KEYS[1],v,'EX',172800); return v")
            .key(format!("{}:llm:budget:{}",self.namespace,reserve.date)).arg((spent+9_999)/10_000).invoke_async(&mut self.redis.clone()).await;
        if cached.is_err() {
            tracing::warn!("LLM cost cache write failed; durable cost remains.")
        }
        Ok(())
    }
}

/// True when the slice and the daily cap both have `need` micro-USD left.
/// A read only check before work that will need the slice later.
pub async fn slice_open(
    pool: &PgPool,
    date: time::Date,
    daily_limit_usd: f64,
    slice: Slice,
    need: i64,
) -> Result<bool, Error> {
    let row = sqlx::query("SELECT COALESCE((SELECT spent_micro_usd+reserved_micro_usd FROM llm_daily_budget WHERE date=$1),0)::bigint AS daily, COALESCE((SELECT spent_slice_micro_usd+reserved_slice_micro_usd FROM llm_purpose_budget WHERE date=$1 AND purpose=$2),0)::bigint AS slice")
        .bind(date)
        .bind(slice.name)
        .fetch_one(pool)
        .await
        .map_err(|_| Error::Storage)?;
    let daily: i64 = row.get("daily");
    let used: i64 = row.get("slice");
    let limit = (daily_limit_usd * 1_000_000.).floor() as i64;
    Ok(daily + need <= limit && used + need <= slice.cap_micro_usd)
}
