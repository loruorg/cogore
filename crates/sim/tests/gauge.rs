use cogore_content::{AutoOrNumber, BoardSnapshot, LevelSpec};
use cogore_sim::{
    ConnectionGauge, SimInput, SimOptions, Simulator,
    gauge::{decode_latency_ns, encode_latency_ms, encode_latency_ns, encode_latency_seconds},
    visual::packet::{PacketMeta, PacketWriter},
};
use sha2::{Digest, Sha256};

fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let mut board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    level.time.ticks = 60;
    level.traffic.classes[0].rate.base = 1.0;
    level.limits = Default::default();
    for connection in &mut board.connections {
        connection.latency = AutoOrNumber::Number(0.00008);
    }
    board.connections[0].bandwidth = AutoOrNumber::Number(1000.0);
    level.given = board.clone();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            visual: true,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn eighty_ns_round_trip_and_units_are_explicit() {
    assert_eq!(encode_latency_ns(80.0).unwrap(), 1623);
    assert_eq!(encode_latency_ms(0.00008).unwrap(), 1623);
    assert_eq!(encode_latency_seconds(0.00000008).unwrap(), 1623);
    assert!((decode_latency_ns(1623) - 80.0).abs() / 80.0 < 0.01);
    assert_eq!(encode_latency_ns(-0.0).unwrap(), 0);
    assert_eq!(encode_latency_ns(0.001).unwrap(), 0);
    assert_eq!(encode_latency_ns(1.0).unwrap(), 256);
    for encode in [encode_latency_ns, encode_latency_ms, encode_latency_seconds] {
        assert_eq!(encode(f64::MAX).unwrap(), u16::MAX);
        for invalid in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(encode(invalid).is_err());
        }
    }
}

#[test]
fn every_log_word_reencodes_and_half_boundaries_keep_order() {
    for word in 0..=u16::MAX {
        assert_eq!(encode_latency_ns(decode_latency_ns(word)).unwrap(), word);
    }
    for word in [1, 255, 256, 1623, 8192, 32768, 65534] {
        let boundary = libm::exp2((word as f64 + 0.5) / 256.0) - 1.0;
        assert_eq!(encode_latency_ns(boundary * (1.0 - 1e-10)).unwrap(), word);
        assert_eq!(
            encode_latency_ns(boundary * (1.0 + 1e-10)).unwrap(),
            word + 1
        );
    }
}

#[test]
fn all_legacy_words_match_the_typescript_conversion_oracle() {
    let mut digest = Sha256::new();
    for word in 0..=u16::MAX {
        digest.update(
            encode_latency_ns(f64::from(word) * 100_000.0)
                .unwrap()
                .to_le_bytes(),
        );
    }
    assert_eq!(
        digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        "ca646d5b782d57a9dd6c08846b8c1456ff06adcf3eb59b5c30c5fbefd90c45db"
    );
}

#[test]
fn json_accepts_only_the_new_gauge_shape() {
    let gauge = ConnectionGauge {
        latency_log2: 1623,
        ..Default::default()
    };
    let encoded = serde_json::to_value(&gauge).unwrap();
    assert_eq!(encoded["latencyLog2"], 1623);
    assert!(encoded.get("latencyMsTenths").is_none());
    assert_eq!(
        serde_json::from_value::<ConnectionGauge>(encoded.clone()).unwrap(),
        gauge
    );
    for wrong in [
        serde_json::json!(65536),
        serde_json::json!(-1),
        serde_json::json!(1.5),
        serde_json::json!("1623"),
    ] {
        let mut invalid = encoded.clone();
        invalid["latencyLog2"] = wrong;
        assert!(serde_json::from_value::<ConnectionGauge>(invalid).is_err());
    }
    let mut mixed = encoded;
    mixed["latencyMsTenths"] = serde_json::json!(0);
    assert!(serde_json::from_value::<ConnectionGauge>(mixed.clone()).is_err());
    mixed.as_object_mut().unwrap().remove("latencyLog2");
    assert!(serde_json::from_value::<ConnectionGauge>(mixed).is_err());
}

#[test]
fn physical_link_keeps_eighty_ns_in_frame_packet_and_pulse() {
    let simulator = Simulator::default();
    let input = input();
    let mut engine = simulator.live_engine(&input).unwrap();
    let mut writer = PacketWriter::new();
    let mut pure = engine.frame().clone();
    pure.connections[0].latency_log2 = encode_latency_ns(80.0).unwrap();
    let bytes = writer
        .write(PacketMeta::default(), &pure, &Default::default())
        .unwrap();
    let link = u32::from_le_bytes(bytes[88..92].try_into().unwrap()) as usize;
    assert_eq!(&bytes[link + 2..link + 4], &1623u16.to_le_bytes());
    // This fixture uses one request/s, 4,720 HTTP/2 wire bytes and 1 Gbps.
    // The M/D/1 queue delay is lambda / (2 * mu * (mu - lambda)) seconds.
    // It is real work, separate from the pure 80-ns transport value.
    let capacity = 1e9 / (4720.0 * 8.0);
    let measured_ns = 80.0 + 1e9 / (2.0 * capacity * (capacity - 1.0));
    let measured_word = encode_latency_ns(measured_ns).unwrap();
    assert_eq!(measured_word, 1626);
    let mut saw_pulse = false;
    for _ in 0..input.level.time.ticks {
        engine.step(1).unwrap();
        assert_eq!(engine.frame().connections[0].latency_log2, measured_word);
        let displayed_ns = decode_latency_ns(engine.frame().connections[0].latency_log2);
        assert!((displayed_ns - measured_ns).abs() / measured_ns < 0.01);
        assert!((displayed_ns - 80.0).abs() / 80.0 < 0.01);
        let bytes = writer
            .write(PacketMeta::default(), engine.frame(), engine.visual_frame())
            .unwrap();
        assert_eq!(&bytes[4..6], &2u16.to_le_bytes());
        let link = u32::from_le_bytes(bytes[88..92].try_into().unwrap()) as usize;
        assert_eq!(&bytes[link + 2..link + 4], &measured_word.to_le_bytes());
        for pulse in &engine.visual_frame().pulses {
            if pulse.connection == 0 {
                assert!((1e9 / pulse.speed - 80.0).abs() / 80.0 < 0.01);
                saw_pulse = true;
            }
        }
    }
    assert!(saw_pulse);
    let shown = engine.output();
    let mut plain_input = input;
    plain_input.options.visual = false;
    let plain = simulator.run(&plain_input).unwrap();
    assert_eq!(shown.report, plain.report);
    assert_eq!(shown.hash, plain.hash);
    assert_eq!(engine.summary().final_frame.as_ref(), Some(engine.frame()));
}

#[cfg(feature = "replay-state")]
#[test]
fn old_display_state_versions_reject_without_mutating_the_next_tick() {
    use cogore_sim::replay_codec::{CodecError, StateBuffer};
    let sim = Simulator::default();
    let input = input();
    let mut current = sim.live_engine(&input).unwrap();
    let mut control = sim.live_engine(&input).unwrap();
    current.step(17).unwrap();
    control.step(17).unwrap();
    let save = |engine: &cogore_sim::Engine| {
        let mut bytes = StateBuffer::new(1 << 20).unwrap();
        engine.save_replay_state([71; 32], &mut bytes).unwrap();
        bytes
    };
    let saved = save(&current);
    for old_version in [1u16, 2] {
        let mut bytes = saved.bytes().to_vec();
        bytes[4..6].copy_from_slice(&old_version.to_le_bytes());
        assert_eq!(
            current.restore_replay_state([71; 32], &bytes, 1 << 20),
            Err(CodecError::Version)
        );
        assert_eq!(save(&current).bytes(), saved.bytes());
    }
    current
        .restore_replay_state([71; 32], saved.bytes(), 1 << 20)
        .unwrap();
    assert_eq!(save(&current).bytes(), saved.bytes());
    current.step(1).unwrap();
    control.step(1).unwrap();
    assert_eq!(save(&current).bytes(), save(&control).bytes());
    assert_eq!(current.frame(), control.frame());
}
