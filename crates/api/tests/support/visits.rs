//! Product events (docs/privacy/analytics.md): each one counts one time.
use super::*;

const SETTLE: std::time::Duration = std::time::Duration::from_millis(300);

/// The events after the first `seen` ones, when no more come.
async fn after(f: &Fixture, seen: usize) -> Vec<String> {
    let mut count = f.visits.lock().await.len();
    loop {
        tokio::time::sleep(SETTLE).await;
        let events = f.visits.lock().await;
        if events.len() == count {
            return events[seen..].to_vec();
        }
        count = events.len();
    }
}

#[tokio::test]
async fn new_accounts_first_passes_and_new_lessons_count_once() {
    let f = Fixture::new().await;
    let cookie = f.signin("visits@example.test").await;
    let (_, github) = github_trip(
        &f,
        "/v1/auth/github/start?return_to=/map&age_confirmed=true",
        None,
        None,
    )
    .await;
    assert!(github.is_some());
    assert_eq!(after(&f, 0).await, ["sign_up", "sign_up"]);
    f.clock.advance(61);
    f.signin("visits@example.test").await;
    assert!(after(&f, 2).await.is_empty(), "a return is no sign-up");

    let lesson = json!({"cursor":null,"items":[{"kind":"lesson","key":"adamw","value":{"read":true},"updatedAt":"2026-10-03T00:00:00Z","deleted":false}]});
    for _ in 0..2 {
        assert_status(
            f.request("POST", "/v1/me/study", Some(&cookie))
                .json(&lesson)
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }
    assert_eq!(after(&f, 2).await, ["lesson_saved"]);

    for _ in 0..2 {
        assert_status(
            f.request("POST", "/v1/runs", Some(&cookie))
                .json(&run_request())
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
    }
    assert_eq!(after(&f, 3).await, ["level_passed"]);
    f.close().await;
}
