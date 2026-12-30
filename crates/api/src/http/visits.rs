//! Product events for Micaforge, the operator's own statistics service
//! (docs/privacy/analytics.md). An event has no account id, no email address and no level or
//! lesson. It goes out one time after the change is stored: a failure never changes the
//! reply, and a repeat can never count twice.
use axum::{
    Extension,
    extract::ConnectInfo,
    http::{HeaderMap, HeaderName, header},
};
use cogore_auth::SignIn;
use cogore_common::config::Config;
use ring::hmac;
use std::{net::SocketAddr, time::Duration};

use crate::{AppState, http::client_ip};

const ENDPOINT: &str = "https://api.micaforge.com/api/log/edge";
/// The site `cogore.com`, as in the site Worker (`infra/cloudflare/worker.mjs`).
const SITE_ID: u32 = 58;
const HOSTNAME: &str = "cogore.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    SignUp,
    /// The first verified pass of one level by one account.
    LevelPassed,
    /// An account stored a lesson for the first time.
    LessonSaved,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Self::SignUp => "sign_up",
            Self::LevelPassed => "level_passed",
            Self::LessonSaved => "lesson_saved",
        }
    }
}

#[derive(Clone)]
pub struct Visits {
    client: reqwest::Client,
    key: hmac::Key,
    endpoint: String,
}

impl Visits {
    /// None without `MICAFORGE_INGEST_KEY`: then nothing is sent.
    pub fn new(config: &Config) -> Result<Option<Self>, reqwest::Error> {
        config
            .micaforge_ingest_key
            .as_ref()
            .map(|key| Self::to(ENDPOINT, key.expose()))
            .transpose()
    }

    pub fn to(endpoint: &str, key: &str) -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(5))
                .build()?,
            key: hmac::Key::new(hmac::HMAC_SHA256, key.as_bytes()),
            endpoint: endpoint.into(),
        })
    }

    async fn send(self, body: String, at: i64) {
        let tag = hmac::sign(&self.key, format!("{at}.{body}").as_bytes());
        let signature: String = tag
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let reply = self
            .client
            .post(self.endpoint)
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-micaforge-signature", format!("t={at},v1={signature}"))
            .body(body)
            .send()
            .await;
        match reply {
            Ok(reply) if reply.status().is_success() => {}
            Ok(reply) => tracing::warn!(
                status = reply.status().as_u16(),
                "Micaforge refused an event. Check MICAFORGE_INGEST_KEY."
            ),
            Err(_) => tracing::warn!("Cannot reach Micaforge. The event is not counted."),
        }
    }
}

/// The page statistics do not run for these visitors, so their events do not count.
fn opted_out(headers: &HeaderMap) -> bool {
    ["sec-gpc", "dnt"]
        .iter()
        .any(|name| headers.get(*name).is_some_and(|value| value == "1"))
}

fn body(event: Event, headers: &HeaderMap, ip: Option<String>, at: time::OffsetDateTime) -> String {
    let text = |name: HeaderName| headers.get(name).and_then(|value| value.to_str().ok());
    // Micaforge reads the address and these headers to tell a person from a program and to
    // find the visit of the same day. It stores none of them.
    serde_json::json!({
        "site_id": SITE_ID,
        "agent_events": [],
        "events": [{
            "timestamp": super::time(at),
            "kind": "custom",
            "event_name": event.name(),
            "hostname": HOSTNAME,
            "pathname": "/",
            "ip": ip,
            "user_agent": text(header::USER_AGENT),
            "accept": text(header::ACCEPT),
            "accept_language": text(header::ACCEPT_LANGUAGE),
            "sec_fetch_mode": text(HeaderName::from_static("sec-fetch-mode")),
            "sec_ch_ua": text(HeaderName::from_static("sec-ch-ua")),
        }],
    })
    .to_string()
}

impl AppState {
    pub fn count(
        &self,
        event: Event,
        headers: &HeaderMap,
        peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ) {
        let Some(visits) = self.visits.clone().filter(|_| !opted_out(headers)) else {
            return;
        };
        let ip = client_ip(
            headers,
            peer.map(|peer| peer.0.0),
            &self.config.trusted_proxy_cidrs,
        )
        .ok()
        .flatten()
        .map(|ip| ip.to_string());
        // The signature needs the real time, also when a test moves the clock.
        let now = time::OffsetDateTime::now_utc();
        tokio::spawn(visits.send(body(event, headers, ip, now), now.unix_timestamp()));
    }

    pub fn count_sign_up(
        &self,
        result: &SignIn,
        headers: &HeaderMap,
        peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ) {
        if matches!(
            result,
            SignIn::Session {
                new_account: true,
                ..
            }
        ) {
            self.count(Event::SignUp, headers, peer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, http::StatusCode, routing::post};
    use tokio::sync::mpsc;

    fn headers(extra: &[(&'static str, &'static str)]) -> HeaderMap {
        [
            ("user-agent", "Mozilla/5.0 (X11; Linux x86_64)"),
            ("cookie", "cg_session=secret"),
        ]
        .iter()
        .chain(extra)
        .map(|(name, value)| (HeaderName::from_static(name), value.parse().unwrap()))
        .collect()
    }

    async fn server() -> (String, mpsc::UnboundedReceiver<(HeaderMap, String)>) {
        let (sent, received) = mpsc::unbounded_channel();
        let app = Router::new().route(
            "/",
            post(move |headers: HeaderMap, body: String| async move {
                sent.send((headers, body)).unwrap();
                StatusCode::ACCEPTED
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, received)
    }

    fn config() -> Config {
        Config::from_values([("APP_ENV".into(), "dev".into())]).unwrap()
    }

    fn state(url: &str) -> AppState {
        let mut state = AppState::without_storage(config());
        state.visits = Some(Visits::to(url, "test-key").unwrap());
        state
    }

    #[tokio::test]
    async fn an_event_is_signed_and_has_no_account_data() {
        let (url, mut received) = server().await;
        let peer = Some(Extension(ConnectInfo("203.0.113.7:4000".parse().unwrap())));
        state(&url).count(Event::SignUp, &headers(&[]), peer);
        let (sent, body) = received.recv().await.unwrap();
        let signature = sent["x-micaforge-signature"].to_str().unwrap();
        let (at, v1) = signature
            .strip_prefix("t=")
            .and_then(|rest| rest.split_once(",v1="))
            .unwrap();
        let key = hmac::Key::new(hmac::HMAC_SHA256, b"test-key");
        let expected = hmac::sign(&key, format!("{at}.{body}").as_bytes());
        let expected: String = expected
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(v1, expected);
        assert!(!body.contains("secret"));
        let body: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["site_id"], SITE_ID);
        assert_eq!(body["agent_events"], serde_json::json!([]));
        let event = &body["events"][0];
        assert_eq!(event["kind"], "custom");
        assert_eq!(event["event_name"], "sign_up");
        assert_eq!(event["hostname"], "cogore.com");
        assert_eq!(event["ip"], "203.0.113.7");
        assert_eq!(event["user_agent"], "Mozilla/5.0 (X11; Linux x86_64)");
    }

    #[tokio::test]
    async fn a_visitor_who_opted_out_is_not_counted() {
        let (url, mut received) = server().await;
        let state = state(&url);
        state.count(Event::LevelPassed, &headers(&[("sec-gpc", "1")]), None);
        state.count(Event::LevelPassed, &headers(&[("dnt", "1")]), None);
        state.count(Event::LessonSaved, &headers(&[("dnt", "0")]), None);
        let (_, body) = received.recv().await.unwrap();
        assert!(body.contains("lesson_saved"));
        assert!(
            tokio::time::timeout(Duration::from_millis(200), received.recv())
                .await
                .is_err()
        );
    }

    #[test]
    fn no_key_sends_nothing() {
        assert!(Visits::new(&config()).unwrap().is_none());
    }
}
