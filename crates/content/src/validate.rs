use crate::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{path}: {message}")]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}
impl ValidationError {
    pub fn at(path: &str, message: &str) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

fn check(condition: bool, path: &str, message: &str) -> Result<(), ValidationError> {
    if condition {
        Ok(())
    } else {
        Err(ValidationError::at(path, message))
    }
}
fn finite_nonnegative(n: f64) -> bool {
    n.is_finite() && n >= 0.0
}
fn valid_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-')
}
fn unique(values: &[String]) -> bool {
    values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

pub fn validate_level(level: &LevelSpec, catalog: &PartCatalog) -> Result<(), ValidationError> {
    validate_level_context(level, catalog, true)
}

/// Free simulation validates traffic against the current board. The caller's
/// given board stays unchanged, so placed parts still count toward its limits.
pub fn validate_sandbox(
    level: &LevelSpec,
    catalog: &PartCatalog,
    board: &BoardSnapshot,
) -> Result<(), ValidationError> {
    canonicalize(&level.given, catalog)?;
    lab_scope::validate_lab_part_scope(level, &level.given)?;
    lab_scope::validate_lab_part_scope(level, board)?;
    let mut context = level.clone();
    context.given = board.clone();
    validate_level_context(&context, catalog, false)
}

fn validate_level_context(
    level: &LevelSpec,
    catalog: &PartCatalog,
    require_targets: bool,
) -> Result<(), ValidationError> {
    lab_scope::validate_lab_part_scope(level, &level.given)?;
    let is_path = validate_path_header(level)?;
    check(
        valid_slug(&level.id) && valid_slug(&level.slug),
        "id",
        "id and slug must use lowercase ASCII, digits, or hyphens",
    )?;
    check(
        (1..=5).contains(&level.difficulty),
        "difficulty",
        "difficulty must be between 1 and 5",
    )?;
    check(level.order > 0, "order", "level position must be positive")?;
    check(
        (1..=3).contains(&level.concepts.len()) && unique(&level.concepts),
        "concepts",
        "use one to three distinct concepts",
    )?;
    check(
        level.time.ticks > 0 && level.time.ticks <= 864_000,
        "time.ticks",
        "tick count is out of range",
    )?;
    check(
        level.time.tick_seconds.is_finite() && (0.001..=86400.0).contains(&level.time.tick_seconds),
        "time.tickSeconds",
        "tick duration must be between 0.001 and 86400 seconds",
    )?;
    check(
        !level.price_table.is_empty() && !level.sim_version.is_empty(),
        "versions",
        "price and simulation versions are required",
    )?;
    let class_ids: Vec<_> = level.traffic.classes.iter().map(|c| c.id.clone()).collect();
    check(
        is_path
            || (!class_ids.is_empty()
                && unique(&class_ids)
                && class_ids.contains(&level.traffic.primary_class)),
        "traffic",
        "primary class must exist and classes must be unique",
    )?;
    for class in &level.traffic.classes {
        check(
            valid_slug(&class.id),
            "traffic.class.id",
            "invalid traffic class id",
        )?;
        check(
            class
                .dataset
                .as_ref()
                .is_none_or(|id| id.len() <= 64 && valid_slug(id) && !id.contains("--")),
            "traffic.dataset",
            "data identity must be a slug of 1 to 64 characters",
        )?;
        check(
            level.given.parts.iter().any(|p| {
                p.id == class.from
                    && catalog
                        .parts
                        .get(&p.part_type)
                        .is_some_and(|p| p.behaviour == BehaviourKind::Client)
            }),
            "traffic.from",
            "traffic must start at a given client",
        )?;
        check(
            finite_nonnegative(class.rate.base)
                && class.read_ratio.is_finite()
                && (0.0..=1.0).contains(&class.read_ratio),
            "traffic",
            "invalid rate or read ratio",
        )?;
        check(
            class.destinations.len() <= 500
                && unique(&class.destinations)
                && class.destinations.iter().all(|id| {
                    id != &class.from && level.given.parts.iter().any(|part| &part.id == id)
                }),
            "traffic.destinations",
            "use at most 500 distinct given sink parts; exclude the source client",
        )?;
        check(
            class.req_bytes <= 1_000_000_000_000 && class.resp_bytes <= 1_000_000_000_000,
            "traffic.bytes",
            "payload is out of range",
        )?;
        if let Some(keys) = &class.keys {
            check(
                keys.count > 0
                    && keys.count <= 9_007_199_254_740_991
                    && keys.zipf.is_finite()
                    && (0.0..=4.0).contains(&keys.zipf)
                    && (1..=keys.count).contains(&keys.variants_per_key)
                    && keys.missing_ratio.is_finite()
                    && (0.0..=1.0).contains(&keys.missing_ratio),
                "traffic.keys",
                "invalid key distribution",
            )?;
        }
        if let Some(query) = &class.query {
            check(
                (1..=9_007_199_254_740_991).contains(&query.rows)
                    && (1..=10000).contains(&query.result_rows)
                    && (1..=1000).contains(&query.terms),
                "traffic.query",
                "invalid fixed query workload",
            )?;
        }
        if let Some(jobs) = &class.jobs {
            check(
                jobs.initial_count <= 9_007_199_254_740_991
                    && finite_nonnegative(jobs.duration_seconds)
                    && finite_nonnegative(jobs.delay_seconds)
                    && jobs.poison_ratio.is_finite()
                    && (0.0..=1.0).contains(&jobs.poison_ratio),
                "traffic.jobs",
                "invalid fixed task workload",
            )?;
        }
        if let Some(saga) = &class.saga {
            let targets: Vec<_> = saga
                .steps
                .iter()
                .flat_map(|step| std::iter::once(&step.forward).chain(step.compensate.as_ref()))
                .collect();
            check(
                (1..=16).contains(&saga.steps.len())
                    && targets.iter().collect::<BTreeSet<_>>().len() == targets.len()
                    && targets.iter().all(|id| {
                        *id != &class.from && level.given.parts.iter().any(|part| &part.id == *id)
                    }),
                "traffic.saga",
                "use 1 to 16 ordered steps with distinct given target parts; exclude the source client",
            )?;
        }
        if let Some(retention) = &class.retention {
            check(
                [
                    retention.total_seconds,
                    retention.raw_seconds,
                    retention.aggregate_seconds,
                ]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0 && *v <= 3_153_600_000.0)
                    && retention.raw_seconds <= retention.total_seconds
                    && retention.aggregate_seconds <= retention.raw_seconds,
                "traffic.retention",
                "invalid fixed retention requirement",
            )?;
        }
        if let Some(n) = class.rate.factor {
            check(
                finite_nonnegative(n),
                "traffic.rate.factor",
                "factor must be nonnegative",
            )?;
        }
        if let Some(n) = class.rate.duration {
            check(
                n.is_finite() && n > 0.0,
                "traffic.rate.duration",
                "duration must be positive",
            )?;
        }
        if let Some(n) = class.rate.spike_at {
            check(
                finite_nonnegative(n),
                "traffic.rate.spikeAt",
                "time must be nonnegative",
            )?;
        }
        if class.rate.curve == Curve::Spike {
            check(
                class.rate.factor.is_some()
                    && class.rate.spike_at.is_some()
                    && class.rate.duration.is_some(),
                "traffic.rate",
                "spike needs a factor, start, and duration",
            )?;
        }
        if class.rate.curve == Curve::Points {
            check(
                !class.rate.points.is_empty(),
                "traffic.rate.points",
                "curve needs points",
            )?;
        }
        let mut previous = -1.0;
        for point in &class.rate.points {
            check(
                finite_nonnegative(point.at)
                    && finite_nonnegative(point.rate)
                    && point.at > previous,
                "traffic.rate.points",
                "points must be finite and strictly ordered",
            )?;
            previous = point.at;
        }
    }
    check(
        !require_targets || !level.targets.is_empty(),
        "targets",
        "at least one hard target is required",
    )?;
    for target in &level.targets {
        validate_target(target, &class_ids)?;
    }
    for event in &level.events {
        validate_event(event, level)?;
    }
    if let Some(budget) = level.limits.budget_usd_per_month {
        check(
            finite_nonnegative(budget),
            "limits.budget",
            "budget must be nonnegative",
        )?;
    }
    for id in level
        .limits
        .allowed_parts
        .iter()
        .chain(&level.limits.banned_parts)
    {
        check(
            catalog.parts.contains_key(id),
            "limits.parts",
            "part id is not in the catalog",
        )?;
    }
    check(
        level
            .limits
            .allowed_parts
            .iter()
            .all(|id| !level.limits.banned_parts.contains(id)),
        "limits.parts",
        "a part cannot be allowed and banned",
    )?;
    if let Some(hosts) = &level.limits.hosts {
        let ids: Vec<_> = hosts.fixed.iter().map(|h| h.id.clone()).collect();
        check(
            unique(&ids),
            "limits.hosts",
            "fixed host ids must be unique",
        )?;
        for host in &hosts.fixed {
            check(
                [host.vcpu, host.ram_gb, host.disk_gb, host.nic_mbps]
                    .iter()
                    .all(|n| n.is_finite() && *n > 0.0),
                "limits.hosts",
                "host capacity must be positive",
            )?;
        }
    }
    canonicalize(&level.given, catalog)?;
    validate_tune_controls(level, catalog)?;
    validate_replication_timing(level, catalog)?;
    validate_isolation_rules(level)?;
    check(
        level.reference.board != level.naive.board,
        "reference",
        "reference and naive boards must be distinct",
    )?;
    for reference in std::iter::once(&level.reference)
        .chain(std::iter::once(&level.naive))
        .chain(&level.alternatives)
    {
        check(
            reference.board.ends_with(".json")
                && !reference.board.starts_with('/')
                && !reference.board.split('/').any(|p| p == ".."),
            "board",
            "board path must be local and end in .json",
        )?;
    }
    check(
        level.stars.third.min.is_some() != level.stars.third.max.is_some(),
        "stars.third",
        "third star needs exactly one bound",
    )?;
    for bound in level.stars.third.min.iter().chain(&level.stars.third.max) {
        check(
            match bound {
                ParBound::Number(value) => value.is_finite(),
                ParBound::Par(_) => matches!(
                    level.stars.third.metric,
                    Metric::Cost | Metric::Parts | Metric::P99
                ),
            },
            "stars.third",
            "third star needs a finite bound; par is only available for cost, parts, and p99",
        )?;
    }
    check(
        (level.level_type == LevelType::Estimate) == level.estimate.is_some(),
        "estimate",
        "estimate data must match the level type",
    )?;
    check(
        (level.level_type == LevelType::Order) == level.order_puzzle.is_some(),
        "orderPuzzle",
        "order data must match the level type",
    )?;
    check(
        (level.level_type == LevelType::Choose) == level.choose.is_some(),
        "choose",
        "choice data must match the level type",
    )?;
    check(
        (level.level_type == LevelType::Survive) == level.survive.is_some(),
        "survive",
        "wave data must match the level type",
    )?;
    if level.level_type == LevelType::Fix {
        check(
            level.limits.max_edits.is_some_and(|n| n > 0),
            "limits.maxEdits",
            "Fix levels need an edit budget",
        )?;
    }
    if let Some(puzzle) = &level.estimate {
        check(
            puzzle.answer.is_finite()
                && puzzle.answer > 0.0
                && !puzzle.unit.is_empty()
                && !puzzle.worked.is_empty(),
            "estimate",
            "estimate needs a positive answer, unit, and worked steps",
        )?;
        check(
            puzzle.bands.iter().all(|n| n.is_finite() && *n > 0.0)
                && puzzle.bands.windows(2).all(|pair| pair[0] < pair[1]),
            "estimate.bands",
            "tolerance bands must increase",
        )?;
    }
    if let Some(puzzle) = &level.order_puzzle {
        check(
            puzzle.steps.len() >= 2 && unique(&puzzle.steps) && !puzzle.consequences.is_empty(),
            "orderPuzzle",
            "order needs distinct steps and a worked result",
        )?;
        let expected: BTreeSet<_> = puzzle.steps.iter().collect();
        for solution in std::iter::once(&puzzle.solution).chain(&puzzle.alternative_solutions) {
            check(
                unique(solution) && solution.iter().collect::<BTreeSet<_>>() == expected,
                "orderPuzzle.solution",
                "solution must contain every step once",
            )?;
        }
    }
    if let Some(puzzle) = &level.choose {
        check(
            (2..=4).contains(&puzzle.options.len())
                && unique(&puzzle.options)
                && puzzle.options.contains(&puzzle.correct),
            "choose",
            "choose needs two to four distinct options and one correct option",
        )?;
        check(
            puzzle.options.iter().collect::<BTreeSet<_>>()
                == puzzle.simulate.keys().collect::<BTreeSet<_>>(),
            "choose.simulate",
            "every choice needs a board and result",
        )?;
    }
    if let Some(survive) = &level.survive {
        check(
            !survive.waves.is_empty()
                && survive.required_slo_fraction.is_finite()
                && (0.0..=1.0).contains(&survive.required_slo_fraction),
            "survive",
            "survive needs waves and an SLO fraction",
        )?;
        let mut end = 0.0;
        for wave in &survive.waves {
            check(
                finite_nonnegative(wave.at)
                    && wave.at >= end
                    && wave.duration.is_finite()
                    && wave.duration > 0.0
                    && finite_nonnegative(wave.rate_factor)
                    && finite_nonnegative(wave.budget_grant)
                    && finite_nonnegative(wave.build_seconds),
                "survive.waves",
                "waves must be positive, ordered, and cannot overlap",
            )?;
            end = wave.at + wave.duration;
            check(
                end <= level.time.ticks as f64 * level.time.tick_seconds,
                "survive.waves",
                "wave ends after the level",
            )?;
            for event in &wave.events {
                validate_event(event, level)?;
            }
        }
    }
    if let Some(lab) = &level.lab {
        validate_lab(lab)?;
    }
    Ok(())
}

/// Path owns time, workload and geometry. Legacy active settings must fail.
fn validate_path_header(level: &LevelSpec) -> Result<bool, ValidationError> {
    #[cfg(not(feature = "lab-codec"))]
    {
        let _ = level;
        Ok(false)
    }
    #[cfg(feature = "lab-codec")]
    {
        let Some(LabSpec::Path { source }) = &level.lab else {
            return Ok(false);
        };
        // A scenario owns its clock, events, waves and edit budget (round C1).
        // A source with no scenario keeps every older rule unchanged.
        let scenario = source.scenario.is_some();
        check(
            scenario || (level.time.ticks == 1 && level.time.tick_seconds == 0.001),
            "time",
            "Path needs neutral time: one tick of 0.001 seconds.",
        )?;
        check(
            level.traffic.classes.is_empty() && level.traffic.primary_class.is_empty(),
            "traffic",
            "Path uses its own workload. Legacy traffic must be empty.",
        )?;
        check(
            scenario || level.events.is_empty(),
            "events",
            "Path legacy events must be empty.",
        )?;
        check(
            level.replication_timing.is_empty(),
            "replicationTiming",
            "Path legacy replica timing must be empty.",
        )?;
        check(
            level.isolation_rules.is_empty(),
            "isolationRules",
            "Path legacy isolation rules must be empty.",
        )?;
        check(
            level.geo.is_none(),
            "geo",
            "Path uses geometry from its checked source.",
        )?;
        check(
            matches!(
                level.level_type,
                LevelType::Build
                    | LevelType::Tune
                    | LevelType::Estimate
                    | LevelType::Order
                    | LevelType::Choose
            ) || (scenario && matches!(level.level_type, LevelType::Fix | LevelType::Survive)),
            "type",
            "Path authoring supports Build, Tune, Estimate, Order and Choose. Fix and Survive need a scenario.",
        )?;
        check(
            level.limits.max_edits.is_none() || (scenario && level.level_type == LevelType::Fix),
            "limits.maxEdits",
            "Path edit grading needs a Fix scenario.",
        )?;
        check(
            level.tune_controls.is_none(),
            "tuneControls",
            "Path uses controls from its checked source.",
        )?;
        let supported = |metric| {
            matches!(
                metric,
                Metric::P50 | Metric::P99 | Metric::CompletionTime | Metric::Cost | Metric::Parts
            ) || (scenario
                && matches!(
                    metric,
                    Metric::Availability
                        | Metric::ErrorRate
                        | Metric::Rpo
                        | Metric::Rto
                        | Metric::RamGb
                        | Metric::Edits
                ))
        };
        for target in &level.targets {
            check(
                target.class.is_none() && supported(target.metric),
                "targets",
                "Path targets need a supported metric with no traffic class.",
            )?;
        }
        check(
            level.stars.third.class.is_none() && supported(level.stars.third.metric),
            "stars.third",
            "Path stars need a supported metric with no traffic class.",
        )?;
        Ok(true)
    }
}

pub fn validate_target(target: &Target, classes: &[String]) -> Result<(), ValidationError> {
    check(
        target.min.is_some() != target.max.is_some(),
        "target",
        "target needs exactly one bound",
    )?;
    check(
        target.min.or(target.max).is_some_and(finite_nonnegative),
        "target",
        "target bound must be finite and nonnegative",
    )?;
    check(
        target
            .class
            .as_ref()
            .is_none_or(|id| id == "*" || classes.contains(id)),
        "target.class",
        "target class does not exist",
    )
}
pub fn validate_event(event: &Event, level: &LevelSpec) -> Result<(), ValidationError> {
    #[cfg(feature = "lab-codec")]
    if let Some(LabSpec::WorkQueue { source }) = &level.lab {
        return source
            .fault(event)
            .map(|_| ())
            .map_err(|error| ValidationError::at("event", &error.to_string()));
    }
    #[cfg(feature = "lab-codec")]
    if let Some(LabSpec::WorkQueueV2 { source }) = &level.lab {
        return source
            .fault(event)
            .map(|_| ())
            .map_err(|error| ValidationError::at("event", &error.to_string()));
    }
    check(
        finite_nonnegative(event.at())
            && event.at() < level.time.ticks as f64 * level.time.tick_seconds,
        "event.at",
        "event must occur during the run",
    )?;
    #[cfg(feature = "lab-codec")]
    if let Some(LabSpec::Path { .. }) = &level.lab {
        check(
            matches!(
                event,
                Event::Cut { .. }
                    | Event::Heal { .. }
                    | Event::Fail { .. }
                    | Event::Recover { .. }
                    | Event::Loss { .. }
                    | Event::Slow { .. }
            ),
            "event",
            "Path scenarios support cut, heal, fail, recover, loss and slow events.",
        )?;
    }
    match event {
        Event::LinkLatency {
            connection,
            ms,
            duration,
            ..
        } => {
            check(
                level
                    .given
                    .connections
                    .iter()
                    .any(|link| &link.id == connection),
                "event.connection",
                "latency event connection does not exist",
            )?;
            check(
                finite_nonnegative(*ms),
                "event.ms",
                "added latency must be finite and nonnegative",
            )?;
            if let Some(duration) = duration {
                check(
                    duration.is_finite() && *duration > 0.0,
                    "event.duration",
                    "duration must be positive",
                )?;
            }
        }
        Event::Delete {
            part,
            class,
            fraction,
            ..
        } => {
            check(
                level.given.parts.iter().any(|p| &p.id == part),
                "event.part",
                "delete source does not exist",
            )?;
            check(
                level.traffic.classes.iter().any(|c| &c.id == class),
                "event.class",
                "delete class does not exist",
            )?;
            check(
                fraction.is_finite() && (0.0..=1.0).contains(fraction),
                "event.fraction",
                "delete fraction is invalid",
            )?;
        }
        Event::Fail {
            part,
            zone,
            duration,
            ..
        } => {
            check(
                part.is_some() != zone.is_some(),
                "event.fail",
                "fail needs exactly one part or zone",
            )?;
            if let Some(n) = duration {
                check(
                    n.is_finite() && *n > 0.0,
                    "event.duration",
                    "duration must be positive",
                )?;
            }
        }
        Event::Recover { part, zone, .. } => check(
            part.is_some() != zone.is_some(),
            "event.recover",
            "recover needs exactly one part or zone",
        )?,
        Event::Slow {
            factor, duration, ..
        }
        | Event::Spike {
            factor, duration, ..
        }
        | Event::NoisyNeighbor {
            factor, duration, ..
        } => {
            check(
                finite_nonnegative(*factor) && duration.is_finite() && *duration > 0.0,
                "event",
                "factor and duration are invalid",
            )?;
        }
        Event::Loss { p, duration, .. }
        | Event::HotKey {
            share: p, duration, ..
        } => check(
            p.is_finite() && (0.0..=1.0).contains(p) && duration.is_finite() && *duration > 0.0,
            "event",
            "probability and duration are invalid",
        )?,
        Event::Partition { a, b, duration, .. } => check(
            a != b && duration.is_finite() && *duration > 0.0,
            "event.partition",
            "partition needs distinct ends and a positive duration",
        )?,
        Event::PriceChange { factor, .. } => check(
            finite_nonnegative(*factor),
            "event.factor",
            "price factor is invalid",
        )?,
        Event::GcPause { ms, .. } => {
            check(finite_nonnegative(*ms), "event.ms", "pause is invalid")?
        }
        Event::ClockSkew { ms, .. } => check(ms.is_finite(), "event.ms", "clock skew is invalid")?,
        Event::Deploy { error_rate, .. } => check(
            error_rate.is_finite() && (0.0..=1.0).contains(error_rate),
            "event.errorRate",
            "error rate is invalid",
        )?,
        Event::RegionOutage { duration, .. } | Event::Cut { duration, .. } => {
            if let Some(n) = duration {
                check(
                    n.is_finite() && *n > 0.0,
                    "event.duration",
                    "duration must be positive",
                )?;
            }
        }
        Event::DataLoss { part, .. } => check(
            !part.is_empty(),
            "event.part",
            "data loss must name a simulated database",
        )?,
        Event::ConfigChange { props, .. } => crate::link_physics::validate_region(props)?,
        Event::Corrupt { part, share, .. } => check(
            !part.is_empty() && share.is_finite() && (0.0..=1.0).contains(share),
            "event.share",
            "corrupt needs a part and a share from 0 to 1",
        )?,
        Event::Compromise { part, rate, .. } => check(
            !part.is_empty() && rate.is_none_or(|rate| rate.is_finite() && rate >= 0.0),
            "event.rate",
            "compromise needs a part and a rate of 0 or more",
        )?,
        Event::Heal { .. } => {}
    }
    if let Event::Spike { class, .. } | Event::HotKey { class, .. } = event {
        check(
            level.traffic.classes.iter().any(|c| &c.id == class),
            "event.class",
            "event class does not exist",
        )?;
    }
    Ok(())
}
#[cfg(not(feature = "lab-codec"))]
pub fn validate_lab(_lab: &LabSpec) -> Result<(), ValidationError> {
    Err(ValidationError::at(
        "lab",
        "Lab data requires the separate lab module.",
    ))
}

#[cfg(feature = "lab-codec")]
pub fn validate_lab(lab: &LabSpec) -> Result<(), ValidationError> {
    match lab {
        LabSpec::Path { source } => {
            source
                .validate_shape()
                .map_err(|error| ValidationError::at("lab.path", &error.to_string()))?;
        }
        LabSpec::WorkQueue { source } => {
            source
                .validate()
                .map_err(|error| ValidationError::at("lab.workQueue", &error.to_string()))?;
        }
        LabSpec::WorkQueueV2 { source } => {
            source
                .validate()
                .map_err(|error| ValidationError::at("lab.workQueue", &error.to_string()))?;
        }
        LabSpec::Tx {
            rows,
            transactions,
            schedule,
            invariants,
            ..
        } => {
            check(
                (2..=3).contains(&transactions.len()) && !rows.is_empty(),
                "lab.tx",
                "transaction lab needs two or three transactions and rows",
            )?;
            check(
                rows.len() <= 256
                    && rows
                        .values()
                        .all(|value| value.unsigned_abs() <= 9_007_199_254_740_991),
                "lab.tx.rows",
                "use at most 256 rows with safe integer values",
            )?;
            check(
                invariants.len() <= 16,
                "lab.tx.invariants",
                "use at most 16 final-state rules",
            )?;
            for invariant in invariants {
                let valid = match invariant {
                    TransactionInvariant::SumAtLeast {
                        rows: selected,
                        minimum,
                    } => {
                        (1..=256).contains(&selected.len())
                            && unique(selected)
                            && selected.iter().all(|row| rows.contains_key(row))
                            && minimum.unsigned_abs() <= 9_007_199_254_740_991
                    }
                    TransactionInvariant::RowCountAtMost { prefix, maximum } => {
                        (1..=128).contains(&prefix.len()) && *maximum <= 256
                    }
                };
                check(
                    valid,
                    "lab.tx.invariants",
                    "final-state rule has invalid rows, prefix, or bounds",
                )?;
            }
            let ids: Vec<_> = transactions.iter().map(|t| t.id.clone()).collect();
            check(unique(&ids), "lab.tx", "transaction ids must be unique")?;
            for step in schedule {
                check(
                    transactions.iter().any(|t| {
                        t.id == step.transaction && (step.operation as usize) < t.operations.len()
                    }),
                    "lab.tx.schedule",
                    "schedule refers to an unknown operation",
                )?;
            }
        }
        LabSpec::Raft {
            nodes,
            heartbeat_ms,
            election_min_ms,
            election_max_ms,
            ..
        } => {
            let ids: Vec<_> = nodes.iter().map(|n| n.id.clone()).collect();
            check(
                (3..=7).contains(&nodes.len()) && unique(&ids),
                "lab.raft",
                "Raft needs three to seven distinct nodes",
            )?;
            check(
                heartbeat_ms.is_finite()
                    && *heartbeat_ms > 0.0
                    && election_min_ms.is_finite()
                    && *election_min_ms > *heartbeat_ms
                    && election_max_ms.is_finite()
                    && *election_max_ms > *election_min_ms,
                "lab.raft",
                "invalid heartbeat or election range",
            )?;
        }
        LabSpec::Clock { nodes, writes, .. } => {
            let ids: Vec<_> = nodes.iter().map(|n| n.id.clone()).collect();
            check(
                nodes.len() >= 2 && unique(&ids) && nodes.iter().all(|n| n.skew_ms.is_finite()),
                "lab.clock",
                "clock nodes are invalid",
            )?;
            check(
                writes
                    .iter()
                    .all(|w| finite_nonnegative(w.at) && ids.contains(&w.node)),
                "lab.clock.writes",
                "clock writes must name a node and a valid time",
            )?;
        }
    }
    Ok(())
}
pub fn validate_level_text(level: &LevelSpec, text: &LevelText) -> Result<(), ValidationError> {
    for (key, value, max) in [
        ("title", text.title.as_str(), 40),
        ("brief", text.brief.as_str(), 280),
        ("explanation", text.explanation.as_str(), 400),
    ] {
        check(
            !value.is_empty() && value.chars().count() <= max,
            key,
            "text is empty or exceeds its length limit",
        )?;
    }
    for hint in &text.hints {
        check(
            !hint.is_empty() && hint.chars().count() <= 140,
            "hints",
            "hint is empty or exceeds 140 characters",
        )?;
    }
    check(
        text.concept_card.split_whitespace().count() <= 80 && !text.concept_card.is_empty(),
        "concept_card",
        "concept card must contain one to 80 words",
    )?;
    check(
        (level.level_type == LevelType::Fix) == text.pager.is_some(),
        "pager",
        "only Fix levels need a pager",
    )?;
    if let Some(pager) = &text.pager {
        check(
            !pager.is_empty() && pager.chars().count() <= 140,
            "pager",
            "pager is empty or exceeds 140 characters",
        )?;
    }
    if let Some(choose) = &level.choose {
        check(
            text.options.as_ref().is_some_and(|labels| {
                labels.keys().collect::<BTreeSet<_>>()
                    == choose.options.iter().collect::<BTreeSet<_>>()
            }),
            "options",
            "choice labels must match the options",
        )?;
    }
    if let Some(order) = &level.order_puzzle {
        check(
            text.steps.as_ref().is_some_and(|labels| {
                labels.keys().collect::<BTreeSet<_>>()
                    == order.steps.iter().collect::<BTreeSet<_>>()
            }),
            "steps",
            "step labels must match the steps",
        )?;
    }
    let value =
        serde_json::to_value(text).map_err(|e| ValidationError::at("text", &e.to_string()))?;
    lint_text_value(&value)
}
pub fn lint_text_value(value: &serde_json::Value) -> Result<(), ValidationError> {
    match value {
        serde_json::Value::String(s) => {
            check(!s.contains('\u{2014}'), "text", "em dash is not allowed")?
        }
        serde_json::Value::Array(a) => {
            for v in a {
                lint_text_value(v)?;
            }
        }
        serde_json::Value::Object(m) => {
            for v in m.values() {
                lint_text_value(v)?;
            }
        }
        _ => {}
    }
    Ok(())
}
pub fn validate_challenge(
    challenge: &ChallengeSpec,
    catalog: &PartCatalog,
    level_ids: &BTreeSet<String>,
) -> Result<(), ValidationError> {
    check(
        valid_slug(&challenge.id) && !challenge.focus.is_empty(),
        "challenge",
        "challenge id and focus are required",
    )?;
    check(
        (4..=6).contains(&challenge.stages.len()),
        "challenge.stages",
        "challenge needs four to six stages",
    )?;
    check(
        challenge
            .prerequisites
            .iter()
            .all(|id| level_ids.contains(id)),
        "challenge.prerequisites",
        "prerequisite level does not exist",
    )?;
    let ids: Vec<_> = challenge.stages.iter().map(|s| s.id.clone()).collect();
    check(unique(&ids), "challenge.stages", "stage ids must be unique")?;
    for (index, stage) in challenge.stages.iter().enumerate() {
        check(
            stage.carry_board == (index > 0),
            "challenge.carryBoard",
            "the first stage starts a board and later stages keep it",
        )?;
        validate_level(&stage.level, catalog)?;
    }
    let final_level = &challenge.stages.last().expect("stage count checked").level;
    for event in &challenge.burn_in.events {
        validate_event(event, final_level)?;
    }
    Ok(())
}
