use crate::{Error, Ledger, Usage};
use reqwest::{Client, Url};
use serde_json::Value;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Transport {
    client: Client,
    key: Option<String>,
    ledger: Ledger,
    allow_http_hosts: Vec<String>,
}
impl Transport {
    pub fn new(key: String, ledger: Ledger) -> Result<Self, Error> {
        Self::configured(Some(key), ledger, Vec::new())
    }
    pub fn configured(
        key: Option<String>,
        ledger: Ledger,
        allow_http_hosts: Vec<String>,
    ) -> Result<Self, Error> {
        if key
            .as_ref()
            .is_some_and(|key| key.is_empty() || key.contains(['\r', '\n']))
        {
            return Err(Error::Config);
        }
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|_| Error::Config)?;
        Ok(Self {
            client,
            key,
            ledger,
            allow_http_hosts,
        })
    }
    pub(crate) fn endpoint(&self, value: &str) -> Result<Url, Error> {
        endpoint(value, &self.allow_http_hosts)
    }
    pub(crate) fn jev_endpoint(&self, value: &str) -> Result<Url, Error> {
        jev_endpoint(value, &self.allow_http_hosts)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn post<T>(
        &self,
        url: &Url,
        purpose: &str,
        model: &str,
        reserve_micro: i64,
        tag: crate::ledger::CallTag,
        prices: crate::chat::TokenPrices,
        body: Value,
        validate: impl Fn(Value) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let bytes = serde_json::to_vec(&body).map_err(|_| Error::Request)?;
        if bytes.len() > 512 * 1024 {
            return Err(Error::RequestSize);
        }
        for attempt in 0..4 {
            let reservation = self
                .ledger
                .reserve(purpose, model, reserve_micro, tag)
                .await?;
            let start = Instant::now();
            let mut request = self
                .client
                .post(url.clone())
                .header("HTTP-Referer", "https://cogore.com")
                .header("X-Title", "Cogore")
                .header("Content-Type", "application/json")
                .body(bytes.clone());
            if let Some(key) = &self.key {
                request = request.bearer_auth(key);
            }
            let response = request.send().await;
            let mut delay = None;
            let mut retry = false;
            let mut usage = None;
            let mut billed_model = model.to_owned();
            let result = match response {
                Err(_) => {
                    retry = true;
                    Err(Error::Network)
                }
                Ok(response) => {
                    let status = response.status().as_u16();
                    delay = response
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(retry_after);
                    match read_body(response).await {
                        Err(error) => {
                            retry = (500..600).contains(&status) || status == 429;
                            Err(if retry {
                                Error::Provider(status)
                            } else {
                                error
                            })
                        }
                        Ok(value) => {
                            let parsed_usage = match value.get("usage").filter(|v| !v.is_null()) {
                                None => Ok(None),
                                Some(value) => serde_json::from_value::<Usage>(value.clone())
                                    .map_err(|_| Error::Response)
                                    .and_then(|u| u.resolved(prices))
                                    .map(Some),
                            };
                            let valid_usage = parsed_usage.is_ok();
                            usage = parsed_usage.ok().flatten();
                            if let Some(id) = value
                                .get("model")
                                .and_then(Value::as_str)
                                .filter(|id| !id.is_empty() && id.len() <= 200)
                            {
                                billed_model = id.to_owned()
                            }
                            if !(200..300).contains(&status) {
                                retry = status == 429
                                    || (500..600).contains(&status)
                                    || (status == 402 && in_flight_limit(&value));
                                // A confirmed rejection has no completion cost. Provider usage wins if present.
                                if usage.is_none() {
                                    usage = Some(Usage {
                                        input_tokens: 0,
                                        output_tokens: 0,
                                        cost: Some(0.),
                                    })
                                }
                                Err(if status == 402 && retry {
                                    Error::InFlightBudget
                                } else {
                                    Error::Provider(status)
                                })
                            } else if !valid_usage {
                                Err(Error::Response)
                            } else {
                                validate(value)
                            }
                        }
                    }
                }
            };
            self.ledger
                .complete(
                    reservation,
                    &billed_model,
                    usage.as_ref(),
                    result.is_ok(),
                    start.elapsed().as_millis().min(i32::MAX as u128) as i32,
                )
                .await?;
            // A longer server delay is a job retry, never an early provider retry.
            if retry
                && let Some(delay) = delay
                    .filter(|d| !d.is_zero() && (attempt == 3 || *d > Duration::from_secs(180)))
            {
                return Err(Error::RetryLater(delay.as_secs()));
            }
            if !retry || attempt == 3 {
                return result;
            }
            let jitter = uuid::Uuid::now_v7().as_bytes()[15] as u64;
            let backoff = Duration::from_millis(250 * (1 << attempt) + jitter);
            tokio::time::sleep(delay.unwrap_or_default().max(backoff)).await;
        }
        unreachable!()
    }
}
pub(crate) fn endpoint(value: &str, allow_http_hosts: &[String]) -> Result<Url, Error> {
    let url = Url::parse(value).map_err(|_| Error::Config)?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let allowed = url.host_str().is_some_and(|host| {
        allow_http_hosts
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(host))
    });
    if url.host_str().is_none()
        || (url.scheme() != "https" && !(url.scheme() == "http" && (local || allowed)))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
    {
        return Err(Error::Config);
    }
    Ok(url)
}
pub(crate) fn jev_endpoint(value: &str, allow_http_hosts: &[String]) -> Result<Url, Error> {
    let mut url = endpoint(value, allow_http_hosts)?;
    match url.path().trim_end_matches('/') {
        "" => url.set_path("/v1/systemone"),
        "/api/alpha" => url.set_path("/api/alpha/decisions"),
        _ => {}
    }
    Ok(url)
}
async fn read_body(mut response: reqwest::Response) -> Result<Value, Error> {
    if response
        .content_length()
        .is_some_and(|size| size > 2 * 1024 * 1024)
    {
        return Err(Error::Response);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Error::Network)? {
        if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(Error::Response);
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| Error::Response)
}
fn in_flight_limit(value: &Value) -> bool {
    [
        "/limit_source",
        "/error/limit_source",
        "/error/metadata/limit_source",
    ]
    .iter()
    .any(|path| value.pointer(path).and_then(Value::as_str) == Some("openrouter_in_flight_budget"))
}
fn retry_after(value: &str) -> Option<Duration> {
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let format = time::macros::format_description!(
        "[weekday repr:short], [day] [month repr:short] [year] [hour]:[minute]:[second] GMT"
    );
    let when = time::PrimitiveDateTime::parse(value, format)
        .ok()?
        .assume_utc();
    Some(Duration::from_secs(
        (when - time::OffsetDateTime::now_utc())
            .whole_seconds()
            .max(0) as u64,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_dates_and_secret_urls() {
        assert_eq!(retry_after("12"), Some(Duration::from_secs(12)));
        assert_eq!(
            retry_after("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(Duration::ZERO)
        );
        assert!(endpoint("https://secret@example.test/chat", &[]).is_err());
        assert!(endpoint("http://public.example/chat", &[]).is_err());
        assert!(endpoint("http://localhost:8080/v1/systemone", &[]).is_ok());
    }
    #[test]
    fn jev_urls_and_http_hosts_are_explicit() {
        for (input, expected) in [
            ("https://jev.example", "https://jev.example/v1/systemone"),
            (
                "https://openrouter.ai/api/alpha/",
                "https://openrouter.ai/api/alpha/decisions",
            ),
            (
                "http://localhost:8099/v1/systemone",
                "http://localhost:8099/v1/systemone",
            ),
        ] {
            assert_eq!(jev_endpoint(input, &[]).unwrap().as_str(), expected);
        }
        let hosts = vec!["jev.internal".into()];
        assert_eq!(
            jev_endpoint("http://jev.internal:8000", &hosts)
                .unwrap()
                .path(),
            "/v1/systemone"
        );
        for input in [
            "http://other.internal",
            "http://jev.internal.attacker.test",
            "https://user:secret@jev.internal",
            "https://jev.internal/?key=secret",
            "https://jev.internal/#secret",
        ] {
            assert!(jev_endpoint(input, &hosts).is_err(), "{input}");
        }
    }
}
