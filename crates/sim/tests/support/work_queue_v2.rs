use cogore_content::{
    BoardSnapshot, Connection, Endpoint, Part, PartCatalog, PartSpec, PortDirection, PortSpec,
    PropertySpec, PropertyValue, Protocol, Side, work_queue_v2::*,
};
use cogore_sim::labs::work_queue_v2::{WorkQueueMachineV2, check_work_queue_v2};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const PRODUCER: &str = "wqProducer01";
pub const INBOX: &str = "wqInbox00001";
pub const W0: &str = "wqWorker0000";
pub const W1: &str = "wqWorker0001";
pub const D0: &str = "wqDispatch00";
pub const D1: &str = "wqDispatch01";
pub const S0: &str = "wqRecord0000";
pub const S1: &str = "wqRecord0001";
pub const TIMER: &str = "wqTimer00001";

pub fn enqueue(id: &str, time: u32, job: &str) -> Value {
    json!({"id":id,"atMs":time,"action":{"kind":"enqueue","jobId":job}})
}
pub fn reserve(id: &str, time: u32, worker: &str, delay: u32) -> Value {
    json!({"id":id,"atMs":time,"action":{"kind":"reserve","workerId":worker,"reservationId":id,"commitDelayMs":delay}})
}
pub fn complete(id: &str, time: u32, worker: &str, call: &str) -> Value {
    json!({"id":id,"atMs":time,"action":{"kind":"complete","workerId":worker,"reservationId":call}})
}
pub fn fail(id: &str, time: u32, worker: &str, call: &str) -> Value {
    json!({"id":id,"atMs":time,"action":{"kind":"fail","workerId":worker,"reservationId":call}})
}
pub fn source(
    jobs: &[&str],
    operations: Vec<Value>,
    completed: &[&str],
    dead_letters: &[&str],
    horizon: u32,
) -> WorkQueueSpecV2 {
    let raw = json!({"kind":"workQueue","schema":2,"horizonMs":horizon,
        "bindings":{"producerId":PRODUCER,"queueId":INBOX,"workerIds":[W0,W1]},
        "jobs":jobs,"operations":operations,"expected":{"completed":completed,"deadLetters":dead_letters},
        "defaults":{"inbox":{"capacityJobs":8,"maxAttempts":3},"dispatcher":{"visibilityTimeoutMs":60},"timer":{"retryDelayMs":10}},
        "policy":{"allowedRoles":["producer","worker","inbox","dispatcher","store","timer"],"maxParts":24,"maxLinks":64,
            "capacityJobs":{"min":1,"max":256},"maxAttempts":{"min":1,"max":16},
            "visibilityTimeoutMs":{"min":1,"max":60000},"retryDelayMs":{"min":0,"max":60000}}});
    WorkQueueSpecV2::parse_json(raw.to_string().as_bytes()).unwrap()
}
fn number(default: f64, min: f64, max: f64) -> PropertySpec {
    PropertySpec::Number {
        default,
        min,
        max,
        integer: true,
        editable: true,
        unit: None,
    }
}
pub fn catalog() -> PartCatalog {
    let template: PartSpec = serde_json::from_str(include_str!(
        "../../../../packages/content/catalog/parts/queue.work.json"
    ))
    .unwrap();
    let mut parts = BTreeMap::new();
    for role in [
        WorkQueueActorRoleV2::Producer,
        WorkQueueActorRoleV2::Worker,
        WorkQueueActorRoleV2::Inbox,
        WorkQueueActorRoleV2::Dispatcher,
        WorkQueueActorRoleV2::Store,
        WorkQueueActorRoleV2::Timer,
    ] {
        let mut part = template.clone();
        part.id = role.catalog_id().into();
        part.props = BTreeMap::new();
        match role {
            WorkQueueActorRoleV2::Inbox => {
                part.props
                    .insert("capacityJobs".into(), number(8., 1., 256.));
                part.props.insert("maxAttempts".into(), number(3., 1., 16.));
            }
            WorkQueueActorRoleV2::Dispatcher => {
                part.props
                    .insert("visibilityTimeoutMs".into(), number(60., 1., 60000.));
            }
            WorkQueueActorRoleV2::Timer => {
                part.props
                    .insert("retryDelayMs".into(), number(10., 0., 60000.));
            }
            _ => {}
        }
        part.ports = WorkQueuePortV2::ALL
            .into_iter()
            .filter_map(|port| {
                port.output_for(role).map(|output| PortSpec {
                    id: port.id().into(),
                    dir: if output {
                        PortDirection::Out
                    } else {
                        PortDirection::In
                    },
                    protocols: vec![Protocol::Http2],
                    max_links: 64,
                    default_side: if output { Side::Right } else { Side::Left },
                })
            })
            .collect();
        parts.insert(part.id.clone(), part);
    }
    PartCatalog {
        version: "queue-v2-test".into(),
        parts,
    }
}
pub fn empty() -> BoardSnapshot {
    let mut board = BoardSnapshot {
        catalog_version: "queue-v2-test".into(),
        ..BoardSnapshot::default()
    };
    for (id, role) in [
        (PRODUCER, WorkQueueActorRoleV2::Producer),
        (INBOX, WorkQueueActorRoleV2::Inbox),
        (W0, WorkQueueActorRoleV2::Worker),
        (W1, WorkQueueActorRoleV2::Worker),
    ] {
        add(&mut board, id, role);
    }
    edge(&mut board, PRODUCER, "submit", INBOX, "submit");
    board
}
pub fn add(board: &mut BoardSnapshot, id: &str, role: WorkQueueActorRoleV2) {
    board.parts.push(Part {
        id: id.into(),
        part_type: role.catalog_id().into(),
        ..Part::default()
    });
}
pub fn edge(board: &mut BoardSnapshot, from: &str, port: &str, to: &str, input: &str) {
    let id = format!("wqLink{:06}", board.connections.len());
    board.connections.push(Connection {
        id,
        from: Endpoint {
            node: from.into(),
            port: port.into(),
        },
        to: Endpoint {
            node: to.into(),
            port: input.into(),
        },
        ..Connection::default()
    });
}
pub fn set(board: &mut BoardSnapshot, id: &str, key: &str, value: f64) {
    board
        .parts
        .iter_mut()
        .find(|part| part.id == id)
        .unwrap()
        .props
        .insert(key.into(), PropertyValue::Number(value));
}
pub fn direct() -> BoardSnapshot {
    let mut board = empty();
    for worker in [W0, W1] {
        edge(&mut board, worker, "reserve", INBOX, "reserve");
        edge(&mut board, worker, "complete", INBOX, "ack");
    }
    board
}
pub fn local() -> BoardSnapshot {
    let mut board = empty();
    add(&mut board, D0, WorkQueueActorRoleV2::Dispatcher);
    edge(&mut board, D0, "fetch", INBOX, "fetch");
    for worker_id in [W0, W1] {
        worker(&mut board, worker_id, D0);
    }
    board
}
pub fn worker(board: &mut BoardSnapshot, id: &str, dispatcher: &str) {
    for port in ["reserve", "complete", "fail"] {
        edge(board, id, port, dispatcher, port);
    }
}
pub fn store(board: &mut BoardSnapshot, dispatcher: &str, id: &str) {
    if !board.parts.iter().any(|part| part.id == id) {
        add(board, id, WorkQueueActorRoleV2::Store);
        edge(board, id, "released", INBOX, "release");
    }
    edge(board, dispatcher, "records", id, "transaction");
}
pub fn good() -> BoardSnapshot {
    let mut board = local();
    store(&mut board, D0, S0);
    retry(&mut board, &[D0], S0);
    board
}
pub fn retry(board: &mut BoardSnapshot, dispatchers: &[&str], sink: &str) {
    if !board.parts.iter().any(|part| part.id == TIMER) {
        add(board, TIMER, WorkQueueActorRoleV2::Timer);
        edge(board, TIMER, "ready", INBOX, "retry");
    }
    for dispatcher in dispatchers {
        edge(board, dispatcher, "retry", TIMER, "schedule");
        edge(board, dispatcher, "expired", TIMER, "schedule");
        edge(board, dispatcher, "exhausted", sink, "append");
    }
}
pub fn pair(shared: bool) -> BoardSnapshot {
    let mut board = empty();
    for (worker_id, dispatcher, store_id) in [(W0, D0, S0), (W1, D1, if shared { S0 } else { S1 })]
    {
        add(&mut board, dispatcher, WorkQueueActorRoleV2::Dispatcher);
        edge(&mut board, dispatcher, "fetch", INBOX, "fetch");
        worker(&mut board, worker_id, dispatcher);
        store(&mut board, dispatcher, store_id);
    }
    board
}
pub fn machine(source: &WorkQueueSpecV2, board: &BoardSnapshot) -> WorkQueueMachineV2 {
    WorkQueueMachineV2::new(check_work_queue_v2(source, board, &catalog()).unwrap())
}
