use crate::{Job, JobError, Worker};
use cogore_llm::{configured::Clients, jev};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

impl Worker {
    pub(crate) async fn feedback_triage(&self, job: &Job) -> Result<(), JobError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Payload {
            feedback_id: Uuid,
        }
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let Some(text) = sqlx::query_scalar::<_, String>(
            "SELECT text FROM feedback WHERE id=$1 AND triage IS NULL",
        )
        .bind(payload.feedback_id)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(());
        };
        // Do not send profile identity fields or text that contains stored identity data.
        // Private feedback remains available for a local human review.
        let filtered = self.moderation_text(&text).await?;
        let mut result = if let Some(filtered) = &filtered {
            match self.feedback_decide(&filtered.text).await {
                Ok(Some(value)) => value,
                Ok(None) | Err(JobError::Daily(_)) => {
                    json!({"needsReview":true,"reason":"provider_unavailable"})
                }
                Err(error) => return Err(error),
            }
        } else {
            json!({"needsReview":true,"reason":"private_text"})
        };
        result["redacted"] = json!(filtered.as_ref().is_some_and(|value| value.redacted));
        let mut tx = self.pool.begin().await?;
        let Some(current) = sqlx::query_scalar::<_, String>(
            "SELECT text FROM feedback WHERE id=$1 AND triage IS NULL FOR UPDATE",
        )
        .bind(payload.feedback_id)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(());
        };
        if current != text {
            return Err(JobError::Invalid);
        }
        self.lock_triage_lease(&mut tx, job).await?;
        sqlx::query("UPDATE feedback SET triage=$2,status=$3 WHERE id=$1 AND triage IS NULL")
            .bind(payload.feedback_id)
            .bind(&result)
            .bind(if result["assessment"]["hidden"] == true {
                "hidden"
            } else if result["needsReview"] == true {
                "review"
            } else {
                "triaged"
            })
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn lock_triage_lease(
        &self,
        connection: &mut PgConnection,
        job: &Job,
    ) -> Result<(), JobError> {
        let row =
            sqlx::query("SELECT lease_id,status,locked_until FROM jobs WHERE id=$1 FOR UPDATE")
                .bind(job.id)
                .fetch_optional(connection)
                .await?
                .ok_or(JobError::LeaseLost)?;
        if row.get::<Option<Uuid>, _>("lease_id") != Some(job.lease)
            || row.get::<&str, _>("status") != "running"
            || row
                .get::<Option<time::OffsetDateTime>, _>("locked_until")
                .is_none_or(|until| until <= self.clock.now())
        {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
    pub(crate) async fn moderation_text(
        &self,
        text: &str,
    ) -> Result<Option<cogore_llm::pii::Scrubbed>, JobError> {
        let Ok(filtered) = cogore_llm::pii::scrub(text) else {
            return Ok(None);
        };
        if cogore_db::text_has_identity(&self.pool, &filtered.text).await? {
            return Ok(None);
        }
        Ok(Some(filtered))
    }
    async fn feedback_decide(&self, text: &str) -> Result<Option<Value>, JobError> {
        if !Clients::jev_enabled(&self.config).map_err(crate::daily::DailyError::from)? {
            return Ok(None);
        }
        let connection = cogore_common::redis_conn::Redis::connect(
            self.redis.as_ref().ok_or(JobError::NotConfigured)?.clone(),
        )
        .await?;
        let Some(clients) = Clients::new(
            &self.config,
            self.pool.clone(),
            connection,
            self.clock.clone(),
        )
        .map_err(crate::daily::DailyError::from)?
        else {
            return Ok(None);
        };
        let Some(jev) = clients.jev else {
            return Ok(None);
        };
        let expanded = jev::expand_feedback(&[]).map_err(crate::daily::DailyError::from)?;
        let result = jev
            .decide_for(
                "feedback.triage",
                json!({"text":text,"open_topics":{}}),
                expanded.questions.clone(),
            )
            .await
            .map_err(crate::daily::DailyError::from)?;
        let assessment =
            jev::assess_feedback(&result, &expanded).map_err(crate::daily::DailyError::from)?;
        Ok(Some(
            json!({"needsReview":assessment.needs_review,"decisions":result,"assessment":assessment}),
        ))
    }
}
