//! RET-16: season standings from Daily percentiles. Other levels never count,
//! so grinding cannot change a season score.
use crate::{Job, JobError, Worker};
use cogore_common::progression::{SEASON_BEST, best_mean, daily_percentile, season_of};
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use std::collections::BTreeMap;
use time::Date;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    /// The last closed UTC day that the standings include.
    through: String,
}

fn parse_date(text: &str) -> Result<Date, JobError> {
    Date::parse(
        text,
        &time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
            .map_err(|_| JobError::Invalid)?,
    )
    .map_err(|_| JobError::Invalid)
}

/// Season scores from the per-day ranks of each player: (score, days).
pub fn season_scores(ranks: &[(Uuid, u64, u64)]) -> BTreeMap<Uuid, (f64, usize)> {
    let mut percentiles = BTreeMap::<Uuid, Vec<f64>>::new();
    for (user, rank, total) in ranks {
        percentiles
            .entry(*user)
            .or_default()
            .push(daily_percentile(*rank, *total));
    }
    percentiles
        .into_iter()
        .map(|(user, values)| (user, (best_mean(&values, SEASON_BEST), values.len())))
        .collect()
}

impl Worker {
    /// One job per closed UTC day, after the Daily closes at 00:00 UTC.
    pub async fn schedule_seasons(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let Some(through) = now.date().previous_day() else {
            return Ok(());
        };
        if season_of(through).is_none() {
            return Ok(());
        }
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'season.standings',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7()).bind(json!({"through":through.to_string()}))
            .bind(now.date().midnight().assume_utc() + time::Duration::minutes(20))
            .bind(format!("season.standings:{through}")).execute(&self.pool).await?;
        Ok(())
    }

    pub(crate) async fn season_standings(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let through = parse_date(&input.through)?;
        let now = self.clock.now();
        if through >= now.date() {
            return Err(JobError::Invalid);
        }
        let (season, start, end) = season_of(through).ok_or(JobError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET LOCAL statement_timeout='60s'")
            .execute(&mut *tx)
            .await?;
        self.lock_stats_lease(job, &mut tx).await?;
        // One writer per season. A final table is never replaced by an older day.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext('season.standings'),$1)")
            .bind(season as i32)
            .execute(&mut *tx)
            .await?;
        let finished: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM season_standings WHERE season=$1 AND final)",
        )
        .bind(season as i32)
        .fetch_one(&mut *tx)
        .await?;
        if finished {
            tx.commit().await?;
            return Ok(());
        }
        let rows = sqlx::query("SELECT r.user_id,rank() OVER(PARTITION BY r.n ORDER BY r.score DESC) AS rank,count(*) OVER(PARTITION BY r.n) AS total FROM daily_results r JOIN daily_levels d ON d.n=r.n JOIN users u ON u.id=r.user_id WHERE d.date BETWEEN $1 AND $2 AND u.deleted_at IS NULL")
            .bind(start).bind(through.min(end)).fetch_all(&mut *tx).await?;
        let ranks: Vec<(Uuid, u64, u64)> = rows
            .iter()
            .map(|row| {
                (
                    row.get("user_id"),
                    row.get::<i64, _>("rank").max(1) as u64,
                    row.get::<i64, _>("total").max(1) as u64,
                )
            })
            .collect();
        let mut scores: Vec<(Uuid, f64, usize)> = season_scores(&ranks)
            .into_iter()
            .map(|(user, (score, days))| (user, score, days))
            .collect();
        scores.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let players = scores.len() as i32;
        let mut users = Vec::with_capacity(scores.len());
        let mut values = Vec::with_capacity(scores.len());
        let mut days = Vec::with_capacity(scores.len());
        let mut places = Vec::with_capacity(scores.len());
        let mut rank = 0_i32;
        let mut last = f64::NAN;
        for (index, (user, score, count)) in scores.iter().enumerate() {
            // Equal scores share a rank (RET-08 rule).
            if index == 0 || *score != last {
                rank = index as i32 + 1;
                last = *score;
            }
            users.push(*user);
            values.push(*score);
            days.push(*count as i32);
            places.push(rank);
        }
        sqlx::query("DELETE FROM season_standings WHERE season=$1")
            .bind(season as i32)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO season_standings(season,user_id,score,days,rank,players,final,updated_at) SELECT $1,u,s,d,r,$6,$7,$8 FROM unnest($2::uuid[],$3::float8[],$4::int[],$5::int[]) AS x(u,s,d,r)")
            .bind(season as i32).bind(&users).bind(&values).bind(&days).bind(&places)
            .bind(players).bind(through >= end).bind(now).execute(&mut *tx).await?;
        self.lock_stats_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_daily_ranks_count_and_ties_score_the_same() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let ranks = vec![(a, 1, 11), (b, 1, 11), (a, 6, 11)];
        let scores = season_scores(&ranks);
        // a: 0 and 50, plus 18 missing days at 100.
        assert_eq!(scores[&a], ((0.0 + 50.0 + 1800.0) / 20.0, 2));
        assert_eq!(scores[&b], (1900.0 / 20.0, 1));
    }
}
