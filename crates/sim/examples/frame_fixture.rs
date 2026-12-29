//! One native frame from the unchanged input, without changing its horizon.
use cogore_sim::{SimInput, Simulator};
use sha2::{Digest, Sha256};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("Expected a SimInput JSON path")?;
    let tick = std::env::args()
        .nth(2)
        .ok_or("Expected a completed frame tick")?
        .parse::<u32>()?;
    let bytes = std::fs::read(path)?;
    let input: SimInput = serde_json::from_slice(&bytes)?;
    if tick >= input.level.time.ticks {
        return Err("The requested frame is outside the authored horizon.".into());
    }
    let mut engine = Simulator::default().live_engine(&input)?;
    for _ in 0..=tick {
        engine.step(1)?;
    }
    serde_json::to_writer(
        std::io::stdout().lock(),
        &serde_json::json!({
            "inputHash": Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            "tick": tick,
            "frame": engine.frame(),
        }),
    )?;
    Ok(())
}
