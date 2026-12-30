use std::sync::Arc;

use cogore_common::{
    clock::Clock,
    config::{Config, Environment},
};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    AuthError, crypto,
    email::{EmailSender, code_message, normalize_email},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmailPurpose {
    Signin,
    EmailChange,
    StepUp,
    Recovery,
    RecoveryFinish,
    GithubLink,
}

impl EmailPurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Signin => "signin",
            Self::EmailChange => "email_change",
            Self::StepUp => "step_up",
            Self::Recovery => "recovery",
            Self::RecoveryFinish => "recovery_finish",
            Self::GithubLink => "github_link",
        }
    }
}

#[derive(Clone)]
pub struct RequestMeta {
    pub ip: String,
    pub device_label: String,
    pub country: Option<String>,
}

pub enum SignIn {
    Session {
        token: String,
        session: AuthSession,
        /// True when this sign-in made the account.
        new_account: bool,
    },
    Mfa {
        pending_token: String,
    },
}

impl SignIn {
    /// Marks the sign-in that made the account.
    pub(crate) fn made_account(mut self, made: bool) -> Self {
        if let Self::Session { new_account, .. } = &mut self {
            *new_account = made;
        }
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthSession {
    pub id: Uuid,
    pub user_id: Uuid,
    pub role: String,
    pub step_up_until: Option<OffsetDateTime>,
    pub step_up_method: Option<String>,
    pub mfa_ok: bool,
    pub token_hash: Vec<u8>,
}

#[derive(Clone)]
pub struct AuthService {
    #[cfg(feature = "test-support")]
    pub recovery_verifications: Arc<std::sync::atomic::AtomicU64>,
    pub pool: PgPool,
    pub redis: cogore_common::redis_conn::Redis,
    pub clock: Arc<dyn Clock>,
    pub config: Arc<Config>,
    pub(crate) mailer: Arc<dyn EmailSender>,
    client: reqwest::Client,
    pub(crate) session_pepper: Arc<Vec<u8>>,
    pub(crate) code_pepper: Arc<Vec<u8>>,
    pub(crate) encryption_key: [u8; 32],
}

impl AuthService {
    pub fn new(
        pool: PgPool,
        redis: cogore_common::redis_conn::Redis,
        clock: Arc<dyn Clock>,
        config: Arc<Config>,
        mailer: Arc<dyn EmailSender>,
    ) -> Result<Self, AuthError> {
        let session = config
            .session_pepper
            .as_ref()
            .ok_or(AuthError::NotConfigured)?
            .expose();
        let code = config
            .email_code_pepper
            .as_ref()
            .ok_or(AuthError::NotConfigured)?
            .expose();
        for value in [session, code] {
            if value.len() < 32
                || (config.environment != Environment::Dev
                    && value.to_ascii_lowercase().contains("development"))
            {
                return Err(AuthError::NotConfigured);
            }
        }
        let encryption_key = crypto::key(
            config
                .totp_enc_key
                .as_ref()
                .ok_or(AuthError::NotConfigured)?
                .expose(),
        )?;
        if config.environment != Environment::Dev && encryption_key == [0; 32] {
            return Err(AuthError::NotConfigured);
        }
        Ok(Self {
            #[cfg(feature = "test-support")]
            recovery_verifications: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            pool,
            redis,
            clock,
            config: config.clone(),
            mailer,
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .map_err(|_| AuthError::Internal)?,
            session_pepper: Arc::new(session.as_bytes().to_vec()),
            code_pepper: Arc::new(code.as_bytes().to_vec()),
            encryption_key,
        })
    }

    pub fn email_hash(&self, email: &str) -> Vec<u8> {
        crypto::mac(
            &self.code_pepper,
            b"email:",
            email.to_lowercase().as_bytes(),
        )
    }

    pub fn ip_hash(&self, ip: &str) -> Vec<u8> {
        crypto::mac(&self.session_pepper, b"ip:", ip.as_bytes())
    }

    pub async fn rate_limit(
        &self,
        bucket: &str,
        subject: &[u8],
        limit: u64,
        seconds: u64,
    ) -> Result<(), AuthError> {
        let key = format!(
            "{}:rl:{bucket}:{}",
            self.config.redis_namespace,
            crypto::encode(subject)
        );
        let script = redis::Script::new(
            "local now=tonumber(ARGV[2]); local raw=redis.call('GET',KEYS[1]); local n,until_at=0,now+tonumber(ARGV[1]); if raw then local a,b=string.match(raw,'^(%d+):(%d+)$'); if a then n=tonumber(a); until_at=tonumber(b); else n=tonumber(raw) or 0; until_at=now+math.max(1,redis.call('TTL',KEYS[1])); end; end; if now>=until_at then n=0; until_at=now+tonumber(ARGV[1]); end; n=n+1; redis.call('SET',KEYS[1],tostring(n)..':'..tostring(until_at),'EX',math.max(1,until_at-now)); return n",
        );
        let count: u64 = script
            .key(key)
            .arg(seconds)
            .arg(self.clock.unix_seconds())
            .invoke_async(&mut self.redis.clone())
            .await?;
        if count > limit {
            Err(AuthError::RateLimited)
        } else {
            Ok(())
        }
    }

    pub async fn bot_check(&self, proof: &str) -> Result<(), AuthError> {
        let secret = self
            .config
            .turnstile_secret
            .as_ref()
            .ok_or(AuthError::NotConfigured)?
            .expose();
        if self.config.environment != Environment::Dev
            && !self.config.turnstile_verify_url.starts_with("https://")
        {
            return Err(AuthError::NotConfigured);
        }
        let response = self
            .client
            .post(&self.config.turnstile_verify_url)
            .form(&[("secret", secret), ("response", proof)])
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        let value: serde_json::Value = response.json().await.map_err(|_| AuthError::Unavailable)?;
        if value.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(AuthError::BotCheck);
        }
        Ok(())
    }

    pub async fn start_email(
        &self,
        email: &str,
        locale: &str,
        turnstile: &str,
        purpose: EmailPurpose,
        user_id: Option<Uuid>,
        meta: &RequestMeta,
    ) -> Result<(), AuthError> {
        self.send_email_code(email, locale, Some(turnstile), purpose, user_id, meta)
            .await
    }

    pub(crate) async fn send_email_code(
        &self,
        email: &str,
        locale: &str,
        turnstile: Option<&str>,
        purpose: EmailPurpose,
        user_id: Option<Uuid>,
        meta: &RequestMeta,
    ) -> Result<(), AuthError> {
        let email = normalize_email(email)?;
        let locale = if [
            "en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr",
        ]
        .contains(&locale)
        {
            locale
        } else {
            "en"
        };
        let email_hash = self.email_hash(&email);
        let ip_hash = self.ip_hash(&meta.ip);
        self.rate_limit("auth.email.start.ip", &ip_hash, 10, 3600)
            .await?;
        if let Some(proof) = turnstile {
            self.bot_check(proof).await?;
        }
        self.rate_limit("auth.email.start.email", &email_hash, 3, 900)
            .await?;
        let code = crypto::six_digit_code()?;
        let token = crypto::token()?;
        let code_hmac = crypto::mac(&self.code_pepper, &email_hash, code.as_bytes());
        let magic_hash = crypto::mac(&self.code_pepper, b"magic:", token.as_bytes());
        let email_cipher = crypto::seal(
            &self.encryption_key,
            b"email-code-address",
            email.as_bytes(),
        )?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        let lock = i64::from_be_bytes(email_hash[..8].try_into().expect("hash has 32 bytes"));
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(lock)
            .execute(&mut *tx)
            .await?;
        let user_id = match user_id {
            Some(user) => Some(user),
            None => {
                sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email=$1 FOR KEY SHARE")
                    .bind(&email)
                    .fetch_optional(&mut *tx)
                    .await?
            }
        };
        sqlx::query("UPDATE email_codes SET consumed_at=$1 WHERE email_hash=$2 AND purpose=$3 AND consumed_at IS NULL").bind(now).bind(&email_hash).bind(purpose.as_str()).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO email_codes(id,email_hash,email_cipher,locale,code_hmac,magic_token_hmac,purpose,user_id,created_at,expires_at,ip_hash) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
            .bind(Uuid::now_v7()).bind(email_hash).bind(email_cipher).bind(locale).bind(code_hmac).bind(magic_hash).bind(purpose.as_str()).bind(user_id).bind(now).bind(now+Duration::minutes(10)).bind(ip_hash).execute(&mut *tx).await?;
        tx.commit().await?;
        let link = (purpose == EmailPurpose::Signin)
            .then(|| format!("{}/signin/link#t={token}", self.config.public_site_url));
        self.mailer
            .send(code_message(&email, locale, &code, link.as_deref()))
            .await
    }

    pub async fn consume_code(
        &self,
        email: &str,
        code: &str,
        purpose: EmailPurpose,
        meta: &RequestMeta,
    ) -> Result<String, AuthError> {
        self.consume_scoped_code(email, code, purpose, None, meta)
            .await
    }

    pub(crate) async fn consume_scoped_code(
        &self,
        email: &str,
        code: &str,
        purpose: EmailPurpose,
        user_id: Option<Uuid>,
        meta: &RequestMeta,
    ) -> Result<String, AuthError> {
        self.check_scoped_code(email, code, purpose, user_id, meta, true)
            .await
    }

    /// Check a code. A right code is used only when `consume` is true. A wrong
    /// code always counts as one attempt.
    async fn check_scoped_code(
        &self,
        email: &str,
        code: &str,
        purpose: EmailPurpose,
        user_id: Option<Uuid>,
        meta: &RequestMeta,
        consume: bool,
    ) -> Result<String, AuthError> {
        let email = normalize_email(email)?;
        self.rate_limit("auth.email.verify", &self.ip_hash(&meta.ip), 20, 3600)
            .await?;
        if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(AuthError::Invalid);
        }
        let email_hash = self.email_hash(&email);
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("SELECT id,code_hmac,attempts,locale FROM email_codes WHERE email_hash=$1 AND purpose=$2 AND consumed_at IS NULL AND expires_at>$3 AND ($4::uuid IS NULL OR user_id=$4) ORDER BY created_at DESC LIMIT 1 FOR UPDATE")
            .bind(&email_hash).bind(purpose.as_str()).bind(now).bind(user_id).fetch_optional(&mut *tx).await?.ok_or(AuthError::Invalid)?;
        let attempts: i16 = row.get("attempts");
        if attempts >= 5 {
            return Err(AuthError::Invalid);
        }
        let id: Uuid = row.get("id");
        let expected: Vec<u8> = row.get("code_hmac");
        let accepted =
            crypto::verify_mac(&self.code_pepper, &email_hash, code.as_bytes(), &expected);
        if consume || !accepted {
            sqlx::query("UPDATE email_codes SET attempts=attempts+1, consumed_at=CASE WHEN $2 OR attempts+1 >= 5 THEN $3 ELSE NULL END WHERE id=$1")
                .bind(id).bind(accepted).bind(now).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        if accepted {
            Ok(row.get("locale"))
        } else {
            Err(AuthError::Invalid)
        }
    }

    /// `age_confirmed` is the sign-up answer "I am 16 or older". A code for an
    /// email with no account stays unused until the person confirms it.
    pub async fn verify_email(
        &self,
        email: &str,
        code: &str,
        age_confirmed: bool,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        let email = normalize_email(email)?;
        if !age_confirmed && !self.account_exists(&email).await? {
            self.check_scoped_code(&email, code, EmailPurpose::Signin, None, meta, false)
                .await?;
            return Err(AuthError::AgeRequired);
        }
        let locale = self
            .consume_code(&email, code, EmailPurpose::Signin, meta)
            .await?;
        self.finish_email_signin(&email, &locale, age_confirmed, meta)
            .await
    }

    pub async fn verify_magic(
        &self,
        token: &str,
        age_confirmed: bool,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let hash = crypto::mac(&self.code_pepper, b"magic:", token.as_bytes());
        let now = self.clock.now();
        if !age_confirmed {
            // Read the link without using it. A new account needs the age answer first.
            let encrypted: Vec<u8> = sqlx::query_scalar("SELECT email_cipher FROM email_codes WHERE magic_token_hmac=$1 AND purpose='signin' AND consumed_at IS NULL AND expires_at>$2 AND attempts<5")
                .bind(&hash).bind(now).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)?;
            let email = String::from_utf8(crypto::open(
                &self.encryption_key,
                b"email-code-address",
                &encrypted,
            )?)
            .map_err(|_| AuthError::Internal)?;
            if !self.account_exists(&email).await? {
                return Err(AuthError::AgeRequired);
            }
        }
        let row = sqlx::query("UPDATE email_codes SET consumed_at=$1 WHERE magic_token_hmac=$2 AND purpose='signin' AND consumed_at IS NULL AND expires_at>$1 AND attempts<5 RETURNING email_cipher,locale")
            .bind(now).bind(hash).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)?;
        let encrypted: Vec<u8> = row.get("email_cipher");
        let email = String::from_utf8(crypto::open(
            &self.encryption_key,
            b"email-code-address",
            &encrypted,
        )?)
        .map_err(|_| AuthError::Internal)?;
        self.finish_email_signin(&email, row.get("locale"), age_confirmed, meta)
            .await
    }

    async fn account_exists(&self, email: &str) -> Result<bool, AuthError> {
        Ok(
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email=$1)")
                .bind(email)
                .fetch_one(&self.pool)
                .await?,
        )
    }

    pub async fn preview_magic(
        &self,
        token: &str,
        meta: &RequestMeta,
    ) -> Result<(String, OffsetDateTime), AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        if token.len() != 43
            || !token
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(AuthError::Invalid);
        }
        let hash = crypto::mac(&self.code_pepper, b"magic:", token.as_bytes());
        let row = sqlx::query("SELECT email_cipher,expires_at FROM email_codes WHERE magic_token_hmac=$1 AND purpose='signin' AND consumed_at IS NULL AND expires_at>$2 AND attempts<5")
            .bind(hash).bind(self.clock.now()).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)?;
        let email = String::from_utf8(crypto::open(
            &self.encryption_key,
            b"email-code-address",
            &row.get::<Vec<u8>, _>("email_cipher"),
        )?)
        .map_err(|_| AuthError::Internal)?;
        let (local, domain) = email.split_once('@').ok_or(AuthError::Internal)?;
        let masked = format!(
            "{}***@{}",
            local.chars().next().ok_or(AuthError::Internal)?,
            domain
        );
        Ok((masked, row.get("expires_at")))
    }

    async fn finish_email_signin(
        &self,
        email: &str,
        locale: &str,
        age_confirmed: bool,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        let now = self.clock.now();
        let id = Uuid::now_v7();
        let handle = format!("trace-{}", crypto::public_id()?[..8].to_lowercase());
        let mut tx = self.pool.begin().await?;
        // New accounts start private: no public profile and no leaderboard entry.
        let row = sqlx::query("INSERT INTO users(id,handle,email,email_verified_at,created_at,locale,public_profile,show_on_leaderboards) VALUES($1,$2,$3,$4,$4,$5,false,false) ON CONFLICT(email) DO UPDATE SET email_verified_at=COALESCE(users.email_verified_at,EXCLUDED.email_verified_at) RETURNING id,(xmax=0) AS inserted")
            .bind(id).bind(handle).bind(email).bind(now).bind(locale).fetch_one(&mut *tx).await?;
        let user_id: Uuid = row.get("id");
        let made: bool = row.get("inserted");
        if made {
            if !age_confirmed {
                return Err(AuthError::AgeRequired);
            }
            crate::record_age(&mut tx, user_id, now).await?;
        }
        sqlx::query("INSERT INTO identities(id,user_id,provider,provider_user_id,email,email_verified,created_at) VALUES($1,$2,'email',$3,$4,true,$5) ON CONFLICT(provider,provider_user_id) DO NOTHING")
            .bind(Uuid::now_v7()).bind(user_id).bind(email.to_lowercase()).bind(email).bind(now).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(self.finish_primary(user_id, meta).await?.made_account(made))
    }

    pub(crate) async fn finish_primary(
        &self,
        user_id: Uuid,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        let now = self.clock.now();
        let mfa = self.has_totp(user_id).await?;
        if mfa {
            let pending_token = crypto::token()?;
            let hash = crypto::token_hash(&pending_token, &self.session_pepper)?;
            sqlx::query("INSERT INTO pending_mfa(token_hash,user_id,expires_at,device_label,country,ip_hash) VALUES($1,$2,$3,$4,$5,$6)")
                .bind(hash).bind(user_id).bind(now+Duration::minutes(5)).bind(&meta.device_label).bind(&meta.country).bind(self.ip_hash(&meta.ip)).execute(&self.pool).await?;
            Ok(SignIn::Mfa { pending_token })
        } else {
            self.create_session(user_id, false, meta).await
        }
    }

    pub async fn create_session(
        &self,
        user_id: Uuid,
        mfa_ok: bool,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        let token = crypto::token()?;
        let hash = crypto::token_hash(&token, &self.session_pepper)?;
        let now = self.clock.now();
        let id = Uuid::now_v7();
        let mut tx = self.pool.begin().await?;
        let row=sqlx::query("SELECT role,email::text,email_verified_at FROM users WHERE id=$1 AND (banned_until IS NULL OR banned_until<$2) FOR UPDATE").bind(user_id).bind(now).fetch_optional(&mut *tx).await?.ok_or(AuthError::Required)?;
        let mut role: String = row.get("role");
        let email: Option<String> = row.get("email");
        let verified: Option<OffsetDateTime> = row.get("email_verified_at");
        sqlx::query("UPDATE users SET deleted_at=NULL WHERE id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        if mfa_ok {
            self.cancel_recovery_in_transaction(&mut tx, user_id)
                .await?;
        }
        let has_factor:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM passkeys WHERE user_id=$1) OR EXISTS(SELECT 1 FROM totp_secrets WHERE user_id=$1 AND confirmed_at IS NOT NULL)").bind(user_id).fetch_one(&mut *tx).await?;
        let is_admin = has_factor
            && verified.is_some()
            && email.as_ref().is_some_and(|email| {
                self.config
                    .admin_emails
                    .iter()
                    .any(|admin| admin.expose().trim().eq_ignore_ascii_case(email))
            });
        let new_role = if is_admin { "admin" } else { "player" };
        if role != new_role {
            sqlx::query("UPDATE users SET role=$2 WHERE id=$1")
                .bind(user_id)
                .bind(new_role)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM sessions WHERE user_id=$1")
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
            self.security_audit(
                &mut tx,
                user_id,
                if is_admin {
                    "role.admin_granted"
                } else {
                    "role.admin_removed"
                },
            )
            .await?;
            role = new_role.into();
        }
        sqlx::query("INSERT INTO sessions(id,user_id,token_hash,created_at,last_seen_at,expires_at,idle_expires_at,mfa_ok,device_label,country) VALUES($1,$2,$3,$4,$4,$5,$6,$7,$8,$9)")
            .bind(id).bind(user_id).bind(&hash).bind(now).bind(now+Duration::days(180)).bind(now+Duration::days(30)).bind(mfa_ok).bind(&meta.device_label).bind(&meta.country).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO audit_log(id,user_id,kind,ip_hash,created_at) VALUES($1,$2,'signin',$3,$4)").bind(Uuid::now_v7()).bind(user_id).bind(self.ip_hash(&meta.ip)).bind(now).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(SignIn::Session {
            token,
            session: AuthSession {
                id,
                user_id,
                role,
                step_up_until: None,
                step_up_method: None,
                mfa_ok,
                token_hash: hash,
            },
            new_account: false,
        })
    }

    pub async fn authenticate(&self, token: &str) -> Result<AuthSession, AuthError> {
        let hash =
            crypto::token_hash(token, &self.session_pepper).map_err(|_| AuthError::Required)?;
        let now = self.clock.now();
        let row = sqlx::query("SELECT s.id,s.user_id,s.step_up_until,s.step_up_method,s.mfa_ok,s.last_seen_at,u.role FROM sessions s JOIN users u ON u.id=s.user_id WHERE token_hash=$1 AND expires_at>$2 AND idle_expires_at>$2 AND (u.banned_until IS NULL OR u.banned_until<$2)")
            .bind(&hash).bind(now).fetch_optional(&self.pool).await?.ok_or(AuthError::Required)?;
        let session = AuthSession {
            id: row.get("id"),
            user_id: row.get("user_id"),
            role: row.get("role"),
            step_up_until: row.get("step_up_until"),
            step_up_method: row.get("step_up_method"),
            mfa_ok: row.get("mfa_ok"),
            token_hash: hash,
        };
        let last_seen: OffsetDateTime = row.get("last_seen_at");
        if now - last_seen >= Duration::minutes(1) {
            sqlx::query("UPDATE sessions SET last_seen_at=$1,idle_expires_at=LEAST(expires_at,$2) WHERE id=$3").bind(now).bind(now+Duration::days(30)).bind(session.id).execute(&self.pool).await?;
        }
        Ok(session)
    }

    pub async fn revoke_session(&self, actor: &AuthSession, id: Uuid) -> Result<(), AuthError> {
        let hash: Option<Vec<u8>> = sqlx::query_scalar(
            "DELETE FROM sessions WHERE id=$1 AND user_id=$2 RETURNING token_hash",
        )
        .bind(id)
        .bind(actor.user_id)
        .fetch_optional(&self.pool)
        .await?;
        if let Some(hash) = hash {
            let _: () = self
                .redis
                .clone()
                .del(format!(
                    "{}:sess:{}",
                    self.config.redis_namespace,
                    crypto::encode(&hash)
                ))
                .await?;
        }
        Ok(())
    }

    pub async fn revoke_all(&self, actor: &AuthSession) -> Result<(), AuthError> {
        let hashes: Vec<Vec<u8>> =
            sqlx::query_scalar("DELETE FROM sessions WHERE user_id=$1 RETURNING token_hash")
                .bind(actor.user_id)
                .fetch_all(&self.pool)
                .await?;
        for hash in hashes {
            let _: () = self
                .redis
                .clone()
                .del(format!(
                    "{}:sess:{}",
                    self.config.redis_namespace,
                    crypto::encode(&hash)
                ))
                .await?;
        }
        Ok(())
    }

    pub fn require_step_up(&self, session: &AuthSession) -> Result<(), AuthError> {
        if session
            .step_up_until
            .is_some_and(|until| until > self.clock.now())
        {
            Ok(())
        } else {
            Err(AuthError::StepUp)
        }
    }

    pub fn session_cookie(&self, token: &str) -> String {
        let secure = if self.config.environment == Environment::Dev {
            ""
        } else {
            "; Secure"
        };
        format!(
            "cg_session={token}; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age={}",
            180 * 86400
        )
    }

    pub fn clear_cookie(&self) -> String {
        let secure = if self.config.environment == Environment::Dev {
            ""
        } else {
            "; Secure"
        };
        format!("cg_session=; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age=0")
    }
}
