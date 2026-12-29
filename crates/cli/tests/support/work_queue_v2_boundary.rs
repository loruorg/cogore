//! Isolated native author fixtures. These are not public content or locale proof.
use crate::source::Source;
use cogore_content::{BehaviourKind, BoardSnapshot};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const PAIRS: [(&str, &str); 6] = [
    ("concurrency", "lab.workQueueV2.witness.overlap"),
    ("idempotency", "lab.workQueueV2.witness.terminalReopened"),
    ("retries", "lab.workQueueV2.witness.unrouted"),
    ("deadlines", "lab.workQueueV2.witness.unrouted"),
    ("coordination", "lab.workQueueV2.witness.staleWrite"),
    ("delivery", "lab.workQueueV2.witness.unrouted"),
];
pub struct Scratch(pub PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn save(path: &Path, value: &impl serde::Serialize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}
fn board(path: &Path) -> BoardSnapshot {
    let mut board: BoardSnapshot = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    for part in &mut board.parts {
        if matches!(
            part.part_type.as_str(),
            "queue.producer" | "queue.inbox" | "queue.worker"
        ) {
            part.locked = true;
        }
    }
    board
}
use crate::v1_fixture;

pub fn isolated() -> (Scratch, Source) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut source = v1_fixture::source();
    let path = std::env::temp_dir().join(format!(
        "cogore-v2-boundary-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let fixtures = root.join("crates/sim/tests/fixtures/work_queue_v2");
    source.catalog =
        serde_json::from_slice(&fs::read(fixtures.join("catalog.json")).unwrap()).unwrap();
    source
        .catalog
        .parts
        .get_mut("queue.producer")
        .unwrap()
        .behaviour = BehaviourKind::Client;
    let content = scratch.0.join("content");
    let mut challenge: Value = serde_json::from_slice(
        &fs::read(source.content.join("challenges/work-queue.json")).unwrap(),
    )
    .unwrap();
    let given = board(&fixtures.join("boards/given.json"));
    for (index, stage) in challenge["stages"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let source_raw: Value = serde_json::from_slice(
            &fs::read(fixtures.join(format!("sources/s{}.json", index + 1))).unwrap(),
        )
        .unwrap();
        let level = &mut stage["level"];
        level["type"] = json!("build");
        level["seed"] = json!("0");
        level["simVersion"] = json!(cogore_sim::SIM_VERSION);
        level["given"] = serde_json::to_value(&given).unwrap();
        level["lab"] = json!({"kind":"workQueue", "source":source_raw});
        level["limits"] = json!({"maxParts":24,"allowedParts":["queue.producer","queue.worker","queue.inbox","queue.dispatcher","queue.records","queue.timer"]});
        level["targets"] =
            json!([{"metric":"dataMismatches","max":0},{"metric":"completionTime","max":1}]);
        level["stars"]["third"] = json!({"metric":"completionTime","max":1});
        level.as_object_mut().unwrap().remove("tuneControls");
        level["reference"] = json!({"board":"./work-queue.ref.json"});
        level["alternatives"] = json!([{"board":"./work-queue.alt.json"}]);
        level["naive"] = json!({"board":format!("./work-queue.s{}.naive.json",index+1)});
        level["traffic"]["classes"][0]["from"] = json!("wqProducer01");
        let naive = board(&fixtures.join(format!("boards/s{}.naive.json", index + 1)));
        save(
            &content.join(format!("challenges/work-queue.s{}.naive.json", index + 1)),
            &naive,
        );
        save(
            &content.join(format!(
                "challenges/work-queue.s{}.naive.run.json",
                index + 1
            )),
            &json!({"expectedFailure":{"concept":PAIRS[index].0,"metric":"invariant_violation","textKey":PAIRS[index].1}}),
        );
    }
    challenge["burnIn"] = json!({"seed":"20261005","events":[{"at":0.144,"kind":"fail","part":"wqWorker0001","duration":0.010}]});
    save(&content.join("challenges/work-queue.json"), &challenge);
    save(
        &content.join("challenges/work-queue.ref.json"),
        &board(&fixtures.join("boards/final-central.json")),
    );
    save(
        &content.join("challenges/work-queue.alt.json"),
        &board(&fixtures.join("boards/final-shared.json")),
    );
    let text: Value = serde_json::from_slice(
        &fs::read(source.content.join("text/en/challenges/work-queue.json")).unwrap(),
    )
    .unwrap();
    save(&content.join("text/en/challenges/work-queue.json"), &text);
    source.content = content;
    (scratch, source)
}
