//! One private retention page. No content load, history mutation or delivery.
use crate::{Job, JobError, Worker};
use cogore_db::notice_history::{
    batch::Purpose,
    digest::{self, CleanupSweep, Lease},
    retention::{self, BatchKey, DecisionKey, SourceKey},
};
use serde::{Deserialize, Serialize};
use time::{Date, Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;
#[derive(Clone, Deserialize, Serialize)]
enum WirePurpose {
    #[serde(rename = "friendRecordNotices")]
    Record,
    #[serde(rename = "friendDigest")]
    Digest,
}
impl WirePurpose {
    fn value(&self) -> Purpose {
        match self {
            Self::Record => Purpose::Record,
            Self::Digest => Purpose::Digest,
        }
    }
    fn from(value: Purpose) -> Self {
        match value {
            Purpose::Record => Self::Record,
            Purpose::Digest => Self::Digest,
        }
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WeekCursor {
    owner: Uuid,
    week: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BatchCursor {
    bucket: String,
    owner: Uuid,
    purpose: WirePurpose,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DecisionCursor {
    bucket: String,
    source: Uuid,
    recipient: Uuid,
    purpose: WirePurpose,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SourceCursor {
    accepted_at: String,
    source: Uuid,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(
    tag = "phase",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Payload {
    Weeks {
        sweep_day: String,
        after: Option<WeekCursor>,
    },
    Batches {
        sweep_day: String,
        after: Option<BatchCursor>,
    },
    Decisions {
        sweep_day: String,
        after: Option<DecisionCursor>,
    },
    Sources {
        sweep_day: String,
        after: Option<SourceCursor>,
    },
}
impl Payload {
    fn day(&self) -> &str {
        match self {
            Self::Weeks { sweep_day, .. }
            | Self::Batches { sweep_day, .. }
            | Self::Decisions { sweep_day, .. }
            | Self::Sources { sweep_day, .. } => sweep_day,
        }
    }
}
fn date(value: &str) -> Result<Date, JobError> {
    let format = time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
        .map_err(|_| JobError::Invalid)?;
    let day = Date::parse(value, &format).map_err(|_| JobError::Invalid)?;
    if day.to_string() != value {
        return Err(JobError::Invalid);
    }
    Ok(day)
}
fn instant(value: &str) -> Result<OffsetDateTime, JobError> {
    let at = OffsetDateTime::parse(value, &Rfc3339).map_err(|_| JobError::Invalid)?;
    if at.offset() != time::UtcOffset::UTC
        || at.format(&Rfc3339).map_err(|_| JobError::Invalid)? != value
    {
        return Err(JobError::Invalid);
    }
    Ok(at)
}
enum Prepared {
    Weeks(digest::CleanupPage),
    Batches(retention::BatchPage),
    Decisions(retention::DecisionPage),
    Sources(retention::SourcePage),
}
impl Prepared {
    fn accounts(&self) -> Vec<Uuid> {
        match self {
            Self::Weeks(p) => p.accounts(),
            Self::Batches(p) => p.accounts().to_vec(),
            Self::Decisions(p) => p.accounts().to_vec(),
            Self::Sources(p) => p.accounts().to_vec(),
        }
    }
    fn next(&self, day: &str) -> Result<Option<Payload>, JobError> {
        let sweep_day = day.to_owned();
        Ok(Some(match self {
            Self::Weeks(p) => match p.after() {
                Some((owner, week)) => Payload::Weeks {
                    sweep_day,
                    after: Some(WeekCursor {
                        owner,
                        week: week.to_string(),
                    }),
                },
                None => Payload::Batches {
                    sweep_day,
                    after: None,
                },
            },
            Self::Batches(p) => match p.after() {
                Some(k) => Payload::Batches {
                    sweep_day,
                    after: Some(BatchCursor {
                        bucket: k.bucket.to_string(),
                        owner: k.owner,
                        purpose: WirePurpose::from(k.purpose),
                    }),
                },
                None => Payload::Decisions {
                    sweep_day,
                    after: None,
                },
            },
            Self::Decisions(p) => match p.after() {
                Some(k) => Payload::Decisions {
                    sweep_day,
                    after: Some(DecisionCursor {
                        bucket: k.bucket.to_string(),
                        source: k.source,
                        recipient: k.recipient,
                        purpose: WirePurpose::from(k.purpose),
                    }),
                },
                None => Payload::Sources {
                    sweep_day,
                    after: None,
                },
            },
            Self::Sources(p) => match p.after() {
                Some(k) => Payload::Sources {
                    sweep_day,
                    after: Some(SourceCursor {
                        accepted_at: k.accepted.format(&Rfc3339).map_err(|_| JobError::Invalid)?,
                        source: k.source,
                    }),
                },
                None => return Ok(None),
            },
        }))
    }
}
async fn prepare(
    c: &mut sqlx::PgConnection,
    input: &Payload,
    sweep: CleanupSweep,
    now: OffsetDateTime,
) -> Result<Prepared, JobError> {
    Ok(match input {
        Payload::Weeks { after, .. } => Prepared::Weeks(
            digest::cleanup_page(
                c,
                after
                    .as_ref()
                    .map(|k| {
                        Ok::<_, JobError>((k.owner, digest::Week::checked(date(&k.week)?)?.date()))
                    })
                    .transpose()?,
            )
            .await?,
        ),
        Payload::Batches { after, .. } => Prepared::Batches(
            retention::batch_page(
                c,
                sweep,
                now,
                after
                    .as_ref()
                    .map(|k| {
                        Ok::<_, JobError>(BatchKey {
                            bucket: date(&k.bucket)?,
                            owner: k.owner,
                            purpose: k.purpose.value(),
                        })
                    })
                    .transpose()?,
            )
            .await?,
        ),
        Payload::Decisions { after, .. } => Prepared::Decisions(
            retention::decision_page(
                c,
                sweep,
                now,
                after
                    .as_ref()
                    .map(|k| {
                        Ok::<_, JobError>(DecisionKey {
                            bucket: date(&k.bucket)?,
                            source: k.source,
                            recipient: k.recipient,
                            purpose: k.purpose.value(),
                        })
                    })
                    .transpose()?,
            )
            .await?,
        ),
        Payload::Sources { after, .. } => Prepared::Sources(
            retention::source_page(
                c,
                sweep,
                now,
                after
                    .as_ref()
                    .map(|k| {
                        Ok::<_, JobError>(SourceKey {
                            accepted: instant(&k.accepted_at)?,
                            source: k.source,
                        })
                    })
                    .transpose()?,
            )
            .await?,
        ),
    })
}
async fn enqueue(
    c: &mut sqlx::PgConnection,
    payload: &Payload,
    now: OffsetDateTime,
    key: &str,
) -> Result<(), JobError> {
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.retention',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(serde_json::to_value(payload).map_err(|_|JobError::Invalid)?).bind(now).bind(key).execute(c).await?;
    Ok(())
}
impl Worker {
    pub async fn schedule_notice_retention(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let day = now.to_offset(time::UtcOffset::UTC).date();
        let mut tx = self.pool.begin().await?;
        cogore_db::notice_history::bounds(&mut tx).await?;
        enqueue(
            &mut tx,
            &Payload::Weeks {
                sweep_day: day.to_string(),
                after: None,
            },
            now,
            &format!("notice.retention:{day}"),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn retain_notices(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let sweep = CleanupSweep::checked(date(input.day())?, self.clock.now())?;
        let lease = Lease {
            id: job.id,
            token: job.lease,
        };
        let continuation = format!("notice.retention:continue:{}", job.id);
        for _ in 0..2 {
            let mut read = self.pool.acquire().await?;
            let prepared = prepare(&mut read, &input, sweep, self.clock.now()).await?;
            drop(read);
            let next = prepared.next(input.day())?;
            let mut tx = self.pool.begin().await?;
            retention::before(&mut tx).await?;
            sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
                .bind(prepared.accounts())
                .fetch_all(&mut *tx)
                .await?;
            let repeated: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE dedupe_key=$1)")
                    .bind(&continuation)
                    .fetch_one(&mut *tx)
                    .await?;
            if repeated {
                return Ok(());
            }
            let observed = std::sync::Mutex::new(self.clock.now());
            let clock = || {
                let now = self.clock.now();
                let mut latest = observed.lock().expect("private cleanup clock");
                *latest = (*latest).max(now);
                now
            };
            sweep.cutoff(clock())?;
            let result = match &prepared {
                Prepared::Weeks(p) => digest::cleanup_weeks(&mut tx, p, sweep, lease, &clock)
                    .await
                    .map(|_| ()),
                Prepared::Batches(p) => retention::prune_batches(&mut tx, p, sweep, lease, &clock)
                    .await
                    .map(|_| ()),
                Prepared::Decisions(p) => {
                    retention::prune_decisions(&mut tx, p, sweep, lease, &clock)
                        .await
                        .map(|_| ())
                }
                Prepared::Sources(p) => retention::prune_sources(&mut tx, p, sweep, lease, &clock)
                    .await
                    .map(|_| ()),
            };
            if let Err(error) = result {
                tx.rollback().await?;
                if retention::hint_changed(&error) {
                    continue;
                }
                return Err(error.into());
            }
            if let Some(next) = next {
                enqueue(&mut tx, &next, self.clock.now(), &continuation).await?;
            } else {
                // A completed marker is never claimed. It keeps the final raw
                // page idempotent after a crash before Worker::finish.
                sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key,status) VALUES($1,'notice.retention',$2,$3,$4,'done') ON CONFLICT(dedupe_key) DO NOTHING")
                    .bind(Uuid::now_v7()).bind(serde_json::to_value(&input).map_err(|_|JobError::Invalid)?).bind(clock()).bind(&continuation).execute(&mut *tx).await?;
            }
            let approved = *observed.lock().expect("private cleanup clock");
            retention::final_check(&mut tx, lease, sweep, &clock, approved).await?;
            tx.commit().await?;
            return Ok(());
        }
        let mut tx = self.pool.begin().await?;
        retention::before(&mut tx).await?;
        let now = retention::live_lease(&mut tx, lease, sweep, &|| self.clock.now()).await?;
        enqueue(&mut tx, &input, now + Duration::seconds(5), &continuation).await?;
        retention::final_check(&mut tx, lease, sweep, &|| self.clock.now(), now).await?;
        tx.commit().await?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retention_payload_dates_and_fields_are_closed() {
        assert!(date("2026-1-05").is_err());
        assert!(date("2026-02-30").is_err());
        assert!(instant("2026-01-05T00:00:00+01:00").is_err());
        for raw in [
            r#"{"phase":"weeks","sweepDay":"2026-01-05","after":null,"limit":100000}"#,
            r#"{"phase":"history","sweepDay":"2026-01-05","after":null}"#,
        ] {
            assert!(serde_json::from_str::<Payload>(raw).is_err());
        }
        assert!(
            serde_json::from_str::<Payload>(
                r#"{"phase":"weeks","sweepDay":"2026-01-05","after":null}"#
            )
            .is_ok()
        );
    }
}
