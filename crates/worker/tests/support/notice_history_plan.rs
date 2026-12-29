//! Isolated generic-plan check for the exact bounded key query in migration030.
//! The fixture creates old scalar rows before applying the actual SQLx migrator.
use super::notice_history::{account, locked};
use super::*;
use cogore_db::notice_history;

fn check_nodes(value: &serde_json::Value, indexes: &mut Vec<String>) {
    if let Some(object) = value.as_object() {
        if let Some(rows) = object
            .get("Actual Rows")
            .and_then(serde_json::Value::as_u64)
        {
            assert!(rows <= 512, "unbounded plan node: {object:?}");
        }
        if let Some(rows) = object
            .get("Rows Removed by Filter")
            .and_then(serde_json::Value::as_u64)
        {
            assert!(
                rows <= 256,
                "late cursor scanned earlier history: {object:?}"
            );
        }
        if let Some(index) = object.get("Index Name").and_then(serde_json::Value::as_str) {
            indexes.push(index.into());
        }
        for child in object.values() {
            check_nodes(child, indexes);
        }
    } else if let Some(array) = value.as_array() {
        for child in array {
            check_nodes(child, indexes);
        }
    }
}
#[tokio::test]
async fn late_cursor_generic_plan_bounds_both_owner_indexes_before_union() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let owner = account(&f).await;
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) SELECT lpad(to_hex(n),32,'0')::uuid,$1,'signal-01','practice','old-history','{}','1','1.0.0','old-pack','null','null',0,false,1,$2 FROM generate_series(1,10000) n")
        .bind(owner).bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    // Use real guarded writes to create baseline origins, in legal64-row groups.
    for first in (1u128..=5000).step_by(64) {
        let ids = (first..(first + 64).min(5001))
            .map(Uuid::from_u128)
            .collect::<Vec<_>>();
        let mut tx = locked(&f, &[owner]).await;
        sqlx::query("UPDATE runs SET verified=true WHERE id=ANY($1)")
            .bind(&ids)
            .execute(&mut *tx)
            .await
            .unwrap();
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    sqlx::query("ANALYZE runs")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    sqlx::query("ANALYZE notice_run_origins")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let mut tx = locked(&f, &[owner]).await;
    notice_history::bounds(&mut tx).await.unwrap();
    sqlx::query("SET LOCAL plan_cache_mode='force_generic_plan'")
        .execute(&mut *tx)
        .await
        .unwrap();
    let definition:String=sqlx::query_scalar("SELECT pg_get_functiondef('notice_history_page(uuid,bigint,uuid,text,text)'::regprocedure)")
        .fetch_one(&mut *tx).await.unwrap();
    // Use the real function's key query, so a later SQL edit cannot leave this
    // test measuring a separate, faster query copied into the test source.
    let keys = definition
        .split("RETURN QUERY WITH keys AS (")
        .nth(1)
        .unwrap()
        .split(")\n    SELECT k.key,")
        .next()
        .unwrap();
    let keys = keys.replace("after_run", "$2").replace("owner", "$1");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "PREPARE notice_keys(uuid,uuid) AS WITH keys AS ({keys}) SELECT key FROM keys ORDER BY key"
    )))
    .execute(&mut *tx)
    .await
    .unwrap();
    let after = Uuid::from_u128(8000);
    let plan: serde_json::Value = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) EXECUTE notice_keys('{owner}'::uuid,'{after}'::uuid)"
    )))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let mut indexes = vec![];
    check_nodes(&plan, &mut indexes);
    assert!(
        indexes
            .iter()
            .any(|name| name == "runs_notice_history_owner"),
        "{plan}"
    );
    assert!(
        indexes
            .iter()
            .any(|name| name == "notice_run_origins_owner"),
        "{plan}"
    );
    assert_eq!(plan[0]["Plan"]["Actual Rows"], 256);
    eprintln!("NOTICE_HISTORY_GENERIC_PLAN={plan}");
    sqlx::query("DEALLOCATE notice_keys")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    f.close().await;
}
