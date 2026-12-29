use crate::{Job, JobError, Worker};
use cogore_auth::email::EmailMessage;
use sqlx::Row;
use uuid::Uuid;

impl Worker {
    pub(crate) async fn security_notice(&self, job: &Job) -> Result<(), JobError> {
        let mut tx = self.pool.begin().await?;
        let payload:serde_json::Value=sqlx::query_scalar("SELECT payload FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 FOR UPDATE")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).fetch_optional(&mut *tx).await?.ok_or(JobError::LeaseLost)?;
        if payload["noticeSent"] == true {
            return Ok(());
        }
        let (user, title, text) = if job.kind == "account.security_notice" {
            let user = payload["userId"]
                .as_str()
                .and_then(|v| Uuid::parse_str(v).ok())
                .ok_or(JobError::Invalid)?;
            let (title, text) = match payload["kind"].as_str().ok_or(JobError::Invalid)? {
                "totp.enabled" => (
                    "Authenticator enabled",
                    "An authenticator was added to your account.",
                ),
                "totp.disabled" => (
                    "Authenticator removed",
                    "The authenticator was removed from your account.",
                ),
                "passkey.registered" => ("Passkey added", "A passkey was added to your account."),
                "github.linked" => (
                    "GitHub linked",
                    "A GitHub identity was linked to your account.",
                ),
                "recovery_codes.regenerated" => (
                    "Recovery codes changed",
                    "New recovery codes were created. The old codes no longer work.",
                ),
                "mfa.locked" => (
                    "Sign-in checks locked",
                    "Ten second-factor checks failed. Second-factor checks are locked for 15 minutes.",
                ),
                _ => return Err(JobError::Invalid),
            };
            (
                user,
                title.to_owned(),
                format!("{text} Review your sign-in methods in Settings."),
            )
        } else {
            let recovery = payload["recoveryId"]
                .as_str()
                .and_then(|v| Uuid::parse_str(v).ok())
                .ok_or(JobError::Invalid)?;
            let hours = payload["hours"]
                .as_i64()
                .filter(|h| [1, 24].contains(h))
                .ok_or(JobError::Invalid)?;
            let row=sqlx::query("SELECT user_id,eligible_at FROM account_recovery WHERE id=$1 AND cancelled_at IS NULL AND completed_at IS NULL AND eligible_at>$2 AND expires_at>$2").bind(recovery).bind(self.clock.now()).fetch_optional(&mut *tx).await?;
            let Some(row) = row else { return Ok(()) };
            let eligible: time::OffsetDateTime = row.get("eligible_at");
            if self.clock.now() < eligible - time::Duration::hours(hours)
                || hours == 24 && self.clock.now() >= eligible - time::Duration::hours(1)
            {
                return Ok(());
            }
            (
                row.get("user_id"),
                "Account recovery reminder".into(),
                format!(
                    "The recovery wait ends in {hours} hour(s). If you did not request recovery, sign in and cancel it in Settings."
                ),
            )
        };
        let to: Option<String> = sqlx::query_scalar(
            "SELECT email::text FROM users WHERE id=$1 AND email_verified_at IS NOT NULL",
        )
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        if let Some(to) = to {
            let sender = cogore_auth::email::sender(&self.config)?;
            // Text is fixed server copy. No player text or tokens are in this job.
            sender
                .send(EmailMessage {
                    unsubscribe: None,
                    to,
                    subject: format!("Cogore: {title}"),
                    html: format!("<!doctype html><html><body><p>{text}</p></body></html>"),
                    text,
                })
                .await?;
        }
        sqlx::query("UPDATE jobs SET payload=jsonb_set(payload,'{noticeSent}','true') WHERE id=$1 AND lease_id=$2").bind(job.id).bind(job.lease).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}
