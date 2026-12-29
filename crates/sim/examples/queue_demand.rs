//! Run an exact saved input and report bounded queue storage on failure.
use cogore_sim::{SimInput, Simulator};
use serde_json::json;
use std::{env, fs, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args().nth(1).ok_or("Expected a SimInput JSON path")?;
    let bytes = fs::read(&path)?;
    let input: SimInput = serde_json::from_slice(&bytes)?;
    let reserve = env::args()
        .nth(2)
        .map(|value| value.parse::<usize>())
        .transpose()?;
    let simulator = Simulator::default();
    let mut engine = if let Some(slots) = reserve {
        #[cfg(feature = "queue-diagnostics")]
        {
            simulator.diagnostic_queue_engine(&input, slots)?
        }
        #[cfg(not(feature = "queue-diagnostics"))]
        {
            let _ = slots;
            return Err("An explicit reserve requires --features queue-diagnostics".into());
        }
    } else {
        simulator.live_engine(&input)?
    };
    let start = Instant::now();
    eprintln!(
        "{}",
        json!({"diagnosticReserve":reserve,"input":path,"inputBytes":bytes.len(),"inputHash":blake3::hash(&bytes).to_hex().as_str(),"parts":input.board.parts.len(),"links":input.board.connections.len(),"classes":input.level.traffic.classes.len(),"ticks":input.level.time.ticks,"pool":engine.queue_flight_storage()})
    );
    while !engine.complete() {
        if let Err(error) = engine.step(1) {
            let mut queues = Vec::new();
            engine.visit_queue_flights(|part, class, destination, cohorts, jobs| {
                queues.push(json!({"part":part,"class":class,"destination":destination,"cohorts":cohorts,"jobs":jobs}));
            });
            println!(
                "{}",
                json!({"status":"failed","tick":engine.tick(),"elapsedSeconds":start.elapsed().as_secs_f64(),"error":error.to_string(),"pool":engine.queue_flight_storage(),"queues":queues})
            );
            return Err(error.into());
        }
        if engine.tick().is_multiple_of(100) {
            eprintln!(
                "{}",
                json!({"tick":engine.tick(),"elapsedSeconds":start.elapsed().as_secs_f64(),"pool":engine.queue_flight_storage()})
            );
        }
        #[cfg(feature = "replay-state")]
        if engine.tick().is_multiple_of(1000) {
            eprintln!(
                "{}",
                json!({"tick":engine.tick(),"stateProfile":engine.replay_state_profile()?})
            );
        }
    }
    #[cfg(feature = "replay-state")]
    let profile = engine.replay_state_profile()?;
    #[cfg(not(feature = "replay-state"))]
    let profile = serde_json::Value::Null;
    println!(
        "{}",
        json!({"status":"complete","tick":engine.tick(),"elapsedSeconds":start.elapsed().as_secs_f64(),"pool":engine.queue_flight_storage(),"summary":engine.summary(),"stateProfile":profile})
    );
    Ok(())
}
