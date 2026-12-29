use cogore_sim::{
    ClassGauge, ConnectionGauge, FrameSnapshot, PartGauge, PulseDirection, PulseKind, PulseOutcome,
    PulseSpawn, VisualStream,
    visual::packet::{MAX_PULSES, PULSE_BYTES, PacketMeta, PacketWriter},
};
fn frame() -> FrameSnapshot {
    FrameSnapshot {
        tick: 7,
        parts: vec![PartGauge::default()],
        connections: vec![ConnectionGauge::default()],
        classes: vec![ClassGauge::default()],
        ..Default::default()
    }
}
fn pulse() -> PulseSpawn {
    PulseSpawn {
        connection: 0,
        tick: 7,
        t0: 1_000_000_000.25,
        speed: 10.0,
        class: 0,
        size: 16,
        outcome: PulseOutcome::Retry,
        kind: PulseKind::Write,
        turn: 255,
        dir: PulseDirection::Response,
        flags: 1,
        relaunch_at: Some(1_000_000_002.0),
        replica_lag_ms: None,
    }
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
#[test]
fn exact_pulse_bytes_keep_retry_time_and_long_run_precision() {
    let mut writer = PacketWriter::new();
    let visual = VisualStream {
        pulses: vec![pulse()],
        densities: vec![],
    };
    let meta = PacketMeta {
        simulation_time: 1_000_000_000.0,
        first_tick: 7,
        ..Default::default()
    };
    let bytes = writer.write(meta, &frame(), &visual).unwrap();
    assert_eq!(PULSE_BYTES, 16);
    let offset = u32_at(bytes, 64 + 6 * 16 + 8) as usize;
    assert_eq!(&bytes[offset..offset + 4], &[0, 0, 1, 1]);
    assert_eq!(&bytes[offset + 4..offset + 8], &0.25_f32.to_le_bytes());
    assert_eq!(&bytes[offset + 8..offset + 12], &10.0_f32.to_le_bytes());
    assert_eq!(&bytes[offset + 12..offset + 16], &[255, 16, 1, 1]);
    let timing = u32_at(bytes, 64 + 7 * 16 + 8) as usize;
    assert_eq!(&bytes[timing + 8..timing + 16], &2.0_f64.to_le_bytes());
    assert_eq!(u32_at(bytes, 8) as usize, bytes.len());
    for section in 0..9 {
        assert_eq!(u32_at(bytes, 64 + section * 16 + 8) % 8, 0);
    }
}
#[test]
fn frame_writer_reuses_its_memory_and_rejects_invalid_marks() {
    let mut writer = PacketWriter::new();
    let meta = PacketMeta {
        simulation_time: 1e9,
        ..Default::default()
    };
    let mut visual = VisualStream {
        pulses: vec![pulse()],
        densities: vec![],
    };
    let pointer = writer.write(meta, &frame(), &visual).unwrap().as_ptr();
    assert_eq!(
        writer.write(meta, &frame(), &visual).unwrap().as_ptr(),
        pointer
    );
    visual.pulses[0].class = 1;
    assert!(writer.write(meta, &frame(), &visual).is_err());
    visual.pulses[0] = pulse();
    visual.pulses[0].speed = f64::NAN;
    assert!(writer.write(meta, &frame(), &visual).is_err());
    visual.pulses = vec![pulse(); MAX_PULSES + 1];
    assert!(writer.write(meta, &frame(), &visual).is_err());
}
