//! A level link lock keeps the player from making a link faster.
use cogore_content::{
    AutoOrNumber, BoardSnapshot, Connection, Endpoint, LevelSpec, LinkLock, LinkLockProp, Medium,
    Part, Protocol,
};
use cogore_sim::{SimInput, SimOptions, Simulator, board_check::link_lock_violations};

fn level() -> LevelSpec {
    serde_json::from_str(include_str!("fixtures/link-lock/level.json")).unwrap()
}
fn link_mut<'a>(board: &'a mut BoardSnapshot, id: &str) -> &'a mut Connection {
    board
        .connections
        .iter_mut()
        .find(|link| link.id == id)
        .unwrap()
}
/// The limit result and the full run must agree.
fn locked(level: &LevelSpec, board: &BoardSnapshot) -> Vec<String> {
    let check = Simulator::default().validate_board(level, board);
    let limit = check
        .limits
        .iter()
        .find(|limit| limit.text_key == "sim.limit.fixedConnection");
    let output = Simulator::default()
        .run(&SimInput {
            seed: level.seed,
            level: level.clone(),
            board: board.clone(),
            options: SimOptions::default(),
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        })
        .unwrap();
    match limit {
        Some(limit) => {
            assert_eq!(limit.pass, limit.part_ids.is_empty());
            assert_eq!(check.valid, limit.pass);
            if !limit.pass {
                assert!(!output.report.pass);
            }
            limit.part_ids.clone()
        }
        None => vec![],
    }
}

#[test]
fn json_default_locks_latency_only() {
    let lock: LinkLock = serde_json::from_str("{}").unwrap();
    assert_eq!(lock.props, vec![LinkLockProp::Latency]);
    assert!(!lock.added_links);
    let mut level = level();
    level.limits.link_lock = None;
    let text = serde_json::to_string(&level.limits).unwrap();
    assert!(!text.contains("linkLock"), "{text}");
}

#[test]
fn given_links_keep_latency_bandwidth_and_medium() {
    let level = level();
    let given = level.given.clone();
    assert!(locked(&level, &given).is_empty());
    let mut slower = given.clone();
    link_mut(&mut slower, "users-api").latency = AutoOrNumber::Number(60.0);
    link_mut(&mut slower, "users-api").bandwidth = AutoOrNumber::Number(50.0);
    assert!(locked(&level, &slower).is_empty());
    let changes: [fn(&mut Connection); 5] = [
        |link: &mut Connection| link.latency = AutoOrNumber::Number(10.0),
        |link: &mut Connection| link.latency = AutoOrNumber::default(),
        |link: &mut Connection| link.bandwidth = AutoOrNumber::Number(1000.0),
        |link: &mut Connection| link.bandwidth = AutoOrNumber::default(),
        |link: &mut Connection| link.medium = Some(Medium::Hcf),
    ];
    for change in changes {
        let mut board = given.clone();
        change(link_mut(&mut board, "users-api"));
        assert_eq!(locked(&level, &board), vec!["users-api".to_owned()]);
    }
    // A new ID between the same two parts is the same link.
    let mut renamed = given.clone();
    let link = link_mut(&mut renamed, "users-api");
    link.id = "fast".into();
    link.latency = AutoOrNumber::Number(1.0);
    assert_eq!(locked(&level, &renamed), vec!["fast".to_owned()]);
}

#[test]
fn added_links_keep_automatic_values() {
    let level = level();
    let mut board = level.given.clone();
    board.parts.push(Part {
        id: "store".into(),
        part_type: "db.kv".into(),
        ..Default::default()
    });
    board.connections.push(Connection {
        id: "api-store".into(),
        from: Endpoint {
            node: "api".into(),
            port: "out".into(),
        },
        to: Endpoint {
            node: "store".into(),
            port: "in".into(),
        },
        protocol: Protocol::Grpc,
        ..Default::default()
    });
    assert!(locked(&level, &board).is_empty());
    link_mut(&mut board, "api-store").latency = AutoOrNumber::Number(0.01);
    assert_eq!(locked(&level, &board), vec!["api-store".to_owned()]);
    let mut open = level.clone();
    open.limits.link_lock.as_mut().unwrap().added_links = false;
    assert!(locked(&open, &board).is_empty());
}

#[test]
fn a_level_without_a_lock_keeps_open_links() {
    let mut level = level();
    level.limits.link_lock = None;
    let mut board = level.given.clone();
    link_mut(&mut board, "users-api").latency = AutoOrNumber::Number(0.5);
    assert!(locked(&level, &board).is_empty());
    let check = Simulator::default().validate_board(&level, &board);
    assert!(
        check
            .limits
            .iter()
            .all(|limit| limit.text_key != "sim.limit.fixedConnection")
    );
}

#[test]
fn only_locked_settings_are_checked() {
    let lock = LinkLock {
        props: vec![LinkLockProp::Bandwidth],
        added_links: false,
    };
    let given = level().given;
    let mut board = given.clone();
    link_mut(&mut board, "users-api").latency = AutoOrNumber::Number(1.0);
    assert!(link_lock_violations(&lock, &given, &board).is_empty());
    link_mut(&mut board, "users-api").bandwidth = AutoOrNumber::Number(101.0);
    assert_eq!(
        link_lock_violations(&lock, &given, &board),
        vec!["users-api".to_owned()]
    );
}
