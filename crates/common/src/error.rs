use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Problem details used by every REST error response.
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    #[serde(rename = "type")]
    pub type_uri: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    pub code: String,
    pub request_id: String,
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum ApiError {
    #[error("This endpoint is not implemented.")]
    NotImplemented,
    #[error("This route does not exist.")]
    NotFound,
    #[error("The service is not ready.")]
    NotReady,
    #[error("The service is not configured.")]
    NotConfigured,
    #[error("A fresh sign-in proof is required.")]
    StepUp,
    #[error("The bot check failed.")]
    BotCheck,
    #[error("Sign in to continue.")]
    Unauthorized,
    #[error("You do not have access to this action.")]
    Forbidden,
    #[error("The request origin or CSRF header is invalid.")]
    Csrf,
    #[error("The code is invalid or expired.")]
    CodeInvalid,
    #[error("The submitted report does not match the server report.")]
    VerifyMismatch,
    #[error("The idempotency key was already used with a different request.")]
    IdempotencyConflict,
    #[error("Use the notice control to enable this message.")]
    NoticeExplicitEnable,
    #[error("The notice setting changed. Load it and try again.")]
    NoticeStaleGeneration,
    #[error("The notice check is still in progress. Try again later.")]
    NoticePending,
    #[error("The text needs an administrator review.")]
    ModerationReview,
    #[error("The text is not allowed.")]
    ModerationRejected,
    #[error("The request limit was reached. Try again later.")]
    RateLimited,
    #[error("The request body is too large.")]
    PayloadTooLarge,
    #[error("The request is invalid: {0}")]
    Validation(String),
    #[error("The service cannot complete this request.")]
    Internal,
    #[error("Confirm that you are 16 or older to make an account.")]
    AgeRequired,
    #[error("The study data is full: 50,000 items, 20 MB, or 50,000 deleted items in 90 days.")]
    StudyFull,
    #[error("The study cursor is too old. Sync again without a cursor.")]
    StudyCursor,
}

impl ApiError {
    pub fn status(&self) -> u16 {
        match self {
            Self::NotImplemented => 501,
            Self::NotFound => 404,
            Self::NotReady | Self::NotConfigured => 503,
            Self::Unauthorized => 401,
            Self::Forbidden | Self::Csrf | Self::StepUp | Self::BotCheck => 403,
            Self::CodeInvalid | Self::Validation(_) | Self::ModerationRejected => 400,
            Self::VerifyMismatch
            | Self::IdempotencyConflict
            | Self::ModerationReview
            | Self::NoticeExplicitEnable
            | Self::NoticeStaleGeneration
            | Self::NoticePending
            | Self::AgeRequired
            | Self::StudyFull
            | Self::StudyCursor => 409,
            Self::RateLimited => 429,
            Self::PayloadTooLarge => 413,
            Self::Internal => 500,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::NotImplemented => "service.not_implemented",
            Self::NotFound => "route.not_found",
            Self::NotReady => "service.not_ready",
            Self::NotConfigured => "service.not_configured",
            Self::StepUp => "auth.step_up",
            Self::BotCheck => "auth.bot_check_failed",
            Self::Unauthorized => "auth.required",
            Self::Forbidden => "auth.forbidden",
            Self::Csrf => "auth.csrf_invalid",
            Self::CodeInvalid => "auth.code_invalid",
            Self::VerifyMismatch => "run.verify_mismatch",
            Self::IdempotencyConflict => "request.idempotency_conflict",
            Self::NoticeExplicitEnable => "notice.explicit_enable",
            Self::NoticeStaleGeneration => "notice.stale_generation",
            Self::NoticePending => "notice.pending",
            Self::ModerationReview => "moderation.review_required",
            Self::ModerationRejected => "moderation.rejected",
            Self::RateLimited => "rate.limited",
            Self::PayloadTooLarge => "request.too_large",
            Self::Validation(_) => "request.invalid",
            Self::Internal => "service.internal",
            Self::AgeRequired => "auth.age_required",
            Self::StudyFull => "study.full",
            Self::StudyCursor => "study.cursor_expired",
        }
    }

    pub fn problem(&self, request_id: impl Into<String>) -> Problem {
        Problem {
            type_uri: format!("https://api.cogore.com/problems/{}", self.code()),
            title: self.to_string(),
            status: self.status(),
            detail: self.to_string(),
            code: self.code().to_owned(),
            request_id: request_id.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_has_rfc_fields_and_stable_code() {
        let value = serde_json::to_value(ApiError::VerifyMismatch.problem("req-1")).unwrap();
        assert_eq!(value["status"], 409);
        assert_eq!(value["code"], "run.verify_mismatch");
        assert_eq!(value["requestId"], "req-1");
        assert!(value["type"].as_str().unwrap().starts_with("https://"));
    }
}
