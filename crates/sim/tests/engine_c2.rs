//! Engine round C2: LLM serving, voice turns, chain facts, keys and the
//! client device model. Each feature is opt-in per level.
use cogore_content::{
    BoardSnapshot, Connection, Endpoint, LevelSpec, Metric, Part, PropertyValue, Protocol,
};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn level(name: &str) -> LevelSpec {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/engine-c2")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn input(level: LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn run(level: &LevelSpec, board: &BoardSnapshot) -> SimOutput {
    Simulator::default()
        .run(&input(level.clone(), board.clone()))
        .unwrap()
}
fn part<'a>(board: &'a mut BoardSnapshot, id: &str) -> &'a mut Part {
    board
        .parts
        .iter_mut()
        .find(|candidate| candidate.id == id)
        .unwrap()
}
fn set(board: &mut BoardSnapshot, id: &str, key: &str, value: PropertyValue) {
    part(board, id).props.insert(key.into(), value);
}
fn num(value: f64) -> PropertyValue {
    PropertyValue::Number(value)
}
fn text(value: &str) -> PropertyValue {
    PropertyValue::Text(value.into())
}
fn link_mut<'a>(board: &'a mut BoardSnapshot, id: &str) -> &'a mut Connection {
    board
        .connections
        .iter_mut()
        .find(|candidate| candidate.id == id)
        .unwrap()
}
fn link(id: &str, from: &str, to: &str, latency: f64) -> Connection {
    Connection {
        id: id.into(),
        from: Endpoint {
            node: from.into(),
            port: "out".into(),
        },
        to: Endpoint {
            node: to.into(),
            port: "in".into(),
        },
        protocol: Protocol::Http2,
        latency: cogore_content::AutoOrNumber::Number(latency),
        timeout_ms: 60_000.0,
        ..Default::default()
    }
}
fn new_part(id: &str, kind: &str, props: serde_json::Value) -> Part {
    serde_json::from_value(serde_json::json!({ "id": id, "type": kind, "props": props })).unwrap()
}
fn measured(output: &SimOutput, metric: Metric, class: Option<&str>) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric && target.class.as_deref() == class)
        .unwrap_or_else(|| panic!("no {metric:?} target for {class:?}"))
        .measured
}
fn cost_of(output: &SimOutput, item: &str) -> f64 {
    output
        .report
        .invoice
        .iter()
        .filter(|line| line.item == item)
        .map(|line| line.cost_usd_month)
        .sum()
}

// C2a. Without a stream the first token comes with the full answer. With a
// streaming LLM and an SSE link from the client it comes after the TTFT.
#[test]
fn streaming_shows_the_first_token_after_the_time_to_first_token() {
    let base = level("chat.json");
    let plain = run(&base, &base.given);
    let ttft = measured(&plain, Metric::Ttft, Some("chat"));
    let p99 = measured(&plain, Metric::P99, Some("chat"));
    assert!(ttft > 7_000.0, "ttft {ttft}");
    assert!((ttft - p99).abs() / p99 < 0.05, "ttft {ttft} p99 {p99}");

    let mut board = base.given.clone();
    set(&mut board, "llm", "stream", PropertyValue::Bool(true));
    // An LLM stream alone does not reach a client that waits for one reply.
    let half = run(&base, &board);
    assert!(measured(&half, Metric::Ttft, Some("chat")) > 7_000.0);
    link_mut(&mut board, "users-api").protocol = Protocol::Sse;
    let streamed = run(&base, &board);
    let first = measured(&streamed, Metric::Ttft, Some("chat"));
    assert!(first < 1_500.0, "streamed ttft {first}");
    // A stream does not change the full answer time or the request rate.
    let full = measured(&streamed, Metric::P99, Some("chat"));
    assert!(full > 7_000.0, "full answer {full}");
    assert!((streamed.report.classes[0].requests - plain.report.classes[0].requests).abs() < 1.0);
}

// C2a. An API holds one worker for each open LLM call.
#[test]
fn an_api_worker_waits_for_the_llm_answer() {
    let base = level("chat.json");
    let roomy = run(&base, &base.given);
    assert!(measured(&roomy, Metric::ErrorRate, Some("chat")) < 0.01);
    let mut board = base.given.clone();
    // 20 calls/s of about 8.5 s each need about 170 workers.
    set(&mut board, "api", "workerPool", num(64.0));
    let small = run(&base, &board);
    let p99 = measured(&small, Metric::P99, Some("chat"));
    let errors = measured(&small, Metric::ErrorRate, Some("chat"));
    assert!(
        errors > 0.05 || p99 > measured(&roomy, Metric::P99, Some("chat")) * 1.5,
        "errors {errors} p99 {p99}"
    );
}

// C2a. Tokens cost money by model tier; a prompt cache cuts the input bill.
#[test]
fn tokens_are_billed_by_model_tier_and_the_prompt_cache() {
    let base = level("chat.json");
    let plain = run(&base, &base.given);
    let input = cost_of(&plain, "llm.small.input");
    let output = cost_of(&plain, "llm.small.output");
    // 20/s x 2,000 tokens x 2,592,000 s = 103,680 M tokens at 0.1 USD.
    assert!((input - 10_368.0).abs() / 10_368.0 < 0.03, "input {input}");
    // 20/s x 400 tokens x 2,592,000 s = 20,736 M tokens at 0.4 USD.
    assert!((output - 8_294.4).abs() / 8_294.4 < 0.03, "output {output}");
    assert!(plain.report.cost_usd_month > input + output);

    let mut board = base.given.clone();
    set(&mut board, "llm", "promptCacheRatio", num(1.0));
    let cached = run(&base, &board);
    // Only the 0.8 shared prefix is cached, at 10 percent of the price.
    let expected = input * (0.2 + 0.8 * 0.1);
    let measured_input = cost_of(&cached, "llm.small.input");
    assert!(
        (measured_input - expected).abs() / expected < 0.03,
        "cached input {measured_input} expected {expected}"
    );
    set(&mut board, "llm", "modelTier", text("large"));
    let large = run(&base, &board);
    assert!(cost_of(&large, "llm.large.output") > output * 25.0);
    assert_eq!(cost_of(&large, "llm.small.output"), 0.0);
    // The large model answers more questions right.
    assert!(
        measured(&large, Metric::Quality, Some("chat"))
            > measured(&cached, Metric::Quality, Some("chat")) + 0.1
    );
}

// C2a. A GPU server outside a host rents a whole GPU host.
#[test]
fn a_gpu_server_outside_a_host_costs_a_gpu_host() {
    let base = level("chat.json");
    let mut board = base.given.clone();
    board.parts.retain(|part| part.id != "llm");
    board.parts.push(new_part(
        "gpu",
        "llm.server",
        serde_json::json!({ "gpuModel": "h100", "replicas": 2 }),
    ));
    board.connections.retain(|link| link.id != "api-llm");
    board.connections.push(link("api-gpu", "api", "gpu", 1.0));
    let output = run(&base, &board);
    assert!((cost_of(&output, "host.gpu.h100") - 3_800.0).abs() < 1e-6);
    assert_eq!(cost_of(&output, "llm.server"), 0.0);
    // A context cut below the needed tokens lowers the answer share.
    let quality = measured(&output, Metric::Quality, Some("chat"));
    assert!((quality - 0.85).abs() < 0.02, "quality {quality}");
    set(&mut board, "gpu", "contextTokens", num(1200.0));
    let cut = run(&base, &board);
    let quality = measured(&cut, Metric::Quality, Some("chat"));
    assert!((quality - 0.85 * 0.5).abs() < 0.02, "cut quality {quality}");
}

// C2a. A gateway sends the calls that its first model rejects to a fallback.
#[test]
fn a_gateway_fallback_takes_the_rejected_calls() {
    let base = level("chat.json");
    let mut board = base.given.clone();
    board.connections.retain(|link| link.id != "api-llm");
    board.parts.push(new_part(
        "router",
        "llm.gateway",
        serde_json::json!({ "rpm": 1000000 }),
    ));
    board.parts.push(new_part(
        "backup",
        "llm.api",
        serde_json::json!({ "ttftMs": 400, "tokensPerSecond": 50, "rpm": 100000, "tpm": 1000000000, "errorRate": 0 }),
    ));
    // The primary quota is 600 calls a minute: 10 of the 20 calls/s.
    set(&mut board, "llm", "rpm", num(600.0));
    set(&mut board, "llm", "bufferSize", num(0.0));
    board
        .connections
        .push(link("api-router", "api", "router", 1.0));
    board
        .connections
        .push(link("router-llm", "router", "llm", 30.0));
    board
        .connections
        .push(link("router-backup", "router", "backup", 30.0));
    set(
        &mut board,
        "router",
        "fallbacks",
        PropertyValue::TextList(vec!["backup".into()]),
    );
    let output = run(&base, &board);
    let errors = measured(&output, Metric::ErrorRate, Some("chat"));
    assert!(errors < 0.02, "errors with a fallback {errors}");
    set(
        &mut board,
        "router",
        "fallbacks",
        PropertyValue::TextList(vec![]),
    );
    board.connections.retain(|link| link.id != "router-backup");
    board.parts.retain(|part| part.id != "backup");
    let alone = run(&base, &board);
    let errors = measured(&alone, Metric::ErrorRate, Some("chat"));
    assert!(errors > 0.3, "errors with no fallback {errors}");
}

// C2a. A target on the first token needs LLM facts on its class.
#[test]
fn a_first_token_target_needs_llm_facts() {
    let mut base = level("chat.json");
    base.traffic.classes[0].llm = None;
    base.traffic.classes[0].labels = None;
    base.targets
        .retain(|target| target.metric != Metric::Quality);
    let error = Simulator::default()
        .run(&input(base.clone(), base.given.clone()))
        .err()
        .unwrap();
    assert!(error.to_string().contains("Ttft"), "{error}");
}

// C2b. Serial stages add their full times. Streaming stages add only their
// first chunk, and a streaming LLM adds its time to first token.
#[test]
fn streaming_stages_cut_the_time_to_first_audio() {
    let base = level("voice.json");
    let serial = run(&base, &base.given);
    let audio = measured(&serial, Metric::TimeToFirstAudio, Some("turn"));
    let p99 = measured(&serial, Metric::P99, Some("turn"));
    assert!(
        (audio - p99).abs() / p99 < 0.05,
        "serial audio {audio} p99 {p99}"
    );
    let mut board = base.given.clone();
    for id in ["callers-gw", "gw-asr", "asr-llm", "llm-tts"] {
        link_mut(&mut board, id).protocol = Protocol::Grpc;
    }
    // The LLM part still sends one reply: its full time stays in the path.
    let partial = run(&base, &board);
    let partial_audio = measured(&partial, Metric::TimeToFirstAudio, Some("turn"));
    assert!(
        partial_audio < audio * 0.85,
        "partial {partial_audio} serial {audio}"
    );
    set(&mut board, "llm", "stream", PropertyValue::Bool(true));
    let streamed = run(&base, &board);
    let streamed_audio = measured(&streamed, Metric::TimeToFirstAudio, Some("turn"));
    assert!(
        streamed_audio < audio * 0.5,
        "streamed {streamed_audio} serial {audio}"
    );
    // The full turn takes as long as with one reply from the LLM.
    let full = measured(&streamed, Metric::P99, Some("turn"));
    let before = measured(&partial, Metric::P99, Some("turn"));
    assert!(
        (full - before).abs() / before < 0.1,
        "full {full} before {before}"
    );
}

// C2b. Barge-in stops the answer only over a two-way client link.
#[test]
fn barge_in_needs_a_two_way_link_to_stop_the_answer() {
    let base = level("voice.json");
    let plain = run(&base, &base.given);
    assert!((measured(&plain, Metric::TalkOver, Some("turn")) - 1.0).abs() < 1e-9);
    let mut board = base.given.clone();
    link_mut(&mut board, "callers-gw").protocol = Protocol::Websocket;
    let two_way = run(&base, &board);
    assert_eq!(measured(&two_way, Metric::TalkOver, Some("turn")), 0.0);
}

// C2b. A first audio target needs voice facts on its class.
#[test]
fn a_first_audio_target_needs_voice_facts() {
    let mut base = level("voice.json");
    base.traffic.classes[0].voice = None;
    base.targets
        .retain(|target| target.metric != Metric::TalkOver);
    let error = Simulator::default()
        .run(&input(base.clone(), base.given.clone()))
        .err()
        .unwrap();
    assert!(error.to_string().contains("TimeToFirstAudio"), "{error}");
}

// C2c. Chain reads cost little CPU and time; writes wait for blocks.
#[test]
fn chain_reads_are_cheap_and_writes_wait_for_blocks() {
    let base = level("chain.json");
    let output = run(&base, &base.given);
    let reads = measured(&output, Metric::P99, Some("reads"));
    assert!(reads < 100.0, "read p99 {reads}");
    assert!(measured(&output, Metric::ErrorRate, Some("reads")) < 0.01);
    // Without chain facts every read waits like a transaction.
    let mut old = base.clone();
    old.traffic.classes[0].chain = None;
    old.traffic.classes[1].chain = None;
    old.targets
        .retain(|target| !matches!(target.metric, Metric::GasCost | Metric::DoubleSpends));
    let output = run(&old, &old.given);
    assert!(measured(&output, Metric::P99, Some("reads")) > 5_000.0);
}

// C2c. A low fee bid waits when other bids rise; a higher bid costs more.
#[test]
fn a_fee_bid_buys_block_space_in_a_busy_market() {
    let base = level("chain.json");
    let low = run(&base, &base.given);
    let mut board = base.given.clone();
    set(&mut board, "node", "feeBid", num(10.0));
    let high = run(&base, &board);
    let low_p99 = measured(&low, Metric::P99, Some("payouts"));
    let high_p99 = measured(&high, Metric::P99, Some("payouts"));
    assert!(low_p99 > high_p99 * 1.5, "low {low_p99} high {high_p99}");
    let low_gas = measured(&low, Metric::GasCost, Some("payouts"));
    let high_gas = measured(&high, Metric::GasCost, Some("payouts"));
    assert!(
        high_gas > low_gas * 5.0,
        "gas low {low_gas} high {high_gas}"
    );
    // 10 tx/s x 10 units x 0.001 USD x 86,400 s is about 8,640 USD a day.
    assert!(high_gas > 6_000.0 && high_gas < 9_500.0, "gas {high_gas}");
}

// C2c. A reorg removes credited deposits; more confirmations prevent it.
#[test]
fn a_reorg_counts_double_spends_below_the_confirmation_depth() {
    let base = level("chain.json");
    let mut board = base.given.clone();
    set(&mut board, "node", "feeBid", num(10.0));
    let shallow = run(&base, &board);
    let doubles = measured(&shallow, Metric::DoubleSpends, None);
    // 10 deposits/s x 12 s x (3 - 1 + 1) blocks.
    assert!((doubles - 360.0).abs() < 1.0, "double spends {doubles}");
    set(&mut board, "node", "confirmations", num(4.0));
    let deep = run(&base, &board);
    assert_eq!(measured(&deep, Metric::DoubleSpends, None), 0.0);
    assert!(
        measured(&deep, Metric::P99, Some("payouts"))
            > measured(&shallow, Metric::P99, Some("payouts")) + 20_000.0
    );
}

// C2c. A small hot wallet runs dry; a large one raises the theft risk. A
// withdrawal above the hot limit fails at the hot wallet.
#[test]
fn hot_wallet_size_trades_failed_withdrawals_for_theft_risk() {
    let base = level("custody.json");
    let output = run(&base, &base.given);
    assert!(measured(&output, Metric::ErrorRate, Some("small")) < 0.01);
    assert!(measured(&output, Metric::ErrorRate, Some("large")) > 0.99);
    // At most 1 M hot at 0.05 (withdrawals drain it) and the rest cold at 0.002^2.
    let risk = measured(&output, Metric::TheftRisk, None);
    assert!(risk > 0.0003 && risk < 0.00051, "risk {risk}");
    let mut board = base.given.clone();
    set(&mut board, "hot", "hotFraction", num(0.0002));
    let dry = run(&base, &board);
    assert!(measured(&dry, Metric::ErrorRate, Some("small")) > 0.3);
    set(&mut board, "hot", "hotFraction", num(0.5));
    let big = run(&base, &board);
    assert!(measured(&big, Metric::TheftRisk, None) > 0.02);
}

// C2c. One bad feed moves the price unless a median of three feeds serves it.
#[test]
fn a_median_of_three_feeds_ignores_one_bad_feed() {
    let base = level("pricefeed.json");
    let single = run(&base, &base.given);
    let error = measured(&single, Metric::PriceError, Some("price"));
    assert!(error > 0.09, "single feed error {error}");
    let mut board = base.given.clone();
    board
        .connections
        .push(link("oracle-a", "oracle", "feed-a", 10.0));
    board
        .connections
        .push(link("oracle-c", "oracle", "feed-c", 10.0));
    set(&mut board, "oracle", "fanout", num(3.0));
    let median = run(&base, &board);
    let error = measured(&median, Metric::PriceError, Some("price"));
    assert!(error < 0.01, "median error {error}");
    // feed-c stops at 10 s; the median drops it after maxAgeS.
    let age = measured(&median, Metric::PriceAge, Some("price"));
    assert!(age < 16.0, "median age {age}");
    // A single stopped feed serves an old price.
    let mut stale = base.given.clone();
    stale.connections.retain(|link| link.id != "oracle-b");
    stale
        .connections
        .push(link("oracle-c", "oracle", "feed-c", 10.0));
    let output = run(&base, &stale);
    assert!(measured(&output, Metric::PriceAge, Some("price")) > 45.0);
}

// C2e. A user's download speed and phone CPU add to latency; payloadFactor
// (a smaller bundle) cuts both.
#[test]
fn a_smaller_bundle_loads_faster_on_a_slow_phone() {
    let base = level("pixel.json");
    let full = run(&base, &base.given);
    let p50 = measured(&full, Metric::P50, Some("bundle"));
    // 400 KB at 5 Mbps is 640 ms and 0.4 MB at 2,000 ms/MB is 800 ms.
    assert!(p50 > 1_400.0, "bundle p50 {p50}");
    let mut board = base.given.clone();
    set(&mut board, "app", "payloadFactor", num(0.5));
    let half = run(&base, &board);
    let small = measured(&half, Metric::P50, Some("bundle"));
    assert!(
        (p50 - small - 720.0).abs() < 120.0,
        "p50 {p50} half {small}"
    );
    // Compression cuts the transfer, not the device time.
    set(&mut board, "app", "compressionLevel", num(9.0));
    let packed = run(&base, &board);
    let packed = measured(&packed, Metric::P50, Some("bundle"));
    assert!(packed < small - 150.0 && packed > 450.0, "packed {packed}");
}

// C2e. A CDN that resizes images sends and bills far fewer bytes.
#[test]
fn a_resizing_cdn_sends_fewer_bytes() {
    let base = level("pixel.json");
    let plain = run(&base, &base.given);
    let mut board = base.given.clone();
    set(&mut board, "cdn", "imageResize", PropertyValue::Bool(true));
    let resized = run(&base, &board);
    let before = measured(&plain, Metric::P50, Some("photo"));
    let after = measured(&resized, Metric::P50, Some("photo"));
    // 2.4 MB at 20 Mbps is 960 ms; 90 KB is 36 ms.
    assert!(before - after > 800.0, "photo p50 {before} -> {after}");
    let egress = |output: &SimOutput| cost_of(output, "egress.cdn");
    assert!(egress(&resized) < egress(&plain) * 0.05);
}

// C2e. Offset pages show moved items again; keyset pages do not.
#[test]
fn offset_pages_repeat_items_when_new_items_arrive() {
    let base = level("feed.json");
    let offset = run(&base, &base.given);
    let duplicates = measured(&offset, Metric::Duplicates, None);
    // 100 pages/s x 30 s x min(50, 2 x 3) items.
    assert!(
        (duplicates - 18_000.0).abs() < 900.0,
        "duplicates {duplicates}"
    );
    let mut board = base.given.clone();
    set(&mut board, "db", "pagination", text("keyset"));
    let keyset = run(&base, &board);
    assert_eq!(measured(&keyset, Metric::Duplicates, None), 0.0);
}

// C2e. A conflating gateway sends one update per key and subscriber each interval.
#[test]
fn conflation_drops_superseded_updates() {
    let base = level("feed.json");
    let plain = run(&base, &base.given);
    assert_eq!(measured(&plain, Metric::SupersededUpdates, None), 0.0);
    let mut board = base.given.clone();
    set(&mut board, "gw", "batchRequests", PropertyValue::Bool(true));
    let conflated = run(&base, &board);
    // 10,000 updates/s over 100 keys, at most 1 per key each second: 1 percent sent.
    let superseded = measured(&conflated, Metric::SupersededUpdates, None);
    let all = 10_000.0 * 50.0 * 30.0;
    assert!(
        (superseded - all * 0.99).abs() / all < 0.02,
        "superseded {superseded}"
    );
    assert!(
        measured(&conflated, Metric::BandwidthMbps, None)
            < measured(&plain, Metric::BandwidthMbps, None) * 0.1
    );
    // An update waits half an interval on average.
    assert!(measured(&conflated, Metric::P99, Some("ticks")) > 500.0);
}

// C2d. Popular devices run out of one-time prekeys; a larger pool helps.
#[test]
fn popular_devices_run_out_of_prekeys() {
    let base = level("keys.json");
    let small = run(&base, &base.given);
    let exhausted = measured(&small, Metric::PrekeyExhaustion, Some("sessions"));
    assert!(exhausted > 0.05, "exhaustion {exhausted}");
    let mut board = base.given.clone();
    set(&mut board, "keys", "burst", num(100_000.0));
    let large = run(&base, &board);
    assert_eq!(
        measured(&large, Metric::PrekeyExhaustion, Some("sessions")),
        0.0
    );
}

// C2d. A server key on the path of private data is a key holder. The
// upload of a large backup waits on the phone uplink.
#[test]
fn a_server_key_part_can_read_private_data() {
    let base = level("keys.json");
    let held = run(&base, &base.given);
    assert_eq!(measured(&held, Metric::KeyHolders, Some("backup")), 1.0);
    // 100 KB at 2 Mbps is 400 ms.
    assert!(measured(&held, Metric::P50, Some("backup")) > 400.0);
    let mut board = base.given.clone();
    board.connections.retain(|link| link.id != "owners-api");
    board
        .connections
        .push(link("owners-store", "owners", "store", 50.0));
    let client_side = run(&base, &board);
    assert_eq!(
        measured(&client_side, Metric::KeyHolders, Some("backup")),
        0.0
    );
}

fn with(board: &BoardSnapshot, id: &str, key: &str, value: PropertyValue) -> BoardSnapshot {
    let mut board = board.clone();
    set(&mut board, id, key, value);
    board
}

// C2f. Events later than the watermark are dropped unless a side output keeps
// them; the watermark adds its wait to each event.
#[test]
fn the_watermark_drops_late_events_and_adds_wait() {
    let base = level("stream.json");
    let output = run(&base, &base.given);
    let late = measured(&output, Metric::LateEventsDropped, None);
    // 100 events/s x 60 s x 0.05, less the events rejected after the schema change.
    assert!(late > 180.0 && late < 310.0, "late {late}");
    assert!(measured(&output, Metric::P50, Some("events")) > 10_000.0);
    let wide = run(&base, &with(&base.given, "proc", "watermarkS", num(30.0)));
    assert_eq!(measured(&wide, Metric::LateEventsDropped, None), 0.0);
    let side = run(
        &base,
        &with(
            &base.given,
            "proc",
            "lateSideOutput",
            PropertyValue::Bool(true),
        ),
    );
    assert_eq!(measured(&side, Metric::LateEventsDropped, None), 0.0);
}

// C2f. A new field breaks an incompatible processor; a gate keeps bad records out.
#[test]
fn schema_changes_and_bad_batches_need_processor_rules() {
    let base = level("stream.json");
    let output = run(&base, &base.given);
    let errors = measured(&output, Metric::ErrorRate, Some("events"));
    assert!(errors > 0.25 && errors < 0.4, "errors {errors}");
    let compatible = run(
        &base,
        &with(
            &base.given,
            "proc",
            "schemaCompatible",
            PropertyValue::Bool(true),
        ),
    );
    assert!(measured(&compatible, Metric::ErrorRate, Some("events")) < 0.01);
    let bad = measured(&output, Metric::DataMismatches, Some("events"));
    // 100 events/s x 10 s x 0.5.
    assert!((bad - 500.0).abs() < 50.0, "bad {bad}");
    let gated = run(
        &base,
        &with(
            &base.given,
            "proc",
            "qualityGate",
            PropertyValue::Bool(true),
        ),
    );
    assert_eq!(
        measured(&gated, Metric::DataMismatches, Some("events")),
        0.0
    );
}

// C2f. A restart repeats the events since the last checkpoint unless exactly once.
#[test]
fn a_restart_repeats_events_without_exactly_once() {
    let mut base = level("stream.json");
    base.events = serde_json::from_value(serde_json::json!([
        { "kind": "fail", "at": 30, "part": "proc", "duration": 2 }
    ]))
    .unwrap();
    let output = run(&base, &base.given);
    let duplicates = measured(&output, Metric::Duplicates, None);
    // 100 events/s x 30 s checkpoint interval.
    assert!(
        (duplicates - 3_000.0).abs() < 150.0,
        "duplicates {duplicates}"
    );
    let once = run(
        &base,
        &with(
            &base.given,
            "proc",
            "exactlyOnce",
            PropertyValue::Bool(true),
        ),
    );
    assert_eq!(measured(&once, Metric::Duplicates, None), 0.0);
}

// C2d. A store with signed links rejects requests that carry no valid link.
#[test]
fn signed_links_stop_requests_with_no_valid_link() {
    let base = level("keys.json");
    let open = run(&base, &base.given);
    assert!(measured(&open, Metric::ForbiddenReach, Some("leech")) > 500.0);
    let signed = run(
        &base,
        &with(
            &base.given,
            "store",
            "signedUrls",
            PropertyValue::Bool(true),
        ),
    );
    assert_eq!(
        measured(&signed, Metric::ForbiddenReach, Some("leech")),
        0.0
    );
    // Requests with a valid link still pass.
    assert!(measured(&signed, Metric::P50, Some("backup")) > 0.0);
    assert!(signed.report.classes[1].errors < 1.0);
}
