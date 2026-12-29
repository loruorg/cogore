//! Native exact state and binary-frame digests for every historical tick.
#[cfg(feature = "replay-state")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use cogore_sim::visual::packet::{PacketMeta, PacketWriter};
    use cogore_sim::{SimInput, Simulator, VisualStream, replay_codec::StateBuffer};
    use sha2::{Digest, Sha256};
    let path = std::env::args()
        .nth(1)
        .ok_or("Expected a native fixture path")?;
    let cases: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(path)?)?;
    let simulator = Simulator::default();
    let mut output = vec![];
    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write;
        let mut result = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(result, "{byte:02x}").unwrap();
        }
        result
    }
    for case in cases {
        let input: SimInput = serde_json::from_value(case["input"].clone())?;
        if input.level.lab.is_some() || input.lab.is_some() {
            continue;
        }
        let name = case["name"].as_str().ok_or("Missing case name")?;
        let ticks = case["output"]["report"]["ticksCompleted"]
            .as_u64()
            .ok_or("Missing tick count")? as u32;
        eprintln!("{name}: {ticks} ticks");
        let mut engine = simulator.summary_engine(&input)?;
        let mut state = StateBuffer::new(4_000_000)?;
        let mut packet = PacketWriter::new();
        let mut display = VisualStream::default();
        let mut hashes = Vec::with_capacity(ticks as usize);
        for tick in 0..ticks {
            engine.step(1)?;
            engine.save_replay_state([31; 32], &mut state)?;
            engine.write_densities(&mut display.densities);
            let bytes = packet.write(
                PacketMeta {
                    epoch: 0,
                    sequence: 0,
                    layout_revision: 1,
                    first_tick: tick,
                    simulation_time: f64::from(tick + 1) * input.level.time.tick_seconds,
                    complete: false,
                    overflow: false,
                },
                engine.frame(),
                &display,
            )?;
            hashes.push([hex(&state.bytes()[56..88]), hex(&Sha256::digest(bytes))]);
        }
        let summary = serde_json::to_value(engine.summary())?;
        assert_eq!(
            summary["hash"], case["summary"]["hash"],
            "{name}: native report hash"
        );
        // The JS harness compares every summary field with the original JSON.
        // Re-reading a computed tiny decimal through serde_json's default
        // parser can change one ULP, even when the written JSON is unchanged.
        output.push(serde_json::json!({"name":name, "hashes":hashes, "summary":summary}));
    }
    serde_json::to_writer(std::io::stdout().lock(), &output)?;
    Ok(())
}

#[cfg(not(feature = "replay-state"))]
fn main() {
    panic!("This proof requires --features replay-state");
}
