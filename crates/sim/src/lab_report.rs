use crate::{
    SimError, SimInput, SimOutput, Timeline, board_check, labs,
    report::{CauseStep, Correctness, LimitKind, LimitResult, TargetResult, TestReport},
    resources::Resources,
};
use cogore_content::{LabSpec, Metric, ParBound};

fn same<T: serde::Serialize>(a: &T, b: &T) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

pub(crate) fn selected(input: &SimInput) -> Result<&LabSpec, SimError> {
    let original = input
        .level
        .lab
        .as_ref()
        .ok_or_else(|| SimError::Invalid("This level has no lab.".into()))?;
    let Some(selected) = input.lab.as_ref() else {
        return Ok(original);
    };
    let legal = match (original, selected) {
        (LabSpec::WorkQueue { source: a }, LabSpec::WorkQueue { source: b }) => a == b,
        (LabSpec::WorkQueueV2 { source: a }, LabSpec::WorkQueueV2 { source: b }) => a == b,
        (
            LabSpec::Tx {
                rows: a,
                transactions: at,
                invariants: ai,
                ..
            },
            LabSpec::Tx {
                rows: b,
                transactions: bt,
                invariants: bi,
                ..
            },
        ) => same(a, b) && same(at, bt) && same(ai, bi),
        (
            LabSpec::Raft {
                nodes: a,
                entries: ae,
                ..
            },
            LabSpec::Raft {
                nodes: b,
                entries: be,
                ..
            },
        ) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.id == b.id) && ae == be,
        (
            LabSpec::Clock {
                nodes: a,
                writes: aw,
                ..
            },
            LabSpec::Clock {
                nodes: b,
                writes: bw,
                ..
            },
        ) => same(a, b) && same(aw, bw),
        _ => false,
    };
    if !legal {
        return Err(SimError::Invalid(
            "Lab choices changed fixed rows, operations, invariants, actors, or payloads.".into(),
        ));
    }
    Ok(selected)
}

pub(crate) fn run(input: &SimInput, data: &Resources) -> Result<SimOutput, SimError> {
    crate::physical_version::check(input)?;
    cogore_content::validate_level(&input.level, &data.catalog)
        .map_err(|error| SimError::Invalid(error.to_string()))?;
    cogore_content::lab_scope::validate_lab_part_scope(&input.level, &input.board)
        .map_err(|error| SimError::Invalid(error.to_string()))?;
    let spec = selected(input)?;
    let mut canonical = input.clone();
    canonical.options.normalize_display_for_hash();
    canonical.board = cogore_content::canonicalize(&input.board, &data.catalog)
        .map_err(|error| SimError::Invalid(error.to_string()))?;
    let mut raft_slo = None;
    let mut events = input.level.events.clone();
    for event in &mut events {
        let id = match event {
            cogore_content::Event::Cut { connection, .. }
            | cogore_content::Event::Heal { connection, .. } => connection,
            _ => continue,
        };
        if let Some(link) = input.board.connections.iter().find(|link| link.id == *id) {
            *id = labs::connection_id(&link.from.node, &link.to.node);
        }
    }
    let (result, queue_input_hash, queue_time_ms, queue_report_domain) = if matches!(
        spec,
        LabSpec::WorkQueue { .. } | LabSpec::WorkQueueV2 { .. }
    ) {
        let mut session = labs::checked_queue::CheckedQueueSession::open(input, data)?;
        session.finish()?;
        (
            session.report_result()?,
            Some(session.input_hash().to_owned()),
            Some(session.time_ms()),
            Some(session.report_domain()),
        )
    } else if matches!(spec, LabSpec::Raft { .. }) {
        let (result, fraction) = crate::raft_board::run(&canonical, spec)?;
        raft_slo = fraction;
        (result, None, None, None)
    } else {
        (
            labs::run_scored(
                input.level.lab.as_ref().expect("authored lab"),
                spec,
                input.seed,
                &events,
            )?,
            None,
            None,
            None,
        )
    };
    let mut check = board_check::check(&input.level, &canonical.board, data);
    if let (Some(fraction), Some(survive)) = (raft_slo, &input.level.survive) {
        check.limits.push(LimitResult {
            kind: LimitKind::BoardIntegrity,
            pass: fraction >= survive.required_slo_fraction,
            measured: Some(fraction),
            maximum: None,
            part_ids: vec![],
            text_key: "sim.limit.surviveSlo".into(),
        });
    }
    if let Some(answer) = crate::puzzle::check(input) {
        check.valid &= answer.pass;
        check.limits.push(answer);
    }
    let parts = board_check::player_parts(&input.level, &canonical.board);
    // Discrete event spacing is not request latency. These fields have no samples.
    let p50 = 0.0;
    let p99 = 0.0;
    let edits = input.options.edits.unwrap_or(0);
    let measured = |metric| -> Result<f64, SimError> {
        match metric {
            Metric::CompletionTime if queue_time_ms.is_some() => {
                Ok(queue_time_ms.unwrap() as f64 / 1000.0)
            }
            Metric::SloTime if raft_slo.is_some() => Ok(raft_slo.expect("measured wave SLO")),
            Metric::Cost => Ok(check.cost_usd_month),
            Metric::Parts => Ok(parts as f64),
            Metric::Edits => Ok(edits as f64),
            Metric::P50 | Metric::P99 => Err(SimError::Unsupported(
                "Lab timing must use completionTime or rto.".into(),
            )),
            _ => labs::metric(&result, metric)
                .ok_or_else(|| SimError::Unsupported(format!("Lab does not measure {metric:?}."))),
        }
    };
    let targets: Vec<_> = input
        .level
        .targets
        .iter()
        .map(|target| {
            let value = measured(target.metric)?;
            let pass = target.min.is_none_or(|min| value >= min)
                && target.max.is_none_or(|max| value <= max);
            Ok(TargetResult {
                metric: target.metric,
                class: target.class.clone(),
                measured: value,
                min: target.min,
                max: target.max,
                pass,
                first_failed_tick: (!pass)
                    .then(|| result.anomalies.first().map_or(0, |anomaly| anomaly.step)),
            })
        })
        .collect::<Result<_, SimError>>()?;
    if let Some(maximum) = input.level.limits.max_edits {
        check.limits.push(LimitResult {
            kind: LimitKind::MaxEdits,
            pass: edits <= maximum,
            measured: Some(edits as f64),
            maximum: Some(maximum as f64),
            part_ids: vec![],
            text_key: "sim.limit.edits".into(),
        });
    }
    let pass = check.valid
        && result.complete
        && result.pass
        && check.limits.iter().all(|limit| limit.pass)
        && targets.iter().all(|target| target.pass);
    let mut report = TestReport {
        sim_version: crate::SIM_VERSION.into(),
        pass,
        targets,
        limits: check.limits.clone(),
        cost_usd_month: check.cost_usd_month,
        invoice: board_check::invoice(&canonical.board, data),
        p50_ms: p50,
        p99_ms: p99,
        parts,
        availability: f64::from(pass),
        correctness: Correctness {
            lost_writes: f64::from(result.metrics.lost_writes + result.metrics.lost_entries),
            split_brain_writes: f64::from(result.metrics.stale_leader_writes),
            ..Default::default()
        },
        edits: input.options.edits,
        stars: u8::from(pass),
        ticks_completed: result.steps.len() as u32,
        ..Default::default()
    };
    if pass && let Some(par) = &input.par {
        if report.cost_usd_month <= par.cost_usd_month {
            report.stars = 2;
            let goal = &input.level.stars.third;
            let value = measured(goal.metric)?;
            let par_value = match goal.metric {
                Metric::Cost => par.cost_usd_month,
                Metric::Parts => par.parts as f64,
                _ => par.p99_ms,
            };
            let bound = |bound: &Option<ParBound>| {
                bound.as_ref().map(|bound| match bound {
                    ParBound::Number(value) => *value,
                    ParBound::Par(_) => par_value,
                })
            };
            if bound(&goal.min).is_none_or(|min| value >= min)
                && bound(&goal.max).is_none_or(|max| value <= max)
            {
                report.stars = 3;
            }
        }
        let term = |value: f64, par: f64| {
            if value <= 0.0 {
                1.0
            } else {
                (par / value).min(1.5) / 1.5
            }
        };
        report.composite_score = libm::round(
            1000.0
                * (0.4 * term(report.cost_usd_month, par.cost_usd_month)
                    + 0.4 * term(report.p99_ms, par.p99_ms)
                    + 0.2 * term(parts as f64, par.parts as f64)),
        ) as u16;
    }
    if input.options.hint_tier >= 3 {
        report.stars = report.stars.min(2);
    }
    let postmortem = result
        .anomalies
        .iter()
        .filter(|_| !pass)
        .map(|anomaly| CauseStep {
            tick: anomaly.step,
            part_id: anomaly.actors.first().cloned(),
            connection_id: None,
            metric: serde_json::to_value(anomaly.kind)
                .expect("anomaly")
                .as_str()
                .expect("anomaly name")
                .into(),
            value: 1.0,
            threshold: 0.0,
            text_key: anomaly.text_key.clone(),
            params: Default::default(),
        })
        .collect();
    let hash = if let Some(input_hash) = queue_input_hash {
        let mut digest = blake3::Hasher::new();
        digest.update(queue_report_domain.expect("checked queue report domain"));
        digest.update(&serde_json::to_vec(&(input_hash, &report)).expect("checked queue report"));
        *digest.finalize().as_bytes()
    } else {
        // Added catalog props at their default stay out of the hashed board.
        let mut hashed = canonical.clone();
        hashed.board = crate::canonical_hash::legacy_board(&canonical.board).into_owned();
        *blake3::hash(
            &serde_json::to_vec(&(
                serde_json::to_value(&hashed).expect("canonical input"),
                &report,
            ))
            .expect("lab report"),
        )
        .as_bytes()
    };
    Ok(SimOutput {
        report,
        timeline: Timeline::default(),
        postmortem,
        visual: None,
        hash,
    })
}
