#[path = "../../../../fixtures/support/path_current.rs"]
mod current_fixture;
use super::*;
use cogore_content::{BuiltLevel, LabSpec, path::PathSpec};
use cogore_sim::{labs::path::PathRunDetail, resources::Resources};
use serde_json::{Value, json, value::RawValue};

struct Fixture {
    core: CorePack,
    sources: BTreeMap<String, Vec<u8>>,
    physics: Vec<u8>,
    extension: Vec<u8>,
    map: Vec<u8>,
    policies: Vec<u8>,
    modules: PathModuleAssets,
    files: BTreeMap<String, Vec<u8>>,
    request: Vec<u8>,
    summary: Vec<u8>,
}
impl Fixture {
    fn authored() -> (Self, BTreeMap<String, PathAuthorFixtures>) {
        let mut f = Self::graded(false);
        let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
        level.level_type = cogore_content::LevelType::Tune;
        level.targets[0].max = Some(0.0000085);
        level.given.parts[0].props.insert(
            "mode".into(),
            cogore_content::PropertyValue::Text("slow".into()),
        );
        let mut source: Value = serde_json::from_slice(&f.sources["private-path"]).unwrap();
        source["resources"][0]["profileId"] = serde_json::json!("eth.slow");
        f.sources
            .insert("private-path".into(), serde_json::to_vec(&source).unwrap());
        let Some(LabSpec::Path { source }) = &mut level.lab else {
            panic!()
        };
        **source = PathSpec::parse_json(&f.sources["private-path"]).unwrap();
        let mut policies: Value = serde_json::from_slice(&f.policies).unwrap();
        policies["private-path"]["baseline"] = serde_json::to_value(&level.given).unwrap();
        f.policies = serde_json::to_vec(&policies).unwrap();
        let mut reference: Value = serde_json::from_slice(&f.request).unwrap();
        reference["selection"] = serde_json::json!({"controls":[{"kind":"profile","controlId":"rate","profileId":"eth.fast"}]});
        let naive = serde_json::json!({"board":level.given});
        let mut alternative = reference.clone();
        alternative["board"]["connections"][0]["lengthM"] = serde_json::json!(2);
        alternative["selection"]["controls"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"kind":"distance","controlId":"length","valueUm":2000000}));
        let requests = BTreeMap::from([
            (
                level.reference.board.clone(),
                serde_json::to_vec(&reference).unwrap(),
            ),
            (
                level.naive.board.clone(),
                serde_json::to_vec(&naive).unwrap(),
            ),
            (
                level.alternatives[0].board.clone(),
                serde_json::to_vec(&alternative).unwrap(),
            ),
        ]);
        let fixtures = BTreeMap::from([(
            "private-path".into(),
            PathAuthorFixtures {
                answers: BTreeMap::new(),
                requests,
                naive_failure: crate::source::ExpectedFailure {
                    concept: level.concepts[0].clone(),
                    part: None,
                    metric: Some("p99".into()),
                    text_key: Some("sim.path.target".into()),
                },
            },
        )]);
        (f, fixtures)
    }
    fn graded(alpha: bool) -> Self {
        let mut f = Self::new(alpha);
        let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
        level.time = cogore_content::TimeSpec {
            ticks: 1,
            tick_seconds: 0.001,
        };
        level.traffic = Default::default();
        level.limits = serde_json::from_str("{}").unwrap();
        level.targets = vec![cogore_content::Target {
            metric: cogore_content::Metric::P99,
            class: None,
            min: None,
            max: Some(10.0),
        }];
        level.stars.third.class = None;
        f
    }
    fn new(alpha: bool) -> Self {
        let (level, physics, extension, map, policies, request, summary) = if alpha {
            (
                include_str!("fixtures/alpha/level.json"),
                include_str!("fixtures/alpha/physics.json"),
                include_str!("fixtures/alpha/extension.json"),
                include_str!("fixtures/alpha/map.json"),
                include_str!("fixtures/alpha/policies.json"),
                include_str!("fixtures/alpha/request.json"),
                include_str!("fixtures/alpha/summary.json"),
            )
        } else {
            (
                include_str!("fixtures/frame/level.json"),
                include_str!("fixtures/frame/physics.json"),
                include_str!("fixtures/frame/extension.json"),
                include_str!("fixtures/frame/map.json"),
                include_str!("fixtures/frame/policies.json"),
                include_str!("fixtures/frame/request.json"),
                include_str!("fixtures/frame/summary.json"),
            )
        };
        let built: BuiltLevel = serde_json::from_str(level).unwrap();
        let source = raw_source(level.as_bytes());
        let base = Resources::builtin();
        let core = CorePack {
            schema: 1,
            content_version: "test.path.1".into(),
            sim_version: cogore_sim::SIM_VERSION.into(),
            catalog: base.catalog.clone(),
            work_queue_v2_catalog: None,
            protocols: base.protocols.clone(),
            network: base.network.clone(),
            prices: BTreeMap::from([(base.prices.version.clone(), base.prices.clone())]),
            levels: BTreeMap::from([(built.spec.id.clone(), built)]),
            challenges: BTreeMap::new(),
            bosses: None,
            concepts: BTreeMap::new(),
            comparisons: BTreeMap::new(),
            daily_reserve: BTreeMap::new(),
            duel_pool: vec![],
        };
        let mut files = BTreeMap::new();
        let mut asset = |path: &str, bytes: &[u8]| {
            insert(&mut files, path.into(), bytes, RESOURCE_LIMIT).unwrap()
        };
        let modules = PathModuleAssets {
            grade: None,
            core_js: asset(
                "modules/core.js",
                b"export const wasm=new URL('core_bg.wasm',import.meta.url);",
            ),
            core_wasm: asset("modules/core_bg.wasm", b"\0asm\x01\0\0\0"),
            labs_js: asset(
                "modules/labs.js",
                b"export const wasm=new URL('labs_bg.wasm',import.meta.url);",
            ),
            labs_wasm: asset("modules/labs_bg.wasm", b"\0asm\x01\0\0\0"),
        };
        let extension_catalog: cogore_content::PartCatalog =
            serde_json::from_str(extension).unwrap();
        let mut current_map: Value = serde_json::from_str(map).unwrap();
        current_map["partCatalog"]["sha256"] = serde_json::json!(current_fixture::parts_hash(
            &base.catalog,
            &extension_catalog,
            "parts.1"
        ));
        Self {
            core,
            sources: BTreeMap::from([("private-path".into(), source)]),
            physics: physics.as_bytes().to_vec(),
            extension: extension.as_bytes().to_vec(),
            map: serde_json::to_vec(&current_map).unwrap(),
            policies: policies.as_bytes().to_vec(),
            modules,
            files,
            request: request.as_bytes().to_vec(),
            summary: summary.as_bytes().to_vec(),
        }
    }
    fn input(&self) -> PathDraftInput<'_> {
        PathDraftInput {
            core: &self.core,
            original_sources: &self.sources,
            catalog_version: PhysicsVersion::new("parts.1").unwrap(),
            physics: &self.physics,
            parts_extension: &self.extension,
            part_map: &self.map,
            board_policies: &self.policies,
            modules: self.modules.clone(),
            module_bytes: &self.files,
        }
    }
}
fn raw_source(built: &[u8]) -> Vec<u8> {
    let row: BTreeMap<&str, &RawValue> = serde_json::from_slice(built).unwrap();
    let spec: BTreeMap<&str, &RawValue> = serde_json::from_str(row["spec"].get()).unwrap();
    let lab: BTreeMap<&str, &RawValue> = serde_json::from_str(spec["lab"].get()).unwrap();
    lab["source"].get().as_bytes().to_vec()
}
fn encoded_source(bytes: &[u8], group: &str) -> Vec<u8> {
    let row: BTreeMap<&str, &RawValue> = serde_json::from_slice(bytes).unwrap();
    let levels: BTreeMap<&str, &RawValue> = serde_json::from_str(row[group].get()).unwrap();
    raw_source(levels["private-path"].get().as_bytes())
}

#[test]
fn current_draft_repeats_exact_bytes_and_keeps_fixed_physical_results() {
    for alpha in [false, true] {
        let f = Fixture::new(alpha);
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        assert_eq!(draft.files().len(), 10);
        assert_eq!(draft.manifest().content_version, "test.path.1");
        assert_eq!(
            serde_json::to_vec(draft.manifest()).unwrap(),
            draft.manifest_bytes()
        );
        let session = draft.native().session("private-path", 1).unwrap();
        let first = session.run(&f.request, PathRunDetail::Summary).unwrap();
        assert_eq!(
            first,
            session.run(&f.request, PathRunDetail::Summary).unwrap()
        );
        assert_eq!(
            current_fixture::semantic_reply(std::str::from_utf8(&first).unwrap()),
            current_fixture::semantic_reply(std::str::from_utf8(&f.summary).unwrap())
        );
        assert_eq!(
            encoded_source(&draft.files()[&draft.manifest().core.path], "levels"),
            f.sources["private-path"]
        );
    }
}

#[test]
fn encoding_changes_only_catalog_and_original_path_source_ranges() {
    let mut f = Fixture::new(false);
    let raw = String::from_utf8(f.sources["private-path"].clone()).unwrap();
    let raw = raw.replace("\"distanceUm\": 1000000", "\"distanceUm\": 1e6");
    assert_ne!(raw.as_bytes(), f.sources["private-path"]);
    f.sources.insert("private-path".into(), raw.into_bytes());
    let encoded = encode::encode_core(&f.core, &f.sources).unwrap();
    assert_eq!(
        encoded_source(&encoded, "levels"),
        f.sources["private-path"]
    );
    let mut before: Value = serde_json::from_slice(&serde_json::to_vec(&f.core).unwrap()).unwrap();
    let mut after: Value = serde_json::from_slice(&encoded).unwrap();
    before["catalog"] = Value::Null;
    before["levels"]["private-path"]["spec"]["lab"]["source"] = Value::Null;
    after["catalog"] = Value::Null;
    after["levels"]["private-path"]["spec"]["lab"]["source"] = Value::Null;
    assert_eq!(before, after);
    let decoded: CorePack = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(
        serde_json::to_vec(&decoded.catalog).unwrap(),
        serde_json::to_vec(&f.core.catalog).unwrap()
    );
}

#[test]
fn exact_catalog_keeps_safe_integer_boundary_negative_zero_and_fraction() {
    let mut f = Fixture::new(false);
    let mut catalog = serde_json::to_value(&f.core.catalog).unwrap();
    let part = catalog["parts"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap();
    part["props"] = serde_json::json!({"a":{"type":"number","editable":true,"min":-9007199254740991_f64,"max":9007199254740991_f64,"default":9007199254740991_f64},
        "b":{"type":"number","editable":true,"min":-9007199254740991_f64,"max":9007199254740991_f64,"default":-0.0_f64},"c":{"type":"number","editable":true,"min":-9007199254740991_f64,"max":9007199254740991_f64,"default":0.125_f64}});
    f.core.catalog = serde_json::from_value(catalog).unwrap();
    let bytes = encode::encode_core(&f.core, &f.sources).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("\"default\":9007199254740991"));
    assert!(String::from_utf8_lossy(&bytes).contains("\"default\":-0.0"));
    let decoded: CorePack = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        serde_json::to_vec(&decoded.catalog).unwrap(),
        serde_json::to_vec(&f.core.catalog).unwrap()
    );
    // Encoding a changed catalog is separate from accepting its authority.
    assert!(DraftPathPack::prepare(f.input()).is_err());
}

#[test]
fn raw_tokens_are_checked_before_typed_agreement() {
    for token in [
        "1000000.0000000000000001",
        "-0",
        "1e-999",
        "1000000,\"distanceUm\":2000000",
    ] {
        let mut f = Fixture::new(false);
        let raw = String::from_utf8(f.sources["private-path"].clone()).unwrap();
        let changed = raw.replace(
            "\"distanceUm\": 1000000",
            &format!("\"distanceUm\": {token}"),
        );
        assert_ne!(changed, raw);
        f.sources
            .insert("private-path".into(), changed.into_bytes());
        assert!(encode::encode_core(&f.core, &f.sources).is_err(), "{token}");
    }
}

#[test]
fn source_set_must_be_exact_and_match_the_typed_source() {
    let mut f = Fixture::new(false);
    let original = f.sources["private-path"].clone();
    f.sources.clear();
    assert!(encode::encode_core(&f.core, &f.sources).is_err());
    f.sources.insert("private-path".into(), original.clone());
    f.sources.insert("extra".into(), original);
    assert!(encode::encode_core(&f.core, &f.sources).is_err());
    f.sources.remove("extra");
    let Some(LabSpec::Path { source }) =
        &mut f.core.levels.get_mut("private-path").unwrap().spec.lab
    else {
        panic!()
    };
    let mut value = serde_json::to_value(&source).unwrap();
    value["horizonPs"] = serde_json::json!("2000000000");
    **source = PathSpec::parse_json(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(encode::encode_core(&f.core, &f.sources).is_err());
}

#[test]
fn reserve_source_is_exact_and_non_path_pack_is_not_reencoded() {
    let mut f = Fixture::new(false);
    f.core.daily_reserve = std::mem::take(&mut f.core.levels);
    let bytes = encode::encode_core(&f.core, &f.sources).unwrap();
    assert_eq!(
        encoded_source(&bytes, "dailyReserve"),
        f.sources["private-path"]
    );
    f.core.daily_reserve.clear();
    assert!(encode::encode_core(&f.core, &BTreeMap::new()).is_err());
}

#[test]
fn module_closure_rejects_missing_extra_changed_and_colliding_files() {
    for mode in 0..4 {
        let mut f = Fixture::new(false);
        match mode {
            0 => {
                f.files.remove("modules/core.js");
            }
            1 => {
                f.files
                    .insert("modules/extra.js".into(), b"export{}".to_vec());
            }
            2 => {
                f.files.get_mut("modules/core.js").unwrap()[0] ^= 1;
            }
            _ => {
                f.modules.labs_js = f.modules.core_js.clone();
            }
        }
        assert!(DraftPathPack::prepare(f.input()).is_err(), "{mode}");
    }
}

#[test]
fn corrupt_or_replaced_resource_fails_before_a_draft_exists() {
    for mode in 0..6 {
        let mut f = Fixture::new(false);
        match mode {
            0 => f.physics = b"{}".to_vec(),
            1 => f.extension = b"{}".to_vec(),
            2 => f.map = b"{}".to_vec(),
            3 => f.policies = b"{}".to_vec(),
            4 => f.core.sim_version = "changed".into(),
            _ => f.core.content_version = "../escape".into(),
        }
        assert!(DraftPathPack::prepare(f.input()).is_err(), "{mode}");
    }
}

#[test]
fn bounded_json_and_resources_fail_at_their_exact_limits() {
    assert_eq!(encode::bounded_json(&"a", 3).unwrap(), br#""a""#);
    assert!(encode::bounded_json(&"a", 2).is_err());
    let mut files = BTreeMap::new();
    assert!(insert(&mut files, "empty".into(), &[], 3).is_err());
    assert!(insert(&mut files, "bound".into(), b"abc", 3).is_ok());
    assert!(insert(&mut files, "large".into(), b"abcd", 3).is_err());
    assert!(insert(&mut files, "bound".into(), b"x", 3).is_err());
}

#[test]
fn challenge_headers_and_built_stages_keep_the_same_original_source() {
    use cogore_content::{BuiltChallenge, BurnIn, ChallengeSpec, ChallengeStage};
    let mut f = Fixture::new(false);
    let baseline = DraftPathPack::prepare(f.input())
        .unwrap()
        .native()
        .session("private-path", 1)
        .unwrap()
        .run(&f.request, PathRunDetail::Summary)
        .unwrap();
    assert_eq!(
        current_fixture::semantic_reply(std::str::from_utf8(&baseline).unwrap()),
        current_fixture::semantic_reply(std::str::from_utf8(&f.summary).unwrap())
    );
    let built = f.core.levels.remove("private-path").unwrap();
    f.core.challenges.insert(
        "challenge".into(),
        BuiltChallenge {
            spec: ChallengeSpec {
                id: "challenge".into(),
                product: "Test".into(),
                focus: "Test".into(),
                prerequisites: vec![],
                stages: vec![ChallengeStage {
                    id: "first".into(),
                    level: built.spec.clone(),
                    carry_board: false,
                }],
                burn_in: BurnIn {
                    seed: 1,
                    events: vec![],
                },
            },
            stages: BTreeMap::from([("first".into(), built)]),
        },
    );
    let bytes = encode::encode_core(&f.core, &f.sources).unwrap();
    let source = &f.sources["private-path"];
    assert_eq!(
        bytes
            .windows(source.len())
            .filter(|window| *window == source)
            .count(),
        2
    );
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    assert_eq!(
        draft
            .native()
            .session("private-path", 1)
            .unwrap()
            .run(&f.request, PathRunDetail::Summary)
            .unwrap(),
        baseline
    );
    f.core.challenges.get_mut("challenge").unwrap().spec.stages[0]
        .level
        .id = "other".into();
    assert!(encode::encode_core(&f.core, &f.sources).is_err());
}

#[test]
fn path_concepts_keep_source_bytes_but_cannot_enter_an_unproved_runtime() {
    use cogore_content::{ConceptSpec, InteractiveControl, MiniBoard};
    let mut f = Fixture::new(false);
    let level = f.core.levels.remove("private-path").unwrap().spec;
    f.core.concepts.insert(
        "concept".into(),
        ConceptSpec {
            id: "concept".into(),
            world: level.world,
            parent: None,
            related: vec![],
            levels: vec![],
            comparisons: vec![],
            numbers: vec![],
            mini_board: MiniBoard {
                spec: level,
                interactive: InteractiveControl::Toggle { target: "x".into() },
            },
            measured: None,
        },
    );
    let bytes = encode::encode_core(&f.core, &f.sources).unwrap();
    let source = &f.sources["private-path"];
    assert_eq!(
        bytes
            .windows(source.len())
            .filter(|window| *window == source)
            .count(),
        1
    );
    assert!(DraftPathPack::prepare(f.input()).is_err());
}

#[test]
fn original_source_bound_is_checked_before_splicing() {
    let mut f = Fixture::new(false);
    let source = f.sources.get_mut("private-path").unwrap();
    source.resize(cogore_content::path::MAX_PATH_INPUT_BYTES + 1, b' ');
    assert!(encode::encode_core(&f.core, &f.sources).is_err());
}

#[test]
fn build_grade_uses_real_frame_and_collective_latency_cost_and_parts() {
    for alpha in [false, true] {
        let mut f = Fixture::graded(alpha);
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        let grader = PathGrader::new(&draft).unwrap();
        let first = grader.measure("private-path", &f.request).unwrap();
        assert!(first.report().pass, "{:?}", first.report());
        assert_eq!(first.report().stars, 1);
        assert!(first.report().p99_ms > 0.0);
        let identity: Value = serde_json::from_slice(first.native_reply()).unwrap();
        let mut times: Vec<u64> = identity["result"]["identity"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|message| message["latencyPs"].as_str().unwrap().parse().unwrap())
            .collect();
        times.sort_unstable();
        assert_eq!(
            first.report().p99_ms,
            times[(times.len() * 99).div_ceil(100) - 1] as f64 / 1_000_000_000.0
        );
        assert_eq!(
            first.report().p50_ms,
            times[(times.len() * 50).div_ceil(100) - 1] as f64 / 1_000_000_000.0
        );
        let report = first.report();
        f.core.levels.get_mut("private-path").unwrap().par = cogore_content::ParValues {
            cost_usd_month: report.cost_usd_month,
            p99_ms: report.p99_ms,
            parts: report.parts,
        };
        let final_draft = DraftPathPack::prepare(f.input()).unwrap();
        let result = PathGrader::new(&final_draft)
            .unwrap()
            .grade("private-path", &f.request)
            .unwrap();
        assert_eq!(result.report().stars, 3);
        assert!(result.postmortem().is_empty());
        assert_ne!(first.input_hash(), result.input_hash());
        assert_ne!(first.result_hash(), result.result_hash());
    }
}

#[test]
fn path_header_rejects_each_active_legacy_setting_and_unsupported_grade() {
    for mode in 0..13 {
        let mut f = Fixture::graded(false);
        let original = Fixture::new(false);
        let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
        match mode {
            0 => level.time.ticks = 2,
            1 => level.time.tick_seconds = 0.1,
            2 => level.traffic = original.core.levels["private-path"].spec.traffic.clone(),
            3 => level.traffic.primary_class = "active".into(),
            4 => level.targets[0].metric = cogore_content::Metric::Throughput,
            5 => level.targets[0].class = Some("*".into()),
            6 => level.stars.third.metric = cogore_content::Metric::ErrorRate,
            7 => level.stars.third.class = Some("*".into()),
            8 => level.level_type = cogore_content::LevelType::Fix,
            9 => level.limits.max_edits = Some(1),
            10 => level.order = 0,
            11 => level.reference = level.naive.clone(),
            _ => level.stars.third.min = Some(cogore_content::ParBound::Number(0.0)),
        }
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        assert!(
            PathGrader::new(&draft)
                .unwrap()
                .measure("private-path", &f.request)
                .is_err(),
            "{mode}"
        );
    }
}

#[test]
fn path_grade_rejects_forged_authority_and_empty_completed_work() {
    let mut f = Fixture::graded(false);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let grader = PathGrader::new(&draft).unwrap();
    let mut request: Value = serde_json::from_slice(&f.request).unwrap();
    request["par"] = serde_json::json!({"costUsdMonth":0,"p99Ms":0,"parts":0});
    assert!(
        grader
            .grade("private-path", &serde_json::to_vec(&request).unwrap())
            .is_err()
    );
    request.as_object_mut().unwrap().remove("par");
    request["options"] = serde_json::json!({"edits":0});
    assert!(
        grader
            .grade("private-path", &serde_json::to_vec(&request).unwrap())
            .is_err()
    );
    let source = f.sources.get_mut("private-path").unwrap();
    let mut value: Value = serde_json::from_slice(source).unwrap();
    value["horizonPs"] = serde_json::json!("1");
    *source = serde_json::to_vec(&value).unwrap();
    let Some(LabSpec::Path { source: typed }) =
        &mut f.core.levels.get_mut("private-path").unwrap().spec.lab
    else {
        panic!()
    };
    **typed = PathSpec::parse_json(source).unwrap();
    let early = DraftPathPack::prepare(f.input()).unwrap();
    assert!(
        PathGrader::new(&early)
            .unwrap()
            .measure("private-path", &f.request)
            .is_err()
    );
}

#[test]
fn path_grade_rejects_missing_prices_and_does_not_round_picoseconds_to_zero() {
    let mut f = Fixture::graded(false);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let result = PathGrader::new(&draft)
        .unwrap()
        .measure("private-path", &f.request)
        .unwrap();
    assert_eq!(result.report().p99_ms, 0.000004776);
    f.core
        .prices
        .get_mut("2026-10")
        .unwrap()
        .items
        .remove("host.gpu.h100");
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    assert!(
        PathGrader::new(&draft)
            .unwrap()
            .measure("private-path", &f.request)
            .is_err()
    );
}

#[test]
fn author_proof_measures_par_and_reruns_every_declared_design() {
    let (f, fixtures) = Fixture::authored();
    let proof = ValidatedPathAuthorPack::check(f.input(), &fixtures).unwrap();
    let evidence = &proof.evidence()["private-path"];
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(evidence.margins().iter().all(|margin| margin.pass));
    assert_eq!(evidence.par().p99_ms, 0.000004776);
    assert_ne!(
        evidence.par().p99_ms,
        f.core.levels["private-path"].par.p99_ms
    );
    assert!(!evidence.naive().report().pass);
    assert!(!evidence.blank().report().pass);
    assert!(evidence.alternatives()[0].report().pass);
    let core: CorePack =
        serde_json::from_slice(&proof.draft().files()[&proof.draft().manifest().core.path])
            .unwrap();
    assert_eq!(
        serde_json::to_vec(&core.levels["private-path"].par).unwrap(),
        serde_json::to_vec(evidence.par()).unwrap()
    );
}

#[test]
fn author_proof_rejects_missing_extra_fake_and_wrong_naive_evidence() {
    for mode in 0..7 {
        let (f, mut fixtures) = Fixture::authored();
        let level = &f.core.levels["private-path"].spec;
        let fixture = fixtures.get_mut("private-path").unwrap();
        match mode {
            0 => {
                fixture.requests.remove(&level.naive.board);
            }
            1 => {
                fixture.requests.insert("extra.json".into(), b"{}".to_vec());
            }
            2 => {
                fixture.requests.insert(
                    level.naive.board.clone(),
                    fixture.requests[&level.reference.board].clone(),
                );
            }
            3 => {
                fixture.naive_failure.concept = "not-declared".into();
            }
            4 => {
                fixture.naive_failure.metric = Some("errorRate".into());
            }
            5 => {
                fixture.requests.insert(
                    level.alternatives[0].board.clone(),
                    fixture.requests[&level.reference.board].clone(),
                );
            }
            _ => {
                let mut value: Value =
                    serde_json::from_slice(&fixture.requests[&level.reference.board]).unwrap();
                value["board"]["parts"][0]["x"] = serde_json::json!(800);
                fixture.requests.insert(
                    level.alternatives[0].board.clone(),
                    serde_json::to_vec(&value).unwrap(),
                );
            }
        }
        assert!(
            ValidatedPathAuthorPack::check(f.input(), &fixtures).is_err(),
            "{mode}"
        );
    }
}

#[test]
fn author_proof_rejects_a_passing_given_board_or_insufficient_margin() {
    for target in [0.00002, 0.0000048] {
        let (mut f, fixtures) = Fixture::authored();
        f.core.levels.get_mut("private-path").unwrap().spec.targets[0].max = Some(target);
        assert!(ValidatedPathAuthorPack::check(f.input(), &fixtures).is_err());
    }
}

#[test]
fn native_design_key_ignores_layout_locks_default_and_reordered_selection() {
    let f = Fixture::new(false);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native().session("private-path", 1).unwrap();
    let result_before = session.run(&f.request, PathRunDetail::Summary).unwrap();
    assert_eq!(
        current_fixture::semantic_reply(std::str::from_utf8(&result_before).unwrap()),
        current_fixture::semantic_reply(std::str::from_utf8(&f.summary).unwrap())
    );
    let baseline = session.design_key(&f.request).unwrap();
    assert!(baseline.len() <= 32 * 1024 * 1024);
    let mut value: Value = serde_json::from_slice(&f.request).unwrap();
    value["board"]["parts"][0]["x"] = serde_json::json!(850);
    value["board"]["parts"][0]["y"] = serde_json::json!(450);
    assert_eq!(
        session
            .design_key(&serde_json::to_vec(&value).unwrap())
            .unwrap(),
        baseline
    );
    value["board"]["parts"][0]["locked"] = serde_json::json!(true);
    assert!(
        session
            .design_key(&serde_json::to_vec(&value).unwrap())
            .is_err()
    );
    value["board"]["parts"][0]["locked"] = serde_json::json!(false);
    value["selection"] = serde_json::json!({"controls":[
        {"kind":"profile","controlId":"rate","profileId":"eth.fast"},
        {"kind":"distance","controlId":"length","valueUm":1000000}]});
    assert_eq!(
        session
            .design_key(&serde_json::to_vec(&value).unwrap())
            .unwrap(),
        baseline
    );
    value["selection"]["controls"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        session
            .design_key(&serde_json::to_vec(&value).unwrap())
            .unwrap(),
        baseline
    );
    value["selection"]["controls"][0]["valueUm"] = serde_json::json!(2000000);
    value["board"]["connections"][0]["lengthM"] = serde_json::json!(2);
    assert_ne!(
        session
            .design_key(&serde_json::to_vec(&value).unwrap())
            .unwrap(),
        baseline
    );
    assert_eq!(
        session.run(&f.request, PathRunDetail::Summary).unwrap(),
        result_before
    );
}

#[test]
fn path_header_rejects_active_events_geometry_replication_and_isolation() {
    let f = Fixture::graded(false);
    let mut catalog = f.core.catalog.clone();
    let extension: cogore_content::PartCatalog = serde_json::from_slice(&f.extension).unwrap();
    catalog.parts.extend(extension.parts);
    catalog.version = "parts.1".into();
    for mode in 0..4 {
        let mut level = f.core.levels["private-path"].spec.clone();
        match mode {
            0 => level.events.push(cogore_content::Event::Cut {
                at: 0.0,
                connection: "edge".into(),
                duration: None,
            }),
            1 => level.geo = Some(cogore_content::GeoMode::Distance),
            2 => {
                level.replication_timing.insert(
                    "part_a".into(),
                    cogore_content::ReplicaTiming {
                        apply_delay_seconds: vec![0.1],
                    },
                );
            }
            _ => level.isolation_rules.push(cogore_content::IsolationRule {
                classes: ["a".into(), "b".into()],
                resource: cogore_content::IsolationResource::ServiceWorkerPool,
            }),
        }
        assert!(
            cogore_content::validate_level(&level, &catalog).is_err(),
            "{mode}"
        );
    }
}

#[test]
fn path_p50_and_completion_stars_need_numeric_bounds() {
    use cogore_content::{Metric, Par, ParBound, ParValues};
    for metric in [Metric::P50, Metric::CompletionTime] {
        for minimum in [false, true] {
            let mut f = Fixture::graded(false);
            let third = &mut f
                .core
                .levels
                .get_mut("private-path")
                .unwrap()
                .spec
                .stars
                .third;
            third.metric = metric;
            third.min = minimum.then_some(ParBound::Number(0.0));
            third.max = (!minimum).then_some(ParBound::Number(10.0));
            let draft = DraftPathPack::prepare(f.input()).unwrap();
            let measured = PathGrader::new(&draft)
                .unwrap()
                .measure("private-path", &f.request)
                .unwrap();
            let report = measured.report();
            f.core.levels.get_mut("private-path").unwrap().par = ParValues {
                cost_usd_month: report.cost_usd_month,
                p99_ms: report.p99_ms,
                parts: report.parts,
            };
            let numeric = DraftPathPack::prepare(f.input()).unwrap();
            let grade = PathGrader::new(&numeric)
                .unwrap()
                .grade("private-path", &f.request)
                .unwrap();
            assert_eq!(grade.report().stars, 3);
            let third = &mut f
                .core
                .levels
                .get_mut("private-path")
                .unwrap()
                .spec
                .stars
                .third;
            if minimum {
                third.min = Some(ParBound::Par(Par::Par));
            } else {
                third.max = Some(ParBound::Par(Par::Par));
            }
            let invalid = DraftPathPack::prepare(f.input()).unwrap();
            let grader = PathGrader::new(&invalid).unwrap();
            assert!(grader.measure("private-path", &f.request).is_err());
            assert!(grader.grade("private-path", &f.request).is_err());
        }
    }
}

#[test]
fn native_design_key_rejects_part_zone_and_connection_id_changes() {
    let mut f = Fixture::new(false);
    let mut request: Value = serde_json::from_slice(&f.request).unwrap();
    let mut board: cogore_content::BoardSnapshot =
        serde_json::from_value(request["board"].clone()).unwrap();
    board.zones.push(cogore_content::Zone {
        id: "rack".into(),
        zone_type: cogore_content::ZoneType::Rack,
        w: 1.0,
        h: 1.0,
        ..Default::default()
    });
    for part in &mut board.parts {
        part.parent = Some("rack".into());
    }
    f.core.levels.get_mut("private-path").unwrap().spec.given = board.clone();
    let mut policies: Value = serde_json::from_slice(&f.policies).unwrap();
    policies["private-path"]["baseline"] = serde_json::to_value(&board).unwrap();
    f.policies = serde_json::to_vec(&policies).unwrap();
    request["board"] = serde_json::to_value(&board).unwrap();
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native().session("private-path", 1).unwrap();
    let baseline = serde_json::to_vec(&request).unwrap();
    assert!(session.design_key(&baseline).is_ok());
    for kind in 0..3 {
        let mut changed = request.clone();
        match kind {
            0 => {
                let old = changed["board"]["parts"][0]["id"].clone();
                changed["board"]["parts"][0]["id"] = serde_json::json!("renamed");
                for connection in changed["board"]["connections"].as_array_mut().unwrap() {
                    for endpoint in ["from", "to"] {
                        if connection[endpoint]["node"] == old {
                            connection[endpoint]["node"] = serde_json::json!("renamed");
                        }
                    }
                }
            }
            1 => {
                changed["board"]["zones"][0]["id"] = serde_json::json!("renamed");
                for part in changed["board"]["parts"].as_array_mut().unwrap() {
                    part["parent"] = serde_json::json!("renamed");
                }
            }
            _ => changed["board"]["connections"][0]["id"] = serde_json::json!("renamed"),
        }
        assert!(
            session
                .design_key(&serde_json::to_vec(&changed).unwrap())
                .is_err(),
            "ID change {kind} must fail at the fixed topology boundary"
        );
        assert!(session.design_key(&baseline).is_ok());
    }
}

fn puzzle_fixture(kind: cogore_content::LevelType) -> Fixture {
    use cogore_content::*;
    let mut f = Fixture::graded(false);
    let built = f.core.levels.get_mut("private-path").unwrap();
    let level = &mut built.spec;
    level.level_type = kind;
    let worked = WorkedStep {
        text_key: "path.math".into(),
        operands: vec![12.0, 1000.0],
        operation: Operation::Multiply,
        result: 12000.0,
        unit: "ns".into(),
    };
    match kind {
        LevelType::Estimate => {
            level.estimate = Some(EstimatePuzzle {
                answer: 12000.0,
                unit: "ns".into(),
                bands: [0.1, 0.25, 0.5],
                worked: vec![worked],
            })
        }
        LevelType::Order => {
            level.order_puzzle = Some(OrderPuzzle {
                steps: vec!["read".into(), "write".into(), "reply".into()],
                solution: vec!["read".into(), "write".into(), "reply".into()],
                alternative_solutions: vec![vec!["write".into(), "read".into(), "reply".into()]],
                consequences: vec![worked],
            })
        }
        LevelType::Choose => {
            level.targets[0].max = Some(0.0000085);
            let mut slow = level.given.clone();
            slow.parts[0]
                .props
                .insert("mode".into(), PropertyValue::Text("slow".into()));
            let mut far = level.given.clone();
            far.connections[0].length_m = Some(3.0);
            let rows = [("a", level.given.clone()), ("b", slow), ("c", far)];
            let simulate = rows
                .iter()
                .map(|(id, _)| {
                    (
                        id.to_string(),
                        ChoiceOutcome {
                            board: BoardReference {
                                board: format!("./choice-{id}.json"),
                            },
                            reason_key: format!("path.choice.{id}"),
                        },
                    )
                })
                .collect();
            for (id, board) in rows {
                built.boards.insert(format!("./choice-{id}.json"), board);
            }
            level.choose = Some(ChoosePuzzle {
                options: vec!["a".into(), "b".into(), "c".into()],
                correct: "a".into(),
                simulate,
            });
        }
        _ => panic!(),
    }
    f
}

#[test]
fn trusted_estimate_converts_units_and_keeps_execution_bytes_separate_from_answers() {
    use cogore_content::{LevelType, PlayerAnswer};
    let f = puzzle_fixture(LevelType::Estimate);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let grader = PathGrader::new(&draft).unwrap();
    let correct = PlayerAnswer::Estimate {
        value: 12.0,
        unit: "µs".into(),
    };
    let baseline = grader
        .grade_answer("private-path", &f.request, Some(&correct))
        .unwrap();
    assert!(baseline.report().pass);
    assert_eq!(baseline.report().stars, 3);
    for (value, unit, stars) in [
        (12000.0, "ns", 3),
        (0.012, "ms", 3),
        (12.0, "μs", 3),
        (13200.0, "ns", 3),
        (15000.0, "ns", 2),
        (18000.0, "ns", 1),
        (18001.0, "ns", 0),
        (-1.0, "ns", 0),
        (12.0, "MB", 0),
    ] {
        let answer = PlayerAnswer::Estimate {
            value,
            unit: unit.into(),
        };
        let grade = grader
            .grade_answer("private-path", &f.request, Some(&answer))
            .unwrap();
        assert_eq!(grade.report().stars, stars, "{value} {unit}");
        assert_eq!(grade.report().pass, stars > 0);
        assert_eq!(grade.native_reply(), baseline.native_reply());
        assert_eq!(grade.input_hash(), baseline.input_hash());
        assert_eq!(grade.result_hash(), baseline.result_hash());
        assert_ne!(grade.grade_hash(), baseline.grade_hash());
        let wire: Value = serde_json::from_slice(&grade.to_json().unwrap()).unwrap();
        assert_eq!(wire["report"]["stars"], stars);
    }
    assert!(
        !grader
            .grade_answer("private-path", &f.request, None)
            .unwrap()
            .report()
            .pass
    );
    assert!(
        grader
            .grade_answer(
                "private-path",
                &f.request,
                Some(&PlayerAnswer::Estimate {
                    value: f64::NAN,
                    unit: "ns".into()
                })
            )
            .is_err()
    );
    let mut changed: Value = serde_json::from_slice(&f.request).unwrap();
    changed["seed"] = json!("999");
    assert!(
        grader
            .grade_answer(
                "private-path",
                &serde_json::to_vec(&changed).unwrap(),
                Some(&correct)
            )
            .is_err()
    );
}

#[test]
fn trusted_order_accepts_only_complete_checked_permutations() {
    use cogore_content::{LevelType, PlayerAnswer};
    let f = puzzle_fixture(LevelType::Order);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let grader = PathGrader::new(&draft).unwrap();
    for (steps, pass) in [
        (vec!["read", "write", "reply"], true),
        (vec!["write", "read", "reply"], true),
        (vec!["reply", "read", "write"], false),
        (vec!["read", "write"], false),
        (vec!["read", "read", "reply"], false),
        (vec!["read", "write", "extra"], false),
    ] {
        let answer = PlayerAnswer::Order {
            steps: steps.into_iter().map(str::to_owned).collect(),
        };
        let grade = grader
            .grade_answer("private-path", &f.request, Some(&answer))
            .unwrap();
        assert_eq!(grade.report().pass, pass);
        assert!(grade.report().p99_ms > 0.0);
    }
    assert!(
        !grader
            .grade_answer("private-path", &f.request, None)
            .unwrap()
            .report()
            .pass
    );
    assert!(
        !grader
            .grade_answer(
                "private-path",
                &f.request,
                Some(&PlayerAnswer::Choose {
                    option: "read".into()
                })
            )
            .unwrap()
            .report()
            .pass
    );
}

#[test]
fn trusted_choose_runs_sealed_profile_and_distance_boards_and_rejects_replacement() {
    use cogore_content::{LevelType, PlayerAnswer};
    let f = puzzle_fixture(LevelType::Choose);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let grader = PathGrader::new(&draft).unwrap();
    let mut p99 = Vec::new();
    for option in ["a", "b", "c"] {
        let request=serde_json::to_vec(&json!({"board":f.core.levels["private-path"].boards[&format!("./choice-{option}.json")]})).unwrap();
        let answer = PlayerAnswer::Choose {
            option: option.into(),
        };
        let grade = grader
            .grade_answer("private-path", &request, Some(&answer))
            .unwrap();
        assert_eq!(grade.report().pass, option == "a");
        p99.push(grade.report().p99_ms);
        if option != "a" {
            assert!(
                grader
                    .grade_answer("private-path", &f.request, Some(&answer))
                    .is_err()
            );
        }
    }
    assert!(p99[1] > p99[0]);
    assert!(p99[2] > p99[0]);
    assert_ne!(p99[1], p99[2]);
    assert!(
        !grader
            .grade_answer("private-path", &f.request, None)
            .unwrap()
            .report()
            .pass
    );
    assert!(
        !grader
            .grade_answer(
                "private-path",
                &f.request,
                Some(&PlayerAnswer::Choose {
                    option: "absent".into()
                })
            )
            .unwrap()
            .report()
            .pass
    );
    let mut changed: Value = serde_json::from_slice(&f.request).unwrap();
    changed["selection"] =
        json!({"controls":[{"kind":"profile","controlId":"rate","profileId":"eth.slow"}]});
    assert!(
        grader
            .grade_answer(
                "private-path",
                &serde_json::to_vec(&changed).unwrap(),
                Some(&PlayerAnswer::Choose { option: "a".into() })
            )
            .is_err()
    );
}

#[test]
fn puzzle_admission_rejects_false_math_bounds_and_incomplete_option_sets() {
    use cogore_content::LevelType;
    for mode in 0..8 {
        let mut f = puzzle_fixture(if mode < 4 {
            LevelType::Estimate
        } else if mode < 6 {
            LevelType::Order
        } else {
            LevelType::Choose
        });
        let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
        match mode {
            0 => level.estimate.as_mut().unwrap().worked[0].result = 42.0,
            1 => level.estimate.as_mut().unwrap().bands = [0.1, 0.5, 1.0],
            2 => level.estimate.as_mut().unwrap().worked[0].operands = vec![12000.0, 0.0],
            3 => level.estimate.as_mut().unwrap().worked[0].unit = "ms".into(),
            4 => {
                level.order_puzzle.as_mut().unwrap().solution =
                    vec!["read".into(), "read".into(), "reply".into()]
            }
            5 => level.order_puzzle.as_mut().unwrap().consequences.clear(),
            6 => {
                level.choose.as_mut().unwrap().simulate.remove("c");
            }
            _ => {
                level
                    .choose
                    .as_mut()
                    .unwrap()
                    .simulate
                    .get_mut("b")
                    .unwrap()
                    .reason_key = "path.choice.a".into()
            }
        }
        if mode == 2 {
            let draft = DraftPathPack::prepare(f.input()).unwrap();
            let grader = PathGrader::new(&draft).unwrap();
            assert!(
                grader
                    .grade_answer(
                        "private-path",
                        &f.request,
                        Some(&cogore_content::PlayerAnswer::Estimate {
                            value: 12.0,
                            unit: "us".into()
                        })
                    )
                    .is_err()
            );
        } else {
            assert!(DraftPathPack::prepare(f.input()).is_err(), "{mode}");
        }
    }
}

#[test]
fn board_grade_rejects_puzzle_answer_and_grade_hash_binds_pack_identity() {
    use cogore_content::PlayerAnswer;
    let f = Fixture::graded(false);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native.session("private-path", 1).unwrap();
    assert!(
        session
            .grade(
                &f.request,
                Some(&PlayerAnswer::Choose { option: "a".into() })
            )
            .is_err()
    );
    let first = session.grade(&f.request, None).unwrap();
    let second = session.grade(&f.request, None).unwrap();
    assert_eq!(first.grade_hash(), second.grade_hash());
    assert_eq!(first.to_json().unwrap(), second.to_json().unwrap());
    let mut changed = Fixture::graded(false);
    changed.core.content_version = "test.path.2".into();
    let draft = DraftPathPack::prepare(changed.input()).unwrap();
    let other = draft
        .native
        .session("private-path", 1)
        .unwrap()
        .grade(&changed.request, None)
        .unwrap();
    assert_eq!(first.input_hash(), other.input_hash());
    assert_eq!(first.result_hash(), other.result_hash());
    assert_ne!(first.grade_hash(), other.grade_hash());
}

#[test]
fn checked_native_grade_retains_common_header_validation() {
    for mode in 0..8 {
        let mut f = Fixture::graded(false);
        let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
        match mode {
            0 => level.order = 0,
            1 => level.difficulty = 0,
            2 => level.slug = "bad slug".into(),
            3 => level.concepts = vec![],
            4 => level.reference = level.naive.clone(),
            5 => level.naive.board = "../outside.json".into(),
            6 => level.limits.allowed_parts = vec!["not-in-catalog".into()],
            _ => level.limits.budget_usd_per_month = Some(-1.0),
        }
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        let session = draft.native.session("private-path", 1).unwrap();
        assert!(session.grade(&f.request, None).is_err(), "{mode}");
    }
}

#[test]
#[ignore = "Writes private native grading fixtures for a real WASM browser check."]
fn emit_path_grade_browser_fixtures() {
    use cogore_content::{LevelType, PlayerAnswer};
    use std::path::PathBuf;
    let output = PathBuf::from(
        std::env::var_os("PATH_GRADE_FIXTURES").expect("Set a private output directory."),
    );
    for (name, kind) in [
        ("build", LevelType::Build),
        ("tune", LevelType::Tune),
        ("estimate", LevelType::Estimate),
        ("order", LevelType::Order),
        ("choose", LevelType::Choose),
    ] {
        let mut f = if matches!(kind, LevelType::Build | LevelType::Tune) {
            let mut f = Fixture::graded(false);
            f.core
                .levels
                .get_mut("private-path")
                .unwrap()
                .spec
                .level_type = kind;
            f
        } else {
            puzzle_fixture(kind)
        };
        if let Some(modules) = std::env::var_os("PATH_GRADE_MODULES") {
            let root = PathBuf::from(modules);
            f.files.clear();
            let mut asset = |path: &str| {
                let bytes = std::fs::read(root.join(path)).unwrap();
                insert(&mut f.files, path.into(), &bytes, RESOURCE_LIMIT).unwrap()
            };
            let grade = if root.join("modules/grade.js").exists() {
                Some(cogore_content::PathGradeModuleAssets {
                    js: asset("modules/grade.js"),
                    wasm: asset("modules/cogore_sim_path_grade_wasm_bg.wasm"),
                })
            } else {
                None
            };
            f.modules = PathModuleAssets {
                grade,
                core_js: asset("modules/core.js"),
                core_wasm: asset("modules/cogore_sim_wasm_bg.wasm"),
                labs_js: asset("modules/labs.js"),
                labs_wasm: asset("modules/cogore_sim_path_wasm_bg.wasm"),
            };
        }
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        let grader = PathGrader::new(&draft).unwrap();
        let directory = output.join(name);
        std::fs::create_dir_all(&directory).unwrap();
        for (path, bytes) in draft.files() {
            let path = directory.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        std::fs::write(directory.join("manifest.json"), draft.manifest_bytes()).unwrap();
        let answers: Vec<Option<PlayerAnswer>> = match kind {
            LevelType::Estimate => vec![
                Some(PlayerAnswer::Estimate {
                    value: 12.0,
                    unit: "µs".into(),
                }),
                Some(PlayerAnswer::Estimate {
                    value: 15000.0,
                    unit: "ns".into(),
                }),
                Some(PlayerAnswer::Estimate {
                    value: 18000.0,
                    unit: "ns".into(),
                }),
                Some(PlayerAnswer::Estimate {
                    value: 18001.0,
                    unit: "ns".into(),
                }),
                Some(PlayerAnswer::Estimate {
                    value: 12.0,
                    unit: "MB".into(),
                }),
                None,
            ],
            LevelType::Order => vec![
                Some(PlayerAnswer::Order {
                    steps: vec!["read".into(), "write".into(), "reply".into()],
                }),
                Some(PlayerAnswer::Order {
                    steps: vec!["write".into(), "read".into(), "reply".into()],
                }),
                Some(PlayerAnswer::Order {
                    steps: vec!["read".into(), "read".into(), "reply".into()],
                }),
                None,
            ],
            LevelType::Choose => vec![
                Some(PlayerAnswer::Choose { option: "a".into() }),
                Some(PlayerAnswer::Choose { option: "b".into() }),
                Some(PlayerAnswer::Choose { option: "c".into() }),
                Some(PlayerAnswer::Choose {
                    option: "absent".into(),
                }),
                None,
            ],
            _ => vec![None],
        };
        let mut cases = Vec::new();
        for answer in answers {
            let request = if let Some(PlayerAnswer::Choose { option }) = &answer {
                f.core.levels["private-path"]
                    .boards
                    .get(&format!("./choice-{option}.json"))
                    .map(|board| serde_json::to_vec(&json!({"board":board})).unwrap())
                    .unwrap_or_else(|| f.request.clone())
            } else {
                f.request.clone()
            };
            let grade = grader
                .grade_answer("private-path", &request, answer.as_ref())
                .unwrap();
            let board_check = f.modules.grade.as_ref().map(|_| {
                let host = draft
                    .native
                    .grader_from_build("private-path", 1, |_| {
                        panic!("Board validation must not execute a simulation.")
                    })
                    .unwrap();
                let parsed: Value = serde_json::from_slice(&request).unwrap();
                let board = serde_json::to_vec(&parsed["board"]).unwrap();
                serde_json::to_string(&host.check_board("private-path", 1, &board).unwrap())
                    .unwrap()
            });
            cases.push(json!({"request":String::from_utf8(request).unwrap(),"answer":serde_json::to_string(&answer).unwrap(),"reply":String::from_utf8(grade.to_json().unwrap()).unwrap(),"run":String::from_utf8(grade.native_reply().to_vec()).unwrap(),"boardCheck":board_check}));
        }
        std::fs::write(directory.join("proof.json"),serde_json::to_vec(&json!({"levelId":"private-path","modules":draft.manifest.path.as_ref().map(|_|&f.modules).unwrap(),"manifestSha256":cogore_content::sha256(draft.manifest_bytes()),"cases":cases})).unwrap()).unwrap();
    }
}

fn puzzle_author_fixture(
    kind: cogore_content::LevelType,
) -> (Fixture, BTreeMap<String, PathAuthorFixtures>) {
    use cogore_content::{LevelType, PlayerAnswer};
    let mut f = puzzle_fixture(kind);
    let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
    level.alternatives.clear();
    let mut requests = BTreeMap::new();
    let mut answers = BTreeMap::new();
    if kind == LevelType::Order {
        requests.insert(level.reference.board.clone(), f.request.clone());
        requests.insert(level.naive.board.clone(), f.request.clone());
        answers.insert(
            level.reference.board.clone(),
            PlayerAnswer::Order {
                steps: level.order_puzzle.as_ref().unwrap().solution.clone(),
            },
        );
        answers.insert(
            level.naive.board.clone(),
            PlayerAnswer::Order {
                steps: vec!["reply".into(), "write".into(), "read".into()],
            },
        );
    } else {
        let choose = level.choose.as_ref().unwrap().clone();
        let reference_path = level.reference.board.clone();
        let naive_path = level.naive.board.clone();
        for (option, outcome) in &choose.simulate {
            let request = serde_json::to_vec(
                &json!({"board":f.core.levels["private-path"].boards[&outcome.board.board]}),
            )
            .unwrap();
            requests.insert(outcome.board.board.clone(), request.clone());
            answers.insert(
                outcome.board.board.clone(),
                PlayerAnswer::Choose {
                    option: option.clone(),
                },
            );
            if option == "a" {
                requests.insert(reference_path.clone(), request.clone());
                answers.insert(
                    reference_path.clone(),
                    PlayerAnswer::Choose {
                        option: option.clone(),
                    },
                );
            }
            if option == "b" {
                requests.insert(naive_path.clone(), request);
                answers.insert(
                    naive_path.clone(),
                    PlayerAnswer::Choose {
                        option: option.clone(),
                    },
                );
            }
        }
    }
    let level = &f.core.levels["private-path"].spec;
    let fixtures = BTreeMap::from([(
        "private-path".into(),
        PathAuthorFixtures {
            requests,
            answers,
            naive_failure: crate::source::ExpectedFailure {
                concept: level.concepts[0].clone(),
                part: None,
                metric: Some(
                    if kind == LevelType::Order {
                        "answer"
                    } else {
                        "p99"
                    }
                    .into(),
                ),
                text_key: Some(
                    if kind == LevelType::Order {
                        "sim.answer.incorrect"
                    } else {
                        "sim.path.target"
                    }
                    .into(),
                ),
            },
        },
    )]);
    (f, fixtures)
}

#[test]
fn order_and_choose_author_proof_runs_all_consequences_and_requires_real_causes() {
    use cogore_content::LevelType;
    for kind in [LevelType::Order, LevelType::Choose] {
        let (f, fixtures) = puzzle_author_fixture(kind);
        let checked = ValidatedPathAuthorPack::check(f.input(), &fixtures).unwrap();
        let evidence = &checked.evidence()["private-path"];
        assert_eq!(evidence.reference().report().stars, 3);
        assert!(!evidence.naive().report().pass);
        assert!(!evidence.blank().report().pass);
        if kind == LevelType::Choose {
            assert_eq!(evidence.choices().len(), 3);
            for (id, grade) in evidence.choices() {
                if id != "a" {
                    assert!(grade.report().targets.iter().any(|row| !row.pass));
                }
            }
        }
    }
}

#[test]
fn choose_author_rejects_passing_wrong_board_duplicate_cause_and_missing_answer() {
    use cogore_content::LevelType;
    for mode in 0..3 {
        let (mut f, mut fixtures) = puzzle_author_fixture(LevelType::Choose);
        if mode < 2 {
            let built = f.core.levels.get_mut("private-path").unwrap();
            let board = if mode == 0 {
                built.spec.given.clone()
            } else {
                let mut board = built.boards["./choice-b.json"].clone();
                board.connections[0].length_m = Some(1.0);
                board
            };
            built.boards.insert("./choice-c.json".into(), board.clone());
            fixtures.get_mut("private-path").unwrap().requests.insert(
                "./choice-c.json".into(),
                serde_json::to_vec(&json!({"board":board})).unwrap(),
            );
        } else {
            fixtures
                .get_mut("private-path")
                .unwrap()
                .answers
                .remove("./choice-c.json");
        }
        assert!(
            ValidatedPathAuthorPack::check(f.input(), &fixtures).is_err(),
            "{mode}"
        );
    }
}

#[test]
fn estimate_unproved_publication_fails_and_hint_three_caps_public_grade() {
    use cogore_content::{LevelType, PlayerAnswer};
    let f = puzzle_fixture(LevelType::Estimate);
    let (_, fixtures) = Fixture::authored();
    assert!(ValidatedPathAuthorPack::check(f.input(), &fixtures).is_err());
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native().session("private-path", 1).unwrap();
    let mut request: Value = serde_json::from_slice(&f.request).unwrap();
    request["options"] = json!({"hintTier":3});
    let answer = PlayerAnswer::Estimate {
        value: 12.0,
        unit: "µs".into(),
    };
    let grade = session
        .grade(&serde_json::to_vec(&request).unwrap(), Some(&answer))
        .unwrap();
    assert!(grade.report().pass);
    assert_eq!(grade.report().stars, 2);
    let mut board = Fixture::graded(false);
    let draft = DraftPathPack::prepare(board.input()).unwrap();
    let first = PathGrader::new(&draft)
        .unwrap()
        .measure("private-path", &board.request)
        .unwrap();
    let report = first.report();
    board.core.levels.get_mut("private-path").unwrap().par = cogore_content::ParValues {
        cost_usd_month: report.cost_usd_month,
        p99_ms: report.p99_ms,
        parts: report.parts,
    };
    let draft = DraftPathPack::prepare(board.input()).unwrap();
    let mut request: Value = serde_json::from_slice(&board.request).unwrap();
    request["options"] = json!({"hintTier":3});
    assert_eq!(
        draft
            .native()
            .session("private-path", 1)
            .unwrap()
            .grade(&serde_json::to_vec(&request).unwrap(), None)
            .unwrap()
            .report()
            .stars,
        2
    );
}

fn split_grade_fixture() -> Fixture {
    let mut f = Fixture::graded(false);
    let js = insert(
        &mut f.files,
        "modules/grade.js".into(),
        b"export const file = new URL('grade.wasm', import.meta.url);",
        RESOURCE_LIMIT,
    )
    .unwrap();
    let wasm = insert(
        &mut f.files,
        "modules/grade.wasm".into(),
        b"\0asm\x01\0\0\0",
        RESOURCE_LIMIT,
    )
    .unwrap();
    f.modules.grade = Some(cogore_content::PathGradeModuleAssets { js, wasm });
    f
}

#[test]
fn path_split_grade_matches_direct_native_and_binds_level_generation() {
    use std::{cell::Cell, rc::Rc};
    let f = split_grade_fixture();
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native.session("private-path", 9).unwrap();
    let expected = session.grade(&f.request, None).unwrap().to_json().unwrap();
    let calls = Rc::new(Cell::new(0));
    let counter = Rc::clone(&calls);
    let split = draft
        .native
        .grader_from_build("private-path", 9, move |request| {
            counter.set(counter.get() + 1);
            String::from_utf8(session.run_for_grade(request.as_bytes())?)
                .map_err(|e| PathError::at("test", e.to_string()))
        })
        .unwrap();
    assert!(split.grade("foreign-level", 9, &f.request, None).is_err());
    assert!(split.grade("private-path", 8, &f.request, None).is_err());
    assert_eq!(calls.get(), 0);
    assert_eq!(
        split
            .grade("private-path", 9, &f.request, None)
            .unwrap()
            .to_json()
            .unwrap(),
        expected
    );
    assert_eq!(calls.get(), 1);
}

#[test]
fn path_split_grade_rejects_forged_input_and_result_hashes() {
    for input_hash in [true, false] {
        let f = split_grade_fixture();
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        let session = draft.native.session("private-path", 1).unwrap();
        let split = draft
            .native
            .grader_from_build("private-path", 1, move |request| {
                let bytes = session.run_for_grade(request.as_bytes())?;
                let mut result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                if input_hash {
                    result["result"]["identity"]["inputHash"] = json!("0".repeat(64));
                } else {
                    result["result"]["resultHash"] = json!("0".repeat(64));
                }
                Ok(serde_json::to_string(&result).unwrap())
            })
            .unwrap();
        let error = split
            .grade("private-path", 1, &f.request, None)
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.contains(if input_hash {
                "another input"
            } else {
                "complete identity"
            }),
            "{error}"
        );
    }
}

#[test]
fn path_split_grade_recovers_after_executor_failure_without_session_change() {
    use std::{cell::Cell, rc::Rc};
    let f = split_grade_fixture();
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native.session("private-path", 1).unwrap();
    let expected = session.grade(&f.request, None).unwrap().to_json().unwrap();
    let first = Rc::new(Cell::new(true));
    let split = draft
        .native
        .grader_from_build("private-path", 1, move |request| {
            if first.replace(false) {
                return Err(PathError::at("test", "Injected executor failure."));
            }
            String::from_utf8(session.run_for_grade(request.as_bytes())?)
                .map_err(|e| PathError::at("test", e.to_string()))
        })
        .unwrap();
    assert!(split.grade("private-path", 1, &f.request, None).is_err());
    assert_eq!(
        split
            .grade("private-path", 1, &f.request, None)
            .unwrap()
            .to_json()
            .unwrap(),
        expected
    );
}

#[test]
fn path_split_grade_requires_optional_build_assets_but_old_native_stays_valid() {
    let f = Fixture::graded(false);
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    assert!(
        draft
            .native
            .grader_from_build("private-path", 1, |_| unreachable!())
            .is_err()
    );
    assert!(
        draft
            .native
            .session("private-path", 1)
            .unwrap()
            .grade(&f.request, None)
            .is_ok()
    );
    let bytes = serde_json::to_vec(&f.modules).unwrap();
    assert!(!String::from_utf8(bytes.clone()).unwrap().contains("grade"));
    let mut invalid: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    invalid["grade"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<PathModuleAssets>(invalid).is_err());
}

#[test]
fn path_split_grade_module_closure_rejects_extra_changed_and_over_budget_assets() {
    let f = split_grade_fixture();
    let mut data = f.input();
    let mut changed = f.files.clone();
    let name = f.modules.grade.as_ref().unwrap().js.path.clone();
    changed.get_mut(&name).unwrap()[0] ^= 1;
    data.module_bytes = &changed;
    assert!(DraftPathPack::prepare(data).is_err());
    let mut data = f.input();
    data.modules.grade.as_mut().unwrap().wasm.bytes = RESOURCE_LIMIT as u64 + 1;
    assert!(DraftPathPack::prepare(data).is_err());
    let mut data = f.input();
    data.modules.grade.as_mut().unwrap().wasm.path = data.modules.labs_wasm.path.clone();
    assert!(DraftPathPack::prepare(data).is_err());
}

#[test]
fn path_split_low_level_run_cannot_certify_a_malformed_worked_answer() {
    let mut f = puzzle_fixture(cogore_content::LevelType::Estimate);
    let level = &mut f.core.levels.get_mut("private-path").unwrap().spec;
    level.estimate.as_mut().unwrap().worked[0].operands[0] += 1.0;
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native.session("private-path", 1).unwrap();
    // A low-level engine reply checks physics, not authored answer semantics.
    assert!(
        session
            .run(&f.request, cogore_sim::labs::path::PathRunDetail::Summary)
            .is_ok()
    );
    assert!(
        session
            .grade(
                &f.request,
                Some(&cogore_content::PlayerAnswer::Estimate {
                    value: 12.0,
                    unit: "us".into()
                })
            )
            .is_err()
    );
    let grader = PathGrader::new(&draft).unwrap();
    assert!(
        grader
            .grade_answer(
                "private-path",
                &f.request,
                Some(&cogore_content::PlayerAnswer::Estimate {
                    value: 12.0,
                    unit: "us".into()
                })
            )
            .is_err()
    );
    assert!(
        grader
            .measure_answer(
                "private-path",
                &f.request,
                Some(&cogore_content::PlayerAnswer::Estimate {
                    value: 12.0,
                    unit: "us".into()
                })
            )
            .is_err()
    );
}

fn estimate_author_fixture() -> (Fixture, BTreeMap<String, PathAuthorFixtures>) {
    use cogore_content::{LevelType, PlayerAnswer};
    let mut f = puzzle_fixture(LevelType::Estimate);
    let built = f.core.levels.get_mut("private-path").unwrap();
    let puzzle = built.spec.estimate.as_mut().unwrap();
    puzzle.answer = 4.776;
    puzzle.unit = "ns".into();
    puzzle.worked=serde_json::from_value(json!([{"operation":"identity","operands":[4.776],"result":4.776,"unit":"ns","textKey":"test.actualTime"}])).unwrap();
    let reference = built.spec.reference.board.clone();
    let naive = built.spec.naive.board.clone();
    let alternative = built.spec.alternatives[0].board.clone();
    let given = built.spec.given.clone();
    let mut other = given.clone();
    other.connections[0].length_m = Some(2.0);
    built.boards.insert(reference.clone(), given.clone());
    built.boards.insert(naive.clone(), given.clone());
    built.boards.insert(alternative.clone(), other.clone());
    let requests = BTreeMap::from([
        (
            reference.clone(),
            serde_json::to_vec(&json!({"board":given})).unwrap(),
        ),
        (
            naive.clone(),
            serde_json::to_vec(&json!({"board":given})).unwrap(),
        ),
        (
            alternative.clone(),
            serde_json::to_vec(&json!({"board":other})).unwrap(),
        ),
    ]);
    let correct = PlayerAnswer::Estimate {
        value: 4.776,
        unit: "ns".into(),
    };
    let answers = BTreeMap::from([
        (reference, correct.clone()),
        (
            naive,
            PlayerAnswer::Estimate {
                value: 4776.0,
                unit: "ns".into(),
            },
        ),
        (alternative, correct),
    ]);
    let fixtures = BTreeMap::from([(
        "private-path".into(),
        PathAuthorFixtures {
            requests,
            answers,
            naive_failure: crate::source::ExpectedFailure {
                concept: built.spec.concepts[0].clone(),
                part: None,
                metric: Some("answer".into()),
                text_key: Some("sim.answer.incorrect".into()),
            },
        },
    )]);
    (f, fixtures)
}
#[test]
fn estimate_author_proves_two_physical_designs_and_keeps_player_board_fixed() {
    let (f, fixtures) = estimate_author_fixture();
    let checked = ValidatedPathAuthorPack::check(f.input(), &fixtures).unwrap();
    let evidence = &checked.evidence()["private-path"];
    assert!(evidence.reference().report().pass);
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(!evidence.naive().report().pass);
    assert!(!evidence.blank().report().pass);
    assert_eq!(evidence.alternatives().len(), 1);
    assert_ne!(
        evidence.reference().report().p99_ms,
        evidence.alternatives()[0].report().p99_ms
    );
    let built = &f.core.levels["private-path"];
    let alternative = &built.spec.alternatives[0].board;
    let session = checked.draft().native().session("private-path", 1).unwrap();
    assert!(
        session
            .grade(
                &fixtures["private-path"].requests[alternative],
                fixtures["private-path"].answers.get(alternative)
            )
            .is_err()
    );
    assert!(
        session
            .grade_author_board(
                &f.request,
                fixtures["private-path"].answers.get(alternative),
                "./not-sealed.json",
                true
            )
            .is_err()
    );
}
#[test]
fn estimate_author_rejects_wrong_physics_layout_only_and_caller_board_replacement() {
    for mode in 0..5 {
        let (mut f, mut fixtures) = estimate_author_fixture();
        let built = f.core.levels.get_mut("private-path").unwrap();
        let reference = built.spec.reference.board.clone();
        let alternative = built.spec.alternatives[0].board.clone();
        let data = fixtures.get_mut("private-path").unwrap();
        match mode {
            0 => {
                let estimate = built.spec.estimate.as_mut().unwrap();
                estimate.answer *= 2.0;
                estimate.worked[0].operands[0] *= 2.0;
                estimate.worked[0].result *= 2.0;
            }
            1 => {
                let mut board = built.boards[&reference].clone();
                board.parts[0].x += 100.0;
                built.boards.insert(alternative.clone(), board.clone());
                data.requests.insert(
                    alternative.clone(),
                    serde_json::to_vec(&json!({"board":board})).unwrap(),
                );
            }
            2 => {
                data.requests
                    .insert(alternative.clone(), data.requests[&reference].clone());
            }
            3 => {
                built.boards.remove(&alternative);
            }
            _ => {
                built.spec.targets.push(cogore_content::Target {
                    metric: cogore_content::Metric::P50,
                    class: None,
                    min: None,
                    max: Some(10.0),
                });
            }
        }
        assert!(
            ValidatedPathAuthorPack::check(f.input(), &fixtures).is_err(),
            "{mode}"
        );
    }
}

fn sealed_choice_source_fixture() -> Fixture {
    let mut f = puzzle_fixture(cogore_content::LevelType::Choose);
    let extra = split_grade_fixture();
    f.modules.grade = extra.modules.grade;
    for (name, bytes) in extra
        .files
        .into_iter()
        .filter(|(name, _)| name.contains("grade"))
    {
        f.files.insert(name, bytes);
    }
    let built = f.core.levels.get_mut("private-path").unwrap();
    let given = built.spec.given.clone();
    let mut policies: Value = serde_json::from_slice(&f.policies).unwrap();
    let base = policies["private-path"].clone();
    for (option, size) in [("a", 64), ("b", 128), ("c", 256)] {
        let reference = format!("./choice-{option}.json");
        built.boards.insert(reference.clone(), given.clone());
        let mut source: Value = serde_json::from_slice(&f.sources["private-path"]).unwrap();
        source["workload"]["message"]["bytes"] = json!(size);
        policies["private-path"]["choiceSources"][option] = json!({
            "board": reference, "source": source, "policy": base,
        });
    }
    f.policies = serde_json::to_vec(&policies).unwrap();
    f.request = serde_json::to_vec(&json!({"board": given})).unwrap();
    f
}

#[test]
fn choice_sources_bind_same_board_to_each_sealed_workload_and_direct_grade() {
    use cogore_content::PlayerAnswer;
    let f = sealed_choice_source_fixture();
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native.session("private-path", 1).unwrap();
    let executor = draft.native.session("private-path", 1).unwrap();
    let split = draft
        .native
        .grader_from_build("private-path", 1, move |request| {
            String::from_utf8(executor.run_for_grade(request.as_bytes())?)
                .map_err(|e| PathError::at("test", e.to_string()))
        })
        .unwrap();
    let mut hashes = std::collections::BTreeSet::new();
    let mut times = vec![];
    for option in ["a", "b", "c"] {
        let answer = PlayerAnswer::Choose {
            option: option.into(),
        };
        let direct = session.grade(&f.request, Some(&answer)).unwrap();
        let grade = split
            .grade("private-path", 1, &f.request, Some(&answer))
            .unwrap();
        assert_eq!(grade.to_json().unwrap(), direct.to_json().unwrap());
        hashes.insert(direct.input_hash().clone());
        times.push(direct.report().p99_ms);
    }
    assert_eq!(hashes.len(), 3);
    assert!(times[0] < times[1] && times[1] < times[2]);
    assert!(
        !split
            .grade("private-path", 1, &f.request, None)
            .unwrap()
            .report()
            .pass
    );
}

#[test]
fn choice_sources_reject_swapped_option_reply_and_hashes_before_grade() {
    use cogore_content::PlayerAnswer;
    for mode in 0..4 {
        let f = sealed_choice_source_fixture();
        let draft = DraftPathPack::prepare(f.input()).unwrap();
        let session = draft.native.session("private-path", 1).unwrap();
        let split = draft
            .native
            .grader_from_build("private-path", 1, move |request| {
                let mut payload: Value = serde_json::from_str(request).unwrap();
                if mode < 2 {
                    payload["choice"] = json!("b");
                }
                let raw = serde_json::to_vec(&payload).unwrap();
                let output = session.run_for_grade(&raw)?;
                if mode < 2 {
                    return Ok(String::from_utf8(output).unwrap());
                }
                let mut result: Value = serde_json::from_slice(&output).unwrap();
                if mode == 2 {
                    result["result"]["identity"]["inputHash"] = json!("0".repeat(64));
                } else {
                    result["result"]["resultHash"] = json!("0".repeat(64));
                }
                Ok(serde_json::to_string(&result).unwrap())
            })
            .unwrap();
        assert!(
            split
                .grade(
                    "private-path",
                    1,
                    &f.request,
                    Some(&PlayerAnswer::Choose { option: "a".into() })
                )
                .is_err(),
            "{mode}"
        );
    }
}

#[test]
fn choice_execution_requires_closed_payload_and_known_option() {
    let f = sealed_choice_source_fixture();
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let session = draft.native.session("private-path", 1).unwrap();
    let request: Value = serde_json::from_slice(&f.request).unwrap();
    let good = json!({"request":request,"choice":"a"});
    let expected = session
        .run_for_grade(&serde_json::to_vec(&good).unwrap())
        .unwrap();
    for bad in [
        json!({"request":request}),
        json!({"request":request,"choice":"absent"}),
        json!({"request":request,"choice":"a","source":{}}),
        json!({"request":{"board":request["board"],"policy":{}},"choice":"a"}),
    ] {
        assert!(
            session
                .run_for_grade(&serde_json::to_vec(&bad).unwrap())
                .is_err()
        );
        assert_eq!(
            session
                .run_for_grade(&serde_json::to_vec(&good).unwrap())
                .unwrap(),
            expected
        );
    }
    let other = split_grade_fixture();
    let draft = DraftPathPack::prepare(other.input()).unwrap();
    let session = draft.native.session("private-path", 1).unwrap();
    assert!(
        session
            .run_for_grade(&serde_json::to_vec(&good).unwrap())
            .is_err()
    );
}

#[test]
fn choice_sources_reject_unused_source_and_policy_corruption_at_load() {
    for mode in 0..6 {
        let mut f = sealed_choice_source_fixture();
        let mut policies: Value = serde_json::from_slice(&f.policies).unwrap();
        let row = &mut policies["private-path"]["choiceSources"]["c"];
        match mode {
            0 => row["source"]["workload"]["message"]["bytes"] = json!(64.00000001),
            1 => row["source"]["physics"]["sha256"] = json!("0".repeat(64)),
            2 => row["policy"]["baseline"]["parts"][0]["x"] = json!(123),
            3 => row["board"] = json!("./choice-a.json"),
            4 => {
                policies["private-path"]["choiceSources"]
                    .as_object_mut()
                    .unwrap()
                    .remove("c");
            }
            _ => policies["private-path"]["choiceSources"] = Value::Null,
        }
        f.policies = serde_json::to_vec(&policies).unwrap();
        assert!(DraftPathPack::prepare(f.input()).is_err(), "{mode}");
    }
}

fn load_resealed_test_core(
    draft: &DraftPathPack,
    bytes: Vec<u8>,
) -> std::result::Result<cogore_sim::labs::path::CheckedPathPack, PathError> {
    let mut files = draft.files.clone();
    let mut manifest = draft.manifest.clone();
    manifest.core.bytes = bytes.len() as u64;
    manifest.core.sha256 = sha256(&bytes);
    files.insert(manifest.core.path.clone(), bytes);
    let path = manifest.path.as_mut().unwrap();
    let mut resources: PathPackResources = serde_json::from_slice(&files[&path.path]).unwrap();
    resources.core = manifest.core.clone();
    let resources = serde_json::to_vec(&resources).unwrap();
    path.bytes = resources.len() as u64;
    path.sha256 = sha256(&resources);
    files.insert(path.path.clone(), resources);
    let manifest = serde_json::to_vec(&manifest).unwrap();
    let deployment = PathDeployment::from_build(
        PhysicsHash::new(sha256(&manifest)).unwrap(),
        draft.native.module_assets(),
    )?;
    deployment.load(&manifest, |asset, max| {
        let bytes = files.get(&asset.path).unwrap();
        assert!(bytes.len() <= max);
        Ok(bytes.clone())
    })
}

#[test]
fn sealed_core_rejects_escaped_board_choice_property_duplicates_and_rounded_altitude() {
    let f = sealed_choice_source_fixture();
    let draft = DraftPathPack::prepare(f.input()).unwrap();
    let core = String::from_utf8(draft.files[&draft.manifest.core.path].clone()).unwrap();
    let body_at = core.find("\"levels\":").unwrap();
    let prefix = &core[..body_at];
    let body = &core[body_at..];
    let consequence = serde_json::to_string(
        &f.core.levels["private-path"]
            .spec
            .choose
            .as_ref()
            .unwrap()
            .simulate["a"],
    )
    .unwrap();
    for (needle, replacement) in [
        (
            "\"boards\":{",
            "\"boards\":{\"./choice-\\u0061.json\":{},".into(),
        ),
        (
            "\"simulate\":{",
            format!("\"simulate\":{{\"\\u0061\":{consequence},"),
        ),
        ("\"props\":{", "\"props\":{\"mo\\u0064e\":\"fast\",".into()),
        ("\"altitudeMm\":0.0", "\"altitudeMm\":1e-999".into()),
    ] {
        assert!(body.contains(needle), "{needle}");
        let changed = format!("{prefix}{}", body.replacen(needle, &replacement, 1));
        assert!(
            load_resealed_test_core(&draft, changed.into_bytes()).is_err(),
            "{needle}"
        );
    }
    assert!(load_resealed_test_core(&draft, core.into_bytes()).is_ok());
}
