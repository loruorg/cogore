//! Real HTTP and storage tests for checked Path shares. Module fixtures are not browser proof.
#![allow(
    clippy::duplicate_mod,
    reason = "Independent authored packs share a catalog hash helper."
)]
use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
};
#[path = "../../../cli/tests/support/light_routes.rs"]
mod light;
#[path = "../../../cli/tests/support/metal01.rs"]
mod metal;

fn write_pack(
    directory: &Path,
    checked: &cogore_cli::path_pack::ValidatedPathAuthorPack,
    modules: &cogore_content::PathModuleAssets,
    id: &str,
) -> cogore_content::PackAsset {
    fs::create_dir_all(directory).unwrap();
    for (name, bytes) in checked.draft().files() {
        let path = directory.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let mut manifest = checked.draft().manifest().clone();
    let text: cogore_content::LevelText = serde_json::from_str(match id {
        "metal-01" => {
            include_str!("../../../../packages/content/text/en/levels/metal/metal-01.json")
        }
        "light-02" => {
            include_str!("../../../../packages/content/text/en/levels/light/light-02.json")
        }
        "light-07" => {
            include_str!("../../../../packages/content/text/en/levels/light/light-07.json")
        }
        _ => panic!("Use an explicit checked Path locale fixture"),
    })
    .unwrap();
    let locale = cogore_content::LocalePack {
        schema: 1,
        content_version: manifest.content_version.clone(),
        locale: cogore_content::Locale::En,
        levels: std::collections::BTreeMap::from([(id.to_owned(), text)]),
        challenges: Default::default(),
        bosses: None,
        concepts: Default::default(),
        comparisons: Default::default(),
        daily_reserve: Default::default(),
    };
    let bytes = serde_json::to_vec(&locale).unwrap();
    let relative = format!("{}/en.json", manifest.content_version);
    let file = directory.join(&relative);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, &bytes).unwrap();
    manifest.locales.insert(
        cogore_content::Locale::En,
        cogore_content::PackAsset {
            path: relative,
            bytes: bytes.len() as u64,
            sha256: cogore_content::sha256(&bytes),
        },
    );
    let manifest = serde_json::to_vec(&manifest).unwrap();
    let descriptor = cogore_content::PackAsset {
        path: "manifest.json".into(),
        sha256: cogore_content::sha256(&manifest),
        bytes: manifest.len() as u64,
    };
    fs::write(directory.join("manifest.json"), &manifest).unwrap();
    fs::write(
        directory.join("path-deployment.json"),
        serde_json::to_vec(&json!({"schema":1,"manifest":descriptor,"modules":modules})).unwrap(),
    )
    .unwrap();
    descriptor
}
struct Packs {
    directory: PathBuf,
    metal: metal::Fixture,
    metal_checked: cogore_cli::path_pack::ValidatedPathAuthorPack,
    light: light::Fixture,
    light_checked: cogore_cli::path_pack::ValidatedPathAuthorPack,
}
impl Packs {
    fn new(light_id: &str) -> Self {
        let metal = metal::Fixture::load(false);
        let metal_checked = metal.check().unwrap();
        let light = light::Fixture::load(light_id);
        let light_checked = light.check().unwrap();
        let directory = std::env::temp_dir().join(format!("cogore-path-shares-{}", Uuid::now_v7()));
        write_pack(&directory, &metal_checked, &metal.modules, "metal-01");
        let version = &light_checked.draft().manifest().content_version;
        let mut child = write_pack(
            &directory.join("path").join(version),
            &light_checked,
            &light.modules,
            light_id,
        );
        child.path = format!("path/{version}/manifest.json");
        fs::write(
            directory.join("path-builds.json"),
            serde_json::to_vec(&json!({"schema":1,"packs":[child]})).unwrap(),
        )
        .unwrap();
        Self {
            directory,
            metal,
            metal_checked,
            light,
            light_checked,
        }
    }
    async fn fixture(&self) -> Fixture {
        Fixture::with_config(vec![(
            "CONTENT_PACK_PATH".into(),
            self.directory.join("manifest.json").display().to_string(),
        )])
        .await
    }
    fn input(&self, id: &str, naive: bool) -> (Value, Value) {
        let (core, fixtures, checked) = if id == "metal-01" {
            (&self.metal.core, &self.metal.fixtures, &self.metal_checked)
        } else {
            (&self.light.core, &self.light.fixtures, &self.light_checked)
        };
        let spec = &core.levels[id].spec;
        let reference = if naive {
            &spec.naive.board
        } else {
            &spec.reference.board
        };
        let report = if naive {
            checked.evidence()[id].naive().report()
        } else {
            checked.evidence()[id].reference().report()
        };
        let request: Value = serde_json::from_slice(&fixtures[id].requests[reference]).unwrap();
        let selection = request
            .get("selection")
            .cloned()
            .unwrap_or_else(|| json!({"controls":[]}));
        (
            json!({"type":"snapshot","levelRef":id,"board":request["board"],"seed":spec.seed.to_string(),"answer":fixtures[id].answers.get(reference),"pathSelection":selection}),
            json!(report),
        )
    }
}
impl Drop for Packs {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}
async fn share(f: &Fixture, cookie: Option<&str>, source: &Value) -> Value {
    let body = json!({"kind":"run","source":source,"turnstile":"fixture-proof","public":true});
    for _ in 0..15 {
        let response = f
            .request("POST", "/v1/shares", cookie)
            .json(&body)
            .send()
            .await
            .unwrap();
        if response.status() == 503 {
            assert_eq!(response.headers()["retry-after"], "2");
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        } else {
            return assert_status(response, 201).await;
        }
    }
    panic!("The bounded share fallback was not ready");
}
async fn save(f: &Fixture, cookie: &str, source: &Value, report: &Value) -> Value {
    let mut body = source.clone();
    body.as_object_mut().unwrap().remove("type");
    body["mode"] = json!("practice");
    body["durationMs"] = json!(0);
    body["clientReport"] = report.clone();
    assert_status(
        f.request("POST", "/v1/runs", Some(cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await
}

#[tokio::test]
async fn path_snapshot_shares_use_native_reports_and_hide_solution_controls() {
    let packs = Packs::new("light-02");
    let f = packs.fixture().await;
    let viewer = f.signin("path-share-viewer@example.test").await;
    for id in ["metal-01", "light-02"] {
        let (source, report) = packs.input(id, false);
        let created = share(&f, None, &source).await;
        let title = if id == "metal-01" {
            "Fifty dependent reads"
        } else {
            "Rank long paths"
        };
        assert_eq!(created["title"], title);
        assert_eq!(created["result"]["pass"], report["pass"]);
        assert_eq!(created["result"]["p99Ms"], report["p99Ms"]);
        assert!(created["payload"].get("pathSelection").is_none());
        for field in ["answer", "seed", "hintTier"] {
            assert!(created["payload"].get(field).is_none());
        }
        assert_eq!(created["payload"]["designAccess"], "pass_required");
        let path = format!("/v1/shares/{}", created["id"].as_str().unwrap());
        let hidden = assert_status(
            f.request("GET", &path, Some(&viewer)).send().await.unwrap(),
            200,
        )
        .await;
        assert!(hidden["payload"]["snapshot"].is_null());
        assert!(hidden["payload"].get("pathSelection").is_none());
        assert!(hidden["payload"].get("answer").is_none());
        let stored: Value = sqlx::query_scalar("SELECT snapshot FROM shares WHERE id=$1")
            .bind(created["id"].as_str().unwrap())
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(stored["pathSelection"], source["pathSelection"]);
        let mut catalog = packs.metal.core.catalog.clone();
        let extension: cogore_content::PartCatalog = serde_json::from_slice(if id == "metal-01" {
            &packs.metal.extension
        } else {
            &packs.light.extension
        })
        .unwrap();
        catalog.parts.extend(extension.parts);
        let preview = serde_json::from_value(stored["preview"].clone()).unwrap();
        assert_eq!(
            stored["card"]["board"],
            json!(cogore_content::canonicalize(&preview, &catalog).unwrap())
        );
        if id == "metal-01" {
            assert!(
                !stored["card"]["resultLine"]
                    .as_str()
                    .unwrap()
                    .contains("p99 0 ms")
            );
        }
        let saved = save(&f, &viewer, &source, &report).await;
        let open = assert_status(
            f.request("GET", &path, Some(&viewer)).send().await.unwrap(),
            200,
        )
        .await;
        assert_eq!(open["payload"]["pathSelection"], source["pathSelection"]);
        assert_eq!(open["payload"]["report"], saved["report"]);
        assert_eq!(open["payload"]["answer"], source["answer"]);
        assert_eq!(open["payload"]["seed"], source["seed"]);
        assert_eq!(open["payload"]["hintTier"], 0);
        let (wrong, wrong_report) = packs.input(id, true);
        let failed = share(&f, None, &wrong).await;
        assert_eq!(failed["result"]["pass"], false);
        assert_eq!(failed["result"]["p99Ms"], wrong_report["p99Ms"]);
    }
    f.close().await;
}

#[tokio::test]
async fn saved_child_path_shares_keep_the_exact_version_and_owner() {
    let packs = Packs::new("light-07");
    let f = packs.fixture().await;
    let owner = f.signin("path-share-owner@example.test").await;
    let other = f.signin("path-share-other@example.test").await;
    let (mut source, mut report) = packs.input("light-07", false);
    source["hintTier"] = json!(3);
    report["stars"] = json!(2);
    let selection = source["pathSelection"].clone();
    assert_eq!(selection["controls"].as_array().unwrap().len(), 2);
    let guest = share(&f, None, &source).await;
    assert_eq!(guest["title"], "Where space wins");
    assert_eq!(guest["result"]["pass"], true);
    assert_eq!(guest["result"]["stars"], 2);
    assert_eq!(guest["result"]["p99Ms"], report["p99Ms"]);
    assert!(guest["payload"].get("pathSelection").is_none());
    let saved = save(&f, &owner, &source, &report).await;
    let run_id = Uuid::parse_str(saved["id"].as_str().unwrap()).unwrap();
    let source = json!({"type":"saved","runId":saved["id"]});
    let created = share(&f, Some(&owner), &source).await;
    assert_eq!(created["title"], "Where space wins");
    assert_eq!(created["payload"]["hintTier"], 3);
    assert_eq!(
        created["payload"]["seed"],
        packs.light.core.levels["light-07"].spec.seed.to_string()
    );
    assert_eq!(created["payload"]["report"], saved["report"]);
    assert_eq!(created["payload"]["pathSelection"], selection);
    let version: String = sqlx::query_scalar("SELECT content_version FROM shares WHERE id=$1")
        .bind(created["id"].as_str().unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(version, packs.light.core.content_version);
    assert_ne!(version, packs.metal.core.content_version);
    let body = json!({"kind":"run","source":source,"public":true});
    assert_status(
        f.request("POST", "/v1/shares", Some(&other))
            .json(&body)
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("UPDATE runs SET content_version='old-path-build' WHERE id=$1")
        .bind(run_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(
        f.request("POST", "/v1/shares", Some(&owner))
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.close().await;
}

#[tokio::test]
async fn path_share_requests_reject_forged_authority_and_lossy_number_tokens() {
    let packs = Packs::new("light-02");
    let f = packs.fixture().await;
    let (source, _) = packs.input("light-02", false);
    let body = json!({"kind":"run","source":source,"turnstile":"fixture-proof","public":true});
    let raw = serde_json::to_string(&body).unwrap();
    assert!(raw.contains("35786000000.0"));
    for changed in [
        raw.replacen("35786000000.0", "35786000000.0000000000001", 1),
        raw.replacen("\"board\":{", "\"board\":{\"parts\":[],", 1),
        raw.replace(
            "\"pathSelection\":{\"controls\":[]}",
            "\"pathSelection\":null",
        ),
        raw.replace("\"controls\":[]", "\"controls\":[],\"source\":{}"),
        raw.replace(
            "\"controls\":[]",
            "\"controls\":[{\"kind\":\"distance\",\"controlId\":\"foreign\",\"valueUm\":1e3}]",
        ),
    ] {
        assert_ne!(changed, raw);
        assert_status(
            f.request("POST", "/v1/shares", None)
                .header("Content-Type", "application/json")
                .body(changed)
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    let mut changed = body;
    changed["source"]["lab"] = json!(packs.light.core.levels["light-02"].spec.lab);
    assert_status(
        f.request("POST", "/v1/shares", None)
            .json(&changed)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM shares")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    f.close().await;
}
