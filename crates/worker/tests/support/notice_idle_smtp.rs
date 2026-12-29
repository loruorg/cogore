//! One real SMTP chain before idle, during idle, and after verified native play.
use super::*;

async fn publish(f: &Fixture, number: i32) {
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published','{}','manual')")
        .bind(number).bind(f.clock.now().date()).execute(&f.worker.pool).await.unwrap();
}

async fn due_daily(f: &Fixture, worker: &Worker) {
    worker.schedule_daily_reminders().await.unwrap();
    for _ in 0..8 {
        let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM jobs WHERE kind='email.daily_reminder' AND status='pending' AND run_at<=$1 ORDER BY run_at,id LIMIT 1")
            .bind(f.clock.now()).fetch_optional(&f.worker.pool).await.unwrap();
        let Some(id) = id else {
            return;
        };
        let job = super::super::friend_digest::claim(f, id).await;
        worker.dispatch(&job).await.unwrap();
        worker.finish(&job, Ok(())).await.unwrap();
    }
    panic!("The owned Daily chain exceeded eight due jobs");
}

async fn consent(f: &Fixture, owner: Uuid) -> serde_json::Value {
    sqlx::query_scalar("SELECT jsonb_build_object('prefs',u.prefs,'daily',s.daily_reminder_generation,'record',s.friend_record_generation,'digest',s.friend_digest_generation) FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=$1")
        .bind(owner).fetch_one(&f.worker.pool).await.unwrap()
}

#[tokio::test]
async fn earlier_mail_day15_pause_and_native_play_resume_only_the_next_normal_slot() {
    let f = Fixture::new().await;
    at(&f, "2026-10-03T09:00:00Z");
    let owner = account(&f, None).await;
    let created = f.clock.now();
    let smtp = super::super::smtp::Smtp::new(false).await;
    let worker = worker(&f, &smtp);
    publish(&f, 1).await;
    due_daily(&f, &worker).await;
    assert_eq!(smtp.letters.lock().await.len(), 1);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    let first = smtp.letters.lock().await[0].clone();
    assert!(first.contains("/daily/1"));
    mail_token(&first);
    let enabled = consent(&f, owner).await;
    assert_eq!(enabled["prefs"]["dailyReminder"], true);
    // Day15 starts after exactly fourteen full days from account creation.
    f.clock.advance(14 * 86400);
    assert_eq!(f.clock.now() - created, Duration::hours(336));
    publish(&f, 2).await;
    due_daily(&f, &worker).await;
    due_daily(&f, &worker).await;
    assert_eq!(
        smtp.letters.lock().await.as_slice(),
        std::slice::from_ref(&first)
    );
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 1);
    let (epoch, notified, count): (i64,i64,i64) = sqlx::query_as("SELECT idle_epoch,pause_notice_epoch,(SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused') FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!((epoch, notified, count), (1, 1, 1));
    assert_eq!(consent(&f, owner).await, enabled);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(owner)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    f.clock.advance(3600);
    let played = f.clock.now();
    let pack = super::super::leaderboards::PackFile::new("notice-idle-resume-native");
    let run = super::super::leaderboards::run(
        &f,
        &pack.pack,
        owner,
        Some(&pack.pack.content_version),
        played,
    )
    .await;
    let saved: serde_json::Value =
        sqlx::query_scalar("SELECT report FROM runs WHERE id=$1 AND verified")
            .bind(run)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(saved["pass"], true);
    due_daily(&f, &worker).await;
    assert_eq!(
        smtp.letters.lock().await.len(),
        1,
        "Play outside the normal slot must not send mail"
    );
    f.clock.advance(23 * 3600);
    publish(&f, 3).await;
    due_daily(&f, &worker).await;
    due_daily(&f, &worker).await;
    let letters = smtp.letters.lock().await;
    assert_eq!(letters.len(), 2);
    assert_eq!(letters[0], first);
    assert!(letters[1].contains("/daily/3"));
    mail_token(&letters[1]);
    drop(letters);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 2);
    assert_eq!(consent(&f, owner).await, enabled);
    let state:(Option<time::OffsetDateTime>,Option<Uuid>,Option<time::OffsetDateTime>,i64,i64)=sqlx::query_as("SELECT last_verified_run_at,last_verified_run_id,idle_paused_at,idle_epoch,(SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused') FROM retention_notice_state WHERE user_id=$1")
        .bind(owner).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(state, (Some(played), Some(run), None, 1, 1));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1")
            .bind(owner)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        2
    );
    f.close().await;
}
