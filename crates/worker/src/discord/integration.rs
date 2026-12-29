use super::{db, message};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[tokio::test]
async fn one_post_a_day_and_roles_that_follow_the_choice() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let admin = cogore_db::connect(&url).await.unwrap();
    let name = format!("cogore_discord_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let prefix = url.rsplit_once('/').unwrap().0;
    let pool = cogore_db::connect(&format!("{prefix}/{name}"))
        .await
        .unwrap();
    cogore_db::migrate(&pool).await.unwrap();
    let today = OffsetDateTime::now_utc().date();

    for _ in 0..2 {
        db::plan_daily(&pool, today, &message::daily(today))
            .await
            .unwrap();
    }
    let post = db::claim_post(&pool).await.unwrap().unwrap();
    assert_eq!((post.kind.as_str(), post.attempts), ("daily", 1));
    assert!(db::claim_post(&pool).await.unwrap().is_none());
    db::finish_post(&pool, &post, Some(0.0)).await.unwrap();
    let post = db::claim_post(&pool).await.unwrap().unwrap();
    assert_eq!(post.attempts, 2);
    db::finish_post(&pool, &post, None).await.unwrap();
    assert!(db::claim_post(&pool).await.unwrap().is_none());

    // The first run learns what exists. Later items make one post a day.
    let items = message::items();
    let (new, known) = items.split_at(2);
    db::plan_news(&pool, today, known, message::news)
        .await
        .unwrap();
    assert!(db::claim_post(&pool).await.unwrap().is_none());
    for _ in 0..2 {
        db::plan_news(&pool, today, &items, message::news)
            .await
            .unwrap();
    }
    let post = db::claim_post(&pool).await.unwrap().unwrap();
    assert_eq!(post.kind, "news");
    assert!(new.iter().all(|item| post.body.contains(item.as_str())));
    db::finish_post(&pool, &post, None).await.unwrap();
    db::plan_news(&pool, today + Duration::DAY, &items, message::news)
        .await
        .unwrap();
    assert!(db::claim_post(&pool).await.unwrap().is_none());

    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,'roletest',now())")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    assert!(!db::set_path(&pool, user, Some("inference")).await.unwrap());
    assert!(db::link(&pool, user, 42).await.unwrap());
    assert!(db::claim_role(&pool).await.unwrap().is_none());
    assert!(db::set_path(&pool, user, Some("inference")).await.unwrap());
    let change = db::claim_role(&pool).await.unwrap().unwrap();
    assert_eq!(
        (change.discord, change.path.as_deref()),
        (42, Some("inference"))
    );
    assert!(db::claim_role(&pool).await.unwrap().is_none());
    db::role_changed(&pool, &change).await.unwrap();
    db::set_path(&pool, user, None).await.unwrap();
    let change = db::claim_role(&pool).await.unwrap().unwrap();
    assert_eq!(
        (change.path, change.old.as_deref()),
        (None, Some("inference"))
    );
}
