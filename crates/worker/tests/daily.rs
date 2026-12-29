//! Daily pipeline tests use real local stores and the native simulator.
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_content::*;
use cogore_worker::{
    Worker,
    daily::{self, Candidate, Source},
};
use object_store::{ObjectStoreExt, path::Path};
use serde_json::{Value, json};
use sqlx::Row;
use std::{path::PathBuf, sync::Arc};
use uuid::Uuid;

#[path = "support/daily_provider.rs"]
mod daily_provider;
#[path = "support/reserve_qa.rs"]
mod reserve_qa;

fn source() -> Source {
    let path = std::env::var("CONTENT_PACK_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/web/public/packs/manifest.json")
        });
    let mut source = Source::load(&path).expect("A built, verified content pack is required");
    // Public packs do not contain solutions. This local test uses checked source fixtures.
    let folder =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/levels/signal");
    let built = source.core.levels.get_mut("signal-01").unwrap();
    for reference in [&built.spec.reference, &built.spec.naive] {
        let board: BoardSnapshot =
            serde_json::from_slice(&std::fs::read(folder.join(&reference.board)).unwrap()).unwrap();
        built.boards.insert(reference.board.clone(), board);
    }
    source
}
fn candidate(source: &Source) -> Candidate {
    let built = source
        .core
        .levels
        .get("signal-01")
        .expect("The fixture uses the real Signal 01 level");
    Candidate {
        level: built.spec.clone(),
        reference_board: built.boards[&built.spec.reference.board].clone(),
        naive_board: built.boards[&built.spec.naive.board].clone(),
        text: source.english.levels["signal-01"].clone(),
        reference_checkpoints: vec![],
        naive_checkpoints: vec![],
    }
}

#[test]
fn real_reserve_pool_has_thirty_native_proofs_and_all_committed_texts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut source = source();
    source.load_private(&root).unwrap();
    assert_eq!(source.reserve_candidates.len(), 30);
    assert_eq!(source.core.daily_reserve.len(), 30);
    assert_eq!(source.reserve_texts.len(), 30);
    for (id, texts) in &source.reserve_texts {
        assert_eq!(texts.len(), Locale::ALL.len(), "{id}");
        for locale in Locale::ALL {
            let locale_id = serde_json::to_value(locale).unwrap();
            let path = root.join(format!(
                "packages/content/text/{}/daily-reserve/{id}.json",
                locale_id.as_str().unwrap()
            ));
            let committed: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!(json!(texts[&locale]), committed, "{id}/{locale:?}");
        }
    }
}
#[test]
fn private_daily_source_rejects_changed_network_protocol_or_price_data() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for changed in 0..3 {
        let mut source = source();
        match changed {
            0 => source.core.network.same_host_ms += 1.0,
            1 => source.core.protocols.protocols[0].cpu_factor += 0.5,
            _ => {
                source
                    .core
                    .prices
                    .values_mut()
                    .next()
                    .unwrap()
                    .items
                    .values_mut()
                    .next()
                    .unwrap()
                    .usd += 1.0
            }
        }
        assert!(matches!(
            source.load_private(&root),
            Err(daily::DailyError::Invalid(
                "private simulation resources differ from pack"
            ))
        ));
        assert!(source.reserve_candidates.is_empty());
        assert!(source.reserve_texts.is_empty());
    }
}

#[test]
fn native_daily_checks_use_real_reports_and_reject_passing_naive_board() {
    let source = source();
    let input = candidate(&source);
    let validated = daily::validate(&source, input.clone()).unwrap();
    assert!(validated.mutations_failed >= 6);
    assert!(validated.built.par.cost_usd_month > 0.);
    assert_eq!(validated.reference_hash.len(), 64);
    let mut invalid = input.clone();
    invalid.naive_board = invalid.reference_board.clone();
    assert!(matches!(
        daily::validate(&source, invalid),
        Err(daily::DailyError::Invalid("naive board passes"))
    ));
    let mut invalid = input;
    invalid.text.title = "x".repeat(41);
    assert!(daily::validate(&source, invalid).is_err());
}

#[test]
fn daily_third_star_keeps_its_objective_and_does_not_repeat_cost() {
    let source = source();
    let input = candidate(&source);
    let expected = serde_json::to_value(&input.level.stars.third).unwrap();
    let valid = daily::validate(&source, input.clone()).unwrap();
    assert_eq!(
        serde_json::to_value(&valid.built.spec.stars.third).unwrap(),
        expected
    );
    let simulator = cogore_sim::Simulator::new(
        source.core.catalog.clone(),
        source.core.protocols.clone(),
        source.core.network.clone(),
        source.core.prices[&valid.built.spec.price_table].clone(),
    );
    let run = |par| {
        simulator
            .run(&cogore_sim::SimInput {
                level: valid.built.spec.clone(),
                board: valid.built.boards[&valid.built.spec.reference.board].clone(),
                seed: valid.built.spec.seed,
                answer: None,
                checkpoints: vec![],
                lab: None,
                par: Some(par),
                options: cogore_sim::SimOptions {
                    visual: false,
                    timeline: false,
                    sandbox: false,
                    ..Default::default()
                },
            })
            .unwrap()
    };
    let within = run(valid.built.par.clone());
    assert!(within.report.pass);
    assert_eq!(within.report.stars, 3);
    let mut lower_latency_par = valid.built.par.clone();
    lower_latency_par.cost_usd_month *= 1.1;
    lower_latency_par.p99_ms *= 0.5;
    let over = run(lower_latency_par);
    assert!(over.report.pass);
    assert_eq!(over.report.stars, 2);
    let mut cost = input;
    cost.level.stars.third = StarObjective {
        metric: Metric::Cost,
        class: None,
        min: None,
        max: Some(ParBound::Par(Par::Par)),
    };
    let corrected = daily::validate(&source, cost).unwrap();
    assert_eq!(corrected.built.spec.stars.third.metric, Metric::P99);
}
struct Fixture {
    worker: Worker,
    admin: sqlx::PgPool,
    database: String,
    clock: Arc<ManualClock>,
    store: object_store::aws::AmazonS3,
    directory: PathBuf,
}
impl Fixture {
    async fn new() -> Self {
        Self::with_config(vec![]).await
    }
    async fn with_config(extra: Vec<(String, String)>) -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let admin = cogore_db::connect(&url)
            .await
            .expect("Real PostgreSQL is required");
        let database = format!("cogore_daily_test_{}", Uuid::now_v7().simple());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let pool = cogore_db::connect(&format!("{}/{}", url.rsplit_once('/').unwrap().0, database))
            .await
            .unwrap();
        cogore_db::migrate(&pool).await.unwrap();
        let mut source = source();
        let built = source.core.levels["signal-01"].clone();
        let english = source.english.levels["signal-01"].clone();
        // Three local examples exercise the prompt shape. Their real simulation is unchanged.
        for index in 0..2 {
            let mut example = built.clone();
            example.spec.id = format!("fixture-example-{index}");
            source
                .english
                .levels
                .insert(example.spec.id.clone(), english.clone());
            source.core.levels.insert(example.spec.id.clone(), example);
        }
        // One real level is enough to test reserve dispatch. This is not the production pool.
        source
            .core
            .daily_reserve
            .insert("fixture-reserve".into(), built);
        source
            .english
            .daily_reserve
            .insert("fixture-reserve".into(), english);
        let directory = std::env::temp_dir().join(&database);
        std::fs::create_dir(&directory).unwrap();
        let core = serde_json::to_vec(&source.core).unwrap();
        let english = serde_json::to_vec(&source.english).unwrap();
        std::fs::write(directory.join("core.json"), &core).unwrap();
        std::fs::write(directory.join("en.json"), &english).unwrap();
        let manifest = json!({"schema":1,"contentVersion":source.core.content_version,"simVersion":source.core.sim_version,"core":{"path":"core.json","sha256":sha256(&core),"bytes":core.len()},"locales":{"en":{"path":"en.json","sha256":sha256(&english),"bytes":english.len()}}});
        std::fs::write(
            directory.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        let config = Config::from_values(
            [
                ("APP_ENV".into(), "dev".into()),
                (
                    "REDIS_URL".into(),
                    std::env::var("TEST_REDIS_URL")
                        .unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
                ),
                ("REDIS_NAMESPACE".into(), database.clone()),
                (
                    "R2_ENDPOINT".into(),
                    std::env::var("TEST_S3_ENDPOINT").expect("TEST_S3_ENDPOINT is required"),
                ),
                (
                    "R2_ACCESS_KEY_ID".into(),
                    std::env::var("TEST_S3_ACCESS_KEY_ID")
                        .expect("TEST_S3_ACCESS_KEY_ID is required"),
                ),
                (
                    "R2_SECRET_ACCESS_KEY".into(),
                    std::env::var("TEST_S3_SECRET_ACCESS_KEY")
                        .expect("TEST_S3_SECRET_ACCESS_KEY is required"),
                ),
                (
                    "PUBLIC_CDN_URL".into(),
                    "http://localhost:59000/cogore-public".into(),
                ),
                (
                    "CONTENT_PACK_PATH".into(),
                    directory.join("manifest.json").to_string_lossy().into(),
                ),
            ]
            .into_iter()
            .chain(extra),
        )
        .unwrap();
        let clock = Arc::new(ManualClock::new(
            time::macros::datetime!(2026-10-03 22:00 UTC).unix_timestamp(),
        ));
        let worker = Worker::new(pool, clock.clone(), &config).unwrap();
        let store = cogore_common::storage::public(&config).unwrap().unwrap();
        Self {
            worker,
            admin,
            database,
            clock,
            store,
            directory,
        }
    }
    async fn enqueue(&self, kind: &str, date: time::Date) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,$2,$3,$4)")
            .bind(id)
            .bind(kind)
            .bind(json!({"date":date}))
            .bind(self.clock.now())
            .execute(&self.worker.pool)
            .await
            .unwrap();
        id
    }
    async fn close(self) {
        self.worker.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.database
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
        std::fs::remove_dir_all(self.directory).unwrap();
    }
}
#[tokio::test]
async fn daily_fallback_translation_render_publish_and_retries_use_real_stores() {
    let f = Fixture::new().await;
    let date = f.clock.now().date() + time::Duration::days(1);
    f.enqueue("daily.fallback", date).await;
    assert!(f.worker.run_once().await.unwrap());
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(status, "validated");
    assert!(f.worker.run_once().await.unwrap());
    let row = sqlx::query("SELECT status,source,texts,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "ready");
    assert_eq!(row.get::<String, _>("source"), "reserve");
    let texts: Value = row.get("texts");
    let meta: Value = row.get("gen_meta");
    assert_eq!(texts.as_object().unwrap().len(), 11);
    assert_eq!(meta["reviewLocales"].as_array().unwrap().len(), 10);
    assert_eq!(meta["reserveId"], "fixture-reserve");
    assert!(meta["validated"]["mutationsFailed"].as_u64().unwrap() >= 6);
    let urls = meta["packUrls"].as_object().unwrap();
    assert_eq!(urls.len(), 4);
    for (name, url) in urls {
        let key = url
            .as_str()
            .unwrap()
            .strip_prefix("http://localhost:59000/cogore-public/")
            .unwrap();
        let bytes = f
            .store
            .get(&Path::from(key))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert!(!bytes.is_empty());
        assert!(key.contains(&sha256(&bytes)));
        if name == "core" {
            let core: CorePack = serde_json::from_slice(&bytes).unwrap();
            assert!(core.levels["signal-01"].boards.is_empty());
            assert!(core.daily_reserve.is_empty());
        }
        if name == "og" {
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        }
    }
    let before = meta.clone();
    f.enqueue("daily.fallback", date).await;
    f.worker.run_once().await.unwrap();
    let after: Value = sqlx::query_scalar("SELECT gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    f.clock.advance(2 * 3600);
    f.enqueue("daily.publish", date).await;
    f.worker.run_once().await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(status, "published");
    let mut redis = redis::Client::open(
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
    )
    .unwrap()
    .get_multiplexed_async_connection()
    .await
    .unwrap();
    let cached: String = redis::cmd("GET")
        .arg(format!("{}:daily:today", f.database))
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(serde_json::from_str::<Value>(&cached).unwrap()["packUrls"]["core"].is_string());
    // Published output cannot be replaced by a later retry or fallback.
    f.enqueue("daily.fallback", date).await;
    f.worker.run_once().await.unwrap();
    let after: Value = sqlx::query_scalar("SELECT gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    f.close().await;
}

#[tokio::test]
async fn real_reserve_keeps_unapproved_locales_private_without_provider_calls() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::env::var("CONTENT_PACK_PATH").unwrap_or_else(|_| {
        root.join("apps/web/public/packs/manifest.json")
            .to_string_lossy()
            .into()
    });
    let f = Fixture::with_config(vec![
        ("CONTENT_PACK_PATH".into(), manifest),
        ("DAILY_SOURCE_PATH".into(), root.to_string_lossy().into()),
        (
            "GLOSSARY_PATH".into(),
            root.join("packages/i18n/glossary.json")
                .to_string_lossy()
                .into(),
        ),
        // Calls to this unused local endpoint would fail the proof and leave ledger rows.
        (
            "OPENROUTER_API_KEY".into(),
            "local-unused-reserve-fixture".into(),
        ),
        ("OPENROUTER_BASE_URL".into(), "http://127.0.0.1:9/v1".into()),
        (
            "JEV_BASE_URL".into(),
            "http://127.0.0.1:9/v1/systemone".into(),
        ),
        ("LLM_MODEL_GENERATE".into(), "fixture/generate".into()),
        ("LLM_MODEL_TRANSLATE".into(), "fixture/translate".into()),
    ])
    .await;
    let date = f.clock.now().date() + time::Duration::days(1);
    f.enqueue("daily.fallback", date).await;
    assert!(f.worker.run_once().await.unwrap());
    assert!(f.worker.run_once().await.unwrap());
    let row = sqlx::query("SELECT status,source,texts,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "ready");
    assert_eq!(row.get::<String, _>("source"), "reserve");
    let meta: Value = row.get("gen_meta");
    let texts: Value = row.get("texts");
    let id = meta["reserveId"].as_str().unwrap();
    assert!(id.starts_with("reserve-"));
    assert_eq!(meta["textSource"], "committed");
    assert_eq!(meta["translationQa"], "not_run");
    assert_eq!(meta["reviewLocales"].as_array().unwrap().len(), 10);
    assert_eq!(meta["translationProofs"], json!({}));
    assert_eq!(meta["translationStop"], Value::Null);
    assert_eq!(texts.as_object().unwrap().len(), 1);
    assert_eq!(meta["committedTexts"].as_object().unwrap().len(), 11);
    assert_eq!(meta["packUrls"].as_object().unwrap().len(), 4);
    for locale in [Locale::En] {
        let locale_id = serde_json::to_value(locale).unwrap();
        let locale_id = locale_id.as_str().unwrap();
        let committed: Value = serde_json::from_slice(
            &std::fs::read(root.join(format!(
                "packages/content/text/{locale_id}/daily-reserve/{id}.json"
            )))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(texts[locale_id], committed);
        let key = meta["packUrls"][locale_id]
            .as_str()
            .unwrap()
            .strip_prefix("http://localhost:59000/cogore-public/")
            .unwrap();
        let bytes = f
            .store
            .get(&Path::from(key))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let pack: LocalePack = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(pack.locale, locale);
        assert_eq!(json!(pack.levels[id]), committed);
    }
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_calls")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(calls, 0);
    f.clock.advance(2 * 3600);
    f.enqueue("daily.publish", date).await;
    assert!(f.worker.run_once().await.unwrap());
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(status, "published");
    f.close().await;
}
#[tokio::test]
async fn midnight_publish_uses_valid_english_reserve_and_records_operator_alert() {
    let f = Fixture::new().await;
    let date = f.clock.now().date() + time::Duration::days(1);
    // This job exists before midnight; no scheduler tick is needed at 00:00.
    f.worker.schedule_daily().await.unwrap();
    sqlx::query("DELETE FROM jobs WHERE kind<>'daily.publish' OR run_at<$1")
        .bind(date.midnight().assume_utc())
        .execute(&f.worker.pool)
        .await
        .unwrap();
    assert!(!f.worker.run_once().await.unwrap());
    let at = date.midnight().assume_utc() + time::Duration::seconds(1);
    f.clock
        .advance(at.unix_timestamp() - f.clock.unix_seconds());
    assert!(f.worker.run_once().await.unwrap());
    let row = sqlx::query("SELECT status,source,texts,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "published");
    assert_eq!(row.get::<String, _>("source"), "reserve");
    let texts: Value = row.get("texts");
    let meta: Value = row.get("gen_meta");
    assert_eq!(texts.as_object().unwrap().len(), 1);
    assert!(texts.get("en").is_some());
    assert_eq!(meta["emergencyReserve"], true);
    assert_eq!(meta["alert"]["kind"], "daily.reserve_published");
    assert_eq!(meta["alert"]["reviewRequired"], true);
    assert_eq!(meta["reviewLocales"].as_array().unwrap().len(), 10);
    assert_eq!(meta["reserveId"], "fixture-reserve");
    let assets = meta["packUrls"].as_object().unwrap();
    assert_eq!(assets.len(), 4); // core, English, given-board SVG, English OG.
    for value in assets.values() {
        let key = value
            .as_str()
            .unwrap()
            .strip_prefix("http://localhost:59000/cogore-public/")
            .unwrap();
        assert!(
            !f.store
                .get(&Path::from(key))
                .await
                .unwrap()
                .bytes()
                .await
                .unwrap()
                .is_empty()
        );
    }
    let before = meta.clone();
    f.enqueue("daily.publish", date).await;
    assert!(f.worker.run_once().await.unwrap());
    let after: Value = sqlx::query_scalar("SELECT gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_calls")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(calls, 0);
    f.close().await;
}

#[tokio::test]
async fn midnight_reserve_empty_and_exhausted_pools_fail_without_publication() {
    for empty in [true, false] {
        let f = Fixture::new().await;
        let date = f.clock.now().date() + time::Duration::days(1);
        if empty {
            let path = f.directory.join("core.json");
            let mut core: CorePack =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            core.daily_reserve.clear();
            let bytes = serde_json::to_vec(&core).unwrap();
            std::fs::write(path, &bytes).unwrap();
            let path = f.directory.join("manifest.json");
            let mut manifest: Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            manifest["core"]["sha256"] = json!(sha256(&bytes));
            manifest["core"]["bytes"] = json!(bytes.len());
            std::fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        } else {
            sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES(1,$1,'published','{}',$2,'reserve')")
                .bind(date-time::Duration::days(1)).bind(json!({"reserveId":"fixture-reserve"})).execute(&f.worker.pool).await.unwrap();
        }
        let at = date.midnight().assume_utc() + time::Duration::seconds(1);
        f.clock
            .advance(at.unix_timestamp() - f.clock.unix_seconds());
        f.enqueue("daily.publish", date).await;
        let job = f.worker.claim().await.unwrap().unwrap();
        let result = f.worker.dispatch(&job).await;
        assert!(
            matches!(&result, Err(cogore_worker::JobError::Daily(daily::DailyError::Invalid(reason)))
            if *reason == if empty { "reserve pool is empty" } else { "no unused reserve passes validation" })
        );
        f.worker.finish(&job, result).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM daily_levels WHERE date=$1")
                .bind(date)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap(),
            0
        );
        let row = sqlx::query("SELECT status,last_error FROM jobs WHERE id=$1")
            .bind(job.id)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        assert_eq!(row.get::<String, _>("status"), "pending");
        assert_eq!(
            row.get::<String, _>("last_error"),
            "Daily content unavailable"
        );
        f.close().await;
    }
}

#[tokio::test]
async fn midnight_duplicate_workers_wait_for_the_date_lock_and_keep_one_publication() {
    let f = Fixture::new().await;
    let date = f.clock.now().date() + time::Duration::days(1);
    let at = date.midnight().assume_utc() + time::Duration::seconds(1);
    f.clock
        .advance(at.unix_timestamp() - f.clock.unix_seconds());
    f.enqueue("daily.publish", date).await;
    f.enqueue("daily.publish", date).await;
    let first = f.worker.claim().await.unwrap().unwrap();
    let second = f.worker.claim().await.unwrap().unwrap();
    assert_ne!(first.id, second.id);
    let mut lock = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(81734,$1)")
        .bind(date.to_julian_day())
        .execute(&mut *lock)
        .await
        .unwrap();
    let worker = f.worker.clone();
    let a = tokio::spawn(async move {
        let result = worker.dispatch(&first).await;
        assert!(result.is_ok(), "{result:?}");
        worker.finish(&first, result).await.unwrap();
    });
    let worker = f.worker.clone();
    let b = tokio::spawn(async move {
        let result = worker.dispatch(&second).await;
        assert!(result.is_ok(), "{result:?}");
        worker.finish(&second, result).await.unwrap();
    });
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_locks WHERE locktype='advisory' AND classid=81734 AND objid=$1::integer::oid AND NOT granted")
                .bind(date.to_julian_day()).fetch_one(&f.worker.pool).await.unwrap();
            if waiting == 2 { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM daily_levels WHERE date=$1")
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    lock.commit().await.unwrap();
    a.await.unwrap();
    b.await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM daily_levels WHERE date=$1 AND status='published'"
        )
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE status='done'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        2
    );
    f.close().await;
}

#[tokio::test]
async fn daily_schedule_is_idempotent_and_a_missing_provider_records_failure() {
    let f = Fixture::new().await;
    f.worker.schedule_daily().await.unwrap();
    f.worker.schedule_daily().await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 5);
    let publish: Vec<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT run_at FROM jobs WHERE kind='daily.publish' ORDER BY run_at")
            .fetch_all(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(
        publish,
        vec![
            f.clock.now().date().midnight().assume_utc(),
            (f.clock.now().date() + time::Duration::days(1))
                .midnight()
                .assume_utc()
        ]
    );
    // Run only the generation job; the other due jobs are tested in the preceding test.
    sqlx::query("DELETE FROM jobs WHERE kind<>'daily.generate'")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.worker.run_once().await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(status, "failed");
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_calls")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(calls, 0);
    f.close().await;
}

#[tokio::test]
async fn a_stale_daily_worker_cannot_save_a_new_revision() {
    let f = Fixture::new().await;
    let date = f.clock.now().date() + time::Duration::days(1);
    f.enqueue("daily.fallback", date).await;
    let old = f.worker.claim().await.unwrap().unwrap();
    f.clock.advance(61);
    let current = f.worker.claim().await.unwrap().unwrap();
    assert_ne!(old.lease, current.lease);
    assert!(matches!(
        f.worker.dispatch(&old).await,
        Err(cogore_worker::JobError::LeaseLost)
    ));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_levels")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    f.worker.dispatch(&current).await.unwrap();
    f.worker.finish(&current, Ok(())).await.unwrap();
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM daily_levels WHERE status='validated'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    f.close().await;
}

#[tokio::test]
async fn failed_daily_dates_requeue_at_most_three_times_and_keep_the_date_window() {
    let f = Fixture::new().await;
    let today = f.clock.now().date();
    let date = today + time::Duration::days(2);
    let outside = today + time::Duration::days(8);
    for (n, date) in [(-101, date), (-102, outside)] {
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'failed','{}','{}','llm')").bind(n).bind(date).execute(&f.worker.pool).await.unwrap();
    }
    for expected in 1..=3 {
        f.enqueue("daily.requeue", today).await;
        f.worker.run_once().await.unwrap();
        let row = sqlx::query("SELECT status,gen_meta FROM daily_levels WHERE date=$1")
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        assert_eq!(row.get::<String, _>("status"), "draft");
        assert_eq!(row.get::<Value, _>("gen_meta")["requeues"], expected);
        f.worker.run_once().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
                .bind(date)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap(),
            "failed"
        );
    }
    f.enqueue("daily.requeue", today).await;
    f.worker.run_once().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='daily.generate'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        3
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
            .bind(outside)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        "failed"
    );
    f.close().await;
}
