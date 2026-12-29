//! A local proxy that keeps a received PUT alive after its client is cancelled.
use axum::{
    body::{Body, to_bytes},
    extract::State,
    http::{Method, Request, Response, StatusCode},
    response::IntoResponse,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::{Notify, Semaphore, mpsc};

#[derive(Clone)]
struct ProxyState {
    client: reqwest::Client,
    endpoint: String,
    first: Arc<AtomicBool>,
    entered: Arc<Notify>,
    release: Arc<Semaphore>,
    complete: mpsc::Sender<u16>,
}
pub struct DelayedStore {
    pub endpoint: String,
    entered: Arc<Notify>,
    release: Arc<Semaphore>,
    complete: mpsc::Receiver<u16>,
    server: tokio::task::JoinHandle<()>,
}
impl DelayedStore {
    pub async fn start() -> Self {
        let endpoint = std::env::var("TEST_S3_ENDPOINT").unwrap();
        let url = reqwest::Url::parse(&endpoint).unwrap();
        assert!(matches!(
            url.host_str(),
            Some("127.0.0.1" | "localhost" | "::1")
        ));
        assert_eq!(url.scheme(), "http");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let local = format!("http://{}", listener.local_addr().unwrap());
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Semaphore::new(0));
        let (complete, receiver) = mpsc::channel(1);
        let state = ProxyState {
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap(),
            endpoint,
            first: Arc::new(AtomicBool::new(true)),
            entered: entered.clone(),
            release: release.clone(),
            complete,
        };
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                axum::Router::new().fallback(forward).with_state(state),
            )
            .await
            .unwrap();
        });
        Self {
            endpoint: local,
            entered,
            release,
            complete: receiver,
            server,
        }
    }
    pub async fn wait_for_put(&self) {
        tokio::time::timeout(std::time::Duration::from_secs(5), self.entered.notified())
            .await
            .expect("Old PUT must reach the local proxy");
    }
    pub async fn finish_put(&mut self) -> u16 {
        self.release.add_permits(1);
        tokio::time::timeout(std::time::Duration::from_secs(5), self.complete.recv())
            .await
            .unwrap()
            .unwrap()
    }
}
impl Drop for DelayedStore {
    fn drop(&mut self) {
        self.release.close();
        self.server.abort();
    }
}
async fn forward(
    State(state): State<ProxyState>,
    request: Request<Body>,
) -> axum::response::Response {
    let (parts, body) = request.into_parts();
    let body = to_bytes(body, 1_048_576).await.unwrap();
    let hold = parts.method == Method::PUT && state.first.swap(false, Ordering::SeqCst);
    // A detached task models an accepted remote request. Cancelling the worker
    // cannot cancel this task or its eventual conditional PUT to real MinIO.
    tokio::spawn(async move {
        if hold {
            state.entered.notify_one();
            let Ok(permit) = state.release.acquire().await else {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            };
            permit.forget();
        }
        let response = state
            .client
            .request(
                parts.method,
                format!(
                    "{}{}",
                    state.endpoint.trim_end_matches('/'),
                    parts.uri.path_and_query().unwrap()
                ),
            )
            .headers(parts.headers)
            .body(body)
            .send()
            .await
            .unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.bytes().await.unwrap();
        if hold {
            let _ = state.complete.send(status.as_u16()).await;
        }
        let mut result = Response::new(Body::from(body));
        *result.status_mut() = status;
        *result.headers_mut() = headers;
        result
    })
    .await
    .unwrap()
}
