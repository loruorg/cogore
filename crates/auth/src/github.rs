use crate::{AuthError, AuthService, AuthSession, EmailPurpose, RequestMeta, SignIn, crypto};
use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet,
    EndpointSet, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, TokenUrl,
    basic::BasicClient,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use subtle::ConstantTimeEq;
use time::Duration;
use uuid::Uuid;

type GithubClient =
    BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;
#[derive(Serialize, Deserialize)]
struct GithubFlow {
    verifier: Vec<u8>,
    return_to: String,
    /// The sign-up answer "I am 16 or older". Old flows have no value.
    #[serde(default)]
    age_confirmed: bool,
}
pub struct GithubStart {
    pub url: String,
    pub browser_state: String,
}
pub enum GithubOutcome {
    SignedIn(SignIn),
    /// The signed-in member connected GitHub. The session stays as it is.
    Linked,
    /// An account has the primary email of this GitHub account. The code that went to
    /// that address and this token connect the two.
    Confirm {
        flow_token: String,
    },
}
pub struct GithubComplete {
    pub outcome: GithubOutcome,
    pub return_to: String,
}
/// Why GitHub sign-in stopped. The site has one sentence for each.
#[derive(Debug, thiserror::Error)]
pub enum GithubError {
    #[error("The GitHub sign-in is not valid or has expired.")]
    Expired,
    #[error("GitHub did not answer as expected.")]
    Provider,
    #[error("The GitHub account has no verified primary email.")]
    EmailNeeded,
    #[error("This GitHub account belongs to a different account.")]
    Taken,
    #[error("The account is connected to a different GitHub account.")]
    OtherConnected,
    #[error("Confirm that you are 16 or older to make an account.")]
    AgeRequired { return_to: String },
    #[error(transparent)]
    Auth(#[from] AuthError),
}
impl From<sqlx::Error> for GithubError {
    fn from(error: sqlx::Error) -> Self {
        Self::Auth(error.into())
    }
}
/// The GitHub account that waits for the email code.
#[derive(Serialize, Deserialize)]
struct PendingLink {
    provider_id: String,
    login: String,
}
#[derive(Deserialize)]
struct GithubUser {
    id: u64,
    login: String,
}
#[derive(Deserialize)]
struct GithubEmail {
    email: String,
    verified: bool,
    primary: bool,
}

struct GithubAccount {
    id: String,
    login: String,
    email: Option<String>,
}

/// The verified primary address. GitHub's own noreply address takes no mail.
fn primary_email(emails: &[GithubEmail]) -> Option<String> {
    emails
        .iter()
        .find(|email| email.primary && email.verified)
        .and_then(|email| crate::email::normalize_email(&email.email).ok())
        .filter(|email| {
            !email
                .to_ascii_lowercase()
                .ends_with("@users.noreply.github.com")
        })
}
async fn lock_github_account(
    tx: &mut sqlx::PgConnection,
    provider_id: &str,
) -> Result<(), sqlx::Error> {
    let hash = crypto::digest(provider_id.as_bytes());
    let lock = i64::from_be_bytes(hash[..8].try_into().expect("hash has 32 bytes"));
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(lock)
        .execute(tx)
        .await?;
    Ok(())
}
async fn github_owner(
    tx: &mut sqlx::PgConnection,
    provider_id: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT user_id FROM identities WHERE provider='github' AND provider_user_id=$1",
    )
    .bind(provider_id)
    .fetch_optional(tx)
    .await
}
async fn refuse_second_github(
    tx: &mut sqlx::PgConnection,
    user: Uuid,
    provider_id: &str,
) -> Result<(), GithubError> {
    // The row lock makes two links of one account wait for each other.
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    let other: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM identities WHERE user_id=$1 AND provider='github' AND provider_user_id<>$2)")
        .bind(user).bind(provider_id).fetch_one(&mut *tx).await?;
    if other {
        Err(GithubError::OtherConnected)
    } else {
        Ok(())
    }
}
/// Save the GitHub sign-in method. One GitHub account has one Cogore account, both ways.
/// Call it with the lock of `lock_github_account`.
async fn connect(
    tx: &mut sqlx::PgConnection,
    user: Uuid,
    account: &GithubAccount,
    now: time::OffsetDateTime,
) -> Result<(), GithubError> {
    if github_owner(&mut *tx, &account.id)
        .await?
        .is_some_and(|owner| owner != user)
    {
        return Err(GithubError::Taken);
    }
    refuse_second_github(&mut *tx, user, &account.id).await?;
    sqlx::query("INSERT INTO identities(id,user_id,provider,provider_user_id,provider_login,email,email_verified,created_at) VALUES($1,$2,'github',$3,$4,$5,$6,$7) ON CONFLICT(provider,provider_user_id) DO UPDATE SET provider_login=EXCLUDED.provider_login,email=EXCLUDED.email,email_verified=EXCLUDED.email_verified")
        .bind(Uuid::now_v7()).bind(user).bind(&account.id).bind(&account.login).bind(&account.email).bind(account.email.is_some()).bind(now).execute(&mut *tx).await?;
    Ok(())
}

impl AuthService {
    fn github_client(&self) -> Result<GithubClient, AuthError> {
        if self.config.environment != cogore_common::config::Environment::Dev
            && [
                &self.config.github_authorize_url,
                &self.config.github_token_url,
                &self.config.github_api_url,
            ]
            .iter()
            .any(|url| !url.starts_with("https://"))
        {
            return Err(AuthError::NotConfigured);
        }
        Ok(BasicClient::new(ClientId::new(
            self.config
                .github_client_id
                .clone()
                .ok_or(AuthError::NotConfigured)?,
        ))
        .set_client_secret(ClientSecret::new(
            self.config
                .github_client_secret
                .as_ref()
                .ok_or(AuthError::NotConfigured)?
                .expose()
                .into(),
        ))
        .set_auth_uri(
            AuthUrl::new(self.config.github_authorize_url.clone())
                .map_err(|_| AuthError::NotConfigured)?,
        )
        .set_token_uri(
            TokenUrl::new(self.config.github_token_url.clone())
                .map_err(|_| AuthError::NotConfigured)?,
        )
        .set_redirect_uri(
            RedirectUrl::new(format!(
                "{}/v1/auth/github/callback",
                self.config.public_api_url
            ))
            .map_err(|_| AuthError::NotConfigured)?,
        )
        .set_auth_type(AuthType::RequestBody))
    }

    pub async fn github_start(
        &self,
        return_to: &str,
        actor: Option<&AuthSession>,
        age_confirmed: bool,
        meta: &RequestMeta,
    ) -> Result<GithubStart, AuthError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        if !valid_return_path(return_to) {
            return Err(AuthError::Invalid);
        }
        if let Some(actor) = actor {
            self.require_step_up(actor)?;
        }
        let client = self.github_client()?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let state = crypto::token()?;
        let (url, _) = client
            .authorize_url(|| CsrfToken::new(state.clone()))
            // GitHub gives the id and the login without a scope.
            .add_scope(Scope::new("user:email".into()))
            .set_pkce_challenge(challenge)
            .url();
        let flow = GithubFlow {
            verifier: crypto::seal(
                &self.encryption_key,
                b"github-pkce",
                verifier.secret().as_bytes(),
            )?,
            return_to: return_to.into(),
            age_confirmed,
        };
        sqlx::query("INSERT INTO auth_flows(token_hash,kind,user_id,state,expires_at) VALUES($1,'github',$2,$3,$4)")
            .bind(crypto::token_hash(&state,&self.session_pepper)?).bind(actor.map(|actor|actor.user_id)).bind(serde_json::to_value(flow).map_err(|_|AuthError::Internal)?).bind(self.clock.now()+Duration::minutes(10)).execute(&self.pool).await?;
        Ok(GithubStart {
            url: url.to_string(),
            browser_state: state,
        })
    }

    /// `session` is the session of this browser. Only a link that began in Settings uses it.
    pub async fn github_callback(
        &self,
        state: &str,
        browser_state: &str,
        code: &str,
        session: Option<&AuthSession>,
        meta: &RequestMeta,
    ) -> Result<GithubComplete, GithubError> {
        self.rate_limit("auth.other", &self.ip_hash(&meta.ip), 30, 600)
            .await?;
        if !bool::from(state.as_bytes().ct_eq(browser_state.as_bytes())) {
            return Err(GithubError::Expired);
        }
        let token_hash =
            crypto::token_hash(state, &self.session_pepper).map_err(|_| GithubError::Expired)?;
        let row = sqlx::query("UPDATE auth_flows SET consumed_at=$1 WHERE token_hash=$2 AND kind='github' AND consumed_at IS NULL AND expires_at>$1 RETURNING user_id,state")
            .bind(self.clock.now()).bind(token_hash).fetch_optional(&self.pool).await?.ok_or(GithubError::Expired)?;
        let flow: GithubFlow =
            serde_json::from_value(row.get("state")).map_err(|_| AuthError::Internal)?;
        let link_user: Option<Uuid> = row.get("user_id");
        if link_user.is_some() && link_user != session.map(|session| session.user_id) {
            return Err(GithubError::Expired);
        }
        let verifier = String::from_utf8(crypto::open(
            &self.encryption_key,
            b"github-pkce",
            &flow.verifier,
        )?)
        .map_err(|_| AuthError::Internal)?;
        let account = self.github_account(code, verifier).await?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        lock_github_account(&mut tx, &account.id).await?;
        let existing = github_owner(&mut tx, &account.id).await?;
        if let Some(target) = link_user {
            connect(&mut tx, target, &account, now).await?;
            if existing.is_none() {
                self.security_audit(&mut tx, target, "github.linked")
                    .await?;
            }
            tx.commit().await?;
            return Ok(GithubComplete {
                outcome: GithubOutcome::Linked,
                return_to: flow.return_to,
            });
        }
        let (user_id, made) = if let Some(id) = existing {
            connect(&mut tx, id, &account, now).await?;
            (id, false)
        } else {
            // Step-up and recovery need an address, so an account cannot start without one.
            let email = account.email.as_deref().ok_or(GithubError::EmailNeeded)?;
            let matching = sqlx::query("SELECT id,locale FROM users WHERE email=$1")
                .bind(email)
                .fetch_optional(&mut *tx)
                .await?;
            if let Some(row) = matching {
                let user: Uuid = row.get("id");
                refuse_second_github(&mut tx, user, &account.id).await?;
                tx.commit().await?;
                let flow_token = self
                    .ask_for_link_code(user, email, row.get("locale"), &account, meta)
                    .await?;
                return Ok(GithubComplete {
                    outcome: GithubOutcome::Confirm { flow_token },
                    return_to: flow.return_to,
                });
            }
            // A first GitHub sign-in makes an account. It needs the age answer.
            // Nothing from GitHub is kept when the answer is missing.
            if !flow.age_confirmed {
                return Err(GithubError::AgeRequired {
                    return_to: flow.return_to,
                });
            }
            let id = Uuid::now_v7();
            let handle = format!("trace-{}", crypto::public_id()?[..8].to_lowercase());
            sqlx::query("INSERT INTO users(id,handle,email,email_verified_at,created_at,public_profile,show_on_leaderboards) VALUES($1,$2,$3,$4,$4,false,false)").bind(id).bind(handle).bind(email).bind(now).execute(&mut *tx).await?;
            crate::record_age(&mut tx, id, now).await?;
            connect(&mut tx, id, &account, now).await?;
            self.security_audit(&mut tx, id, "github.linked").await?;
            (id, true)
        };
        tx.commit().await?;
        Ok(GithubComplete {
            outcome: GithubOutcome::SignedIn(
                self.finish_primary(user_id, meta).await?.made_account(made),
            ),
            return_to: flow.return_to,
        })
    }

    /// Exchange the code and read the account. The access token ends with this call.
    async fn github_account(
        &self,
        code: &str,
        verifier: String,
    ) -> Result<GithubAccount, GithubError> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|_| AuthError::Internal)?;
        let adapter = |request: oauth2::HttpRequest| {
            let http = http.clone();
            async move {
                let (parts, body) = request.into_parts();
                let result = http
                    .request(parts.method, parts.uri.to_string())
                    .headers(parts.headers)
                    .header("Accept", "application/json")
                    .body(body)
                    .send()
                    .await?;
                let status = result.status();
                let headers = result.headers().clone();
                let mut response = oauth2::HttpResponse::new(result.bytes().await?.to_vec());
                *response.status_mut() = status;
                *response.headers_mut() = headers;
                Ok::<_, reqwest::Error>(response)
            }
        };
        let response = self
            .github_client()?
            .exchange_code(AuthorizationCode::new(code.into()))
            .set_pkce_verifier(PkceCodeVerifier::new(verifier))
            .request_async(&adapter)
            .await
            .map_err(|_| GithubError::Provider)?;
        let token = response.access_token().secret();
        let get = |path: &str| {
            http.get(format!("{}{path}", self.config.github_api_url))
                .bearer_auth(token)
                .header("User-Agent", "Cogore")
                .header("Accept", "application/vnd.github+json")
        };
        let read = async {
            let (profile, emails) =
                tokio::try_join!(get("/user").send(), get("/user/emails").send())?;
            tokio::try_join!(
                profile.error_for_status()?.json::<GithubUser>(),
                emails.error_for_status()?.json::<Vec<GithubEmail>>()
            )
        };
        let (profile, emails) = read.await.map_err(|_| GithubError::Provider)?;
        Ok(GithubAccount {
            id: profile.id.to_string(),
            login: profile.login,
            email: primary_email(&emails),
        })
    }

    async fn ask_for_link_code(
        &self,
        user: Uuid,
        email: &str,
        locale: &str,
        account: &GithubAccount,
        meta: &RequestMeta,
    ) -> Result<String, AuthError> {
        self.send_email_code(
            email,
            locale,
            None,
            EmailPurpose::GithubLink,
            Some(user),
            meta,
        )
        .await?;
        let token = crypto::token()?;
        let pending = PendingLink {
            provider_id: account.id.clone(),
            login: account.login.clone(),
        };
        sqlx::query("INSERT INTO auth_flows(token_hash,kind,user_id,state,expires_at) VALUES($1,'github_link',$2,$3,$4)")
            .bind(crypto::token_hash(&token,&self.session_pepper)?).bind(user).bind(serde_json::to_value(pending).map_err(|_|AuthError::Internal)?).bind(self.clock.now()+Duration::minutes(10)).execute(&self.pool).await?;
        Ok(token)
    }

    /// Connect the waiting GitHub account with the code from the account email, and sign in.
    pub async fn github_confirm(
        &self,
        flow_token: &str,
        code: &str,
        meta: &RequestMeta,
    ) -> Result<SignIn, AuthError> {
        let hash =
            crypto::token_hash(flow_token, &self.session_pepper).map_err(|_| AuthError::Invalid)?;
        let now = self.clock.now();
        let row = sqlx::query("SELECT f.user_id,f.state,u.email::text AS email FROM auth_flows f JOIN users u ON u.id=f.user_id WHERE f.token_hash=$1 AND f.kind='github_link' AND f.consumed_at IS NULL AND f.expires_at>$2 AND u.email IS NOT NULL")
            .bind(&hash).bind(now).fetch_optional(&self.pool).await?.ok_or(AuthError::Invalid)?;
        let user: Uuid = row.get("user_id");
        let email: String = row.get("email");
        let pending: PendingLink =
            serde_json::from_value(row.get("state")).map_err(|_| AuthError::Internal)?;
        self.consume_scoped_code(&email, code, EmailPurpose::GithubLink, Some(user), meta)
            .await?;
        let account = GithubAccount {
            id: pending.provider_id,
            login: pending.login,
            email: Some(email),
        };
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE auth_flows SET consumed_at=$1 WHERE token_hash=$2 AND consumed_at IS NULL RETURNING token_hash")
            .bind(now).bind(&hash).fetch_optional(&mut *tx).await?.ok_or(AuthError::Invalid)?;
        lock_github_account(&mut tx, &account.id).await?;
        connect(&mut tx, user, &account, now)
            .await
            .map_err(|error| match error {
                GithubError::Auth(error) => error,
                _ => AuthError::Invalid,
            })?;
        sqlx::query(
            "UPDATE users SET email_verified_at=COALESCE(email_verified_at,$1) WHERE id=$2",
        )
        .bind(now)
        .bind(user)
        .execute(&mut *tx)
        .await?;
        self.security_audit(&mut tx, user, "github.linked").await?;
        tx.commit().await?;
        self.finish_primary(user, meta).await
    }

    pub async fn github_unlink(&self, session: &AuthSession) -> Result<(), AuthError> {
        self.require_step_up(session)?;
        let mut tx = self.pool.begin().await?;
        let valid:bool=sqlx::query_scalar("SELECT (email_verified_at IS NOT NULL AND email IS NOT NULL) OR EXISTS(SELECT 1 FROM passkeys WHERE user_id=users.id) FROM users WHERE id=$1 FOR UPDATE")
            .bind(session.user_id).fetch_one(&mut *tx).await?;
        if !valid {
            return Err(AuthError::Invalid);
        }
        sqlx::query("DELETE FROM identities WHERE user_id=$1 AND provider='github'")
            .bind(session.user_id)
            .execute(&mut *tx)
            .await?;
        self.security_audit(&mut tx, session.user_id, "github.unlinked")
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

fn valid_return_path(value: &str) -> bool {
    value.starts_with('/')
        && !value.starts_with("//")
        && value.len() <= 512
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/_-.?=&%#".contains(&c))
}
#[cfg(test)]
mod primary_email_tests {
    use super::{GithubEmail, primary_email};
    fn row(email: &str, verified: bool, primary: bool) -> GithubEmail {
        GithubEmail {
            email: email.into(),
            verified,
            primary,
        }
    }
    #[test]
    fn only_a_verified_primary_address_that_takes_mail_counts() {
        let second = || row("second@example.test", true, false);
        assert_eq!(
            primary_email(&[second(), row("first@example.test", true, true)]).as_deref(),
            Some("first@example.test")
        );
        assert!(primary_email(&[second(), row("first@example.test", false, true)]).is_none());
        assert!(primary_email(&[row("7+a@Users.Noreply.GitHub.com", true, true)]).is_none());
        assert!(primary_email(&[]).is_none());
    }
}
#[cfg(test)]
mod return_path_tests {
    use super::valid_return_path;
    #[test]
    fn callback_paths_are_bounded_ascii_paths() {
        for value in ["/", "/settings#security", "/map?track=signal&x=1", "/x%20y"] {
            assert!(valid_return_path(value));
        }
        for value in ["/\u{1}", "/\t", "//x", "/\\x", "/a b", "https://evil.test"] {
            assert!(!valid_return_path(value));
        }
        assert!(!valid_return_path(&format!("/{}", "x".repeat(600))));
        assert!(valid_return_path(&format!("/{}", "x".repeat(511))));
    }
}
