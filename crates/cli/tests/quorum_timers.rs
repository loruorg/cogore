use cogore_cli::{source::Source, verify};
use cogore_content::LabSpec;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;
#[test]
fn unfenced_timer_settings_cannot_wait_past_the_authored_fault() {
    let source = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = source.load_level("quorum-03").unwrap();
    let simulator = verify::simulator(&source, &level.spec).unwrap();
    let mut total = 0;
    for heartbeat in [25., 50., 100.] {
        for minimum in [75., 150., 300., 600., 1000., 2000.] {
            if minimum <= heartbeat {
                continue;
            }
            for multiplier in [1.001, 1.5, 2., 4.] {
                let maximum = minimum * multiplier;
                total += 1;
                let mut lab = level.spec.lab.clone().unwrap();
                let LabSpec::Raft {
                    election_min_ms,
                    election_max_ms,
                    heartbeat_ms,
                    fencing,
                    ..
                } = &mut lab
                else {
                    panic!("raft")
                };
                *election_min_ms = minimum;
                *election_max_ms = maximum;
                *heartbeat_ms = heartbeat;
                *fencing = false;
                let output = simulator
                    .run(&SimInput {
                        level: level.spec.clone(),
                        board: level.spec.given.clone(),
                        seed: level.spec.seed,
                        options: SimOptions::default(),
                        answer: None,
                        checkpoints: vec![],
                        lab: Some(lab),
                        par: None,
                    })
                    .unwrap();
                assert!(
                    !output.report.pass,
                    "timers {minimum}–{maximum}, heartbeat {heartbeat}"
                );
                assert!(
                    output.report.targets.iter().any(|target| !target.pass),
                    "a physical target must reject the setting"
                );
            }
        }
    }
    assert_eq!(total, 68);
}
