use crate::{
    AuthError, AuthService, AuthSession, EmailPurpose, RequestMeta, SignIn, crypto,
    email::EmailMessage,
};
use sqlx::Row;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub struct RecoveryWait {
    pub token: String,
    pub eligible_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}
pub struct RecoveryStatus {
    pub state: &'static str,
    pub eligible_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}

impl AuthService {
    pub(crate) async fn cancel_recovery_in_transaction(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user: Uuid,
    ) -> Result<(), AuthError> {
        let changed=sqlx::query("UPDATE account_recovery SET cancelled_at=$1 WHERE user_id=$2 AND completed_at IS NULL AND cancelled_at IS NULL")
            .bind(self.clock.now()).bind(user).execute(&mut **tx).await?.rows_affected();
        if changed > 0 {
            self.security_audit(tx, user, "account_recovery.cancelled")
                .await?;
        }
        Ok(())
    }
    pub async fn recovery_cancel_session(&self, session: &AuthSession) -> Result<(), AuthError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
            .bind(session.user_id)
            .fetch_one(&mut *tx)
            .await?;
        self.cancel_recovery_in_transaction(&mut tx, session.user_id)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn recovery_finish_start(
        &self,
        token: &str,
        proof: &str,
        locale: &str,
        meta: &RequestMeta,
    ) -> Result<(), AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let (user, email) = self.eligible_recovery(token).await?;
        self.start_email(
            &email,
            locale,
            proof,
            EmailPurpose::RecoveryFinish,
            Some(user),
            meta,
        )
        .await
    }
    async fn eligible_recovery(&self, token: &str) -> Result<(Uuid, String), AuthError> {
        let hash = crypto::token_hash(token, &self.session_pepper)?;
        sqlx::query_as("SELECT r.user_id,u.email::text FROM account_recovery r JOIN users u ON u.id=r.user_id WHERE r.token_hash=$1 AND r.eligible_at<=$2 AND r.expires_at>$2 AND r.completed_at IS NULL AND r.cancelled_at IS NULL AND u.email_verified_at IS NOT NULL")
            .bind(hash).bind(self.clock.now()).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)
    }
    pub async fn recovery_verify(
        &self,
        email: &str,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<RecoveryWait, AuthError> {
        self.consume_code(email, code, EmailPurpose::Recovery, meta)
            .await?;
        let row = sqlx::query(
            "SELECT id,email::text FROM users WHERE email=$1 AND email_verified_at IS NOT NULL",
        )
        .bind(email.trim())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AuthError::Invalid)?;
        let user_id: Uuid = row.get("id");
        let email: String = row.get("email");
        let token = crypto::token()?;
        let cancel = crypto::token()?;
        let hash = crypto::token_hash(&token, &self.session_pepper)?;
        let cancel_hash = crypto::token_hash(&cancel, &self.session_pepper)?;
        let now = self.clock.now();
        let eligible_at = now + Duration::hours(72);
        let expires_at = eligible_at + Duration::days(7);
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE account_recovery SET cancelled_at=$1 WHERE user_id=$2 AND completed_at IS NULL AND cancelled_at IS NULL").bind(now).bind(user_id).execute(&mut *tx).await?;
        let recovery_id = Uuid::now_v7();
        sqlx::query("INSERT INTO account_recovery(id,user_id,token_hash,cancel_token_hash,started_at,eligible_at,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(recovery_id).bind(user_id).bind(hash).bind(cancel_hash).bind(now).bind(eligible_at).bind(expires_at).execute(&mut *tx).await?;
        for hours in [24, 1] {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'account.recovery_notice',$2,$3,$4)").bind(Uuid::now_v7()).bind(serde_json::json!({"recoveryId":recovery_id,"hours":hours})).bind(eligible_at-Duration::hours(hours)).bind(format!("recovery-notice:{recovery_id}:{hours}")).execute(&mut *tx).await?;
        }
        self.security_audit(&mut tx, user_id, "account_recovery.started")
            .await?;
        tx.commit().await?;
        let cancel_url = format!(
            "{}/settings?recoveryCancel={cancel}",
            self.config.public_site_url
        );
        self.notice(&email,"Account recovery started",&format!("Account recovery was requested. It can finish after 72 hours. If you did not request it, cancel it here: {cancel_url}")).await?;
        Ok(RecoveryWait {
            token,
            eligible_at,
            expires_at,
        })
    }

    pub async fn recovery_status(&self, token: &str) -> Result<RecoveryStatus, AuthError> {
        let hash = crypto::token_hash(token, &self.session_pepper)?;
        let row = sqlx::query("SELECT eligible_at,expires_at,completed_at,cancelled_at FROM account_recovery WHERE token_hash=$1").bind(hash).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)?;
        let eligible_at: OffsetDateTime = row.get("eligible_at");
        let expires_at: OffsetDateTime = row.get("expires_at");
        let complete: Option<OffsetDateTime> = row.get("completed_at");
        let cancelled: Option<OffsetDateTime> = row.get("cancelled_at");
        let now = self.clock.now();
        let state = if complete.is_some() {
            "complete"
        } else if cancelled.is_some() {
            "cancelled"
        } else if expires_at <= now {
            "expired"
        } else if eligible_at <= now {
            "ready"
        } else {
            "waiting"
        };
        Ok(RecoveryStatus {
            state,
            eligible_at,
            expires_at,
        })
    }

    pub async fn recovery_cancel(&self, token: &str) -> Result<(), AuthError> {
        let hash = crypto::token_hash(token, &self.session_pepper)?;
        let mut tx = self.pool.begin().await?;
        let user_id:Uuid = sqlx::query_scalar("UPDATE account_recovery SET cancelled_at=$1 WHERE cancel_token_hash=$2 AND completed_at IS NULL AND cancelled_at IS NULL AND expires_at>$1 RETURNING user_id")
            .bind(self.clock.now()).bind(hash).fetch_optional(&mut *tx).await?.ok_or(AuthError::Invalid)?;
        self.security_audit(&mut tx, user_id, "account_recovery.cancelled")
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn recovery_finish(
        &self,
        token: &str,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let (expected_user, expected_email) = self.eligible_recovery(token).await?;
        self.consume_scoped_code(
            &expected_email,
            code,
            EmailPurpose::RecoveryFinish,
            Some(expected_user),
            meta,
        )
        .await?;
        let hash = crypto::token_hash(token, &self.session_pepper)?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        // Recheck after the code transaction. Cancellation or an email change must win.
        let email: Option<String> =
            sqlx::query_scalar("SELECT email::text FROM users WHERE id=$1 FOR UPDATE")
                .bind(expected_user)
                .fetch_one(&mut *tx)
                .await?;
        if email.as_deref() != Some(expected_email.as_str()) {
            return Err(AuthError::Invalid);
        }
        let user_id:Uuid = sqlx::query_scalar("UPDATE account_recovery SET completed_at=$1 WHERE token_hash=$2 AND user_id=$3 AND eligible_at<=$1 AND expires_at>$1 AND completed_at IS NULL AND cancelled_at IS NULL RETURNING user_id")
            .bind(now).bind(hash).bind(expected_user).fetch_optional(&mut *tx).await?.ok_or(AuthError::Invalid)?;
        sqlx::query("DELETE FROM totp_secrets WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM recovery_codes WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM passkeys WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM pending_mfa WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM auth_flows WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        self.security_audit(&mut tx, user_id, "account_recovery.completed")
            .await?;
        let email: String = sqlx::query_scalar("SELECT email::text FROM users WHERE id=$1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        self.notice(&email,"Account recovery complete","Account recovery is complete. The old second factors and sessions were removed. Sign in to set up new factors.").await?;
        self.create_session(user_id, false, meta).await
    }

    pub(crate) async fn notice(&self, to: &str, title: &str, text: &str) -> Result<(), AuthError> {
        let safe = |value: &str| {
            value
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        self.mailer
            .send(EmailMessage {
                unsubscribe: None,
                to: to.into(),
                subject: format!("Cogore: {title}"),
                text: text.into(),
                html: format!(
                    "<!doctype html><html><body><p>{}</p><p>{}</p></body></html>",
                    safe(title),
                    safe(text)
                ),
            })
            .await
    }
}
