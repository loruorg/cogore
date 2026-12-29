use super::*;

#[tokio::test]
async fn ranked_isolation_keeps_the_trusted_rule_when_the_player_removes_it() {
    use cogore_content::{BoardSnapshot, BuiltLevel, LevelSpec, ParValues, PropertyValue};
    let manifest = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let mut pack = (*cogore_api::content::load(std::path::Path::new(&manifest)).unwrap()).clone();
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/scale/scale-20.json"
    ))
    .unwrap();
    let board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/scale/scale-20.ref.json"
    ))
    .unwrap();
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&level.price_table].clone(),
    );
    let mut input = cogore_sim::SimInput {
        seed: level.seed,
        level,
        board,
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
        options: cogore_sim::SimOptions {
            visual: false,
            timeline: false,
            ..Default::default()
        },
    };
    let reference = simulator.run(&input).unwrap().report;
    assert!(reference.pass, "{reference:?}");
    let par = ParValues {
        cost_usd_month: reference.cost_usd_month,
        p99_ms: reference.p99_ms,
        parts: reference.parts,
    };
    input.par = Some(par.clone());
    pack.levels.insert(
        input.level.id.clone(),
        BuiltLevel {
            spec: input.level.clone(),
            par,
            boards: BTreeMap::new(),
        },
    );
    let file =
        std::env::temp_dir().join(format!("cogore-isolation-policy-{}.json", Uuid::now_v7()));
    write_single_file_pack(&file, &pack);
    let f = Fixture::with_config(vec![(
        "CONTENT_PACK_PATH".into(),
        file.display().to_string(),
    )])
    .await;
    let cookie = f.signin("isolation-policy@example.test").await;
    let worker = input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "batch-workers")
        .unwrap();
    for (key, value) in [("vcpu", 2.0), ("workerPool", 64.0)] {
        worker
            .props
            .insert(key.into(), PropertyValue::Number(value));
    }
    let links = input.board.connections.clone();
    for link in &mut input.board.connections {
        link.to.node = "shared".into();
    }
    for mut link in links {
        link.id = format!("{}-extra", link.id);
        link.to.node = "batch-workers".into();
        input.board.connections.push(link);
    }
    let trusted = simulator.run(&input).unwrap().report;
    assert!(trusted.targets.iter().all(|target| target.pass));
    let failed: Vec<_> = trusted.limits.iter().filter(|limit| !limit.pass).collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].text_key, "sim.limit.workerIsolation");
    input.level.isolation_rules.clear();
    let claim = simulator.run(&input).unwrap().report;
    assert!(claim.pass);
    let body = json!({"levelRef":"scale-20","board":input.board,"seed":input.seed.to_string(),"mode":"ranked","clientReport":claim,"durationMs":12000,"hintTier":0,"checkpoints":[]});
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let stored: Value = sqlx::query_scalar("SELECT report FROM runs WHERE level_ref='scale-20'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(stored["pass"], false);
    assert!(stored.to_string().contains("sim.limit.workerIsolation"));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM verified_level_bests")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        0
    );
    f.close().await;
    std::fs::remove_file(file).unwrap();
}
#[tokio::test]
async fn b2_proxy_ip_limits_use_only_explicit_trusted_peers() {
    for trusted in [true, false] {
        let f = Fixture::with_config(vec![(
            "TRUSTED_PROXY_CIDRS".into(),
            if trusted { "127.0.0.1/32" } else { "" }.into(),
        )])
        .await;
        for index in 0..11 {
            let response=f.request("POST","/v1/auth/email/start",None).header("cf-connecting-ip",format!("192.0.2.{}",index+1)).json(&json!({"email":format!("unique-{index}@example.test"),"locale":"en","turnstile":"fixture-proof"})).send().await.unwrap();
            assert_eq!(
                response.status().as_u16(),
                if trusted || index < 10 { 202 } else { 429 }
            );
        }
        if trusted {
            for index in 0..11 {
                let response=f.request("POST","/v1/auth/email/start",None).header("cf-connecting-ip","198.51.100.250").json(&json!({"email":format!("shared-{index}@example.test"),"locale":"en","turnstile":"fixture-proof"})).send().await.unwrap();
                assert_eq!(
                    response.status().as_u16(),
                    if index < 10 { 202 } else { 429 }
                );
            }
            let hashes: Vec<Vec<u8>> = sqlx::query_scalar("SELECT ip_hash FROM email_codes")
                .fetch_all(&f.pool)
                .await
                .unwrap();
            assert!(hashes.contains(&f.state.auth.as_ref().unwrap().ip_hash("192.0.2.1")));
        }
        let duplicate=f.request("POST","/v1/auth/email/start",None).header("cf-connecting-ip","192.0.2.4").header("cf-connecting-ip","192.0.2.5").json(&json!({"email":"duplicate@example.test","locale":"en","turnstile":"fixture-proof"})).send().await.unwrap();
        assert_eq!(duplicate.status(), 400);
        f.close().await;
    }
}
#[tokio::test]
async fn b2_contract_migrations_upgrade_old_rows_without_losing_seed_bits() {
    let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let admin = cogore_db::connect(&database_url).await.unwrap();
    let name = format!("cogore_b2_upgrade_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let pool = cogore_db::connect(&format!(
        "{}/{}",
        database_url.rsplit_once('/').unwrap().0,
        name
    ))
    .await
    .unwrap();
    let prefix = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            cogore_db::MIGRATOR
                .iter()
                .filter(|m| m.version <= 202610030013)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    prefix.run(&pool).await.unwrap();
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at)VALUES($1,'old-account',now())")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO recovery_codes(id,user_id,code_hash)VALUES($1,$2,'old-argon2-hash')")
        .bind(Uuid::now_v7())
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO shares(id,kind,ref_id,created_at)VALUES('OldShare0001','board','old',now())",
    )
    .execute(&pool)
    .await
    .unwrap();
    cogore_db::migrate(&pool).await.unwrap();
    let legacy: (Option<Vec<u8>>, Option<time::OffsetDateTime>) =
        sqlx::query_as("SELECT lookup_mac,used_at FROM recovery_codes WHERE user_id=$1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(legacy, (None, None));
    let public: bool = sqlx::query_scalar("SELECT public FROM shares WHERE id='OldShare0001'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!public);
    for (id, seed) in [
        ("SeedZero0000", "0"),
        ("SeedMax00000", "18446744073709551615"),
    ] {
        sqlx::query(
            "INSERT INTO shares(id,kind,ref_id,seed,created_at)VALUES($1,'daily','test',$2,now())",
        )
        .bind(id)
        .bind(seed)
        .execute(&pool)
        .await
        .unwrap();
        let saved: String = sqlx::query_scalar("SELECT seed FROM shares WHERE id=$1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(saved, seed);
    }
    for invalid in ["18446744073709551616", "-1", "01"] {
        assert!(
            sqlx::query("UPDATE shares SET seed=$1 WHERE id='SeedZero0000'")
                .bind(invalid)
                .execute(&pool)
                .await
                .is_err()
        )
    }
    assert!(sqlx::query("INSERT INTO pending_mfa(token_hash,user_id,expires_at,device_label,ip_hash,attempts)VALUES($1,$2,now(),'test',$1,6)").bind(vec![1_u8;32]).bind(user).execute(&pool).await.is_err());
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
}
#[tokio::test]
async fn b2_contract_safe_methods_and_new_handler_auth() {
    let f = Fixture::new().await;
    let robots = f
        .client
        .get(format!("{}/robots.txt", f.base))
        .send()
        .await
        .unwrap();
    assert_eq!(robots.status(), 200);
    assert_eq!(robots.text().await.unwrap(), "User-agent: *\nDisallow: /\n");
    assert_eq!(
        f.request("GET", "/v1/auth/recovery/status", None)
            .send()
            .await
            .unwrap()
            .status(),
        405
    );
    for path in [
        "/v1/auth/email/link/preview",
        "/v1/auth/recovery/finish/start",
        "/v1/me/recovery/cancel",
    ] {
        assert_eq!(
            f.request("POST", path, None)
                .json(&json!({}))
                .send()
                .await
                .unwrap()
                .status(),
            if path == "/v1/me/recovery/cancel" {
                401
            } else {
                400
            }
        );
        assert_eq!(
            f.client
                .post(format!("{}{path}", f.base))
                .json(&json!({}))
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
    }
    f.close().await;
}

#[tokio::test]
async fn ranked_runs_apply_the_trusted_tune_policy_to_unlisted_properties() {
    let manifest = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let mut pack = (*cogore_api::content::load(std::path::Path::new(&manifest)).unwrap()).clone();
    let board: cogore_content::BoardSnapshot = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    let built = pack.levels.get_mut("signal-01").unwrap();
    built.spec.level_type = cogore_content::LevelType::Tune;
    built.spec.given = board.clone();
    built.spec.tune_controls = Some(cogore_content::TuneControls::default());
    built.spec.limits.max_parts = Some(1);
    let built = built.clone();
    cogore_content::validate_tune_controls(&built.spec, &pack.catalog).unwrap();
    let file = std::env::temp_dir().join(format!("cogore-tune-policy-{}.json", Uuid::now_v7()));
    write_single_file_pack(&file, &pack);
    let f = Fixture::with_config(vec![(
        "CONTENT_PACK_PATH".into(),
        file.display().to_string(),
    )])
    .await;
    let cookie = f.signin("tune-policy@example.test").await;
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let mut input = cogore_sim::SimInput {
        level: built.spec.clone(),
        board,
        seed: built.spec.seed,
        options: cogore_sim::SimOptions {
            timeline: false,
            visual: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(built.par),
    };
    let report = simulator.run(&input).unwrap().report;
    assert!(
        report.pass,
        "The fixed trusted design must pass: {report:?}"
    );
    let request = |input: &cogore_sim::SimInput, report: &cogore_sim::TestReport| {
        json!({"levelRef":"signal-01","board":input.board,"seed":input.seed.to_string(),
            "mode":"ranked","clientReport":report,"durationMs":12000,"hintTier":0,"checkpoints":[]})
    };
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&request(&input, &report))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let database = input
        .board
        .parts
        .iter_mut()
        .find(|part| part.part_type == "db.postgres")
        .unwrap();
    database
        .props
        .insert("vcpu".into(), cogore_content::PropertyValue::Number(0.75));
    // A player can compute a passing claim after removing the rule locally.
    input.level.tune_controls = None;
    let forged = simulator.run(&input).unwrap().report;
    assert!(forged.pass);
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&request(&input, &forged))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let stored: Value = sqlx::query_scalar(
        "SELECT report FROM runs WHERE NOT verified ORDER BY created_at DESC LIMIT 1",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(stored.to_string().contains("sim.limit.tuneControls"));
    assert_eq!(stored["pass"], false);
    let ranked: i64 = sqlx::query_scalar("SELECT count(*) FROM verified_level_bests")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(ranked, 1, "Only the trusted fixed design can rank");
    f.close().await;
    std::fs::remove_file(file).unwrap();
}
