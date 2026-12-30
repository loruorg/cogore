use crate::{AuthError, AuthService, AuthSession, RequestMeta, SignIn, crypto};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;
use webauthn_rp::{
    AuthenticatedCredential, DiscoverableAuthentication16, DiscoverableAuthenticationServerState,
    DiscoverableCredentialRequestOptions, PublicKeyCredentialCreationOptions, Registration,
    RegistrationServerState,
    bin::{Decode, Encode},
    request::{
        AsciiDomain, PublicKeyCredentialDescriptor, RpId,
        auth::AuthenticationVerificationOptions,
        register::{
            CoseAlgorithmIdentifier, CredProtect, PublicKeyCredentialUserEntity,
            RegistrationVerificationOptions, UserHandle16,
        },
    },
    response::{
        AuthTransports, CredentialId,
        register::{CompressedPubKey, DynamicState, StaticState},
    },
};

#[derive(Serialize, Deserialize)]
struct Ceremony {
    state: Vec<u8>,
    user: Option<Uuid>,
    name: String,
    locale: String,
    username: String,
    pending_hash: Option<Vec<u8>>,
    session: Option<Uuid>,
    /// The sign-up answer "I am 16 or older". Old ceremonies have no value.
    #[serde(default)]
    age_confirmed: bool,
}
#[derive(Serialize, Deserialize)]
struct Credential {
    static_state: Vec<u8>,
    dynamic_state: [u8; 7],
    transports: u8,
}
pub struct PasskeyChallenge {
    pub id: String,
    pub public_key: Value,
}
pub struct PasskeyInfo {
    pub id: Uuid,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
}
pub enum PasskeyFinish {
    Signup {
        signin: SignIn,
        recovery_codes: Vec<String>,
    },
    Registered {
        key: PasskeyInfo,
        signin: SignIn,
        recovery_codes: Option<Vec<String>>,
    },
}
pub enum PasskeyAuthentication {
    Signin(SignIn),
    StepUp(OffsetDateTime),
}

impl AuthService {
    fn rp_id(&self) -> Result<RpId, AuthError> {
        Ok(RpId::Domain(
            AsciiDomain::try_from(self.config.webauthn_rp_id.clone())
                .map_err(|_| AuthError::NotConfigured)?,
        ))
    }

    async fn save_ceremony(
        &self,
        kind: &str,
        user: Option<Uuid>,
        state: Ceremony,
    ) -> Result<String, AuthError> {
        let id = crypto::token()?;
        sqlx::query("INSERT INTO auth_flows(token_hash,kind,user_id,state,expires_at) VALUES($1,$2,$3,$4,$5)")
            .bind(crypto::token_hash(&id,&self.session_pepper)?).bind(kind).bind(user).bind(serde_json::to_value(state).map_err(|_|AuthError::Internal)?).bind(self.clock.now()+Duration::minutes(5)).execute(&self.pool).await?;
        Ok(id)
    }

    pub async fn passkey_register_start(
        &self,
        actor: Option<&AuthSession>,
        name: Option<&str>,
        locale: &str,
        proof: Option<&str>,
        meta: &RequestMeta,
    ) -> Result<PasskeyChallenge, AuthError> {
        self.passkey_start(actor, name, locale, proof, false, meta)
            .await
    }

    /// A passkey sign-up always makes a new account, so it needs the age answer.
    pub async fn passkey_signup_start(
        &self,
        locale: &str,
        proof: &str,
        age_confirmed: bool,
        meta: &RequestMeta,
    ) -> Result<PasskeyChallenge, AuthError> {
        self.passkey_start(None, None, locale, Some(proof), age_confirmed, meta)
            .await
    }

    async fn passkey_start(
        &self,
        actor: Option<&AuthSession>,
        name: Option<&str>,
        locale: &str,
        proof: Option<&str>,
        age_confirmed: bool,
        meta: &RequestMeta,
    ) -> Result<PasskeyChallenge, AuthError> {
        if actor.is_none() && !age_confirmed {
            return Err(AuthError::AgeRequired);
        }
        if let Some(actor) = actor {
            self.require_step_up(actor)?;
        }
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        if actor.is_none() {
            self.bot_check(proof.ok_or(AuthError::BotCheck)?).await?;
        }
        let user = actor
            .map(|actor| actor.user_id)
            .unwrap_or_else(Uuid::now_v7);
        let name = name.unwrap_or("Passkey").trim();
        if name.is_empty()
            || name.chars().count() > 64
            || ![
                "en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr",
            ]
            .contains(&locale)
        {
            return Err(AuthError::Invalid);
        }
        let rp = self.rp_id()?;
        let handle = UserHandle16::decode(*user.as_bytes()).expect("UUID has 16 bytes");
        let username = if actor.is_some() {
            sqlx::query_scalar::<_, String>("SELECT handle::text FROM users WHERE id=$1")
                .bind(user)
                .fetch_one(&self.pool)
                .await?
        } else {
            format!("trace-{}", crypto::public_id()?[..8].to_lowercase())
        };
        let entity = PublicKeyCredentialUserEntity {
            name: username
                .as_str()
                .try_into()
                .map_err(|_| AuthError::Invalid)?,
            id: &handle,
            display_name: None,
        };
        let rows = sqlx::query("SELECT credential_id,passkey_json FROM passkeys WHERE user_id=$1")
            .bind(user)
            .fetch_all(&self.pool)
            .await?;
        if rows.len() >= 20 {
            return Err(AuthError::Invalid);
        }
        let mut excluded = Vec::new();
        for row in rows {
            let stored: Credential =
                serde_json::from_value(row.get("passkey_json")).map_err(|_| AuthError::Internal)?;
            let raw: Vec<u8> = row.get("credential_id");
            excluded.push(PublicKeyCredentialDescriptor {
                id: CredentialId::decode(raw).map_err(|_| AuthError::Internal)?,
                transports: AuthTransports::decode(stored.transports)
                    .map_err(|_| AuthError::Internal)?,
            });
        }
        let mut options = PublicKeyCredentialCreationOptions::passkey(&rp, entity, excluded);
        options.extensions.cred_protect = CredProtect::None;
        options.pub_key_cred_params = options
            .pub_key_cred_params
            .remove(CoseAlgorithmIdentifier::Rs256);
        let (server, client) = options.start_ceremony().map_err(|_| AuthError::Internal)?;
        let mut public_key = serde_json::to_value(client).map_err(|_| AuthError::Internal)?;
        public_key["rp"]["name"] = Value::String("Cogore".into());
        // Require verification through the core WebAuthn flags. Do not require
        // the optional CTAP credProtect extension from authenticators.
        let state = Ceremony {
            state: server.encode().map_err(|_| AuthError::Internal)?,
            user: Some(user),
            name: name.into(),
            locale: locale.into(),
            username,
            pending_hash: None,
            session: actor.map(|actor| actor.id),
            age_confirmed: actor.is_none() && age_confirmed,
        };
        let id = self
            .save_ceremony(
                if actor.is_some() {
                    "passkey.register"
                } else {
                    "passkey.signup"
                },
                actor.map(|actor| actor.user_id),
                state,
            )
            .await?;
        Ok(PasskeyChallenge { id, public_key })
    }

    pub async fn passkey_register_finish(
        &self,
        actor: Option<&AuthSession>,
        id: &str,
        value: Value,
        meta: &RequestMeta,
    ) -> Result<PasskeyFinish, AuthError> {
        if let Some(actor) = actor {
            self.require_step_up(actor)?;
        }
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let kind = if actor.is_some() {
            "passkey.register"
        } else {
            "passkey.signup"
        };
        let mut tx = self.pool.begin().await?;
        let row=sqlx::query("UPDATE auth_flows SET consumed_at=$1 WHERE token_hash=$2 AND kind=$3 AND consumed_at IS NULL AND expires_at>$1 RETURNING state,user_id")
            .bind(self.clock.now()).bind(crypto::token_hash(id,&self.session_pepper)?).bind(kind).fetch_optional(&mut *tx).await?.ok_or(AuthError::Invalid)?;
        let state: Ceremony =
            serde_json::from_value(row.get("state")).map_err(|_| AuthError::Internal)?;
        let user = state.user.ok_or(AuthError::Internal)?;
        if actor.is_some_and(|actor| actor.user_id != user || Some(actor.id) != state.session) {
            return Err(AuthError::Invalid);
        }
        let registration =
            serde_json::from_value::<Registration>(value).map_err(|_| AuthError::Invalid)?;
        let server = RegistrationServerState::<16>::decode(state.state.as_slice())
            .map_err(|_| AuthError::Internal)?;
        let origins = [self.config.webauthn_rp_origin.as_str()];
        let options = RegistrationVerificationOptions::<&str, &str> {
            allowed_origins: &origins,
            ..Default::default()
        };
        let registered = server
            .verify(&self.rp_id()?, &registration, &options)
            .map_err(|_| AuthError::Invalid)?;
        if registered.user_id().as_ref() != user.as_bytes() {
            return Err(AuthError::Invalid);
        }
        if actor.is_some() {
            sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
                .bind(user)
                .fetch_one(&mut *tx)
                .await?;
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM passkeys WHERE user_id=$1")
                .bind(user)
                .fetch_one(&mut *tx)
                .await?;
            if count >= 20 {
                return Err(AuthError::Invalid);
            }
        }
        let raw = registered.id().as_ref().to_vec();
        let stored = Credential {
            static_state: registered
                .static_state()
                .encode()
                .expect("static encoding cannot fail"),
            dynamic_state: registered
                .dynamic_state()
                .encode()
                .expect("dynamic encoding cannot fail"),
            transports: registered
                .transports()
                .encode()
                .expect("transport encoding cannot fail"),
        };
        let now = self.clock.now();
        let key_id = Uuid::now_v7();
        if actor.is_none() {
            if !state.age_confirmed {
                return Err(AuthError::AgeRequired);
            }
            // New accounts start private: no public profile and no leaderboard entry.
            sqlx::query("INSERT INTO users(id,handle,locale,created_at,public_profile,show_on_leaderboards) VALUES($1,$2,$3,$4,false,false)")
                .bind(user)
                .bind(state.username)
                .bind(state.locale)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            crate::record_age(&mut tx, user, now).await?;
        }
        let has_factor:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM passkeys WHERE user_id=$1) OR EXISTS(SELECT 1 FROM totp_secrets WHERE user_id=$1 AND confirmed_at IS NOT NULL)").bind(user).fetch_one(&mut *tx).await?;
        let recovery_codes = if has_factor {
            None
        } else {
            let codes = crate::security::generate_codes().await?;
            crate::security::replace_codes(self, &mut tx, user, &codes).await?;
            Some(codes.into_iter().map(|(code, _)| code).collect::<Vec<_>>())
        };
        sqlx::query("INSERT INTO passkeys(id,user_id,credential_id,passkey_json,name,created_at) VALUES($1,$2,$3,$4,$5,$6)")
            .bind(key_id).bind(user).bind(raw).bind(serde_json::to_value(stored).map_err(|_|AuthError::Internal)?).bind(&state.name).bind(now).execute(&mut *tx).await.map_err(|error| match &error { sqlx::Error::Database(error) if error.is_unique_violation()=>AuthError::Invalid, _=>AuthError::Unavailable })?;
        self.security_audit(&mut tx, user, "passkey.registered")
            .await?;
        tx.commit().await?;
        if let Some(actor) = actor {
            self.revoke_all(actor).await?;
        }
        let signin = self.create_session(user, true, meta).await?;
        Ok(if actor.is_some() {
            PasskeyFinish::Registered {
                key: PasskeyInfo {
                    id: key_id,
                    name: state.name,
                    created_at: now,
                    last_used_at: None,
                },
                signin,
                recovery_codes,
            }
        } else {
            PasskeyFinish::Signup {
                signin: signin.made_account(true),
                recovery_codes: recovery_codes.expect("first factor codes exist"),
            }
        })
    }

    pub async fn passkey_auth_start(
        &self,
        actor: Option<&AuthSession>,
        pending: Option<&str>,
        meta: &RequestMeta,
    ) -> Result<PasskeyChallenge, AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let pending_hash = pending
            .map(|token| crypto::token_hash(token, &self.session_pepper))
            .transpose()?;
        let user = if let Some(hash) = &pending_hash {
            Some(sqlx::query_scalar::<_,Uuid>("SELECT user_id FROM pending_mfa WHERE token_hash=$1 AND consumed_at IS NULL AND expires_at>$2 AND attempts<5").bind(hash).bind(self.clock.now()).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)?)
        } else {
            actor.map(|actor| actor.user_id)
        };
        if let Some(user) = user {
            self.check_mfa_lock(user).await?;
        }
        let rp = self.rp_id()?;
        let (server, client) = DiscoverableCredentialRequestOptions::passkey(&rp)
            .start_ceremony()
            .map_err(|_| AuthError::Internal)?;
        let public_key = serde_json::to_value(client).map_err(|_| AuthError::Internal)?;
        let kind = if pending.is_some() {
            "passkey.mfa"
        } else if actor.is_some() {
            "passkey.step_up"
        } else {
            "passkey.login"
        };
        let state = Ceremony {
            state: server.encode().map_err(|_| AuthError::Internal)?,
            user,
            name: String::new(),
            locale: String::new(),
            username: String::new(),
            pending_hash,
            session: actor.map(|actor| actor.id),
            age_confirmed: false,
        };
        let id = self.save_ceremony(kind, user, state).await?;
        Ok(PasskeyChallenge { id, public_key })
    }

    pub async fn passkey_auth_finish(
        &self,
        actor: Option<&AuthSession>,
        pending: Option<&str>,
        id: &str,
        value: Value,
        meta: &RequestMeta,
    ) -> Result<PasskeyAuthentication, AuthError> {
        let reject = |reason: &'static str| {
            #[cfg(feature = "test-support")]
            eprintln!("Passkey authentication rejected at {reason}");
            let _ = reason;
            AuthError::Invalid
        };
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        let kind = if pending.is_some() {
            "passkey.mfa"
        } else if actor.is_some() {
            "passkey.step_up"
        } else {
            "passkey.login"
        };
        let mut tx = self.pool.begin().await?;
        let state:Value=sqlx::query_scalar("UPDATE auth_flows SET consumed_at=$1 WHERE token_hash=$2 AND kind=$3 AND consumed_at IS NULL AND expires_at>$1 RETURNING state")
            .bind(self.clock.now()).bind(crypto::token_hash(id,&self.session_pepper)?).bind(kind).fetch_optional(&mut *tx).await?.ok_or_else(|| reject("ceremony-row"))?;
        let state: Ceremony = serde_json::from_value(state).map_err(|_| AuthError::Internal)?;
        if actor.is_some_and(|actor| {
            Some(actor.id) != state.session || Some(actor.user_id) != state.user
        }) {
            return Err(reject("actor-ceremony-binding"));
        }
        if let Some(user) = state.user {
            self.check_mfa_lock(user).await?;
        }
        let authentication = serde_json::from_value::<DiscoverableAuthentication16>(value)
            .map_err(|_| reject("assertion-json"))?;
        let raw = authentication.raw_id().as_ref().to_vec();
        let row = sqlx::query(
            "SELECT id,user_id,passkey_json FROM passkeys WHERE credential_id=$1 FOR UPDATE",
        )
        .bind(raw)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| reject("credential-row"))?;
        let user: Uuid = row.get("user_id");
        let key: Uuid = row.get("id");
        if state.user.is_some_and(|expected| expected != user) {
            return Err(reject("credential-user-binding"));
        }
        let mut stored: Credential =
            serde_json::from_value(row.get("passkey_json")).map_err(|_| AuthError::Internal)?;
        let handle = UserHandle16::decode(*user.as_bytes()).expect("UUID has 16 bytes");
        let static_state =
            StaticState::<CompressedPubKey<[u8; 32], [u8; 32], [u8; 48], Vec<u8>>>::decode(
                stored.static_state.as_slice(),
            )
            .map_err(|_| AuthError::Internal)?;
        let dynamic =
            DynamicState::decode(stored.dynamic_state).map_err(|_| AuthError::Internal)?;
        let mut credential =
            AuthenticatedCredential::new(authentication.raw_id(), &handle, static_state, dynamic)
                .map_err(|_| reject("credential-construction"))?;
        let server = DiscoverableAuthenticationServerState::decode(state.state.as_slice())
            .map_err(|_| AuthError::Internal)?;
        let origins = [self.config.webauthn_rp_origin.as_str()];
        let options = AuthenticationVerificationOptions::<&str, &str> {
            allowed_origins: &origins,
            ..Default::default()
        };
        server
            .verify(&self.rp_id()?, &authentication, &mut credential, &options)
            .map_err(|_| reject("assertion-verification"))?;
        stored.dynamic_state = credential
            .dynamic_state()
            .encode()
            .expect("dynamic encoding cannot fail");
        sqlx::query("UPDATE passkeys SET passkey_json=$1,last_used_at=$2 WHERE id=$3")
            .bind(serde_json::to_value(stored).map_err(|_| AuthError::Internal)?)
            .bind(self.clock.now())
            .bind(key)
            .execute(&mut *tx)
            .await?;
        if let Some(pending) = pending {
            let hash = crypto::token_hash(pending, &self.session_pepper)?;
            if state.pending_hash.as_ref() != Some(&hash) {
                return Err(reject("pending-token-binding"));
            }
            let result=sqlx::query("UPDATE pending_mfa SET consumed_at=$1 WHERE token_hash=$2 AND user_id=$3 AND consumed_at IS NULL AND expires_at>$1")
                .bind(self.clock.now()).bind(hash).bind(user).execute(&mut *tx).await?;
            if result.rows_affected() != 1 {
                return Err(reject("pending-row"));
            }
        }
        if let Some(actor) = actor {
            let until = self.clock.now() + Duration::minutes(10);
            self.cancel_recovery_in_transaction(&mut tx, user).await?;
            sqlx::query("UPDATE sessions SET step_up_until=$1,step_up_method='passkey',mfa_ok=true WHERE id=$2")
                .bind(until)
                .bind(actor.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            Ok(PasskeyAuthentication::StepUp(until))
        } else {
            sqlx::query("UPDATE users SET deleted_at=NULL WHERE id=$1")
                .bind(user)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            Ok(PasskeyAuthentication::Signin(
                self.create_session(user, true, meta).await?,
            ))
        }
    }

    pub async fn passkeys(&self, actor: &AuthSession) -> Result<Vec<PasskeyInfo>, AuthError> {
        Ok(sqlx::query("SELECT id,name,created_at,last_used_at FROM passkeys WHERE user_id=$1 ORDER BY created_at").bind(actor.user_id).fetch_all(&self.pool).await?.iter().map(|row|PasskeyInfo {id:row.get("id"),name:row.get("name"),created_at:row.get("created_at"),last_used_at:row.get("last_used_at")}).collect())
    }
    pub async fn passkey_remove(
        &self,
        actor: &AuthSession,
        key: Uuid,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        self.require_step_up(actor)?;
        let mut tx = self.pool.begin().await?;
        let other:bool=sqlx::query_scalar("SELECT (email IS NOT NULL AND email_verified_at IS NOT NULL) OR EXISTS(SELECT 1 FROM identities WHERE user_id=users.id AND provider='github') OR EXISTS(SELECT 1 FROM passkeys WHERE user_id=users.id AND id<>$2) FROM users WHERE id=$1 FOR UPDATE")
            .bind(actor.user_id).bind(key).fetch_one(&mut *tx).await?;
        if !other {
            return Err(AuthError::Invalid);
        }
        let deleted = sqlx::query("DELETE FROM passkeys WHERE id=$1 AND user_id=$2")
            .bind(key)
            .bind(actor.user_id)
            .execute(&mut *tx)
            .await?;
        if deleted.rows_affected() != 1 {
            return Err(AuthError::Invalid);
        }
        self.security_audit(&mut tx, actor.user_id, "passkey.removed")
            .await?;
        tx.commit().await?;
        self.revoke_all(actor).await?;
        self.create_session(actor.user_id, actor.mfa_ok, meta).await
    }
}
