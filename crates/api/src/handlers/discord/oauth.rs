use cogore_auth::crypto;
use cogore_common::{config::Secret, discord as server};
use reqwest::{Client, Url, redirect::Policy};
use serde::Deserialize;
use std::{sync::LazyLock, time::Duration};

const AUTHORIZE: &str = "https://discord.com/oauth2/authorize";

static CLIENT: LazyLock<Option<Client>> = LazyLock::new(|| {
    Client::builder()
        .user_agent("DiscordBot (https://cogore.com, 1.0)")
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .build()
        .ok()
});

/// `identify` gives the user ID, name and picture. It gives no email and no server list.
pub(super) fn consent(redirect: &str, state: &str, verifier: &str) -> String {
    let challenge = crypto::encode(&crypto::digest(verifier.as_bytes()));
    Url::parse_with_params(
        AUTHORIZE,
        [
            ("client_id", server::APP),
            ("response_type", "code"),
            ("scope", "identify"),
            ("redirect_uri", redirect),
            ("state", state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ],
    )
    .expect("constant address")
    .into()
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct User {
    id: String,
}

/// The Discord user ID. The token lives only inside this function.
pub(super) async fn identify(
    secret: &Secret,
    redirect: &str,
    code: &str,
    verifier: &str,
) -> Option<i64> {
    let client = CLIENT.as_ref()?;
    let token: Token = client
        .post(format!("{}/oauth2/token", server::API))
        .basic_auth(server::APP, Some(secret.expose()))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let user = async {
        client
            .get(format!("{}/users/@me", server::API))
            .bearer_auth(&token.access_token)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json::<User>()
            .await
            .ok()
    }
    .await;
    let revoked = client
        .post(format!("{}/oauth2/token/revoke", server::API))
        .basic_auth(server::APP, Some(secret.expose()))
        .form(&[("token", token.access_token.as_str())])
        .send()
        .await
        .is_ok_and(|reply| reply.status().is_success());
    if !revoked {
        tracing::warn!("Cannot revoke a Discord token. It expires in 7 days.");
    }
    user?.id.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consent_asks_for_the_user_id_only() {
        let url = Url::parse(&consent("https://api.cogore.com/a", "s", "v")).unwrap();
        let query: Vec<_> = url.query_pairs().collect();
        assert!(query.contains(&("scope".into(), "identify".into())));
        assert!(query.contains(&("redirect_uri".into(), "https://api.cogore.com/a".into())));
        assert!(!url.as_str().contains("code_verifier"));
    }
}
