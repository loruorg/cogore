//! Round C1: a challenge whose stages are Path levels validates and builds
//! with the generic challenge rules (carried boards, segments, burn-in).
//! The fixture uses the light-01 assets in a private content root.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const ID: &str = "trading-link";
const MS: u64 = 1_000_000_000;

fn real() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: impl AsRef<Path>) -> Value {
    serde_json::from_slice(&fs::read(path.as_ref()).unwrap()).unwrap()
}
fn write(path: impl AsRef<Path>, value: &Value) {
    fs::create_dir_all(path.as_ref().parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}
#[cfg(unix)]
fn link(from: &Path, to: &Path) {
    std::os::unix::fs::symlink(from, to).unwrap();
}

struct Root {
    dir: PathBuf,
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn zone(detector: &str) -> Value {
    json!({
        "id": "lightOps0001", "type": "zone.region", "x": 0.0, "y": 0.0, "w": 100.0, "h": 100.0,
        "parent": null, "props": { "detector": detector }, "locked": false
    })
}

/// A private root: shared catalog, prices, levels and concepts from the real
/// tree; the challenge, its text and its Path assets in new folders.
fn root(burn_in_events: Value) -> Root {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cogore-c1-challenge-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let content = dir.join("packages/content");
    fs::create_dir_all(&content).unwrap();
    let source = real().join("packages/content");
    for name in [
        "catalog",
        "prices",
        "levels",
        "concepts",
        "core",
        "daily-reserve",
    ] {
        link(&source.join(name), &content.join(name));
    }
    let level = read(source.join("levels/light/light-01.json"));
    let policies = read(source.join("path/light-01/board-policies.json"));
    let mut policy = policies["light-01"].clone();
    policy.as_object_mut().unwrap().remove("answerMeasure");
    // Given: glass link, two towers and a detector zone. The microwave link
    // is a candidate the player draws.
    let mut given = level["given"].clone();
    let links = given["connections"].as_array_mut().unwrap();
    let at = links
        .iter()
        .position(|row| row["id"] == "lightRadioC1")
        .unwrap();
    let microwave = links.remove(at);
    given["zones"] = json!([zone("slow")]);
    policy["baseline"] = given.clone();
    policy["connections"]
        .as_array_mut()
        .unwrap()
        .retain(|row| row["connectionId"] != "lightRadioC1");
    policy["build"] = json!({
        "optionalParts": ["lightRadio01", "lightRadio02"],
        "candidateConnections": [{ "connection": microwave, "segmentId": "microwaveWire", "length": "explicit" }],
        "routes": [{ "slot": "microwave", "routeIds": ["microwave", "glass"] }],
        "knobs": [{ "owner": "lightOps0001", "prop": "detector", "values": {
            "slow": { "detectPs": (20 * MS).to_string() },
            "medium": { "detectPs": (3 * MS).to_string() },
            "fast": { "detectPs": MS.to_string() }
        } }]
    });
    let assets = content.join("path").join(ID);
    fs::create_dir_all(&assets).unwrap();
    for name in ["physics.json", "part-map.json"] {
        fs::copy(source.join("path/light-01").join(name), assets.join(name)).unwrap();
    }
    write(
        assets.join("board-policies.json"),
        &json!({
            format!("{ID}-s1"): policy, format!("{ID}-s2"): policy,
            format!("{ID}-s3"): policy, format!("{ID}-s4"): policy
        }),
    );
    // Stage levels.
    // Three orders by tower and one settlement by glass in each round.
    let mut base_source = level["lab"]["source"].clone();
    for row in base_source["workload"]["sources"].as_array_mut().unwrap() {
        if row["id"] == "microwave" {
            row["count"] = json!(3);
        }
    }
    let stage = |name: &str, targets: Value, scenario: bool, events: Value| {
        let mut source = base_source.clone();
        if scenario {
            source["scenario"] = json!({
                "rounds": { "kind": "periodic", "periodPs": MS.to_string() },
                "detectPs": (2 * MS).to_string()
            });
        }
        json!({
            "id": name,
            "level": {
                "slug": format!("link-{name}"),
                "type": "build",
                "difficulty": 3,
                "concepts": ["propagation", "latency"],
                "priceTable": level["priceTable"],
                "simVersion": level["simVersion"],
                "seed": if scenario { "4202" } else { "4201" },
                "time": if scenario { json!({"ticks": 50, "tickSeconds": 0.001}) } else { json!({"ticks": 1, "tickSeconds": 0.001}) },
                "traffic": { "classes": [], "primaryClass": "" },
                "limits": level["limits"],
                "targets": targets,
                "events": events,
                "given": given,
                "stars": { "third": { "metric": "cost", "max": "par" } },
                "reference": { "board": format!("./{ID}.{name}.ref.json") },
                "naive": { "board": format!("./{ID}.{name}.naive.json") },
                "alternatives": [{ "board": format!("./{ID}.{name}.alt.json") }],
                "lab": { "kind": "path", "source": source }
            },
            "carryBoard": name != "s1"
        })
    };
    let fade = json!([{ "kind": "loss", "at": 0.010, "connection": "lightRadioC1", "p": 1.0, "duration": 0.010 }]);
    let challenge = json!({
        "id": ID,
        "product": "Trading link",
        "focus": "microseconds over distance",
        "prerequisites": ["light-01"],
        "stages": [
            stage("s1", json!([{ "metric": "p50", "max": 5.0 }]), false, json!([])),
            stage("s2", json!([{ "metric": "availability", "min": 0.94 }, { "metric": "p50", "max": 5.0 }]), true, fade.clone()),
            stage("s3", json!([{ "metric": "availability", "min": 0.98 }, { "metric": "p50", "max": 5.0 }]), true, fade.clone()),
            stage("s4", json!([{ "metric": "availability", "min": 0.96 }, { "metric": "p50", "max": 3.8 }]), true, fade)
        ],
        "burnIn": { "seed": "4299", "events": burn_in_events }
    });
    let challenges = content.join("challenges");
    write(challenges.join(format!("{ID}.json")), &challenge);
    // Boards: the drawn link, a slow or fast detector, a shorter route, no towers.
    let board = |drawn: bool, detector: &str, length: f64, towers: bool| {
        let mut board = given.clone();
        board["zones"] = json!([zone(detector)]);
        if drawn {
            board["connections"].as_array_mut().unwrap().push(json!({
                "id": "playerLink77",
                "from": { "node": "lightRadio01", "port": "a" },
                "to": { "node": "lightRadio02", "port": "a" },
                "protocol": "tcp", "dir": "one", "tls": false
            }));
        }
        if !towers {
            board["parts"]
                .as_array_mut()
                .unwrap()
                .retain(|part| part["type"] != "geo.tower");
        }
        for row in board["connections"].as_array_mut().unwrap() {
            row["lengthM"] = json!(length);
        }
        board
    };
    let failure =
        |metric: &str| json!({ "expectedFailure": { "concept": "latency", "metric": metric } });
    // 200 messages. The fade loses 3 orders in each round before the
    // detector moves them: 20 ms loses 30, 3 ms loses 9, 1 ms loses 3.
    let rows = [
        ("s1.ref", board(true, "slow", 1_200_000.0, true), None),
        ("s1.alt", board(true, "slow", 1_100_000.0, true), None),
        (
            "s1.naive",
            board(false, "slow", 1_200_000.0, false),
            Some(failure("p50")),
        ),
        ("s2.ref", board(true, "medium", 1_200_000.0, true), None),
        ("s2.alt", board(true, "fast", 1_200_000.0, true), None),
        (
            "s2.naive",
            board(true, "slow", 1_200_000.0, true),
            Some(failure("availability")),
        ),
        ("s3.ref", board(true, "fast", 1_200_000.0, true), None),
        ("s3.alt", board(true, "fast", 1_100_000.0, true), None),
        (
            "s3.naive",
            board(true, "medium", 1_200_000.0, true),
            Some(failure("availability")),
        ),
        ("s4.ref", board(true, "fast", 1_000_000.0, true), None),
        ("s4.alt", board(true, "fast", 1_100_000.0, true), None),
        (
            "s4.naive",
            board(true, "fast", 1_200_000.0, true),
            Some(failure("p50")),
        ),
    ];
    for (name, board, fixture) in rows {
        write(challenges.join(format!("{ID}.{name}.json")), &board);
        if let Some(fixture) = fixture {
            write(challenges.join(format!("{ID}.{name}.run.json")), &fixture);
        }
    }
    let stage_text = |title: &str| {
        json!({
            "title": title,
            "brief": "Orders go from Chicago to New Jersey, 1,200 km. Keep the median one-way time below 5 ms.",
            "pager": null,
            "hints": ["Look at the medium.", "Air is faster than glass.", "Draw the tower link."],
            "explanation": "Light in air is about 1.47 times faster than in glass.",
            "concept_card": "A microwave tower chain saves about 2 ms one way on 1,200 km.",
            "options": null,
            "steps": null,
            "worked": {}
        })
    };
    write(
        content
            .join("text/en/challenges")
            .join(format!("{ID}.json")),
        &json!({
            "title": "Trading link",
            "brief": "Send orders from Chicago to New Jersey by tower and by glass, and keep them flowing in rain.",
            "focus": "Microseconds over distance",
            "burnIn": "A storm crosses the tower route. Your final board runs with a new seed.",
            "attribution": "Product names belong to their owners. Cogore is not affiliated with them.",
            "stages": {
                "s1": stage_text("Towers"), "s2": stage_text("Rain fade"),
                "s3": stage_text("Fast failover"), "s4": stage_text("Shorter path")
            }
        }),
    );
    // Other English text that a pack build reads.
    for entry in fs::read_dir(source.join("text/en")).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != "challenges" {
            link(
                &entry.path(),
                &content.join("text/en").join(entry.file_name()),
            );
        }
    }
    // Other files that a build reads.
    for name in ["duel-pool.json", "concept-map.json"] {
        if source.join(name).exists() {
            link(&source.join(name), &content.join(name));
        }
    }
    Root { dir }
}

fn build(root: &Root) -> cogore_cli::Result<cogore_cli::challenge::ValidatedChallenge> {
    let source = cogore_cli::source::Source::load(&root.dir)?;
    cogore_cli::challenge::build_development(&source, ID, &["en"])
}

#[cfg(unix)]
#[test]
fn path_stage_challenge_validates_with_carry_segments_and_burn_in() {
    // Storm: the tower link is down for 1 ms.
    let root = root(
        json!([{ "kind": "cut", "at": 0.030, "connection": "lightRadioC1", "duration": 0.001 }]),
    );
    let checked = build(&root).unwrap_or_else(|error| panic!("{error}"));
    let evidence = checked.evidence();
    // Each carried reference is legal in the next stage and fails it.
    assert_eq!(evidence.rejected_boards.len(), 3);
    for row in &evidence.rejected_boards {
        assert!(!row.report.as_ref().unwrap().report.pass, "{}", row.stage);
    }
    // Both final designs pass every stage of the one segment and the burn-in.
    assert_eq!(evidence.carried.len(), 2);
    for design in &evidence.carried {
        assert!(design.burn_in.report.pass, "{}", design.name);
        assert_eq!(design.stages.len(), 4);
    }
    assert_eq!(checked.built().stages.len(), 4);
    assert!(
        checked
            .built()
            .stages
            .values()
            .all(|stage| stage.par.cost_usd_month > 0.0)
    );
    // content build --challenge: the development pack takes the Path stages.
    let source = cogore_cli::source::Source::load(&root.dir).unwrap();
    let output = root.dir.join("pack");
    let manifest =
        cogore_cli::build::build_with_challenges(&source, &[], &["en"], &output, false, &[checked])
            .unwrap_or_else(|error| panic!("{error}"));
    let core: Value = read(output.join(&manifest.core.path));
    assert_eq!(
        core["challenges"][ID]["stages"]["s4"]["spec"]["lab"]["kind"],
        "path"
    );
}

#[cfg(unix)]
#[test]
fn a_burn_in_that_breaks_the_final_design_fails() {
    // A long glass cut: the glass messages have no backup route.
    let root = root(
        json!([{ "kind": "cut", "at": 0.005, "connection": "lightGlassC1", "duration": 0.040 }]),
    );
    let error = build(&root)
        .err()
        .expect("the burn-in must fail")
        .to_string();
    assert!(error.contains("burn-in"), "{error}");
}

#[cfg(unix)]
#[test]
#[ignore = "author diagnosis"]
fn diagnose_stage_runs() {
    let root = root(
        json!([{ "kind": "cut", "at": 0.030, "connection": "lightRadioC1", "duration": 0.001 }]),
    );
    let source = cogore_cli::source::Source::load(&root.dir).unwrap();
    let extended = cogore_cli::challenge::generic::path_stage::source_for(&source, ID)
        .unwrap()
        .unwrap();
    let spec = extended.challenge_draft(ID).unwrap();
    for stage in &spec.stages {
        for kind in ["ref", "alt", "naive"] {
            let board: cogore_content::BoardSnapshot = serde_json::from_value(read(
                root.dir
                    .join("packages/content/challenges")
                    .join(format!("{ID}.{}.{kind}.json", stage.id)),
            ))
            .unwrap();
            let out = cogore_cli::challenge::generic::path_stage::run(
                &extended,
                &stage.level,
                board,
                None,
            )
            .unwrap();
            match out {
                Ok(out) => println!(
                    "{} {kind}: pass {} {:?} limits {:?}",
                    stage.id,
                    out.report.pass,
                    out.report
                        .targets
                        .iter()
                        .map(|t| (t.metric, t.measured))
                        .collect::<Vec<_>>(),
                    out.report
                        .limits
                        .iter()
                        .filter(|l| !l.pass)
                        .map(|l| &l.text_key)
                        .collect::<Vec<_>>()
                ),
                Err(error) => println!("{} {kind}: error {error}", stage.id),
            }
        }
    }
}
