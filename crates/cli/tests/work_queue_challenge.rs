use cogore_cli::source;
use cogore_cli::{
    expected,
    source::{LOCALES, LoadedLevel, Source, read_json},
    text::validate_translation,
    verify,
};
use cogore_content::{
    BoardReference, BoardSnapshot, ChallengeSpec, ChallengeText, LevelSpec, Metric,
};
use cogore_sim::{
    SimOutput,
    labs::work_queue::{
        WorkQueueCallState, WorkQueueEventAction, WorkQueueJobState, WorkQueueOutcome,
        WorkQueueRejection, WorkQueueResult, WorkQueueView, WorkQueueViolation,
    },
    session::ControlSession,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::PathBuf};

#[path = "support/work_queue_v1_source.rs"]
mod v1_fixture;

fn content() -> (Source, ChallengeSpec) {
    let source = v1_fixture::source();
    let challenge = source.challenge("work-queue").unwrap();
    (source, challenge)
}

fn board(source: &Source, level: &LevelSpec, reference: &BoardReference) -> BoardSnapshot {
    let board = source
        .load_board(
            &LoadedLevel {
                path: source.content.join("challenges/work-queue.json"),
                spec: level.clone(),
            },
            reference,
        )
        .unwrap();
    for id in board
        .parts
        .iter()
        .map(|part| part.id.as_str())
        .chain(board.connections.iter().map(|link| link.id.as_str()))
    {
        assert!(
            id.len() == 12 && id.bytes().all(|byte| byte.is_ascii_alphanumeric()),
            "The board document requires 12 alphanumeric ID bytes: {id}"
        );
    }
    board
}

fn control(source: &Source, level: &LevelSpec, board: &BoardSnapshot) -> ControlSession {
    let mut control = ControlSession::load(
        &serde_json::to_string(level).unwrap(),
        &serde_json::to_string(source.prices.get(&level.price_table).unwrap()).unwrap(),
        &source.catalog.version,
    )
    .unwrap();
    control
        .set_board(&serde_json::to_string(board).unwrap())
        .unwrap();
    control
}

fn run(source: &Source, level: &LevelSpec, board: &BoardSnapshot) -> (WorkQueueView, SimOutput) {
    let mut control = control(source, level, board);
    let check = control
        .set_board(&serde_json::to_string(board).unwrap())
        .unwrap();
    assert!(check.valid, "{}: {check:?}", level.id);
    let mut queue = control.work_queue("{}").unwrap();
    queue.finish().unwrap();
    let view = queue.view();
    let output = control.run_lab("{}").unwrap();
    let native = verify::simulator(source, level)
        .unwrap()
        .run(&control.input("{}").unwrap())
        .unwrap();
    assert_eq!(native, output, "{}: Simulator and ControlSession", level.id);
    (view, output)
}

fn score(source: &Source, level: &LevelSpec, design: &BoardSnapshot) -> SimOutput {
    let reference = board(source, level, &level.reference);
    let baseline = control(source, level, &reference).run_lab("{}").unwrap();
    assert!(baseline.report.pass);
    let par = cogore_content::ParValues {
        cost_usd_month: baseline.report.cost_usd_month,
        p99_ms: baseline.report.p99_ms,
        parts: baseline.report.parts,
    };
    let options = json!({"par": par}).to_string();
    let control = control(source, level, design);
    let output = control.run_lab(&options).unwrap();
    assert_eq!(
        verify::simulator(source, level)
            .unwrap()
            .run(&control.input(&options).unwrap())
            .unwrap(),
        output
    );
    output
}

fn measured(output: &SimOutput, metric: Metric) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric)
        .unwrap()
        .measured
}

fn completed(result: &WorkQueueResult) -> BTreeSet<&str> {
    result
        .jobs
        .iter()
        .filter(|job| matches!(job.state, WorkQueueJobState::Completed { .. }))
        .map(|job| job.id.as_str())
        .collect()
}

fn dead_letters(result: &WorkQueueResult) -> BTreeSet<&str> {
    result
        .jobs
        .iter()
        .filter(|job| matches!(job.state, WorkQueueJobState::DeadLetter { .. }))
        .map(|job| job.id.as_str())
        .collect()
}

fn naive(index: usize) -> (WorkQueueView, SimOutput) {
    let (source, challenge) = content();
    let level = &challenge.stages[index].level;
    let board = board(&source, level, &level.naive);
    let (view, output) = run(&source, level, &board);
    assert!(!view.result.pass, "{} naive model must fail", level.id);
    assert!(!output.report.pass, "{} naive report must fail", level.id);
    assert!(measured(&output, Metric::DataMismatches) > 0.0);
    assert!(output.report.limits.iter().all(|limit| limit.pass));
    (view, output)
}

#[test]
fn two_unchanged_final_designs_pass_every_carried_stage() {
    let (source, challenge) = content();
    assert_eq!(challenge.stages.len(), 6);
    let first = &challenge.stages[0].level;
    let expected_done: [&[&str]; 6] = [
        &["one"],
        &["once-0", "once-1", "once-2", "once-3"],
        &[
            "healthy-0",
            "healthy-1",
            "healthy-2",
            "healthy-3",
            "retry-0",
            "retry-1",
        ],
        &["stopped", "long"],
        &["renewed"],
        &[
            "transient",
            "job-1",
            "job-2",
            "job-3",
            "job-4",
            "job-5",
            "job-6",
            "job-7",
            "job-8",
            "job-9",
        ],
    ];
    for (design, reference) in [&first.reference, &first.alternatives[0]]
        .into_iter()
        .enumerate()
    {
        let carried = board(&source, first, reference);
        let saved = serde_json::to_value(&carried).unwrap();
        let settings = serde_json::to_value(
            &carried
                .parts
                .iter()
                .find(|part| part.id == "wqQueue00001")
                .unwrap()
                .props,
        )
        .unwrap();
        let settings = cogore_content::work_queue::WorkQueueSelection::parse_json(
            &serde_json::to_vec(&json!({"settings": settings})).unwrap(),
        )
        .unwrap()
        .settings;
        let mut hashes = BTreeSet::new();
        for (index, stage) in challenge.stages.iter().enumerate() {
            assert_eq!(stage.carry_board, index > 0);
            assert_eq!(stage.level.sim_version, cogore_sim::SIM_VERSION);
            let (view, output) = run(&source, &stage.level, &carried);
            assert!(view.result.pass, "design {design}, {}: {view:?}", stage.id);
            assert!(
                output.report.pass,
                "design {design}, {}: {:?}",
                stage.id, output.report
            );
            assert_eq!(
                score(&source, &stage.level, &carried).report.stars,
                3,
                "design {design}, {}",
                stage.id
            );
            assert!(
                output.report.cost_usd_month <= 80.0,
                "The 100 USD budget needs 20 percent margin"
            );
            assert_eq!(measured(&output, Metric::DataMismatches), 0.0);
            assert_eq!(measured(&output, Metric::LostWrites), 0.0);
            assert_eq!(
                measured(&output, Metric::CompletionTime),
                [0.01, 0.145, 0.17, 0.3, 0.132, 0.4][index]
            );
            assert_eq!(
                completed(&view.result),
                expected_done[index].iter().copied().collect()
            );
            assert_eq!(view.result.jobs.len(), [1, 4, 6, 2, 1, 12][index]);
            assert_eq!(
                view.result.metrics.enqueued as usize,
                view.result.jobs.len()
            );
            let expected_dead: BTreeSet<_> = if index == 5 {
                ["poison-0", "poison-1"].into_iter().collect()
            } else {
                BTreeSet::new()
            };
            assert_eq!(dead_letters(&view.result), expected_dead);
            assert_eq!(
                view.result.metrics.reservations,
                [1, 4, 8, if design == 0 { 4 } else { 3 }, 2, 17][index]
            );
            assert!(
                view.result
                    .trace
                    .iter()
                    .all(|row| row.violations.is_empty())
            );
            assert!(view.result.pending_events.is_empty());
            assert_eq!(view.result.settings, settings);
            assert_eq!(
                view.result.settings.capacity_jobs,
                if design == 0 { 8 } else { 12 }
            );
            assert_eq!(
                view.result.settings.visibility_timeout_ms,
                if design == 0 { 60 } else { 80 }
            );
            assert_eq!(serde_json::to_value(&carried).unwrap(), saved);
            assert!(hashes.insert(view.input_hash));
        }
        assert_eq!(
            hashes.len(),
            6,
            "A carried board must keep each stage identity"
        );
    }
}

#[test]
fn stage_one_naive_issues_two_live_receipts_for_one_job() {
    let (view, _) = naive(0);
    assert!(
        view.result
            .trace
            .iter()
            .any(|row| row.violations.contains(&WorkQueueViolation::Overlap))
    );
    let issued: Vec<_> = view
        .result
        .trace
        .iter()
        .filter_map(|row| match &row.outcome {
            WorkQueueOutcome::Reserved { receipt } => Some(receipt),
            _ => None,
        })
        .collect();
    assert_eq!(issued.len(), 2);
    assert_eq!(issued[0].job_id, issued[1].job_id);
    assert_ne!(issued[0].worker_id, issued[1].worker_id);
}

#[test]
fn stage_two_naive_reopens_each_completed_job() {
    let (view, _) = naive(1);
    assert_eq!(
        view.result
            .trace
            .iter()
            .filter(|row| row
                .violations
                .contains(&WorkQueueViolation::TerminalReopened))
            .count(),
        4
    );
    assert_eq!(view.result.metrics.completed, 8);
    assert_eq!(view.result.jobs.len(), 4);
}

#[test]
fn stage_three_naive_exhausts_attempts_before_transient_jobs_finish() {
    let (view, _) = naive(2);
    assert_eq!(view.result.metrics.completed, 4);
    assert_eq!(view.result.metrics.reservations, 6);
    assert_eq!(
        dead_letters(&view.result),
        ["retry-0", "retry-1"].into_iter().collect()
    );
    assert!(view.result.jobs.iter().all(|job| job.attempts == 1));
    assert!(
        view.result
            .trace
            .iter()
            .all(|row| row.violations.is_empty())
    );
}

#[test]
fn stage_four_naive_keeps_the_stopped_workers_lease_past_the_horizon() {
    let (view, _) = naive(3);
    let stopped = view
        .result
        .jobs
        .iter()
        .find(|job| job.id.as_str() == "stopped")
        .unwrap();
    assert!(matches!(
        stopped.state,
        WorkQueueJobState::Leased {
            deadline_ms: 1001,
            ..
        }
    ));
    assert_eq!(view.result.metrics.expirations, 0);
    assert_eq!(view.result.metrics.completed, 1);
    assert_eq!(view.result.time_ms, 500);
}

#[test]
fn stage_five_naive_changes_current_work_with_an_old_receipt() {
    let (view, _) = naive(4);
    assert!(view.result.trace.iter().any(|row| {
        row.event.at_ms == 110 && row.violations.contains(&WorkQueueViolation::StaleWrite)
    }));
    assert!(matches!(
        &view.result.jobs[0].state,
        WorkQueueJobState::Completed { receipt, at_ms: 111 }
            if receipt.worker_id.as_str() == "wqWorker0000" && receipt.attempt == 1
    ));
}

#[test]
fn stage_five_keeps_old_and_wrong_worker_callbacks_without_changing_current_work() {
    let (source, challenge) = content();
    let level = &challenge.stages[4].level;
    for reference in [&level.reference, &level.alternatives[0]] {
        let control = control(&source, level, &board(&source, level, reference));
        let mut queue = control.work_queue("{}").unwrap();
        queue.finish().unwrap();
        let view = queue.view();
        assert!(view.result.pass);
        for at_ms in [110, 111, 112, 113, 130] {
            let row = view
                .result
                .trace
                .iter()
                .find(|row| {
                    row.event.at_ms == at_ms
                        && matches!(row.event.action, WorkQueueEventAction::Authored { .. })
                })
                .unwrap();
            assert_eq!(
                row.outcome,
                WorkQueueOutcome::Rejected {
                    reason: WorkQueueRejection::InvalidReceipt
                }
            );
            let before = queue.scrub(row.cursor - 1).unwrap();
            let after = queue.scrub(row.cursor).unwrap();
            assert_eq!(before.result.jobs, after.result.jobs);
            assert_eq!(before.result.metrics, after.result.metrics);
        }
        for (at_ms, expected) in [
            (120, WorkQueueOutcome::Completed {}),
            (131, WorkQueueOutcome::AlreadyCompleted {}),
            (132, WorkQueueOutcome::Empty {}),
        ] {
            assert!(
                view.result
                    .trace
                    .iter()
                    .any(|row| row.event.at_ms == at_ms && row.outcome == expected)
            );
        }
        assert_eq!(view.result.metrics.completed, 1);
        assert_eq!(view.result.metrics.reservations, 2);
        assert!(matches!(&view.result.jobs[0].state,
            WorkQueueJobState::Completed { receipt, at_ms: 120 }
                if receipt.worker_id.as_str() == "wqWorker0001" && receipt.attempt == 2));
    }
}

#[test]
fn stage_four_exercises_the_exact_lease_deadline_before_its_callback() {
    let (source, challenge) = content();
    let level = &challenge.stages[3].level;
    let (short, _) = run(&source, level, &board(&source, level, &level.reference));
    let at_deadline: Vec<_> = short
        .result
        .trace
        .iter()
        .filter(|row| row.event.at_ms == 261)
        .collect();
    assert_eq!(at_deadline.len(), 2);
    assert!(matches!(&at_deadline[0].event.action,
        WorkQueueEventAction::Expiry { job_id } if job_id.as_str() == "long"));
    assert_eq!(at_deadline[0].outcome, WorkQueueOutcome::Expired {});
    assert_eq!(
        at_deadline[1].outcome,
        WorkQueueOutcome::Rejected {
            reason: WorkQueueRejection::InvalidReceipt
        }
    );
    assert!(at_deadline[0].cursor < at_deadline[1].cursor);
    let (long, _) = run(
        &source,
        level,
        &board(&source, level, &level.alternatives[0]),
    );
    let at_deadline: Vec<_> = long
        .result
        .trace
        .iter()
        .filter(|row| row.event.at_ms == 261)
        .collect();
    assert_eq!(at_deadline.len(), 1);
    assert_eq!(at_deadline[0].outcome, WorkQueueOutcome::Completed {});
    assert_eq!(short.result.metrics.expirations, 2);
    assert_eq!(long.result.metrics.expirations, 1);
}

#[test]
fn stage_six_naive_loses_the_two_poison_jobs() {
    let (view, output) = naive(5);
    assert_eq!(view.result.metrics.completed, 10);
    assert_eq!(view.result.metrics.dead_letters, 0);
    assert_eq!(view.result.metrics.lost, 2);
    assert_eq!(view.result.metrics.reservations, 17);
    let lost: BTreeSet<_> = view
        .result
        .jobs
        .iter()
        .filter(|job| matches!(job.state, WorkQueueJobState::Lost { .. }))
        .map(|job| job.id.as_str())
        .collect();
    assert_eq!(lost, ["poison-0", "poison-1"].into_iter().collect());
    assert_eq!(measured(&output, Metric::LostWrites), 2.0);
    assert_eq!(
        view.result
            .trace
            .iter()
            .filter(|row| row.violations.contains(&WorkQueueViolation::LostJob))
            .count(),
        2
    );
}

#[test]
fn stage_six_keeps_exact_job_counts_with_two_capacity_choices() {
    let (source, challenge) = content();
    let level = &challenge.stages[5].level;
    for (design, reference) in [&level.reference, &level.alternatives[0]]
        .into_iter()
        .enumerate()
    {
        let (view, _) = run(&source, level, &board(&source, level, reference));
        assert_eq!(view.result.metrics.enqueued, 12);
        assert_eq!(view.result.metrics.completed, 10);
        assert_eq!(view.result.metrics.dead_letters, 2);
        assert_eq!(view.result.metrics.reservations, 17);
        assert_eq!(view.result.metrics.failures, 6);
        assert_eq!(view.result.metrics.expirations, 1);
        assert_eq!(view.result.metrics.lost, 0);
        assert_eq!(
            view.result
                .trace
                .iter()
                .filter(|row| matches!(
                    row.outcome,
                    WorkQueueOutcome::Rejected {
                        reason: WorkQueueRejection::QueueFull
                    }
                ))
                .count(),
            if design == 0 { 3 } else { 0 }
        );
        for job in &view.result.jobs {
            assert_eq!(
                job.attempts,
                if job.id.as_str() == "transient" {
                    2
                } else if job.id.as_str().starts_with("poison-") {
                    3
                } else {
                    1
                }
            );
        }
        let paused = view
            .result
            .calls
            .iter()
            .find(|call| call.id.as_str() == "first-wave-3")
            .unwrap();
        assert!(matches!(
            paused.state,
            WorkQueueCallState::Rejected {
                reason: WorkQueueRejection::Paused
            }
        ));
    }
}

#[test]
fn official_final_burn_in_uses_its_seed_and_worker_fault_on_both_carried_designs() {
    let (source, challenge) = content();
    assert_eq!(
        serde_json::to_value(&challenge.burn_in).unwrap(),
        json!({"seed":"20261005","events":[{"kind":"fail","at":0.091,"part":"wqWorker0001","zone":null,"duration":0.01}]})
    );
    let final_level = &challenge.stages[5].level;
    let mut burn_in = final_level.clone();
    burn_in.seed = challenge.burn_in.seed;
    burn_in.events.extend(challenge.burn_in.events.clone());
    for reference in [&final_level.reference, &final_level.alternatives[0]] {
        let carried = board(&source, final_level, reference);
        let (normal, _) = run(&source, final_level, &carried);
        let (official, output) = run(&source, &burn_in, &carried);
        assert!(official.result.pass);
        assert!(output.report.pass);
        assert_ne!(official.input_hash, normal.input_hash);
        assert_eq!(official.result.metrics.completed, 10);
        assert_eq!(official.result.metrics.dead_letters, 2);
        assert_eq!(official.result.metrics.reservations, 17);
        let retry = official
            .result
            .calls
            .iter()
            .find(|call| call.id.as_str() == "transient-retry")
            .unwrap();
        assert!(matches!(
            retry.state,
            WorkQueueCallState::Rejected {
                reason: WorkQueueRejection::Paused
            }
        ));
        let transient = official
            .result
            .jobs
            .iter()
            .find(|job| job.id.as_str() == "transient")
            .unwrap();
        assert!(
            matches!(&transient.state, WorkQueueJobState::Completed { receipt, at_ms: 98 } if receipt.worker_id.as_str() == "wqWorker0002" && receipt.attempt == 2)
        );
        let reserve_order = |view: &WorkQueueView| -> Vec<String> {
            view.result
                .trace
                .iter()
                .filter_map(|row| match &row.event.action {
                    WorkQueueEventAction::Commit { reservation_id, .. }
                        if [130, 230].contains(&row.event.at_ms) =>
                    {
                        Some(reservation_id.as_str().to_owned())
                    }
                    _ => None,
                })
                .collect()
        };
        assert_ne!(reserve_order(&normal), reserve_order(&official));
        let control = control(&source, &burn_in, &carried);
        for chunk in [1, 7, 256] {
            let mut replay = control.work_queue("{}").unwrap();
            while replay.step(chunk).unwrap() != 0 {}
            assert_eq!(replay.view(), official);
        }
    }
}

#[test]
fn every_stage_rejects_blank_and_disconnected_boards() {
    let (source, challenge) = content();
    for stage in &challenge.stages {
        let reference = board(&source, &stage.level, &stage.level.reference);
        let mut blank = reference.clone();
        blank.parts.clear();
        blank.connections.clear();
        let mut no_producer = reference.clone();
        no_producer
            .connections
            .retain(|link| link.id != "wqInput00001");
        let mut no_worker = reference.clone();
        no_worker
            .connections
            .retain(|link| link.id != "wqOutput0002");
        for rejected in [blank, no_producer, no_worker] {
            let control = control(&source, &stage.level, &rejected);
            assert!(
                control.work_queue("{}").is_err(),
                "{} accepted invalid topology",
                stage.id
            );
            assert!(control.run_lab("{}").is_err());
            assert!(
                verify::simulator(&source, &stage.level)
                    .unwrap()
                    .run(&control.input("{}").unwrap())
                    .is_err()
            );
        }
    }
}

#[test]
fn eleven_locale_files_cover_the_same_six_stages_and_pass_text_rules() {
    let (source, challenge) = content();
    let english: ChallengeText =
        read_json(&source.content.join("text/en/challenges/work-queue.json")).unwrap();
    let english_json = serde_json::to_value(&english).unwrap();
    let expected_stages: BTreeSet<_> = challenge
        .stages
        .iter()
        .map(|stage| stage.id.as_str())
        .collect();
    assert_eq!(LOCALES.len(), 11);
    let mut distinct_titles = BTreeSet::new();
    for locale in LOCALES {
        let file = source
            .content
            .join("text")
            .join(locale)
            .join("challenges/work-queue.json");
        let text: ChallengeText = read_json(&file).unwrap();
        let encoded = serde_json::to_value(&text).unwrap();
        validate_translation(&english_json, &encoded, locale).unwrap();
        assert_eq!(
            text.stages
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            expected_stages
        );
        for stage in &challenge.stages {
            let stage_text = &text.stages[&stage.id];
            cogore_content::validate::validate_level_text(&stage.level, stage_text).unwrap();
            assert!(
                stage_text.concept_card.chars().any(|c| c.is_ascii_digit()),
                "{locale}/{}: the concept card needs a number",
                stage.id
            );
            let digits =
                |text: &str| -> String { text.chars().filter(char::is_ascii_digit).collect() };
            assert_eq!(
                digits(&stage_text.concept_card),
                digits(&english.stages[&stage.id].concept_card),
                "{locale}/{}: the concept value must match English",
                stage.id
            );
        }
        for key in ["title", "brief", "focus", "burnIn", "attribution"] {
            assert!(
                !encoded[key].as_str().unwrap().trim().is_empty(),
                "{locale}/{key}"
            );
        }
        assert!(!encoded.to_string().contains('\u{2014}'));
        distinct_titles.insert(text.title);
    }
    assert_eq!(distinct_titles.len(), 11, "Each locale has its own title");
}

#[test]
fn added_challenge_keeps_all_forty_plan_challenge_ids() {
    let (source, challenge) = content();
    let taxonomy: Value =
        read_json(&source.root.join("packages/content/concepts/taxonomy.json")).unwrap();
    let concept_ids: BTreeSet<_> = taxonomy["concepts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|concept| concept["id"].as_str().unwrap())
        .collect();
    for stage in &challenge.stages {
        assert!(!stage.level.concepts.is_empty());
        assert!(
            stage
                .level
                .concepts
                .iter()
                .all(|id| concept_ids.contains(id.as_str()))
        );
    }
    let original: BTreeSet<_> = [
        "spotify-playback",
        "spotify-wrapped",
        "whatsapp-delivery",
        "discord-voice",
        "discord-giant-servers",
        "youtube-upload",
        "netflix-edge",
        "twitch-live",
        "x-timeline",
        "instagram-photos",
        "uber-dispatch",
        "doordash-eta",
        "ticketmaster-drop",
        "shop-flash-sale",
        "stripe-payments",
        "stock-exchange",
        "crypto-exchange",
        "stablecoin-processor",
        "google-docs",
        "dropbox-sync",
        "search-engine",
        "typeahead",
        "url-shortener",
        "rate-limiter",
        "ad-clicks",
        "trading-link",
        "metrics-platform",
        "notifications",
        "code-judge",
        "chat-assistant",
        "rag-support",
        "coding-agent",
        "voice-agent",
        "card-fraud",
        "music-recs",
        "video-meetings",
        "training-cluster",
        "game-server",
        "e2e-chat",
        "ship-cogore",
    ]
    .into_iter()
    .collect();
    let current: BTreeSet<_> = expected::CHALLENGES
        .iter()
        .copied()
        .filter(|id| *id != "work-queue")
        .collect();
    assert_eq!(original.len(), 40);
    assert_eq!(current, original);
    assert_eq!(expected::CHALLENGES.len(), 41);
    assert_eq!(
        expected::CHALLENGES
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .len(),
        41
    );
    assert!(expected::CHALLENGES.contains(&"work-queue"));
    assert_eq!(challenge.id, "work-queue");
    assert!(!original.contains(challenge.id.as_str()));
    let encoded: Value = serde_json::to_value(&challenge).unwrap();
    assert_eq!(encoded["prerequisites"], json!(["queue-02", "queue-03"]));
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn challenge_loader_rejects_fraction_tokens_that_value_normalization_would_round() {
    let (mut isolated, _) = content();
    let raw = fs::read_to_string(isolated.content.join("challenges/work-queue.json")).unwrap();
    let scratch_path = std::env::temp_dir().join(format!(
        "cogore-work-queue-source-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&scratch_path).unwrap();
    let scratch = Scratch(scratch_path);
    isolated.content = scratch.0.join("content");
    fs::create_dir_all(isolated.content.join("challenges")).unwrap();
    let path = isolated.content.join("challenges/work-queue.json");
    fs::write(&path, &raw).unwrap();
    assert!(isolated.challenge("work-queue").is_ok());
    let bad = raw.replacen(
        "\"horizonMs\": 100",
        "\"horizonMs\": 100.00000000000000001",
        1,
    );
    assert_ne!(bad, raw);
    let rounded: Value = serde_json::from_str(&bad).unwrap();
    assert_eq!(
        rounded["stages"][0]["level"]["lab"]["source"]["horizonMs"].as_f64(),
        Some(100.0)
    );
    assert!(serde_json::from_value::<ChallengeSpec>(rounded).is_ok());
    fs::write(&path, bad).unwrap();
    assert!(isolated.challenge("work-queue").is_err());
    let integral = raw.replacen("\"horizonMs\": 100", "\"horizonMs\": 1e2", 1);
    fs::write(&path, integral).unwrap();
    assert!(isolated.challenge("work-queue").is_ok());
}

#[test]
fn long_leases_cannot_hide_old_receipt_writes_in_the_last_stage_or_burn_in() {
    let (source, challenge) = content();
    let first = &challenge.stages[0].level;
    let mut design = board(&source, first, &first.reference);
    let queue = design
        .parts
        .iter_mut()
        .find(|part| part.id == "wqQueue00001")
        .unwrap();
    queue.props.insert(
        "visibilityTimeoutMs".into(),
        cogore_content::PropertyValue::Number(1000.0),
    );
    queue.props.insert(
        "completionMode".into(),
        cogore_content::PropertyValue::Text("jobId".into()),
    );
    let mut burn_in = challenge.stages[5].level.clone();
    burn_in.seed = challenge.burn_in.seed;
    burn_in.events.extend(challenge.burn_in.events.clone());
    let mut observations = Vec::new();
    for (label, level) in [
        ("s5", &challenge.stages[4].level),
        ("s6", &challenge.stages[5].level),
        ("burn-in", &burn_in),
    ] {
        let (view, output) = run(&source, level, &design);
        observations.push((label, view.result.pass, output.report.pass));
    }
    assert!(
        observations
            .iter()
            .all(|(_, model, report)| !model && !report),
        "Long leases hid unsafe receipt writes: {observations:?}"
    );
}

#[test]
fn final_stage_and_burn_in_reject_each_independent_bad_design() {
    use cogore_content::PropertyValue::{Bool, Number, Text};
    let (source, challenge) = content();
    let final_level = &challenge.stages[5].level;
    let mut burn_in = final_level.clone();
    burn_in.seed = challenge.burn_in.seed;
    burn_in.events.extend(challenge.burn_in.events.clone());
    let baseline = board(&source, final_level, &final_level.reference);
    let cases = [
        (
            "non-atomic reserve",
            "reservationMode",
            Text("readThenWrite".into()),
        ),
        ("job ID completion", "completionMode", Text("jobId".into())),
        ("short lease", "visibilityTimeoutMs", Number(1.0)),
        ("long lease", "visibilityTimeoutMs", Number(1000.0)),
        ("one attempt", "maxAttempts", Number(1.0)),
        ("unfinished poison retries", "maxAttempts", Number(16.0)),
        ("no dead letters", "deadLetters", Bool(false)),
        ("small capacity", "capacityJobs", Number(1.0)),
        ("one worker", "activeWorkers", Number(1.0)),
        ("missing poison worker", "activeWorkers", Number(3.0)),
        ("late retry", "retryDelayMs", Number(60000.0)),
    ];
    for (label, key, value) in cases {
        let mut design = baseline.clone();
        design
            .parts
            .iter_mut()
            .find(|part| part.id == "wqQueue00001")
            .unwrap()
            .props
            .insert(key.into(), value);
        for (scope, level) in [("final stage", final_level), ("burn-in", &burn_in)] {
            let (view, output) = run(&source, level, &design);
            assert!(!view.result.pass, "{scope} accepted {label}");
            assert!(!output.report.pass, "{scope} report accepted {label}");
            assert!(
                measured(&output, Metric::DataMismatches) > 0.0,
                "{scope} has no actual witness for {label}"
            );
        }
    }
}
