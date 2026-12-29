//! Release gate for the worker container health check (P1-4). It needs no services.

use std::process::Command;

fn health(file: &std::path::Path) -> bool {
    Command::new(env!("CARGO_BIN_EXE_cogore-worker"))
        .arg("health")
        .env_clear()
        .env("WORKER_HEARTBEAT_FILE", file)
        .status()
        .unwrap()
        .success()
}

#[test]
fn health_follows_the_heartbeat_file() {
    let file = std::env::temp_dir().join(format!(
        "cogore-worker-heartbeat-{}.alive",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&file);
    assert!(!health(&file), "a missing heartbeat is unhealthy");
    std::fs::write(&file, "0").unwrap();
    assert!(health(&file), "a fresh heartbeat is healthy");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert!(!health(&file), "an old heartbeat is unhealthy");
    std::fs::remove_file(&file).unwrap();
}
