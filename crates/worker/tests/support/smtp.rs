use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::Mutex,
};

pub struct Smtp {
    pub port: u16,
    pub connections: Arc<AtomicUsize>,
    pub letters: Arc<Mutex<Vec<String>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Smtp {
    pub async fn new(lose_reply: bool) -> Self {
        Self::start(lose_reply, false).await
    }
    pub async fn stall() -> Self {
        Self::start(false, true).await
    }
    async fn start(lose_reply: bool, stall: bool) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(AtomicUsize::new(0));
        let letters = Arc::new(Mutex::new(Vec::new()));
        let count = connections.clone();
        let received = letters.clone();
        let task = tokio::spawn(async move {
            let mut clients = tokio::task::JoinSet::new();
            loop {
                let stream = tokio::select! {
                    accepted = listener.accept() => accepted.unwrap().0,
                    _ = clients.join_next(), if !clients.is_empty() => continue,
                };
                count.fetch_add(1, Ordering::SeqCst);
                let received = received.clone();
                clients.spawn(async move {
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    if write.write_all(b"220 local.test ESMTP\r\n").await.is_err() {
                        return;
                    }
                    let mut data = false;
                    let mut letter = String::new();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let reply = if data {
                            if line == "." {
                                received.lock().await.push(letter.clone());
                                if stall {
                                    std::future::pending::<()>().await;
                                }
                                if lose_reply {
                                    return;
                                }
                                data = false;
                                letter.clear();
                                b"250 accepted\r\n".as_slice()
                            } else {
                                letter.push_str(&line);
                                letter.push('\n');
                                continue;
                            }
                        } else if line == "DATA" {
                            data = true;
                            b"354 send data\r\n".as_slice()
                        } else if line == "QUIT" {
                            let _ = write.write_all(b"221 bye\r\n").await;
                            return;
                        } else {
                            b"250 local.test\r\n".as_slice()
                        };
                        if write.write_all(reply).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        Self {
            port,
            connections,
            letters,
            task,
        }
    }
}
impl Drop for Smtp {
    fn drop(&mut self) {
        self.task.abort();
    }
}
