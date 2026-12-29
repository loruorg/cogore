use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use qrcode::{QrCode, render::svg};
use sqlx::{Postgres, Row, Transaction};
use subtle::ConstantTimeEq;
use time::{Duration, OffsetDateTime};
use totp_rs::{Algorithm, Builder, Totp};
use uuid::Uuid;

use crate::{AuthError, AuthService, AuthSession, EmailPurpose, RequestMeta, SignIn, crypto};

pub struct TotpEnrollment {
    pub secret: String,
    pub uri: String,
    pub svg: String,
}
pub struct SecurityChange {
    pub codes: Vec<String>,
    pub signin: SignIn,
}

impl AuthService {
    pub async fn has_totp(&self, user_id: Uuid) -> Result<bool, AuthError> {
        Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM totp_secrets WHERE user_id=$1 AND confirmed_at IS NOT NULL)").bind(user_id).fetch_one(&self.pool).await?)
    }

    pub async fn setup_totp(&self, session: &AuthSession) -> Result<TotpEnrollment, AuthError> {
        self.require_step_up(session)?;
        if self.has_totp(session.user_id).await? {
            return Err(AuthError::Invalid);
        }
        let secret = crypto::random_bytes::<20>()?.to_vec();
        let account: String =
            sqlx::query_scalar("SELECT COALESCE(email::text,handle::text) FROM users WHERE id=$1")
                .bind(session.user_id)
                .fetch_one(&self.pool)
                .await?;
        let totp = make_totp(secret.clone(), account)?;
        let encrypted = crypto::seal(&self.encryption_key, session.user_id.as_bytes(), &secret)?;
        sqlx::query("INSERT INTO totp_secrets(user_id,secret_enc) VALUES($1,$2) ON CONFLICT(user_id) DO UPDATE SET secret_enc=EXCLUDED.secret_enc WHERE totp_secrets.confirmed_at IS NULL")
            .bind(session.user_id).bind(encrypted).execute(&self.pool).await?;
        let uri = totp.to_url().map_err(|_| AuthError::Internal)?;
        let svg = QrCode::new(uri.as_bytes())
            .map_err(|_| AuthError::Internal)?
            .render::<svg::Color>()
            .min_dimensions(240, 240)
            .build();
        Ok(TotpEnrollment {
            secret: totp.secret().to_base32(),
            uri,
            svg,
        })
    }

    async fn totp_in_transaction(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
        code: &str,
        allow_unconfirmed: bool,
    ) -> Result<(), AuthError> {
        let row = sqlx::query("SELECT secret_enc,confirmed_at,last_used_step FROM totp_secrets WHERE user_id=$1 FOR UPDATE").bind(user_id).fetch_optional(&mut **tx).await?.ok_or(AuthError::Invalid)?;
        let confirmed: Option<OffsetDateTime> = row.get("confirmed_at");
        if confirmed.is_none() && !allow_unconfirmed {
            return Err(AuthError::Invalid);
        }
        let encrypted: Vec<u8> = row.get("secret_enc");
        let secret = crypto::open(&self.encryption_key, user_id.as_bytes(), &encrypted)?;
        let totp = make_totp(secret, "Cogore".into())?;
        let last: Option<i64> = row.get("last_used_step");
        let current = self.clock.unix_seconds() / 30;
        let step = ((current - 1)..=(current + 1))
            .rev()
            .find(|step| {
                last.is_none_or(|last| *step > last)
                    && bool::from(
                        totp.generate((*step * 30) as u64)
                            .to_string()
                            .as_bytes()
                            .ct_eq(code.as_bytes()),
                    )
            })
            .ok_or(AuthError::Invalid)?;
        sqlx::query("UPDATE totp_secrets SET last_used_step=$1 WHERE user_id=$2")
            .bind(step)
            .bind(user_id)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    pub async fn confirm_totp(
        &self,
        session: &AuthSession,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<SecurityChange, AuthError> {
        self.require_step_up(session)?;
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let mut tx = self.pool.begin().await?;
        let confirmed: Option<OffsetDateTime> =
            sqlx::query_scalar("SELECT confirmed_at FROM totp_secrets WHERE user_id=$1 FOR UPDATE")
                .bind(session.user_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(AuthError::Invalid)?;
        if confirmed.is_some() {
            return Err(AuthError::Invalid);
        }
        self.totp_in_transaction(&mut tx, session.user_id, code, true)
            .await?;
        let has_passkey: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM passkeys WHERE user_id=$1)")
                .bind(session.user_id)
                .fetch_one(&mut *tx)
                .await?;
        let codes = if has_passkey {
            Vec::new()
        } else {
            generate_codes().await?
        };
        sqlx::query("UPDATE totp_secrets SET confirmed_at=$1 WHERE user_id=$2")
            .bind(self.clock.now())
            .bind(session.user_id)
            .execute(&mut *tx)
            .await?;
        if !codes.is_empty() {
            replace_codes(self, &mut tx, session.user_id, &codes).await?;
        }
        self.security_audit(&mut tx, session.user_id, "totp.enabled")
            .await?;
        tx.commit().await?;
        self.revoke_all(session).await?;
        Ok(SecurityChange {
            codes: codes.into_iter().map(|(code, _)| code).collect(),
            signin: self.create_session(session.user_id, true, meta).await?,
        })
    }

    pub async fn remove_totp(
        &self,
        session: &AuthSession,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        self.require_step_up(session)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM totp_secrets WHERE user_id=$1")
            .bind(session.user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM recovery_codes WHERE user_id=$1 AND NOT EXISTS(SELECT 1 FROM passkeys WHERE user_id=$1)")
            .bind(session.user_id)
            .execute(&mut *tx)
            .await?;
        self.security_audit(&mut tx, session.user_id, "totp.disabled")
            .await?;
        tx.commit().await?;
        self.revoke_all(session).await?;
        self.create_session(session.user_id, false, meta).await
    }

    pub async fn verify_mfa(
        &self,
        pending_token: &str,
        recovery: bool,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let hash = crypto::token_hash(pending_token, &self.session_pepper)?;
        let mut tx = self.pool.begin().await?;
        let user_id: Uuid = sqlx::query_scalar("SELECT user_id FROM pending_mfa WHERE token_hash=$1 AND expires_at>$2 AND consumed_at IS NULL AND attempts<5 FOR UPDATE")
            .bind(&hash).bind(self.clock.now()).fetch_optional(&mut *tx).await?.ok_or(AuthError::Invalid)?;
        self.check_mfa_lock(user_id).await?;
        let checked = if recovery {
            self.recovery_in_transaction(&mut tx, user_id, code).await
        } else {
            self.totp_in_transaction(&mut tx, user_id, code, false)
                .await
        };
        if let Err(error) = checked {
            if !matches!(error, AuthError::Invalid) {
                return Err(error);
            }
            sqlx::query("UPDATE pending_mfa SET attempts=attempts+1,consumed_at=CASE WHEN attempts+1>=5 THEN $2 ELSE NULL END WHERE token_hash=$1").bind(&hash).bind(self.clock.now()).execute(&mut *tx).await?;
            tx.commit().await?;
            return Err(self.record_mfa_failure(user_id).await?);
        }
        sqlx::query("UPDATE pending_mfa SET consumed_at=$1 WHERE token_hash=$2")
            .bind(self.clock.now())
            .bind(hash)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.create_session(user_id, true, meta).await
    }

    async fn recovery_in_transaction(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
        code: &str,
    ) -> Result<(), AuthError> {
        let normalized = normalize_code(code)?;
        let rotation = &self.config.key_rotation["EMAIL_CODE_PEPPER"];
        let mac = recovery_lookup(&self.code_pepper, user_id, &normalized);
        let previous = rotation
            .previous
            .as_ref()
            .map(|key| recovery_lookup(key.expose().as_bytes(), user_id, &normalized));
        // Old rows remain usable until strong regeneration. At most ten old hashes are checked.
        let rows=sqlx::query("SELECT id,code_hash FROM recovery_codes WHERE user_id=$1 AND used_at IS NULL AND (lookup_mac IS NULL OR (lookup_mac=$2 AND lookup_key_id=$3) OR (lookup_mac=$4 AND lookup_key_id=$5)) ORDER BY lookup_mac IS NULL LIMIT 10 FOR UPDATE")
            .bind(user_id).bind(mac).bind(i16::from(rotation.current_id)).bind(previous).bind(rotation.previous_id.map(i16::from)).fetch_all(&mut **tx).await?;
        let candidates: Vec<(Uuid, String)> = rows
            .into_iter()
            .map(|row| (row.get("id"), row.get("code_hash")))
            .collect();
        #[cfg(feature = "test-support")]
        let count = self.recovery_verifications.clone();
        let found = tokio::task::spawn_blocking(move || {
            candidates.into_iter().find_map(|(id, hash)| {
                let parsed = PasswordHash::new(&hash).ok()?;
                #[cfg(feature = "test-support")]
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                Argon2::default()
                    .verify_password(normalized.as_bytes(), &parsed)
                    .is_ok()
                    .then_some(id)
            })
        })
        .await
        .map_err(|_| AuthError::Internal)?
        .ok_or(AuthError::Invalid)?;
        sqlx::query("UPDATE recovery_codes SET used_at=$1 WHERE id=$2")
            .bind(self.clock.now())
            .bind(found)
            .execute(&mut **tx)
            .await?;
        self.security_audit(tx, user_id, "recovery_code.used").await
    }
    pub(crate) async fn check_mfa_lock(&self, user: Uuid) -> Result<(), AuthError> {
        let locked:i64=redis::Script::new("local until_at=tonumber(redis.call('HGET',KEYS[1],'lockedUntil') or '0'); if until_at>tonumber(ARGV[1]) then return 1 end; return 0")
            .key(format!("{}:mfa:fail:{user}",self.config.redis_namespace)).arg(self.clock.unix_seconds()).invoke_async(&mut self.redis.clone()).await?;
        if locked == 1 {
            Err(AuthError::RateLimited)
        } else {
            Ok(())
        }
    }
    async fn record_mfa_failure(&self, user: Uuid) -> Result<AuthError, AuthError> {
        let state:i64=redis::Script::new("local now=tonumber(ARGV[1]); local until_at=tonumber(redis.call('HGET',KEYS[1],'lockedUntil') or '0'); if until_at>now then return 2 end; local start=tonumber(redis.call('HGET',KEYS[1],'start') or '0'); local n=tonumber(redis.call('HGET',KEYS[1],'count') or '0'); if now>=start+900 or until_at>0 then n=0; start=now end; n=n+1; until_at=0; if n>=10 then until_at=now+900 end; redis.call('HSET',KEYS[1],'start',start,'count',n,'lockedUntil',until_at); redis.call('EXPIRE',KEYS[1],900); if n>=10 then return 1 end; return 0")
            .key(format!("{}:mfa:fail:{user}",self.config.redis_namespace)).arg(self.clock.unix_seconds()).invoke_async(&mut self.redis.clone()).await?;
        if state == 1 {
            let mut tx = self.pool.begin().await?;
            self.security_audit(&mut tx, user, "mfa.locked").await?;
            tx.commit().await?;
        }
        Ok(if state > 0 {
            AuthError::RateLimited
        } else {
            AuthError::Invalid
        })
    }

    pub async fn step_up_totp(
        &self,
        session: &AuthSession,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<OffsetDateTime, AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        self.check_mfa_lock(session.user_id).await?;
        let mut tx = self.pool.begin().await?;
        if let Err(error) = self
            .totp_in_transaction(&mut tx, session.user_id, code, false)
            .await
        {
            if !matches!(error, AuthError::Invalid) {
                return Err(error);
            }
            tx.rollback().await?;
            return Err(self.record_mfa_failure(session.user_id).await?);
        }
        self.cancel_recovery_in_transaction(&mut tx, session.user_id)
            .await?;
        let until = self.clock.now() + Duration::minutes(10);
        sqlx::query(
            "UPDATE sessions SET step_up_until=$1,step_up_method='totp',mfa_ok=true WHERE id=$2",
        )
        .bind(until)
        .bind(session.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(until)
    }

    pub async fn step_up_email_start(
        &self,
        session: &AuthSession,
        proof: &str,
        meta: &RequestMeta,
    ) -> Result<(), AuthError> {
        if self.has_totp(session.user_id).await? {
            return Err(AuthError::Invalid);
        }
        let row = sqlx::query(
            "SELECT email::text,locale FROM users WHERE id=$1 AND email_verified_at IS NOT NULL",
        )
        .bind(session.user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AuthError::Invalid)?;
        self.start_email(
            row.get("email"),
            row.get("locale"),
            proof,
            EmailPurpose::StepUp,
            Some(session.user_id),
            meta,
        )
        .await
    }

    pub async fn step_up_email(
        &self,
        session: &AuthSession,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<OffsetDateTime, AuthError> {
        if self.has_totp(session.user_id).await? {
            return Err(AuthError::Invalid);
        }
        let email: String = sqlx::query_scalar(
            "SELECT email::text FROM users WHERE id=$1 AND email_verified_at IS NOT NULL",
        )
        .bind(session.user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AuthError::Invalid)?;
        self.consume_code(&email, code, EmailPurpose::StepUp, meta)
            .await?;
        let until = self.clock.now() + Duration::minutes(10);
        sqlx::query("UPDATE sessions SET step_up_until=$1,step_up_method='email' WHERE id=$2")
            .bind(until)
            .bind(session.id)
            .execute(&self.pool)
            .await?;
        Ok(until)
    }

    pub async fn regenerate_recovery(
        &self,
        session: &AuthSession,
    ) -> Result<Vec<String>, AuthError> {
        self.require_step_up(session)?;
        let has_factor:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM totp_secrets WHERE user_id=$1 AND confirmed_at IS NOT NULL) OR EXISTS(SELECT 1 FROM passkeys WHERE user_id=$1)").bind(session.user_id).fetch_one(&self.pool).await?;
        if !has_factor {
            return Err(AuthError::Invalid);
        }
        let codes = generate_codes().await?;
        let mut tx = self.pool.begin().await?;
        replace_codes(self, &mut tx, session.user_id, &codes).await?;
        self.security_audit(&mut tx, session.user_id, "recovery_codes.regenerated")
            .await?;
        tx.commit().await?;
        Ok(codes.into_iter().map(|(code, _)| code).collect())
    }

    pub(crate) async fn security_audit(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
        kind: &str,
    ) -> Result<(), AuthError> {
        sqlx::query("INSERT INTO audit_log(id,user_id,kind,created_at) VALUES($1,$2,$3,$4)")
            .bind(Uuid::now_v7())
            .bind(user_id)
            .bind(kind)
            .bind(self.clock.now())
            .execute(&mut **tx)
            .await?;
        if [
            "totp.enabled",
            "totp.disabled",
            "passkey.registered",
            "github.linked",
            "recovery_codes.regenerated",
            "mfa.locked",
        ]
        .contains(&kind)
        {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,'account.security_notice',$2,$3)").bind(Uuid::now_v7()).bind(serde_json::json!({"userId":user_id,"kind":kind})).bind(self.clock.now()).execute(&mut **tx).await?;
        }
        Ok(())
    }
}

fn make_totp(secret: Vec<u8>, account: String) -> Result<Totp, AuthError> {
    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(30)
        .with_secret(secret)
        .with_issuer(Some("Cogore"))
        .with_account_name(account)
        .build()
        .map_err(|_| AuthError::Internal)
}

fn normalize_code(code: &str) -> Result<String, AuthError> {
    let value = code.replace('-', "").to_ascii_uppercase();
    if value.len() != 10 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(AuthError::Invalid);
    }
    Ok(value)
}

pub(crate) async fn generate_codes() -> Result<Vec<(String, String)>, AuthError> {
    tokio::task::spawn_blocking(|| {
        const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        (0..10)
            .map(|_| {
                let random = crypto::random_bytes::<10>()?;
                let code: String = random
                    .iter()
                    .map(|byte| ALPHABET[(byte & 31) as usize] as char)
                    .collect();
                let hash = Argon2::default()
                    .hash_password(code.as_bytes())
                    .map_err(|_| AuthError::Internal)?
                    .to_string();
                Ok((format!("{}-{}", &code[..5], &code[5..]), hash))
            })
            .collect()
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

pub(crate) async fn replace_codes(
    service: &AuthService,
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    codes: &[(String, String)],
) -> Result<(), AuthError> {
    sqlx::query("DELETE FROM recovery_codes WHERE user_id=$1")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    for (code, hash) in codes {
        sqlx::query("INSERT INTO recovery_codes(id,user_id,code_hash,lookup_mac,lookup_key_id) VALUES($1,$2,$3,$4,$5)")
            .bind(Uuid::now_v7())
            .bind(user_id)
            .bind(hash)
            .bind(recovery_lookup(&service.code_pepper,user_id,&normalize_code(code)?))
            .bind(i16::from(service.config.key_rotation["EMAIL_CODE_PEPPER"].current_id))
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}
fn recovery_lookup(pepper: &[u8], user: Uuid, code: &str) -> Vec<u8> {
    let context = [b"recovery-code:".as_slice(), user.as_bytes()].concat();
    crypto::mac(pepper, &context, code.as_bytes())
}
