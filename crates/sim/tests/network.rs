use cogore_content::{BoardSnapshot, LevelSpec};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn fixture(number: u32, kind: &str) -> SimInput {
    let mut root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/levels/wire");
    // Retired levels (A.19) keep a frozen copy with the CLI fixtures.
    if !root.join(format!("wire-{number:02}.json")).exists() {
        root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../cli/tests/fixtures/retired-levels/levels/wire");
    }
    let level: LevelSpec = serde_json::from_slice(
        &std::fs::read(root.join(format!("wire-{number:02}.json"))).unwrap(),
    )
    .unwrap();
    let board: BoardSnapshot = serde_json::from_slice(
        &std::fs::read(root.join(format!("wire-{number:02}.{kind}.json"))).unwrap(),
    )
    .unwrap();
    let answer = level
        .choose
        .as_ref()
        .map(|puzzle| cogore_content::PlayerAnswer::Choose {
            option: puzzle.correct.clone(),
        });
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn run(number: u32, kind: &str) -> SimOutput {
    Simulator::default().run(&fixture(number, kind)).unwrap()
}

#[test]
fn idle_expiry_and_http1_slots_limit_the_real_flow() {
    let tuned = run(3, "ref");
    let expired = run(3, "naive");
    assert!(tuned.report.pass);
    assert!(expired.report.p99_ms > tuned.report.p99_ms * 2.0);
    assert!(
        expired
            .postmortem
            .iter()
            .any(|cause| cause.metric == "pool")
    );
    let multiplexed = run(4, "ref");
    let serial = run(4, "naive");
    assert!(multiplexed.report.pass);
    assert!(serial.report.classes[0].error_rate > 0.1);
}

#[test]
fn tls_and_resumed_quic_use_the_protocol_table() {
    let mut input = fixture(2, "naive");
    let tls = Simulator::default().run(&input).unwrap();
    input.board.connections[0].tls = false;
    let plain = Simulator::default().run(&input).unwrap();
    assert!(tls.report.p99_ms > plain.report.p99_ms + 80.0);
    input.board.connections[0].protocol = cogore_content::Protocol::Http3;
    input.board.connections[0].tls = true;
    let full = Simulator::default().run(&input).unwrap();
    input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "users")
        .unwrap()
        .props
        .insert("zeroRtt".into(), cogore_content::PropertyValue::Bool(true));
    input.level.given = input.board.clone();
    let resumed = Simulator::default().run(&input).unwrap();
    assert!(full.report.p99_ms > resumed.report.p99_ms + 80.0);
}

#[test]
fn fresh_connections_pay_for_setup_and_tcp_loss_limits_throughput() {
    let kept = run(2, "ref");
    let fresh = run(2, "naive");
    assert!(fresh.report.p99_ms > kept.report.p99_ms * 2.5);
    let quic = run(5, "ref");
    let tcp = run(5, "naive");
    assert!(quic.report.pass);
    assert!(tcp.report.classes[0].error_rate > quic.report.classes[0].error_rate + 0.1);
    assert!(
        tcp.postmortem
            .iter()
            .any(|cause| cause.metric == "bandwidth")
    );
}

#[test]
fn dns_ttl_changes_failure_exposure_and_geo_routes_each_population() {
    let short = run(8, "ref");
    let long = run(8, "naive");
    assert!(short.report.classes[0].error_rate < 0.03);
    assert!(long.report.classes[0].error_rate > 0.35);
    let local = run(9, "ref");
    let central = run(9, "naive");
    assert!(local.report.pass);
    assert!(local.report.classes.iter().all(|class| class.p99_ms < 85.0));
    assert!(
        central
            .report
            .classes
            .iter()
            .filter(|class| class.p99_ms > 100.0)
            .count()
            >= 2
    );
}

#[test]
fn mesh_fanout_uses_real_uplink_capacity_and_stops_at_receivers() {
    let sfu = run(24, "ref");
    let mesh = run(24, "naive");
    assert!(sfu.report.pass);
    assert!(
        mesh.report
            .classes
            .iter()
            .all(|class| class.error_rate > 0.1)
    );
    assert!(
        mesh.postmortem
            .iter()
            .any(|cause| cause.metric == "bandwidth")
    );
}

#[test]
fn push_saves_poll_requests_and_broadcast_keeps_every_recipient() {
    let push = run(13, "ref");
    let poll = run(13, "naive");
    assert!(push.report.pass);
    assert_eq!(
        poll.report.classes[0].requests,
        push.report.classes[0].requests * 10.0
    );
    let spread = run(16, "ref");
    let single = run(16, "naive");
    assert!(spread.report.pass);
    assert!(single.report.classes[0].error_rate > 0.1);
}

#[test]
fn protobuf_cpu_and_graphql_batching_reduce_downstream_work() {
    let protobuf = run(11, "ref");
    let json = run(11, "naive");
    assert!(protobuf.report.pass);
    assert!(json.postmortem.iter().any(|cause| cause.metric == "cpu"));
    let batched = run(22, "ref");
    let separate = run(22, "naive");
    assert!(batched.report.pass);
    assert!(separate.report.classes[0].error_rate > 0.1);
}

#[test]
fn client_packet_loss_remains_active_after_the_first_tick() {
    let mut input = fixture(23, "ref");
    input.board.connections[0].loss = 0.0;
    input.level.events.clear();
    input.level.level_type = cogore_content::LevelType::Build;
    for part in &mut input.board.parts {
        part.locked = false;
        if part.id == "players" {
            part.props.insert(
                "packetLoss".into(),
                cogore_content::PropertyValue::Number(0.2),
            );
        }
    }
    input.level.given = input.board.clone();
    let output = Simulator::default().run(&input).unwrap();
    assert!(output.report.classes[0].error_rate > 0.15);
    assert!(output.timeline.frames.last().unwrap().classes[0].error_rate > 0.05);
}

#[test]
fn chaos_latency_is_additive_expires_and_replays_after_injection() {
    let sim = Simulator::default();
    let mut request = fixture(2, "ref");
    request.level.time.ticks = 80;
    request.options.timeline = false;
    request.board.connections[0].id = "player-added-link".into();
    let connection = request.board.connections[0].id.clone();
    let baseline = sim.run(&request).unwrap();
    let mut engine = sim.engine(&request).unwrap();
    engine
        .inject(cogore_content::Event::LinkLatency {
            at: 0.1,
            connection: connection.clone(),
            ms: 200.0,
            duration: Some(0.3),
        })
        .unwrap();
    engine
        .inject(cogore_content::Event::LinkLatency {
            at: 0.2,
            connection: connection.clone(),
            ms: 100.0,
            duration: Some(0.1),
        })
        .unwrap();
    engine.step(2).unwrap();
    let once = engine.frame().classes[0].p50_ms;
    engine.step(1).unwrap();
    let both = engine.frame().classes[0].p50_ms;
    assert!(both > once + 50.0, "once={once}, both={both}");
    engine.step(2).unwrap();
    let healed = engine.frame().classes[0].p50_ms;
    assert!(healed < once - 100.0);
    engine.step(75).unwrap();
    assert_eq!(engine.snapshot_at(2).unwrap().classes[0].p50_ms, both);
    assert_ne!(engine.output().hash, baseline.hash);
    let bad = cogore_content::Event::LinkLatency {
        at: 7.9,
        connection,
        ms: f64::NAN,
        duration: None,
    };
    assert!(engine.inject(bad).is_err());
}
