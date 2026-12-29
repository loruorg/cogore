//! UTC idle duration across local clock changes and the actual migration boundary.
use super::*;

fn instant(raw: &str) -> OffsetDateTime {
    OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339).unwrap()
}

#[tokio::test]
async fn pre_policy_native_history_and_new_accounts_keep_exact_utc_idle_boundaries() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let pack = super::super::leaderboards::PackFile::new("idle-prior-native");
    let level = &pack.pack.levels["signal-01"];
    let board: cogore_content::BoardSnapshot = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    let simulator = cogore_sim::Simulator::new(
        pack.pack.catalog.clone(),
        pack.pack.protocols.clone(),
        pack.pack.network.clone(),
        pack.pack.prices[&level.spec.price_table].clone(),
    );
    let input = cogore_sim::SimInput {
        level: level.spec.clone(),
        board,
        seed: level.spec.seed,
        options: cogore_sim::SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(level.par.clone()),
    };
    let report = simulator.run(&input).unwrap().report;
    assert!(report.pass && simulator.verify(&input, &report).unwrap().accepted);
    let anchors = [
        "2025-03-16T02:00:00Z",
        "2025-10-19T07:00:00Z",
        "2025-06-17T00:00:00Z",
    ];
    let zones = ["UTC", "Europe/Berlin", "America/New_York", "Asia/Kathmandu"];
    let mut cases = vec![];
    for raw in anchors {
        let anchor = instant(raw);
        for zone in zones {
            for with_history in [false, true] {
                let owner = account(
                    &f,
                    if with_history {
                        anchor - Duration::days(30)
                    } else {
                        anchor
                    },
                    true,
                )
                .await;
                sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{timezone}',$2) WHERE id=$1")
                    .bind(owner)
                    .bind(json!(zone))
                    .execute(&f.worker.pool)
                    .await
                    .unwrap();
                let prior = if with_history {
                    let id = Uuid::now_v7();
                    // This real native result is prior state written before migration030.
                    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','prior-native',$3,$4,$5,$6,$7,$7,$8,true,1000,$9)")
                        .bind(id).bind(owner).bind(json!(input.board)).bind(level.spec.seed.to_string()).bind(&pack.pack.sim_version).bind(&pack.pack.content_version).bind(json!(report)).bind(report.composite_score as i32).bind(anchor).execute(&f.worker.pool).await.unwrap();
                    Some(id)
                } else {
                    None
                };
                cases.push((owner, anchor, prior, zone));
            }
        }
    }
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    for raw in anchors {
        let anchor = instant(raw) + Duration::days(730);
        for zone in zones {
            let owner = account(&f, anchor, true).await;
            sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{timezone}',$2) WHERE id=$1")
                .bind(owner)
                .bind(json!(zone))
                .execute(&f.worker.pool)
                .await
                .unwrap();
            cases.push((owner, anchor, None, zone));
        }
    }
    let mut changed_local_duration = false;
    for (owner, anchor, prior, zone) in cases {
        let boundary = anchor + Duration::hours(336);
        let local_hours:f64=sqlx::query_scalar("SELECT (EXTRACT(EPOCH FROM (($1::timestamptz AT TIME ZONE $3)-($2::timestamptz AT TIME ZONE $3)))/3600)::float8")
            .bind(boundary).bind(anchor).bind(zone).fetch_one(&f.worker.pool).await.unwrap();
        changed_local_duration |= local_hours != 336.0;
        let before = refresh(&f, owner, boundary - Duration::microseconds(1)).await;
        assert!(!before.idle, "{zone} {anchor}");
        assert_eq!(
            before.activity,
            notice_delivery::Activity {
                at: anchor,
                run: prior
            }
        );
        assert_eq!(count(&f, owner).await, 0);
        for at in [boundary, boundary + Duration::microseconds(1)] {
            let state = refresh(&f, owner, at).await;
            assert!(state.idle, "{zone} {anchor}");
            assert_eq!(state.activity, before.activity);
            assert_eq!(state.epoch, 1);
            assert_eq!(count(&f, owner).await, 1);
        }
        // Changing the display timezone never changes the UTC anchor or epoch.
        sqlx::query("UPDATE users SET prefs=jsonb_set(prefs,'{timezone}','\"Pacific/Auckland\"') WHERE id=$1")
            .bind(owner).execute(&f.worker.pool).await.unwrap();
        assert_eq!(refresh(&f, owner, boundary).await.activity, before.activity);
        assert_eq!(count(&f, owner).await, 1);
    }
    assert!(
        changed_local_duration,
        "The matrix must cross a real DST change"
    );
    f.close().await;
}

#[tokio::test]
async fn frozen_boundary_after_a_real_account_wait_keeps_one_utc_pause() {
    let f = Fixture::new().await;
    let boundary = f.clock.now();
    let anchor = boundary - Duration::hours(336);
    let owner = account(&f, anchor, true).await;
    let mut guard = super::super::notice_history::locked(&f, &[owner]).await;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *guard)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE users SET prefs=jsonb_set(prefs,'{timezone}','\"America/New_York\"') WHERE id=$1",
    )
    .bind(owner)
    .execute(&mut *guard)
    .await
    .unwrap();
    let pool = f.worker.pool.clone();
    let clock = f.clock.clone();
    let waiting = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(owner)
            .execute(&mut *tx)
            .await
            .unwrap();
        let state = notice_delivery::refresh(&mut tx, owner, clock.now())
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();
        state
    });
    super::super::notice_retention_races::blocked(&f.worker.pool, blocker, "SELECT id FROM users")
        .await;
    assert_eq!(f.clock.now(), boundary);
    guard.commit().await.unwrap();
    let state = waiting.await.unwrap();
    assert_eq!(
        state,
        notice_delivery::IdleState {
            idle: true,
            epoch: 1,
            activity: notice_delivery::Activity {
                at: anchor,
                run: None
            }
        }
    );
    assert_eq!(refresh(&f, owner, boundary).await, state);
    assert_eq!(count(&f, owner).await, 1);
    f.close().await;
}
