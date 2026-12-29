//! Real raw-page and query-plan bounds. No plan is saved without execution.
use super::friend_digest::Case;
use super::*;
use cogore_db::notice_history::digest;
fn plan_count(plan: &serde_json::Value, key: &str, optional: bool) -> u64 {
    let Some(value) = plan.get(key) else {
        assert!(optional, "Missing executed plan field: {key}");
        return 0;
    };
    let value = value.as_f64().expect("Executed plan count must be numeric");
    assert!(value.is_finite() && value >= 0.0 && value < u64::MAX as f64);
    // PostgreSQL can report an average per loop. Round up to avoid an undercount.
    value.ceil() as u64
}
fn examined(plan: &serde_json::Value) -> u64 {
    let own = if plan.get("Relation Name").is_some() {
        (plan_count(plan, "Actual Rows", false)
            + plan_count(plan, "Rows Removed by Filter", true)
            + plan_count(plan, "Rows Removed by Index Recheck", true))
        .checked_mul(plan_count(plan, "Actual Loops", false))
        .expect("Executed plan work overflow")
    } else {
        0
    };
    own + plan["Plans"]
        .as_array()
        .map_or(0, |plans| plans.iter().map(examined).sum())
}
#[test]
fn executed_plan_counts_include_decimal_rows_filters_and_all_loops() {
    let plan = json!({"Node Type":"Nested Loop","Plans":[
        {"Relation Name":"parent","Actual Rows":64.0,"Actual Loops":2.0},
        {"Relation Name":"child","Actual Rows":1.5,"Actual Loops":3,
         "Rows Removed by Filter":2.0,"Rows Removed by Index Recheck":1}
    ]});
    assert_eq!(examined(&plan), 143);
    assert!(
        std::panic::catch_unwind(|| examined(&json!({
            "Relation Name":"parent","Actual Loops":1
        })))
        .is_err()
    );
}
fn checked_cleanup_sql(sql: &str) -> sqlx::AssertSqlSafe<String> {
    let source = include_str!("../../../db/src/notice_history/digest.rs");
    assert!(source.contains(sql), "Plan must use the exact cleanup SQL");
    sqlx::AssertSqlSafe(format!("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) {sql}"))
}
fn bound(plan: &serde_json::Value, max: u64, label: &str) {
    let actual = examined(&plan[0]["Plan"]);
    assert!(
        actual <= max,
        "{label} examined {actual}, above {max}: {plan}"
    );
    eprintln!("Digest bounded plan {label}: {plan}");
}
#[tokio::test]
async fn weekly_cleanup_reads_sixty_five_and_removes_at_most_sixty_four_parents() {
    let c = Case::new().await;
    let saved = c.seal().await;
    sqlx::query("INSERT INTO friend_digest_attempts(user_id,week_start,generation,prepared_at,state,authority_hash) SELECT $1,$2::date-(n+100)*7,0,($2::date-(n+99)*7+TIME '09:00') AT TIME ZONE 'UTC','pending',$3 FROM generate_series(1,65) n")
        .bind(c.owner).bind(c.week.date()).bind(c.authority.as_slice()).execute(&c.data.f.worker.pool).await.unwrap();
    let page = digest::cleanup_page(&mut c.data.f.worker.pool.acquire().await.unwrap(), None)
        .await
        .unwrap();
    assert_eq!(page.len(), 64);
    assert!(page.after().is_some());
    let mut tx = super::notice_history::locked(&c.data.f, &page.accounts()).await;
    assert_eq!(
        digest::cleanup_weeks(
            &mut tx,
            &page,
            digest::CleanupSweep::checked(c.data.f.clock.now().date(), c.data.f.clock.now())
                .unwrap(),
            c.lease,
            &|| c.data.f.clock.now()
        )
        .await
        .unwrap(),
        64
    );
    tx.commit().await.unwrap();
    let next = digest::cleanup_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        page.after(),
    )
    .await
    .unwrap();
    assert_eq!(next.len(), 2);
    assert!(next.after().is_none());
    let mut tx = super::notice_history::locked(&c.data.f, &next.accounts()).await;
    assert_eq!(
        digest::cleanup_weeks(
            &mut tx,
            &next,
            digest::CleanupSweep::checked(c.data.f.clock.now().date(), c.data.f.clock.now())
                .unwrap(),
            c.lease,
            &|| c.data.f.clock.now()
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    assert!(digest::same_selection(&saved, &c.saved().await));
    assert_eq!(c.attempt().await.state(), digest::State::Pending);
    c.close().await;
}
#[tokio::test]
async fn hint_saved_owner_and_cleanup_queries_have_executed_row_bounds() {
    let c = Case::new().await;
    let saved = c.seal().await;
    sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) SELECT $1,'friendDigest',$2::date-10000+n,0,$3,'skipped' FROM generate_series(0,9999) n ON CONFLICT DO NOTHING")
        .bind(c.owner).bind(c.week.date()).bind(c.data.f.clock.now()).execute(&c.data.f.worker.pool).await.unwrap();
    sqlx::query("INSERT INTO friend_digest_attempts(user_id,week_start,generation,prepared_at,state,authority_hash) SELECT $1,$2::date-(n+100)*7,0,($2::date-(n+99)*7+TIME '09:00') AT TIME ZONE 'UTC','pending',$3 FROM generate_series(1,10000) n")
        .bind(c.owner).bind(c.week.date()).bind(c.authority.as_slice()).execute(&c.data.f.worker.pool).await.unwrap();
    for table in [
        "notice_record_batches",
        "notice_record_refs",
        "friend_digest_attempts",
        "friend_digest_selection",
        "users",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!("ANALYZE {table}")))
            .execute(&c.data.f.worker.pool)
            .await
            .unwrap();
    }
    let mut tx = c.data.f.worker.pool.begin().await.unwrap();
    cogore_db::notice_history::bounds(&mut tx).await.unwrap();
    sqlx::query("SET LOCAL plan_cache_mode='force_generic_plan'")
        .execute(&mut *tx)
        .await
        .unwrap();
    for bucket in c.week.dates() {
        let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT generation,state FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest' AND bucket=$2")
            .bind(c.owner).bind(bucket).fetch_one(&mut *tx).await.unwrap();
        bound(&plan, 1, "daily-key");
        let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT * FROM notice_record_refs WHERE user_id=$1 AND purpose='friendDigest' AND bucket=$2 ORDER BY slot LIMIT 3")
            .bind(c.owner).bind(bucket).fetch_one(&mut *tx).await.unwrap();
        bound(&plan, 3, "daily-refs");
    }
    let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT * FROM friend_digest_selection WHERE user_id=$1 AND week_start=$2 ORDER BY slot LIMIT 3")
        .bind(c.owner).bind(c.week.date()).fetch_one(&mut *tx).await.unwrap();
    bound(&plan, 3, "saved-selection");
    let plan: serde_json::Value = sqlx::query_scalar(
        "EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT id FROM users ORDER BY id LIMIT 65",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    bound(&plan, 65, "raw-owners");
    let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT user_id,week_start FROM friend_digest_attempts ORDER BY user_id,week_start LIMIT 65").fetch_one(&mut *tx).await.unwrap();
    bound(&plan, 65, "raw-cleanup");
    let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT user_id,week_start FROM friend_digest_attempts WHERE (user_id,week_start)>($1,$2) ORDER BY user_id,week_start LIMIT 65")
        .bind(c.owner).bind(c.week.date()-Duration::weeks(5000)).fetch_one(&mut *tx).await.unwrap();
    bound(&plan, 65, "cleanup-cursor");
    tx.rollback().await.unwrap();
    assert!(digest::same_selection(&saved, &c.saved().await));
    c.close().await;
}
#[tokio::test]
async fn an_old_cleanup_sweep_cannot_gain_new_weeks_after_a_clock_advance() {
    let c = Case::new().await;
    let saved = c.seal().await;
    let at = c.data.f.clock.now();
    let sweep = digest::CleanupSweep::checked(at.date(), at).unwrap();
    assert!(digest::CleanupSweep::checked(at.date() + Duration::days(1), at).is_err());
    assert_eq!(
        sweep.cutoff(at + Duration::days(200)).unwrap(),
        at.date() - Duration::days(90)
    );
    c.data.f.clock.advance(200 * 86400);
    sqlx::query("UPDATE jobs SET locked_until=$2 WHERE id=$1")
        .bind(c.lease.id)
        .bind(c.data.f.clock.now() + Duration::hours(1))
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    let page = digest::cleanup_page(&mut c.data.f.worker.pool.acquire().await.unwrap(), None)
        .await
        .unwrap();
    let mut tx = super::notice_history::locked(&c.data.f, &page.accounts()).await;
    assert_eq!(
        digest::cleanup_weeks(&mut tx, &page, sweep, c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap(),
        0
    );
    tx.commit().await.unwrap();
    assert!(digest::same_selection(&saved, &c.saved().await));
    let fresh =
        digest::CleanupSweep::checked(c.data.f.clock.now().date(), c.data.f.clock.now()).unwrap();
    let mut tx = super::notice_history::locked(&c.data.f, &page.accounts()).await;
    assert_eq!(
        digest::cleanup_weeks(&mut tx, &page, fresh, c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    c.close().await;
}

async fn table_work(c: &mut sqlx::PgConnection) -> (i64, i64, i64) {
    sqlx::query_as("SELECT COALESCE(sum(seq_tup_read+idx_tup_fetch),0)::bigint,COALESCE(sum(n_tup_upd),0)::bigint,COALESCE(sum(n_tup_del),0)::bigint FROM pg_stat_xact_user_tables WHERE relname IN ('friend_digest_attempts','friend_digest_selection')").fetch_one(c).await.unwrap()
}
#[tokio::test]
async fn exact_weekly_cleanup_writes_have_dense_default_and_generic_work_bounds() {
    let c = Case::new().await;
    c.seal().await;
    sqlx::query("INSERT INTO friend_digest_attempts(user_id,week_start,generation,prepared_at,state,authority_hash) SELECT $1,$2::date-(n+100)*7,0,($2::date-(n+99)*7+TIME '09:00') AT TIME ZONE 'UTC','pending',$3 FROM generate_series(1,10000) n")
        .bind(c.owner).bind(c.week.date()).bind(c.authority.as_slice()).execute(&c.data.f.worker.pool).await.unwrap();
    for table in ["friend_digest_attempts", "friend_digest_selection"] {
        sqlx::query(sqlx::AssertSqlSafe(format!("ANALYZE {table}")))
            .execute(&c.data.f.worker.pool)
            .await
            .unwrap();
    }
    for generic in [false, true] {
        for offset in [0, 9900] {
            let mut tx = super::notice_history::locked(&c.data.f, &[c.owner]).await;
            sqlx::query(if generic {
                "SET LOCAL plan_cache_mode='force_generic_plan'"
            } else {
                "SET LOCAL plan_cache_mode='force_custom_plan'"
            })
            .execute(&mut *tx)
            .await
            .unwrap();
            let weeks:Vec<time::Date>=sqlx::query_scalar("SELECT week_start FROM friend_digest_attempts WHERE user_id=$1 ORDER BY week_start OFFSET $2 LIMIT 64").bind(c.owner).bind(offset).fetch_all(&mut *tx).await.unwrap();
            assert_eq!(weeks.len(), 64);
            let cutoff = c.data.f.clock.now().date() - Duration::days(90);
            let before = table_work(&mut tx).await;
            for week in &weeks {
                let plan:serde_json::Value=sqlx::query_scalar(checked_cleanup_sql("SELECT user_id FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 FOR UPDATE"))
                    .bind(c.owner).bind(week).fetch_one(&mut *tx).await.unwrap();
                bound(&plan, 1, "cleanup-parent-lock");
            }
            for week in &weeks {
                let plan:serde_json::Value=sqlx::query_scalar(checked_cleanup_sql("UPDATE friend_digest_attempts SET state=CASE WHEN state='pending' THEN 'skipped' ELSE 'uncertain' END WHERE user_id=$1 AND week_start=$2 AND week_start+7<=$3 AND state IN ('pending','started')"))
                    .bind(c.owner).bind(week).bind(cutoff).fetch_one(&mut *tx).await.unwrap();
                bound(&plan, 1, "cleanup-terminal-write");
                let plan:serde_json::Value=sqlx::query_scalar(checked_cleanup_sql("DELETE FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 AND week_start+7<=$3 AND state IN ('complete','skipped','uncertain')"))
                    .bind(c.owner).bind(week).bind(cutoff).fetch_one(&mut *tx).await.unwrap();
                bound(&plan, 1, "cleanup-parent-delete");
            }
            let after = table_work(&mut tx).await;
            assert!(
                after.0 - before.0 <= 512,
                "cleanup scanned too many rows: {before:?} -> {after:?}"
            );
            assert_eq!(after.1 - before.1, 64);
            assert_eq!(after.2 - before.2, 64);
            eprintln!(
                "Digest exact cleanup work generic={generic} offset={offset}: {before:?} -> {after:?}"
            );
            tx.rollback().await.unwrap();
            // Run the actual helper against the same dense early/late cohort.
            let mut tx = super::notice_history::locked(&c.data.f, &[c.owner]).await;
            sqlx::query(if generic {
                "SET LOCAL plan_cache_mode='force_generic_plan'"
            } else {
                "SET LOCAL plan_cache_mode='force_custom_plan'"
            })
            .execute(&mut *tx)
            .await
            .unwrap();
            let cursor = (offset != 0).then_some((c.owner, weeks[0] - Duration::days(7)));
            let page = digest::cleanup_page(&mut tx, cursor).await.unwrap();
            assert_eq!(page.len(), 64);
            let before = table_work(&mut tx).await;
            let sweep =
                digest::CleanupSweep::checked(c.data.f.clock.now().date(), c.data.f.clock.now())
                    .unwrap();
            assert_eq!(
                digest::cleanup_weeks(&mut tx, &page, sweep, c.lease, &|| c.data.f.clock.now())
                    .await
                    .unwrap(),
                64
            );
            let after = table_work(&mut tx).await;
            assert!(
                after.0 - before.0 <= 512,
                "Actual helper scanned too many rows: {before:?} -> {after:?}"
            );
            assert_eq!(after.1 - before.1, 64);
            assert_eq!(after.2 - before.2, 64);
            eprintln!(
                "Digest actual helper work generic={generic} offset={offset}: {before:?} -> {after:?}"
            );
            tx.rollback().await.unwrap();
        }
    }
    // Real child removal uses the checked helper, not a copied DELETE.
    c.data.f.clock.advance(200 * 86400);
    sqlx::query("UPDATE jobs SET locked_until=$2 WHERE id=$1")
        .bind(c.lease.id)
        .bind(c.data.f.clock.now() + Duration::hours(1))
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    let page = digest::cleanup_page(
        &mut c.data.f.worker.pool.acquire().await.unwrap(),
        Some((c.owner, c.week.date() - Duration::days(1))),
    )
    .await
    .unwrap();
    assert_eq!(page.len(), 1);
    let mut tx = super::notice_history::locked(&c.data.f, &page.accounts()).await;
    let before = table_work(&mut tx).await;
    let sweep =
        digest::CleanupSweep::checked(c.data.f.clock.now().date(), c.data.f.clock.now()).unwrap();
    assert_eq!(
        digest::cleanup_weeks(&mut tx, &page, sweep, c.lease, &|| c.data.f.clock.now())
            .await
            .unwrap(),
        1
    );
    let after = table_work(&mut tx).await;
    assert_eq!(
        after.2 - before.2,
        2,
        "one parent and its one real selected child"
    );
    assert!(after.0 - before.0 <= 32);
    tx.rollback().await.unwrap();
    c.close().await;
}
