//! A report contains a private snapshot. Only checked anonymous text leaves it.
use crate::{Job, JobError, Worker};
use cogore_llm::{configured::Clients, jev};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

impl Worker {
    pub(crate) async fn report_triage(&self, job: &Job) -> Result<(), JobError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Payload {
            report_id: Uuid,
        }
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let Some(row) = sqlx::query("SELECT subject_kind,subject_id,reason,details FROM moderation_flags WHERE id=$1 AND status='new' AND NOT details ? 'triage'")
            .bind(payload.report_id).fetch_optional(&self.pool).await? else { return Ok(()) };
        let kind: String = row.get("subject_kind");
        let target: String = row.get("subject_id");
        let reason: String = row.get("reason");
        let snapshot: Value = row.get("details");
        let input_hash = blake3::hash(
            &serde_json::to_vec(&json!([kind, target, reason, snapshot]))
                .map_err(|_| JobError::Invalid)?,
        )
        .to_hex()
        .to_string();
        let mut triage = if kind == "profile" {
            review("private_identity")
        } else if let Some(text) = subject_text(&kind, &snapshot) {
            match (
                self.moderation_text(&text).await?,
                self.moderation_text(&reason).await?,
            ) {
                (Some(text), Some(reason)) => {
                    let mut value = self.report_decide(&kind, &text.text, &reason.text).await?;
                    value["redacted"] = json!(text.redacted || reason.redacted);
                    value
                }
                _ => review("private_text"),
            }
        } else {
            review("invalid_snapshot")
        };
        triage["inputHash"] = json!(input_hash);
        let mut tx = self.pool.begin().await?;
        let Some(current) = sqlx::query("SELECT subject_kind,subject_id,reason,details,status FROM moderation_flags WHERE id=$1 FOR UPDATE")
            .bind(payload.report_id).fetch_optional(&mut *tx).await? else { return Ok(()) };
        if current.get::<&str, _>("status") != "new"
            || current.get::<Value, _>("details").get("triage").is_some()
        {
            return Ok(());
        }
        if current.get::<&str, _>("subject_kind") != kind
            || current.get::<&str, _>("subject_id") != target
            || current.get::<&str, _>("reason") != reason
            || current.get::<Value, _>("details") != snapshot
        {
            return Err(JobError::Invalid);
        }
        let mut can_hide = false;
        if kind != "profile" {
            let fresh = current_snapshot(&mut tx, &kind, &target).await?;
            if fresh.as_ref() != Some(&snapshot) {
                triage["needsReview"] = json!(true);
                triage["reason"] = json!("stale_content");
            } else {
                can_hide = triage["assessment"]["hide"] == true && triage["needsReview"] == false;
            }
        }
        let affected = if can_hide {
            affected_account(&mut tx, &kind, &target).await?
        } else {
            None
        };
        // Subject locks can wait. Check the clock after those locks and the job
        // lock are held, so the wait cannot turn an expired lease into authority.
        self.lock_triage_lease(&mut tx, job).await?;
        let hidden = can_hide && hide(&mut tx, &kind, &target, self.clock.now()).await?;
        triage["autoHidden"] = json!(hidden);
        triage["jobId"] = json!(job.id);
        triage["actionAt"] = json!(
            self.clock
                .now()
                .format(&time::format_description::well_known::Rfc3339)
                .map_err(|_| JobError::Invalid)?
        );
        triage["target"] = json!({"kind":kind,"id":target});
        triage["action"] = json!(if hidden {
            "hide"
        } else if triage["needsReview"] == true {
            "review"
        } else {
            "keep"
        });
        // Keep the report in the private queue. A reviewer can see the action;
        // a later duplicate job cannot apply it or replace the decision again.
        sqlx::query("UPDATE moderation_flags SET details=jsonb_set(details,'{triage}',$2),scores=$3 WHERE id=$1")
            .bind(payload.report_id).bind(&triage).bind(scores(&triage)).execute(&mut *tx).await?;
        if hidden {
            if kind == "chat_message" {
                cogore_db::enqueue_room_notification(
                    &mut tx,
                    Uuid::parse_str(&target).map_err(|_| JobError::Invalid)?,
                    self.clock.now(),
                )
                .await?;
            }
            if let Some(affected) = affected {
                sqlx::query("INSERT INTO audit_log(id,user_id,kind,meta,created_at) VALUES($1,$2,'moderation.auto_hide',$3,$4)")
                    .bind(Uuid::now_v7()).bind(affected)
                    .bind(json!({"actor":"worker","jobId":job.id,"reportId":payload.report_id,"subjectKind":kind,"subjectId":target}))
                    .bind(self.clock.now()).execute(&mut *tx).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn notify_room(&self, job: &Job) -> Result<(), JobError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Payload {
            doc_id: String,
            message_id: Uuid,
        }
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3)")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).fetch_one(&self.pool).await?;
        if !active {
            return Err(JobError::LeaseLost);
        }
        let matches: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM room_messages m JOIN rooms r ON r.id=m.room_id WHERE m.id=$1 AND r.board_id=$2)")
            .bind(payload.message_id).bind(&payload.doc_id).fetch_one(&self.pool).await?;
        if !matches {
            return Ok(());
        }
        let mut connection = self
            .redis
            .as_ref()
            .ok_or(JobError::NotConfigured)?
            .get_multiplexed_async_connection()
            .await?;
        cogore_sync::room_notifications::publish(
            &mut connection,
            &self.namespace,
            &payload.doc_id,
            job.id,
            payload.message_id,
        )
        .await
        .map_err(|_| JobError::NotConfigured)
    }

    async fn report_decide(&self, kind: &str, text: &str, reason: &str) -> Result<Value, JobError> {
        if !Clients::jev_enabled(&self.config).map_err(crate::daily::DailyError::from)? {
            return Ok(review("provider_unavailable"));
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
            return Ok(review("provider_unavailable"));
        };
        let Some(jev) = clients.jev else {
            return Ok(review("provider_unavailable"));
        };
        let result = jev
            .decide_for(
                "report.triage",
                json!({"subject_kind":kind,"subject_text":text,"reason":reason}),
                jev::task("report_triage")
                    .map_err(crate::daily::DailyError::from)?
                    .questions,
            )
            .await;
        let Ok(result) = result else {
            return Ok(review("provider_unavailable"));
        };
        let Ok(assessment) = jev::assess_report(&result) else {
            return Ok(review("provider_refusal"));
        };
        Ok(
            json!({"needsReview":assessment.needs_review,"assessment":assessment,"decisions":result}),
        )
    }
}

fn review(reason: &str) -> Value {
    json!({"needsReview":true,"reason":reason,"redacted":false})
}
fn scores(triage: &Value) -> Value {
    let mut values = serde_json::Map::new();
    for key in ["breaksRules", "severity", "priority"] {
        if let Some(value) = triage["assessment"][key]
            .as_f64()
            .filter(|value| value.is_finite())
        {
            values.insert(key.into(), json!(value));
        }
    }
    Value::Object(values)
}
fn subject_text(kind: &str, snapshot: &Value) -> Option<String> {
    let text = match kind {
        "room" => snapshot["title"].as_str()?.to_owned(),
        "chat_message" => snapshot["text"].as_str()?.to_owned(),
        "user_level" => format!(
            "{}\n{}",
            snapshot["title"].as_str()?,
            snapshot["brief"].as_str()?
        ),
        _ => return None,
    };
    (text.len() <= 16_384).then_some(text)
}
async fn affected_account(
    connection: &mut PgConnection,
    kind: &str,
    target: &str,
) -> Result<Option<Uuid>, JobError> {
    let query = match kind {
        "room" => "SELECT owner_id FROM rooms WHERE id=$1",
        "chat_message" => "SELECT user_id FROM room_messages WHERE id::text=$1",
        "user_level" => "SELECT owner_id FROM user_levels WHERE id=$1",
        _ => return Ok(None),
    };
    let account = sqlx::query_scalar::<_, Option<Uuid>>(sqlx::AssertSqlSafe(query))
        .bind(target)
        .fetch_optional(&mut *connection)
        .await?
        .flatten();
    if let Some(account) = account {
        // Avoid waiting for this foreign-key lock after the final lease check.
        return Ok(
            sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR KEY SHARE")
                .bind(account)
                .fetch_optional(connection)
                .await?,
        );
    }
    Ok(None)
}
async fn current_snapshot(
    connection: &mut PgConnection,
    kind: &str,
    target: &str,
) -> Result<Option<Value>, JobError> {
    let query = match kind {
        "room" => "SELECT jsonb_build_object('title',title) FROM rooms WHERE id=$1 FOR UPDATE",
        "chat_message" => {
            "SELECT jsonb_build_object('text',text,'roomId',room_id) FROM room_messages WHERE id::text=$1 FOR UPDATE"
        }
        "user_level" => {
            "SELECT jsonb_build_object('title',left(texts->'en'->>'title',40),'brief',left(texts->'en'->>'brief',280)) FROM user_levels WHERE id=$1 FOR UPDATE"
        }
        _ => return Ok(None),
    };
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(target)
        .fetch_optional(connection)
        .await?)
}
async fn hide(
    connection: &mut PgConnection,
    kind: &str,
    target: &str,
    now: time::OffsetDateTime,
) -> Result<bool, JobError> {
    let changed = match kind {
        "room" => sqlx::query("UPDATE rooms SET closed_at=$2 WHERE id=$1 AND closed_at IS NULL")
            .bind(target)
            .bind(now)
            .execute(connection)
            .await?
            .rows_affected(),
        "chat_message" => sqlx::query(
            "UPDATE room_messages SET status='hidden' WHERE id::text=$1 AND status<>'hidden'",
        )
        .bind(target)
        .execute(connection)
        .await?
        .rows_affected(),
        "user_level" => sqlx::query(
            "UPDATE user_levels SET status='rejected' WHERE id=$1 AND status<>'rejected'",
        )
        .bind(target)
        .execute(connection)
        .await?
        .rows_affected(),
        _ => 0,
    };
    Ok(changed == 1)
}
