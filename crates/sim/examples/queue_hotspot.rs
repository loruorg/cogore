//! Bounded local CPU profile. Keep the full input and repeat one exact window.
//! This is not a full-run timing or memory acceptance test.
#[cfg(feature = "replay-state")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use cogore_sim::{SimInput, Simulator, replay_codec::StateBuffer};
    use serde_json::json;
    use std::{env, fs, io, time::Instant};

    let arguments: Vec<_> = env::args().collect();
    let path = arguments
        .get(1)
        .ok_or("Expected a fixed SimInput JSON path")?;
    let first: u32 = arguments.get(2).ok_or("Expected a first tick")?.parse()?;
    let steps: u32 = arguments
        .get(3)
        .ok_or("Expected a window length")?
        .parse()?;
    let rounds: u32 = arguments.get(4).ok_or("Expected a repeat count")?.parse()?;
    if first > 1000 || !(1..=49).contains(&steps) || !(1..=16).contains(&rounds) {
        return Err("Profile bounds: first <= 1000; steps 1..49; rounds 1..16".into());
    }
    let bytes = fs::read(path)?;
    let input: SimInput = serde_json::from_slice(&bytes)?;
    if first + steps > input.level.time.ticks {
        return Err("The profile window must stay inside the unchanged input".into());
    }
    let run = *blake3::hash(&bytes).as_bytes();
    let simulator = Simulator::default();
    let mut engine = simulator.summary_engine(&input)?;
    for _ in 0..first {
        engine.step(1)?;
    }
    let mut saved = StateBuffer::new(8_000_000)?;
    let mut actual = StateBuffer::new(8_000_000)?;
    engine.save_replay_state(run, &mut saved)?;
    let mut queues = Vec::new();
    engine.visit_queue_flights(|part, class, destination, cohorts, jobs| {
        if cohorts > 0 {
            queues.push(json!({"part":part,"class":class,"destination":destination,"cohorts":cohorts,"jobs":jobs}));
        }
    });
    eprintln!(
        "{}",
        json!({"phase":"profile-ready","pid":std::process::id(),"input":path,"inputHash":blake3::hash(&bytes).to_hex().as_str(),"parts":input.board.parts.len(),"links":input.board.connections.len(),"classes":input.level.traffic.classes.len(),"horizon":input.level.time.ticks,"first":first,"steps":steps,"rounds":rounds,"pool":engine.queue_flight_storage(),"queues":queues})
    );
    if env::var_os("COGORE_PROFILE_WAIT").is_some() {
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Err("The profile controller closed before start".into());
        }
    }
    let began = Instant::now();
    let mut expected_state = None;
    let mut expected_frame = None;
    for round in 0..rounds {
        engine.restore_replay_state(run, saved.bytes(), saved.capacity())?;
        for _ in 0..steps {
            engine.step(1)?;
        }
        engine.save_replay_state(run, &mut actual)?;
        if let Some(expected) = &expected_state {
            if expected != actual.bytes() || expected_frame.as_ref() != Some(engine.frame()) {
                return Err("The repeated profile window changed exact state or frame".into());
            }
        } else {
            expected_state = Some(actual.bytes().to_vec());
            expected_frame = Some(engine.frame().clone());
        }
        eprintln!(
            "{}",
            json!({"phase":"profile-round","round":round+1,"tick":engine.tick()})
        );
    }
    let elapsed = began.elapsed().as_secs_f64();
    engine.restore_replay_state(run, saved.bytes(), saved.capacity())?;
    engine.save_replay_state(run, &mut actual)?;
    if saved.bytes() != actual.bytes() {
        return Err("The profile did not restore its exact initial state".into());
    }
    println!(
        "{}",
        json!({"status":"complete","scope":"bounded native CPU profile; not full timing or memory acceptance","first":first,"steps":steps,"rounds":rounds,"secondsWithProfiling":elapsed,"exactState":true,"exactFrame":true,"restored":true,"pool":engine.queue_flight_storage()})
    );
    Ok(())
}

#[cfg(not(feature = "replay-state"))]
fn main() {
    panic!("The profile requires --features replay-state");
}
