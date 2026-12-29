//! `EMAIL_PROVIDER=cloudflare`: one signed HTTPS request per message to the Cogore email
//! Worker (`infra/cloudflare/email`). The Worker sends the message with Cloudflare
//! Email Service. The request and the answer follow the protocol comment at the top of
//! `infra/cloudflare/email/send.mjs`.
//!
//! Each message has one random id. Retries keep the id and sign again with a new time,
//! so the Worker sends one message even when an answer is lost. Nothing here logs an
//! address, a subject or a body.

use std::{
    future::Future,
    pin::Pin,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cogore_common::config::{
    Config, Environment,
    email::{WORKER_SEND_PATH, worker_url},
};
use serde::{Deserialize, Serialize};

use crate::{
    AuthError,
    email::{EmailMessage, EmailSender},
};

/// Time limit of one attempt and the waits between attempts. Three attempts in total
/// by default, so a sign-in request waits at most about 20 seconds.
#[derive(Clone, Debug)]
pub struct RetryPolicy {
    pub timeout: Duration,
    pub delays: Vec<Duration>,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(6),
            delays: vec![Duration::from_millis(250), Duration::from_secs(1)],
        }
    }
}

pub struct CloudflareSender {
    client: reqwest::Client,
    endpoint: reqwest::Url,
    secret: cogore_common::config::Secret,
    from_email: String,
    from_name: Option<String>,
    policy: RetryPolicy,
}

#[derive(Serialize)]
struct Sender<'a> {
    email: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

#[derive(Serialize)]
struct Payload<'a> {
    id: &'a str,
    from: Sender<'a>,
    to: &'a str,
    subject: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unsubscribe: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sent {
    message_id: String,
}

#[derive(Deserialize)]
struct Failed {
    error: String,
}

enum Outcome {
    Sent(String),
    Retry,
    Fail(AuthError),
}

/// The signature header value: `v1=` and the hex HMAC-SHA256 of `v1:{timestamp}:{body}`.
pub fn signature(secret: &str, timestamp: u64, body: &[u8]) -> String {
    let mac = crate::crypto::mac(
        secret.as_bytes(),
        format!("v1:{timestamp}:").as_bytes(),
        body,
    );
    let mut out = String::with_capacity(3 + mac.len() * 2);
    out.push_str("v1=");
    for byte in mac {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

impl CloudflareSender {
    pub fn new(config: &Config) -> Result<Self, AuthError> {
        Self::with_policy(config, RetryPolicy::default())
    }

    pub fn with_policy(config: &Config, policy: RetryPolicy) -> Result<Self, AuthError> {
        let origin = config
            .email_worker_url
            .as_deref()
            .ok_or(AuthError::NotConfigured)?;
        let mut endpoint =
            worker_url(origin, config.environment).map_err(|_| AuthError::NotConfigured)?;
        endpoint.set_path(WORKER_SEND_PATH);
        let secret = config
            .email_worker_secret
            .clone()
            .ok_or(AuthError::NotConfigured)?;
        let from: lettre::message::Mailbox = config
            .email_from
            .parse()
            .map_err(|_| AuthError::NotConfigured)?;
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .https_only(config.environment != Environment::Dev)
            .connect_timeout(policy.timeout.min(Duration::from_secs(5)))
            .timeout(policy.timeout)
            .build()
            .map_err(|_| AuthError::NotConfigured)?;
        Ok(Self {
            client,
            endpoint,
            secret,
            from_email: from.email.to_string(),
            from_name: from.name.filter(|name| !name.is_empty()),
            policy,
        })
    }

    /// Sends one message and returns the Cloudflare message id.
    pub async fn deliver(&self, message: &EmailMessage) -> Result<String, AuthError> {
        message
            .to
            .parse::<lettre::Address>()
            .map_err(|_| AuthError::EmailInvalid)?;
        if message.subject.chars().any(char::is_control) {
            return Err(AuthError::Internal);
        }
        let id = crate::crypto::token()?;
        let body = serde_json::to_vec(&Payload {
            id: &id,
            from: Sender {
                email: &self.from_email,
                name: self.from_name.as_deref(),
            },
            to: &message.to,
            subject: &message.subject,
            text: &message.text,
            html: (!message.html.is_empty()).then_some(message.html.as_str()),
            unsubscribe: message.unsubscribe.as_ref().map(|link| link.url()),
        })
        .map_err(|_| AuthError::Internal)?;
        let attempts = self.policy.delays.len() + 1;
        for attempt in 0..attempts {
            if attempt > 0 {
                tokio::time::sleep(self.policy.delays[attempt - 1]).await;
            }
            match self.attempt(&body).await {
                Outcome::Sent(message_id) => return Ok(message_id),
                Outcome::Retry => continue,
                Outcome::Fail(error) => return Err(error),
            }
        }
        Err(AuthError::Unavailable)
    }

    async fn attempt(&self, body: &[u8]) -> Outcome {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let response = self
            .client
            .post(self.endpoint.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header("x-cogore-timestamp", timestamp.to_string())
            .header(
                "x-cogore-signature",
                signature(self.secret.expose(), timestamp, body),
            )
            .body(body.to_vec())
            .send()
            .await;
        let Ok(mut response) = response else {
            // Connect errors and time limits. The id keeps a retry from a second send.
            return Outcome::Retry;
        };
        let status = response.status().as_u16();
        let mut answer = Vec::new();
        while answer.len() <= 4096 {
            match response.chunk().await {
                Ok(Some(chunk)) => answer.extend_from_slice(&chunk),
                Ok(None) => break,
                Err(_) if (200..300).contains(&status) => break,
                Err(_) => return Outcome::Retry,
            }
        }
        let error = || {
            serde_json::from_slice::<Failed>(&answer)
                .map(|failed| failed.error)
                .unwrap_or_default()
        };
        match status {
            // The Worker sent the message. A short or odd answer cannot undo that.
            200..=299 => Outcome::Sent(
                serde_json::from_slice::<Sent>(&answer)
                    .map(|sent| sent.message_id)
                    .unwrap_or_default(),
            ),
            408 | 409 | 429 | 503 | 504 => Outcome::Retry,
            422 if error() == "recipient_rejected" => Outcome::Fail(AuthError::EmailInvalid),
            // A wrong secret, sender or route, or a Worker without its bindings.
            300..=399 | 401 | 403 | 404 | 405 | 500 => Outcome::Fail(AuthError::NotConfigured),
            400 | 413 | 415 | 422 => Outcome::Fail(AuthError::Internal),
            _ => Outcome::Fail(AuthError::Unavailable),
        }
    }
}

impl EmailSender for CloudflareSender {
    fn send(
        &self,
        message: EmailMessage,
    ) -> Pin<Box<dyn Future<Output = Result<(), AuthError>> + Send + '_>> {
        Box::pin(async move { self.deliver(&message).await.map(|_| ()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    const SECRET: &str = "t3stOnlyKeyForTheEmailWorkerProtocol0123456";

    #[derive(Clone)]
    enum Reply {
        Answer(u16, &'static str),
        Hang,
    }

    #[derive(Debug)]
    struct Seen {
        line: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    impl Seen {
        fn header(&self, name: &str) -> &str {
            self.headers
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
                .unwrap_or_default()
        }
        fn json(&self) -> serde_json::Value {
            serde_json::from_slice(&self.body).unwrap()
        }
    }

    /// A one-file HTTP/1.1 stand-in for the Worker. It answers each request with the
    /// next reply and keeps what it saw.
    async fn worker(replies: Vec<Reply>) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            for reply in replies {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let mut raw = Vec::new();
                let mut buffer = [0; 4096];
                let head_end = loop {
                    let read = stream.read(&mut buffer).await.unwrap();
                    raw.extend_from_slice(&buffer[..read]);
                    if let Some(end) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break end;
                    }
                };
                let head = String::from_utf8(raw[..head_end].to_vec()).unwrap();
                let mut lines = head.split("\r\n");
                let line = lines.next().unwrap().to_owned();
                let headers: Vec<(String, String)> = lines
                    .filter_map(|l| l.split_once(':'))
                    .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
                    .collect();
                let length: usize = headers
                    .iter()
                    .find(|(k, _)| k == "content-length")
                    .map_or(0, |(_, v)| v.parse().unwrap());
                let mut body = raw[head_end + 4..].to_vec();
                while body.len() < length {
                    let read = stream.read(&mut buffer).await.unwrap();
                    body.extend_from_slice(&buffer[..read]);
                }
                log.lock().unwrap().push(Seen {
                    line,
                    headers,
                    body,
                });
                match reply {
                    Reply::Hang => {
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_secs(5)).await;
                            drop(stream);
                        });
                    }
                    Reply::Answer(status, json) => {
                        let text = format!(
                            "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{json}",
                            json.len()
                        );
                        let _ = stream.write_all(text.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                }
            }
        });
        (origin, seen)
    }

    fn config(origin: &str) -> Config {
        Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("EMAIL_PROVIDER".into(), "cloudflare".into()),
            ("EMAIL_WORKER_URL".into(), origin.into()),
            ("EMAIL_WORKER_SECRET".into(), SECRET.into()),
            ("PUBLIC_API_URL".into(), "https://api.cogore.test".into()),
        ])
        .unwrap()
    }

    fn sender(origin: &str) -> CloudflareSender {
        CloudflareSender::with_policy(
            &config(origin),
            RetryPolicy {
                timeout: Duration::from_millis(400),
                delays: vec![Duration::from_millis(5), Duration::from_millis(5)],
            },
        )
        .unwrap()
    }

    fn message() -> EmailMessage {
        crate::email::code_message("player@example.net", "en", "482913", None)
    }

    const OK: &str = r#"{"messageId":"cf-1","duplicate":false}"#;

    #[tokio::test]
    async fn the_request_is_signed_json_for_the_worker() {
        let (origin, seen) = worker(vec![Reply::Answer(200, OK)]).await;
        let mut letter = message();
        let nonce = crate::crypto::encode(&[1; 32]);
        letter.unsubscribe = Some(
            crate::email::UnsubscribeLink::new(&config(&origin), &format!("v1.k1.{nonce}.{nonce}"))
                .unwrap(),
        );
        let before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(sender(&origin).deliver(&letter).await.unwrap(), "cf-1");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let request = &seen[0];
        assert_eq!(request.line, "POST /v1/send HTTP/1.1");
        assert_eq!(request.header("content-type"), "application/json");
        let timestamp: u64 = request.header("x-cogore-timestamp").parse().unwrap();
        assert!(timestamp >= before && timestamp <= before + 5);
        assert_eq!(
            request.header("x-cogore-signature"),
            signature(SECRET, timestamp, &request.body)
        );
        let body = request.json();
        let id = body["id"].as_str().unwrap();
        assert_eq!(id.len(), 43);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        assert_eq!(
            body,
            serde_json::json!({
                "id": id,
                "from": {"email": "play@mail.cogore.com", "name": "Cogore"},
                "to": "player@example.net",
                "subject": letter.subject,
                "text": letter.text,
                "html": letter.html,
                "unsubscribe": format!("https://api.cogore.test/v1/unsubscribe/v1.k1.{nonce}.{nonce}"),
            })
        );
    }

    #[test]
    fn the_signature_matches_the_worker_protocol() {
        // The Worker computes the same value: HMAC-SHA256(secret, "v1:" + ts + ":" + body).
        let value = signature("key", 100, b"{}");
        assert_eq!(value.len(), 67);
        assert!(value.starts_with("v1="));
        assert_ne!(value, signature("key", 101, b"{}"));
        assert_ne!(value, signature("key", 100, b"{ }"));
        assert_ne!(value, signature("other", 100, b"{}"));
        let expected = crate::crypto::mac(b"key", b"v1:100:", b"{}");
        let hex: String = expected.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(value, format!("v1={hex}"));
    }

    #[tokio::test]
    async fn busy_and_rate_limited_answers_retry_with_the_same_id() {
        let (origin, seen) = worker(vec![
            Reply::Answer(503, r#"{"error":"unavailable"}"#),
            Reply::Answer(429, r#"{"error":"rate_limited"}"#),
            Reply::Answer(200, OK),
        ])
        .await;
        let mut empty_html = message();
        empty_html.html.clear();
        assert_eq!(sender(&origin).deliver(&empty_html).await.unwrap(), "cf-1");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        let ids: Vec<_> = seen.iter().map(|s| s.json()["id"].clone()).collect();
        assert!(ids.iter().all(|id| *id == ids[0]));
        for request in seen.iter() {
            let timestamp: u64 = request.header("x-cogore-timestamp").parse().unwrap();
            assert_eq!(
                request.header("x-cogore-signature"),
                signature(SECRET, timestamp, &request.body)
            );
            assert!(request.json().get("html").is_none());
        }
    }

    #[tokio::test]
    async fn a_time_limit_retries_and_then_gives_up() {
        let (origin, seen) = worker(vec![Reply::Hang, Reply::Answer(200, OK)]).await;
        assert_eq!(sender(&origin).deliver(&message()).await.unwrap(), "cf-1");
        assert_eq!(seen.lock().unwrap().len(), 2);
        let (origin, seen) = worker(vec![Reply::Hang, Reply::Hang, Reply::Hang]).await;
        let started = std::time::Instant::now();
        assert!(matches!(
            sender(&origin).deliver(&message()).await,
            Err(AuthError::Unavailable)
        ));
        assert_eq!(seen.lock().unwrap().len(), 3);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    type Check = fn(&AuthError) -> bool;

    #[tokio::test]
    async fn answers_map_to_auth_errors_without_useless_retries() {
        let cases: [(u16, &str, Check, usize); 10] = [
            (
                401,
                r#"{"error":"unauthorized"}"#,
                |e| matches!(e, AuthError::NotConfigured),
                1,
            ),
            (
                403,
                r#"{"error":"sender_not_allowed"}"#,
                |e| matches!(e, AuthError::NotConfigured),
                1,
            ),
            (
                500,
                r#"{"error":"not_configured"}"#,
                |e| matches!(e, AuthError::NotConfigured),
                1,
            ),
            (302, "", |e| matches!(e, AuthError::NotConfigured), 1),
            (
                422,
                r#"{"error":"recipient_rejected"}"#,
                |e| matches!(e, AuthError::EmailInvalid),
                1,
            ),
            (
                422,
                r#"{"error":"message_rejected"}"#,
                |e| matches!(e, AuthError::Internal),
                1,
            ),
            (
                400,
                r#"{"error":"bad_request"}"#,
                |e| matches!(e, AuthError::Internal),
                1,
            ),
            (
                502,
                r#"{"error":"delivery_failed"}"#,
                |e| matches!(e, AuthError::Unavailable),
                1,
            ),
            (
                503,
                r#"{"error":"unavailable"}"#,
                |e| matches!(e, AuthError::Unavailable),
                3,
            ),
            (
                409,
                r#"{"error":"in_progress"}"#,
                |e| matches!(e, AuthError::Unavailable),
                3,
            ),
        ];
        for (status, json, expected, requests) in cases {
            let replies = vec![Reply::Answer(status, json); requests];
            let (origin, seen) = worker(replies).await;
            let error = sender(&origin).deliver(&message()).await.unwrap_err();
            assert!(expected(&error), "{status} {json}: {error:?}");
            assert_eq!(seen.lock().unwrap().len(), requests, "{status} {json}");
        }
    }

    #[tokio::test]
    async fn a_bad_recipient_or_subject_sends_nothing() {
        let (origin, seen) = worker(vec![]).await;
        let sender = sender(&origin);
        let mut letter = message();
        letter.to = "a@example.com, b@example.com".into();
        assert!(matches!(
            sender.deliver(&letter).await,
            Err(AuthError::EmailInvalid)
        ));
        let mut letter = message();
        letter.subject = "Code\r\nBcc: x@example.com".into();
        assert!(matches!(
            sender.deliver(&letter).await,
            Err(AuthError::Internal)
        ));
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn the_sender_needs_its_settings() {
        let mut config = config("http://127.0.0.1:9");
        assert!(CloudflareSender::new(&config).is_ok());
        config.email_worker_secret = None;
        assert!(CloudflareSender::new(&config).is_err());
        let mut config = self::config("http://127.0.0.1:9");
        config.email_worker_url = Some("https://mailer.cogore.test/v1/send".into());
        assert!(CloudflareSender::new(&config).is_err());
        let mut config = self::config("http://127.0.0.1:9");
        config.environment = Environment::Prod;
        assert!(
            CloudflareSender::new(&config).is_err(),
            "plain HTTP outside development"
        );
        config.email_worker_url = Some("https://mailer.cogore.test".into());
        assert!(CloudflareSender::new(&config).is_ok());
        config.email_from = "not an address".into();
        assert!(CloudflareSender::new(&config).is_err());
    }

    #[test]
    fn the_provider_setting_picks_the_sender() {
        let config = config("http://127.0.0.1:9");
        assert!(crate::email::sender(&config).is_ok());
        let mut smtp = config.clone();
        smtp.email_provider = "smtp".into();
        assert!(crate::email::sender(&smtp).is_ok());
        let mut other = config;
        other.email_provider = "resend".into();
        assert!(matches!(
            crate::email::sender(&other),
            Err(AuthError::NotConfigured)
        ));
    }
}
