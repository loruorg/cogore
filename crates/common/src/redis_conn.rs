//! Long-lived Redis connections that recover after Redis restarts.
//!
//! [`Redis`] wraps the connection manager of the `redis` crate. When a command finds the
//! connection lost, the manager starts a bounded series of connection attempts with
//! exponential backoff ([`Settings`]). When a series fails, the next command starts a new
//! series. A peer that goes away with no reset (a container that moves to a new address)
//! does not close the old socket, so commands only time out. Thus a command that times
//! out on a connection with no reply for [`Settings::stale_after`] also replaces the
//! connection.

use redis::{
    Client, Cmd, Pipeline, RedisFuture, RedisResult, Value,
    aio::{ConnectionLike, ConnectionManager, ConnectionManagerConfig},
};
use std::{
    sync::{
        Arc, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Reconnect and timeout settings of a [`Redis`] connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The delay before the second attempt of a series. Each next delay is two times longer.
    pub first_delay: Duration,
    /// The longest delay between two attempts.
    pub max_delay: Duration,
    /// The attempts after the first one in a series.
    pub retries: usize,
    /// The time limit of one connection attempt.
    pub connect_timeout: Duration,
    /// The time limit of one reply.
    pub response_timeout: Duration,
    /// A timeout replaces the connection when it gave no reply for this time.
    pub stale_after: Duration,
}

impl Settings {
    /// The connect and reply limits are the defaults of the `redis` crate.
    pub const DEFAULT: Self = Self {
        first_delay: Duration::from_millis(100),
        max_delay: Duration::from_secs(2),
        retries: 6,
        connect_timeout: Duration::from_secs(1),
        response_timeout: Duration::from_millis(500),
        stale_after: Duration::from_secs(3),
    };

    /// The longest time of one failed series: all attempts time out, and each delay
    /// gets its largest random addition (as long again).
    pub fn longest_series(&self) -> Duration {
        let mut delay = self.first_delay;
        let mut total = self.connect_timeout * (self.retries as u32 + 1);
        for _ in 0..self.retries {
            total += delay * 2;
            delay = (delay * 2).min(self.max_delay);
        }
        total
    }

    fn manager(&self) -> ConnectionManagerConfig {
        ConnectionManagerConfig::new()
            .set_exponent_base(2.0)
            .set_min_delay(self.first_delay)
            .set_max_delay(self.max_delay)
            .set_number_of_retries(self.retries)
            .set_connection_timeout(Some(self.connect_timeout))
            .set_response_timeout(Some(self.response_timeout))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

struct Slot {
    manager: ConnectionManager,
    /// Milliseconds from `Shared::start` to the last reply on this connection.
    last_reply: AtomicU64,
}

struct Shared {
    client: Client,
    settings: Settings,
    start: Instant,
    slot: RwLock<Arc<Slot>>,
}

impl Shared {
    fn now(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

/// A shared Redis connection that connects again by itself. Clones use the same connection.
#[derive(Clone)]
pub struct Redis(Arc<Shared>);

impl Redis {
    /// Connects now. It fails when one series of attempts cannot reach Redis.
    pub async fn connect(client: Client) -> RedisResult<Self> {
        Self::connect_with(client, Settings::DEFAULT).await
    }

    /// Opens the URL and connects now.
    pub async fn open(url: &str) -> RedisResult<Self> {
        Self::connect(Client::open(url)?).await
    }

    pub async fn connect_with(client: Client, settings: Settings) -> RedisResult<Self> {
        let manager =
            ConnectionManager::new_with_config(client.clone(), settings.manager()).await?;
        Ok(Self::with_manager(client, settings, manager))
    }

    /// Connects at the first command. It needs a Tokio runtime.
    pub fn lazy(client: Client) -> RedisResult<Self> {
        Self::lazy_with(client, Settings::DEFAULT)
    }

    pub fn lazy_with(client: Client, settings: Settings) -> RedisResult<Self> {
        let manager = ConnectionManager::new_lazy_with_config(client.clone(), settings.manager())?;
        Ok(Self::with_manager(client, settings, manager))
    }

    fn with_manager(client: Client, settings: Settings, manager: ConnectionManager) -> Self {
        let start = Instant::now();
        Self(Arc::new(Shared {
            client,
            settings,
            start,
            slot: RwLock::new(Arc::new(Slot {
                manager,
                last_reply: AtomicU64::new(0),
            })),
        }))
    }

    /// True when Redis answers PING in `limit`.
    pub async fn ping(&self, limit: Duration) -> bool {
        let mut connection = self.clone();
        let command = redis::cmd("PING");
        let reply = command.query_async::<String>(&mut connection);
        matches!(tokio::time::timeout(limit, reply).await, Ok(Ok(reply)) if reply == "PONG")
    }

    fn slot(&self) -> Arc<Slot> {
        self.0
            .slot
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn observe<T>(&self, slot: &Arc<Slot>, result: &RedisResult<T>) {
        match result {
            Ok(_) => slot.last_reply.store(self.0.now(), Ordering::Relaxed),
            Err(error) if error.is_timeout() => {
                let silent = self
                    .0
                    .now()
                    .saturating_sub(slot.last_reply.load(Ordering::Relaxed));
                if u128::from(silent) >= self.0.settings.stale_after.as_millis() {
                    self.replace(slot);
                }
            }
            Err(_) => {}
        }
    }

    /// Puts a new lazy connection in place of `stale`, unless another command did it first.
    fn replace(&self, stale: &Arc<Slot>) {
        let mut current = self.0.slot.write().unwrap_or_else(PoisonError::into_inner);
        if !Arc::ptr_eq(&current, stale) {
            return;
        }
        match ConnectionManager::new_lazy_with_config(
            self.0.client.clone(),
            self.0.settings.manager(),
        ) {
            Ok(manager) => {
                *current = Arc::new(Slot {
                    manager,
                    last_reply: AtomicU64::new(self.0.now()),
                });
                tracing::warn!(
                    "Redis gave no reply in time; a new connection replaces the old one"
                );
            }
            Err(error) => tracing::error!(error = %error, "cannot make a new Redis connection"),
        }
    }
}

impl ConnectionLike for Redis {
    fn req_packed_command<'a>(&'a mut self, cmd: &'a Cmd) -> RedisFuture<'a, Value> {
        Box::pin(async move {
            let slot = self.slot();
            let mut manager = slot.manager.clone();
            let result = manager.req_packed_command(cmd).await;
            self.observe(&slot, &result);
            result
        })
    }

    fn req_packed_commands<'a>(
        &'a mut self,
        pipeline: &'a Pipeline,
        offset: usize,
        count: usize,
    ) -> RedisFuture<'a, Vec<Value>> {
        Box::pin(async move {
            let slot = self.slot();
            let mut manager = slot.manager.clone();
            let result = manager.req_packed_commands(pipeline, offset, count).await;
            self.observe(&slot, &result);
            result
        })
    }

    fn get_db(&self) -> i64 {
        self.slot().manager.get_db()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, atomic::AtomicBool};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpSocket, TcpStream},
        task::{JoinHandle, JoinSet},
    };

    /// Short delays, so a failed series takes well under one second.
    const FAST: Settings = Settings {
        first_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(50),
        retries: 3,
        connect_timeout: Duration::from_millis(200),
        response_timeout: Duration::from_millis(200),
        stale_after: Duration::from_millis(300),
    };

    /// A small server with the Redis protocol: PING gives PONG, all other commands give OK.
    struct Fake {
        port: u16,
        accept: JoinHandle<()>,
        muted: Arc<Mutex<Vec<Arc<AtomicBool>>>>,
        connections: Arc<AtomicU64>,
    }

    impl Fake {
        async fn start(port: u16) -> Self {
            let socket = TcpSocket::new_v4().unwrap();
            socket.set_reuseaddr(true).unwrap();
            socket
                .bind(std::net::SocketAddr::from(([127, 0, 0, 1], port)))
                .unwrap();
            let listener = socket.listen(64).unwrap();
            let port = listener.local_addr().unwrap().port();
            let muted: Arc<Mutex<Vec<Arc<AtomicBool>>>> = Arc::default();
            let connections = Arc::new(AtomicU64::new(0));
            let accept = {
                let muted = muted.clone();
                let connections = connections.clone();
                tokio::spawn(async move {
                    // Dropping the set on abort closes every connection.
                    let mut tasks = JoinSet::new();
                    while let Ok((stream, _)) = listener.accept().await {
                        let mute = Arc::new(AtomicBool::new(false));
                        muted.lock().unwrap().push(mute.clone());
                        connections.fetch_add(1, Ordering::Relaxed);
                        tasks.spawn(serve(stream, mute));
                    }
                })
            };
            Self {
                port,
                accept,
                muted,
                connections,
            }
        }

        /// Open connections stay open but never reply again. New connections reply.
        fn mute_open_connections(&self) {
            for mute in self.muted.lock().unwrap().iter() {
                mute.store(true, Ordering::Relaxed);
            }
        }

        async fn stop(self) {
            self.accept.abort();
            let _ = self.accept.await;
        }
    }

    async fn serve(mut stream: TcpStream, mute: Arc<AtomicBool>) {
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 4096];
        loop {
            let Ok(read) = stream.read(&mut chunk).await else {
                return;
            };
            if read == 0 {
                return;
            }
            buffer.extend_from_slice(&chunk[..read]);
            while let Some((command, used)) = parse(&buffer) {
                buffer.drain(..used);
                if mute.load(Ordering::Relaxed) {
                    continue;
                }
                let reply: &[u8] = if command.eq_ignore_ascii_case(b"PING") {
                    b"+PONG\r\n"
                } else {
                    b"+OK\r\n"
                };
                if stream.write_all(reply).await.is_err() {
                    return;
                }
            }
        }
    }

    /// Reads one array of bulk strings. Gives the command name and the used length.
    fn parse(buffer: &[u8]) -> Option<(Vec<u8>, usize)> {
        fn line(buffer: &[u8], at: usize) -> Option<(&[u8], usize)> {
            let end = buffer[at..].windows(2).position(|pair| pair == b"\r\n")? + at;
            Some((&buffer[at..end], end + 2))
        }
        let (head, mut at) = line(buffer, 0)?;
        let count: usize = std::str::from_utf8(head.strip_prefix(b"*")?)
            .ok()?
            .parse()
            .ok()?;
        let mut name = Vec::new();
        for index in 0..count {
            let (size, next) = line(buffer, at)?;
            let size: usize = std::str::from_utf8(size.strip_prefix(b"$")?)
                .ok()?
                .parse()
                .ok()?;
            if buffer.len() < next + size + 2 {
                return None;
            }
            if index == 0 {
                name = buffer[next..next + size].to_vec();
            }
            at = next + size + 2;
        }
        Some((name, at))
    }

    fn client(port: u16) -> Client {
        Client::open(format!("redis://127.0.0.1:{port}")).unwrap()
    }

    async fn ping(redis: &mut Redis) -> RedisResult<String> {
        redis::cmd("PING").query_async(redis).await
    }

    /// Sends PING until it gives PONG, for at most `limit`.
    async fn until_pong(redis: &mut Redis, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            if ping(redis).await.is_ok() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    }

    #[test]
    fn default_series_is_bounded_and_short() {
        let settings = Settings::DEFAULT;
        assert!(settings.retries > 0 && settings.retries <= 10);
        assert!(settings.first_delay <= settings.max_delay);
        // Readiness must come back in about 30 seconds after Redis is back.
        assert!(settings.longest_series() < Duration::from_secs(30));
        assert_eq!(
            settings.longest_series(),
            Duration::from_millis(7_000 + 2 * (100 + 200 + 400 + 800 + 1_600 + 2_000))
        );
        assert!(settings.stale_after > settings.response_timeout);
    }

    #[tokio::test]
    async fn reconnects_after_a_restart() {
        let fake = Fake::start(0).await;
        let port = fake.port;
        let mut redis = Redis::connect_with(client(port), FAST).await.unwrap();
        assert_eq!(ping(&mut redis).await.unwrap(), "PONG");

        fake.stop().await;
        // Several series fail while Redis is away. Each command starts the next series.
        let end = Instant::now() + Duration::from_millis(800);
        let mut failures = 0;
        while Instant::now() < end {
            if ping(&mut redis).await.is_err() {
                failures += 1;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(failures > 0, "commands fail while Redis is away");

        let fake = Fake::start(port).await;
        assert!(until_pong(&mut redis, Duration::from_secs(5)).await);
        // Clones share the connection.
        let mut clone = redis.clone();
        assert_eq!(ping(&mut clone).await.unwrap(), "PONG");
        let pipeline: Vec<String> = redis::pipe()
            .cmd("PING")
            .cmd("PING")
            .query_async(&mut clone)
            .await
            .unwrap();
        assert_eq!(pipeline, ["PONG", "PONG"]);
        fake.stop().await;
    }

    #[tokio::test]
    async fn a_lazy_connection_waits_for_redis() {
        // Nothing listens on the port yet.
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        let redis = Redis::lazy_with(client(port), FAST).unwrap();
        assert!(!redis.ping(Duration::from_millis(500)).await);
        let fake = Fake::start(port).await;
        let mut redis = redis;
        assert!(until_pong(&mut redis, Duration::from_secs(5)).await);
        assert!(redis.ping(Duration::from_millis(500)).await);
        fake.stop().await;
    }

    #[tokio::test]
    async fn replaces_a_connection_that_never_replies() {
        let fake = Fake::start(0).await;
        let mut redis = Redis::connect_with(client(fake.port), FAST).await.unwrap();
        assert_eq!(ping(&mut redis).await.unwrap(), "PONG");
        assert_eq!(fake.connections.load(Ordering::Relaxed), 1);

        // The socket stays open, so only the reply timeout shows the problem.
        fake.mute_open_connections();
        let error = ping(&mut redis).await.unwrap_err();
        assert!(error.is_timeout(), "{error}");
        assert!(until_pong(&mut redis, Duration::from_secs(5)).await);
        assert_eq!(fake.connections.load(Ordering::Relaxed), 2);
        fake.stop().await;
    }

    #[tokio::test]
    async fn a_slow_reply_on_a_live_connection_keeps_it() {
        let fake = Fake::start(0).await;
        let settings = Settings {
            stale_after: Duration::from_secs(60),
            ..FAST
        };
        let mut redis = Redis::connect_with(client(fake.port), settings)
            .await
            .unwrap();
        assert_eq!(ping(&mut redis).await.unwrap(), "PONG");
        fake.mute_open_connections();
        // One reply came a short time ago, so a timeout does not replace the connection.
        assert!(ping(&mut redis).await.unwrap_err().is_timeout());
        assert!(ping(&mut redis).await.unwrap_err().is_timeout());
        assert_eq!(fake.connections.load(Ordering::Relaxed), 1);
        fake.stop().await;
    }
}
