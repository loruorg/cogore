//! Exact state and next-tick proof over the native fixture corpus.
#[cfg(feature = "replay-state")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use cogore_sim::{Engine, SimInput, Simulator, replay_codec::StateBuffer};
    use serde_json::Value;
    fn same(a: &Engine, b: &Engine, left: &mut StateBuffer, right: &mut StateBuffer) {
        a.save_replay_state([29; 32], left).unwrap();
        b.save_replay_state([29; 32], right).unwrap();
        assert_eq!(left.bytes(), right.bytes(), "state bytes");
        assert_eq!(a.summary(), b.summary(), "summary");
    }
    let path = std::env::args()
        .nth(1)
        .ok_or("Expected a native fixture JSON path")?;
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(path)?)?;
    let simulator = Simulator::default();
    let mut checked = 0;
    let mut skipped_labs = 0;
    let mut failures = vec![];
    for case in cases {
        let input: SimInput = serde_json::from_value(case["input"].clone())?;
        if input.level.lab.is_some() || input.lab.is_some() {
            skipped_labs += 1;
            continue;
        }
        let name = case["name"].as_str().unwrap();
        eprintln!("{name}");
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let mut source = simulator.live_engine(&input)?;
            let mut left = StateBuffer::new(4_000_000)?;
            let mut right = StateBuffer::new(4_000_000)?;
            for _ in 0..50.min(input.level.time.ticks) {
                source.step(1)?;
            }
            source.save_replay_state([29; 32], &mut left)?;
            let mut target = simulator.engine_from_replay_state(
                &input,
                &[],
                [29; 32],
                left.bytes(),
                left.capacity(),
            )?;
            same(&source, &target, &mut left, &mut right);
            for _ in 0..49 {
                source.step(1)?;
                target.step(1)?;
                assert_eq!(source.frame(), target.frame());
                assert_eq!(source.visual_frame(), target.visual_frame());
            }
            same(&source, &target, &mut left, &mut right);
            while !source.complete() {
                source.step(1)?;
            }
            source.save_replay_state([29; 32], &mut left)?;
            let target = simulator.engine_from_replay_state(
                &input,
                &[],
                [29; 32],
                left.bytes(),
                left.capacity(),
            )?;
            same(&source, &target, &mut left, &mut right);
            Ok(())
        })();
        match result {
            Ok(()) => checked += 1,
            Err(error) => failures.push(serde_json::json!({"name":name,"error":error.to_string()})),
        }
    }
    println!(
        "{}",
        serde_json::json!({"checked":checked,"labCases":skipped_labs,"failures":failures})
    );
    if !failures.is_empty() {
        return Err("Replay fixture proof failed".into());
    }
    Ok(())
}

#[cfg(not(feature = "replay-state"))]
fn main() {
    panic!("This internal proof requires --features replay-state");
}
