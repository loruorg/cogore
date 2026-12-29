use crate::{AuthError, AuthService, AuthSession, EmailPurpose, RequestMeta, SignIn};
use sqlx::Row;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

impl AuthService {
    pub async fn email_change_start(
        &self,
        actor: &AuthSession,
        email: &str,
        meta: &RequestMeta,
    ) -> Result<(), AuthError> {
        self.require_step_up(actor)?;
        let email = crate::email::normalize_email(email)?;
        let locale: String = sqlx::query_scalar("SELECT locale FROM users WHERE id=$1")
            .bind(actor.user_id)
            .fetch_one(&self.pool)
            .await?;
        self.send_email_code(
            &email,
            &locale,
            None,
            EmailPurpose::EmailChange,
            Some(actor.user_id),
            meta,
        )
        .await
    }
    pub async fn email_change_finish(
        &self,
        actor: &AuthSession,
        email: &str,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        self.require_step_up(actor)?;
        let email = crate::email::normalize_email(email)?;
        self.consume_scoped_code(
            &email,
            code,
            EmailPurpose::EmailChange,
            Some(actor.user_id),
            meta,
        )
        .await?;
        let mut tx = self.pool.begin().await?;
        let old: Option<String> =
            sqlx::query_scalar("SELECT email::text FROM users WHERE id=$1 FOR UPDATE")
                .bind(actor.user_id)
                .fetch_one(&mut *tx)
                .await?;
        let occupied: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email=$1 AND id<>$2)")
                .bind(&email)
                .bind(actor.user_id)
                .fetch_one(&mut *tx)
                .await?;
        if occupied {
            return Err(AuthError::Invalid);
        }
        sqlx::query("UPDATE users SET email=$1,email_verified_at=$2 WHERE id=$3")
            .bind(&email)
            .bind(self.clock.now())
            .bind(actor.user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM identities WHERE user_id=$1 AND provider='email'")
            .bind(actor.user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO identities(id,user_id,provider,provider_user_id,email,email_verified,created_at) VALUES($1,$2,'email',$3,$4,true,$5)").bind(Uuid::now_v7()).bind(actor.user_id).bind(email.to_lowercase()).bind(&email).bind(self.clock.now()).execute(&mut *tx).await?;
        sqlx::query("UPDATE account_recovery SET cancelled_at=$1 WHERE user_id=$2 AND completed_at IS NULL AND cancelled_at IS NULL").bind(self.clock.now()).bind(actor.user_id).execute(&mut *tx).await?;
        self.security_audit(&mut tx, actor.user_id, "email.changed")
            .await?;
        tx.commit().await?;
        self.revoke_all(actor).await?;
        if let Some(old) = old {
            self.notice(&old,"Email address changed","The email address on your account was changed. If you did not make this change, contact support.").await?;
        }
        self.create_session(actor.user_id, actor.mfa_ok, meta).await
    }
    pub async fn schedule_deletion(
        &self,
        actor: &AuthSession,
    ) -> Result<OffsetDateTime, AuthError> {
        self.require_step_up(actor)?;
        let now = self.clock.now();
        let delete_at = now + Duration::days(7);
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("UPDATE users SET deleted_at=$1 WHERE id=$2 RETURNING email::text")
            .bind(now)
            .bind(actor.user_id)
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'account.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO UPDATE SET payload=EXCLUDED.payload,run_at=EXCLUDED.run_at,status='pending',attempts=0,locked_until=NULL,last_error=NULL")
            .bind(Uuid::now_v7()).bind(serde_json::json!({"userId":actor.user_id,"requestedAt":now.unix_timestamp()})).bind(delete_at).bind(format!("account.delete:{}",actor.user_id)).execute(&mut *tx).await?;
        self.security_audit(&mut tx, actor.user_id, "account_deletion.scheduled")
            .await?;
        tx.commit().await?;
        if let Some(email) = row.get::<Option<String>, _>("email") {
            self.notice(&email,"Account deletion scheduled","Your account is scheduled for deletion in seven days. Sign in before then to cancel deletion.").await?;
        }
        Ok(delete_at)
    }
}
