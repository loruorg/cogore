//! Code practice review jobs. `code.debrief` runs after an upload and
//! `code.grade` after the debrief answers. Each job makes at most one chat
//! call, so a session makes at most two. A job never retries a call: a failed
//! debrief call uses the authored questions, and a failed grade call ends the
//! session with an error that the web shows as the self-review.
use crate::{Job, JobError, Worker};
use cogore_llm::{
    CachedChatRequest, CallTag,
    code_review::{self as review, Answer, Bundle, DebriefReply, Feedback, Level, Question},
    configured::Clients,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Debrief,
    Grade,
}

/// How a stage ends. Only `Questions` and `Feedback` come from a model call.
#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    Questions(Vec<Question>),
    Feedback(Feedback),
    Failed(&'static str),
}

/// The fallback rule. The daily slice and cap stop the session with `budget`;
/// any other failure keeps the debrief going with the authored questions and
/// ends a grade with `provider`.
pub(crate) fn fallback(
    stage: Stage,
    error: &cogore_llm::Error,
    problem: &review::Problem,
) -> Outcome {
    match (stage, error) {
        (_, cogore_llm::Error::Budget) => Outcome::Failed("budget"),
        (Stage::Debrief, _) => Outcome::Questions(review::seed_questions(problem)),
        (Stage::Grade, _) => Outcome::Failed("provider"),
    }
}

struct Session {
    problem: &'static review::Problem,
    level: Level,
    language: String,
    bundle: Bundle,
    questions: Vec<Question>,
    answers: Vec<Answer>,
}

impl Worker {
    pub(crate) async fn code_review(&self, job: &Job, stage: Stage) -> Result<(), JobError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Payload {
            session_id: Uuid,
        }
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let id = payload.session_id;
        let expected = match stage {
            Stage::Debrief => "received",
            Stage::Grade => "grading",
        };
        let Some(row) = sqlx::query("SELECT problem_id,level,language,bundle,debrief,answers FROM code_sessions WHERE id=$1 AND status=$2")
            .bind(id)
            .bind(expected)
            .fetch_optional(&self.pool)
            .await?
        else {
            // Deleted, expired or already done.
            return Ok(());
        };
        let Some(session) = session(&row) else {
            return self.end(id, expected, Outcome::Failed("provider")).await;
        };
        let outcome = match self.code_review_client().await? {
            None => fallback(stage, &cogore_llm::Error::Config, session.problem),
            Some(client) => call(&client, stage, id, &session).await,
        };
        self.end(id, expected, outcome).await
    }

    async fn code_review_client(&self) -> Result<Option<cogore_llm::ChatClient>, JobError> {
        let Some(redis) = self.redis.as_ref() else {
            return Ok(None);
        };
        let connection = cogore_common::redis_conn::Redis::connect(redis.clone()).await?;
        let clients = Clients::new(
            &self.config,
            self.pool.clone(),
            connection,
            self.clock.clone(),
        )
        .map_err(crate::daily::DailyError::from)?;
        Ok(clients.and_then(|clients| clients.code_review))
    }

    /// Write the result if the session is still at the stage that this job read.
    async fn end(&self, id: Uuid, expected: &str, outcome: Outcome) -> Result<(), JobError> {
        let now = self.clock.now();
        let query = match &outcome {
            Outcome::Questions(questions) => sqlx::query("UPDATE code_sessions SET status='debrief',debrief=$3,updated_at=$4 WHERE id=$1 AND status=$2")
                .bind(id).bind(expected).bind(json!(questions)).bind(now),
            Outcome::Feedback(feedback) => sqlx::query("UPDATE code_sessions SET status='done',feedback=$3,updated_at=$4 WHERE id=$1 AND status=$2")
                .bind(id).bind(expected).bind(json!(feedback)).bind(now),
            Outcome::Failed(error) => sqlx::query("UPDATE code_sessions SET status='failed',error=$3,updated_at=$4 WHERE id=$1 AND status=$2")
                .bind(id).bind(expected).bind(*error).bind(now),
        };
        query.execute(&self.pool).await?;
        Ok(())
    }
}

fn session(row: &sqlx::postgres::PgRow) -> Option<Session> {
    let problem = review::problem(row.get::<&str, _>("problem_id"))?;
    let level = Level::parse(row.get::<&str, _>("level"))?;
    let bundle: Bundle = serde_json::from_value(row.get::<Option<Value>, _>("bundle")?).ok()?;
    let questions: Vec<Question> = match row.get::<Option<Value>, _>("debrief") {
        Some(value) => serde_json::from_value(value).ok()?,
        None => Vec::new(),
    };
    let answers: Vec<Answer> = match row.get::<Option<Value>, _>("answers") {
        Some(value) => serde_json::from_value(value).ok()?,
        None => Vec::new(),
    };
    Some(Session {
        problem,
        level,
        language: row.get("language"),
        bundle,
        questions,
        answers,
    })
}

/// One model call for one stage. The system text and the prefix are the same
/// for both stages of a session.
async fn call(
    client: &cogore_llm::ChatClient,
    stage: Stage,
    id: Uuid,
    session: &Session,
) -> Outcome {
    let prefix = review::prefix(
        session.problem,
        session.level,
        &session.language,
        &session.bundle,
    );
    let tag = CallTag {
        slice: None,
        code_session: Some(id),
    };
    let result = match stage {
        Stage::Debrief => client
            .complete_cached::<DebriefReply>(CachedChatRequest {
                purpose: review::DEBRIEF_PURPOSE,
                schema_name: review::DEBRIEF_SCHEMA_NAME,
                schema: review::debrief_schema(),
                system: review::SYSTEM,
                prefix: &prefix,
                task: review::debrief_task(),
                max_output_tokens: review::DEBRIEF_MAX_TOKENS,
                tag,
            })
            .await
            .and_then(review::questions)
            .map(Outcome::Questions),
        Stage::Grade => client
            .complete_cached::<Feedback>(CachedChatRequest {
                purpose: review::GRADE_PURPOSE,
                schema_name: review::GRADE_SCHEMA_NAME,
                schema: review::grade_schema(session.problem, &session.questions),
                system: review::SYSTEM,
                prefix: &prefix,
                task: &review::grade_task(&session.questions, &session.answers),
                max_output_tokens: review::GRADE_MAX_TOKENS,
                tag,
            })
            .await
            .and_then(|feedback| {
                review::check_feedback(session.problem, &session.questions, feedback)
            })
            .map(Outcome::Feedback),
    };
    result.unwrap_or_else(|error| {
        tracing::warn!(stage = ?stage, error = %error, "Code review call failed");
        fallback(stage, &error, session.problem)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_stops_both_stages_and_other_failures_fall_back() {
        let problem = review::problems().next().expect("an embedded problem");
        for stage in [Stage::Debrief, Stage::Grade] {
            assert_eq!(
                fallback(stage, &cogore_llm::Error::Budget, problem),
                Outcome::Failed("budget")
            );
        }
        for error in [
            cogore_llm::Error::Response,
            cogore_llm::Error::Network,
            cogore_llm::Error::Provider(503),
            cogore_llm::Error::Config,
        ] {
            assert_eq!(
                fallback(Stage::Debrief, &error, problem),
                Outcome::Questions(review::seed_questions(problem))
            );
            assert_eq!(
                fallback(Stage::Grade, &error, problem),
                Outcome::Failed("provider")
            );
        }
    }
}
