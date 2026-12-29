//! Bounded scalar pages at one immutable acceptance boundary.
use sqlx::{PgConnection, Row};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub value: f64,
    pub run: Uuid,
}

/// Cost, p99, and parts, with no invented value for absent evidence.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Best(pub [Option<Measure>; 3]);
impl Best {
    pub fn values(self) -> [Option<f64>; 3] {
        self.0.map(|value| value.map(|value| value.value))
    }
    pub fn runs(self) -> [Option<Uuid>; 3] {
        self.0.map(|value| value.map(|value| value.run))
    }
    pub fn checked(values: [Option<f64>; 3], runs: [Option<Uuid>; 3]) -> Result<Self, sqlx::Error> {
        let mut result = Self::default();
        for index in 0..3 {
            result.0[index] = match (values[index], runs[index]) {
                (None, None) => None,
                (Some(value), Some(run)) if valid_metric(index, value) => {
                    Some(Measure { value, run })
                }
                _ => return Err(invalid()),
            };
        }
        Ok(result)
    }
    fn include(&mut self, run: Uuid, values: [Option<f64>; 3]) -> Result<(), sqlx::Error> {
        for (index, value) in values.into_iter().enumerate() {
            if let Some(value) = value {
                if !valid_metric(index, value) {
                    return Err(invalid());
                }
                if self.0[index]
                    .is_none_or(|old| value < old.value || (value == old.value && run < old.run))
                {
                    self.0[index] = Some(Measure { value, run });
                }
            }
        }
        Ok(())
    }
}
fn valid_metric(index: usize, value: f64) -> bool {
    value.is_finite()
        && value >= 0.0
        && (index != 2 || (value.fract() == 0.0 && value <= u32::MAX as f64))
}
fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("Notice scalar history is invalid".into())
}

pub struct Target<'a> {
    pub level: &'a str,
    pub seed: &'a str,
    pub sim: &'a str,
    pub content: &'a str,
}
#[derive(Debug)]
pub struct Page {
    pub after: Option<Uuid>,
    pub done: bool,
    pub best: Best,
}

/// Caller locks the account and sets the approved query bounds. The function
/// returns at most256 scalar rows. It performs no write. Commit its new cursor
/// and minima together; after a failed page retain the previous values.
pub async fn scan_page(
    connection: &mut PgConnection,
    owner: Uuid,
    boundary: i64,
    after: Option<Uuid>,
    target: Target<'_>,
    mut best: Best,
) -> Result<Page, sqlx::Error> {
    if target.level.is_empty()
        || target.level.len() > 512
        || target.seed.is_empty()
        || target.seed.len() > 20
        || target.sim.is_empty()
        || target.sim.len() > 128
        || target.content.is_empty()
        || target.content.len() > 128
        || target.seed.parse::<u64>().is_err()
        || (target.seed.len() > 1 && target.seed.starts_with('0'))
        || !target.seed.bytes().all(|c| c.is_ascii_digit())
    {
        return Err(invalid());
    }
    Best::checked(best.values(), best.runs())?;
    let rows = sqlx::query("WITH page AS (SELECT * FROM notice_history_page($1,$2,$3,$4,$5)) SELECT run_id,COALESCE((run_value).level_ref=$6 AND (run_value).mode IN ('practice','ranked') AND (run_value).verified AND (run_value).report_state<>'deleted' AND (CASE WHEN (evaluation_value).status IN ('pass','fail','invalid') THEN (evaluation_value).status='pass' ELSE (run_value).sim_version=$4 AND (run_value).content_version=$5 AND (run_value).seed=$7 AND (run_value).passed END),false) AS eligible,(CASE WHEN (evaluation_value).status IN ('pass','fail','invalid') THEN (evaluation_value).cost ELSE (run_value).cost END)::float8 AS cost,(CASE WHEN (evaluation_value).status IN ('pass','fail','invalid') THEN (evaluation_value).p99 ELSE (run_value).p99 END)::float8 AS p99,(CASE WHEN (evaluation_value).status IN ('pass','fail','invalid') THEN (evaluation_value).parts ELSE (run_value).parts END)::bigint AS parts FROM page ORDER BY run_id")
        .bind(owner).bind(boundary).bind(after).bind(target.sim).bind(target.content)
        .bind(target.level).bind(target.seed).fetch_all(connection).await?;
    let mut next = after;
    for row in &rows {
        let run: Uuid = row.try_get("run_id")?;
        if next.is_some_and(|next| run <= next) {
            return Err(invalid());
        }
        next = Some(run);
        if row.try_get::<bool, _>("eligible")? {
            best.include(
                run,
                [
                    row.try_get("cost")?,
                    row.try_get("p99")?,
                    row.try_get::<Option<i64>, _>("parts")?.map(|n| n as f64),
                ],
            )?;
        }
    }
    Ok(Page {
        after: next,
        done: rows.len() < 256,
        best,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_and_invalid_metrics_cannot_form_a_saved_minimum() {
        let id = Uuid::from_u128(1);
        assert_eq!(
            Best::checked([None; 3], [None; 3]).unwrap(),
            Best::default()
        );
        assert!(Best::checked([Some(0.0); 3], [None; 3]).is_err());
        assert!(Best::checked([None; 3], [Some(id); 3]).is_err());
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            assert!(Best::checked([Some(value); 3], [Some(id); 3]).is_err());
        }
        assert!(Best::checked([Some(1.5); 3], [Some(id); 3]).is_err());
        let mut best = Best::default();
        best.include(Uuid::from_u128(2), [Some(0.0), None, Some(3.0)])
            .unwrap();
        best.include(id, [Some(0.0), Some(2.0), Some(4.0)]).unwrap();
        assert_eq!(best.values(), [Some(0.0), Some(2.0), Some(3.0)]);
        assert_eq!(best.runs(), [Some(id), Some(id), Some(Uuid::from_u128(2))]);
    }
}
