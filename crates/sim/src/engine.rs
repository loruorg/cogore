#[path = "derived_adapter.rs"]
mod derived_adapter;
#[path = "isolation.rs"]
mod isolation;
#[path = "log_adapter.rs"]
mod log_adapter;
#[path = "named_delivery.rs"]
mod named_delivery;
#[path = "queue_adapter.rs"]
mod queue_adapter;
#[path = "replay_adapter.rs"]
mod replay_adapter;
#[cfg(feature = "replay-state")]
#[path = "replay_state/engine.rs"]
mod replay_state;
#[path = "saga_adapter.rs"]
mod saga_adapter;
#[path = "scheduler_adapter.rs"]
mod scheduler_adapter;
#[path = "visual.rs"]
pub mod visual;
use std::{collections::BTreeMap, sync::Arc};

use cogore_content::{
    BehaviourKind, BoardSnapshot, Curve, Event, LevelSpec, LevelType, Metric, NetworkDefaults,
    ParBound, PartCatalog, PriceTable, ProtocolTable, TrafficClass,
};

use crate::{
    BoardCheck, ClassGauge, ConnectionGauge, FrameSnapshot, PartGauge, PartState, PulseSpawn,
    SimInput, SimOutput, StreamDensity, Timeline, VisualStream,
    board_check::{self, host_index, number},
    fluid,
    hist::Histogram,
    model::Model,
    network::LinkModel,
    report::{
        Bottleneck, CauseParam, CauseStep, ClassReport, Correctness, LimitKind, LimitResult,
        ReportDifference, TargetResult, TestReport, Verdict,
    },
    resources::Resources,
    rng::Stream,
};

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error("{0}")]
    Invalid(String),
    #[error("Not implemented yet: {0}")]
    Unsupported(String),
}

#[derive(Clone)]
pub struct Simulator {
    data: Arc<Resources>,
}

impl Default for Simulator {
    fn default() -> Self {
        Self {
            data: Resources::builtin(),
        }
    }
}

impl Simulator {
    pub fn new(
        catalog: PartCatalog,
        protocols: ProtocolTable,
        network: NetworkDefaults,
        prices: PriceTable,
    ) -> Self {
        Self {
            data: Arc::new(Resources {
                catalog,
                protocols,
                network,
                prices,
            }),
        }
    }
    pub fn with_prices(prices: PriceTable) -> Self {
        let mut data = (*Resources::builtin()).clone();
        data.prices = prices;
        Self {
            data: Arc::new(data),
        }
    }
    pub(crate) fn from_resources(data: Arc<Resources>) -> Self {
        Self { data }
    }
    pub fn validate_board(&self, level: &LevelSpec, board: &BoardSnapshot) -> BoardCheck {
        board_check::check(level, board, &self.data)
    }
    /// Open the checked queue input with this simulator's exact resources.
    #[cfg(feature = "labs")]
    pub fn work_queue(
        &self,
        input: &SimInput,
    ) -> Result<crate::labs::work_queue::WorkQueueSession, SimError> {
        crate::labs::work_queue::WorkQueueSession::open(input, &self.data)
    }
    /// Open the queue model selected by the trusted level.
    #[cfg(feature = "labs")]
    pub fn checked_work_queue(
        &self,
        input: &SimInput,
    ) -> Result<crate::labs::checked_queue::CheckedQueueSession, SimError> {
        crate::labs::checked_queue::CheckedQueueSession::open(input, &self.data)
    }
    pub fn engine(&self, input: &SimInput) -> Result<Engine, SimError> {
        Engine::new(input, Arc::clone(&self.data))
    }
    /// Live frames leave the worker at once, so no archived pulse area is needed.
    pub fn live_engine(&self, input: &SimInput) -> Result<Engine, SimError> {
        Engine::new_with_mode(input, Arc::clone(&self.data), false)
    }
    /// Browser summaries use exact keyframes instead of a second frame archive.
    /// The input options and report hash are not changed by this storage mode.
    #[cfg(feature = "replay-state")]
    pub fn summary_engine(&self, input: &SimInput) -> Result<Engine, SimError> {
        Engine::new_with_storage(input, Arc::clone(&self.data), false, false, None)
    }
    /// Measure exact flight demand with a caller-selected reserve. This local
    /// diagnostic has no checkpoint support and does not change input hashes.
    #[cfg(feature = "queue-diagnostics")]
    pub fn diagnostic_queue_engine(
        &self,
        input: &SimInput,
        slots: usize,
    ) -> Result<Engine, SimError> {
        if !input.checkpoints.is_empty() {
            return Err(SimError::Invalid(
                "Queue reserve diagnostics require one fixed board".into(),
            ));
        }
        Engine::new_with_queue_capacity(input, Arc::clone(&self.data), false, Some(slots))
    }
    pub fn verify(&self, input: &SimInput, claimed: &TestReport) -> Result<Verdict, SimError> {
        let mut verdict = compare_report(self.run(input)?, claimed);
        verdict.accepted &= !input.options.sandbox;
        Ok(verdict)
    }
    pub fn run(&self, input: &SimInput) -> Result<SimOutput, SimError> {
        if input.level.lab.is_some() || input.lab.is_some() {
            #[cfg(feature = "labs")]
            return crate::lab_report::run(input, &self.data);
            #[cfg(not(feature = "labs"))]
            return Err(SimError::Unsupported(
                "This build uses the separate lab module".into(),
            ));
        }
        let mut engine = self.engine(input)?;
        engine.step(input.level.time.ticks)?;
        Ok(engine.output())
    }
}

#[derive(Debug, Clone)]
struct PartStateData {
    model: Model,
    settings: crate::runtime::Settings,
    rates: Vec<f64>,
    read_rates: Vec<f64>,
    codec_work: Vec<f64>,
    codec_factor: Vec<f64>,
    queued: Vec<f64>,
    wait: Vec<f64>,
    drop: Vec<f64>,
    served: Vec<f64>,
    state_reads: Vec<f64>,
    state_writes: Vec<f64>,
    cache: Option<crate::cache::CacheState>,
    cache_effects: Vec<crate::cache::CacheClassEffects>,
    cache_origin_available: bool,
    search_index: Option<crate::storage::SearchIndex>,
    index_lag_s: f64,
    derived_mismatch: Vec<f64>,
    derived_mapped: Vec<bool>,
    derived_freshness: Vec<f64>,
    mismatched_reads: f64,
    compaction: Option<crate::storage::Compaction>,
    backup: Option<crate::backup::BackupState>,
    backup_link: Option<usize>,
    replay: Option<crate::replay::ReplayState>,
    log: Option<crate::log_state::LogState>,
    log_capacity: Vec<f64>,
    log_dispatch: Vec<f64>,
    replay_link: Option<usize>,
    disk_work_mb_s: f64,
    nic_work_mbps: f64,
    quorum_wire_mbps: f64,
    quorum_nic_mbps: f64,
    retention: crate::ext::Gated<crate::retention::RetentionState>,
    retained_gb: f64,
    replication: Option<crate::replication::ReplicationState>,
    replication_effects: Vec<crate::replication::ReplicationClassEffects>,
    replica_recoveries: Vec<f64>,
    partition_until: f64,
    hot_until: Vec<f64>,
    hot_share: Vec<f64>,
    freshness_peak: Vec<f64>,
    replica_lag_peak: Vec<f64>,
    utilization: f64,
    ram: f64,
    failed_until: f64,
    // Derived from processed power events before each tick, not replay state.
    power_failed_until: f64,
    slow: f64,
    slow_until: f64,
    latency_rng: Stream,
    routing_rng: Stream,
    event_rng: Stream,
    cpu_factor: f64,
    base_cpu_factor: f64,
    steal_until: f64,
    last_active: f64,
    cold_until: f64,
    log_gb: f64,
    disk_gb: f64,
    tokens: Vec<f64>,
    connection_drop: f64,
    rejects: Vec<f64>,
    usage: crate::billing::Usage,
    queues: Vec<crate::queue_state::Queue>,
    queue_dispatch: Vec<f64>,
    queue_blocked: Vec<f64>,
    queue_service_weight: Vec<f64>,
    queue_lag_peak: Vec<f64>,
    delivery_time_ms: Vec<f64>,
    delivery_probability: Vec<f64>,
    mqtt: Option<crate::delivery::SubscriberDelivery>,
    dead_letters: f64,
    delivery_egress_mbps: f64,
    breaker: crate::control::Breaker,
    breaker_allowance: f64,
    breaker_rng: Stream,
    scaler: crate::control::Autoscaler,
    base_replicas: f64,
    base_compute_cost: f64,
}

impl PartStateData {
    fn unavailable_until(&self) -> f64 {
        self.failed_until.max(self.power_failed_until)
    }
    fn unavailable_fraction(&self, now: f64, dt: f64) -> f64 {
        let direct = ((self.failed_until - now) / dt).clamp(0.0, 1.0);
        let power = if self.power_failed_until > now && self.power_failed_until >= now + dt - 1e-9 {
            // A full power outage must not admit rounding residue at the
            // last tick before recovery. Keep prior direct-fault math exact.
            1.0
        } else {
            ((self.power_failed_until - now) / dt).clamp(0.0, 1.0)
        };
        direct.max(power)
    }
}

#[derive(Debug, Clone)]
struct LinkStateData {
    model: LinkModel,
    rates: Vec<f64>,
    read_rates: Vec<f64>,
    wait_ms: f64,
    queue: f64,
    drop: f64,
    utilization: f64,
    cut_until: f64,
    rng: Stream,
    visual_rng: Stream,
    visual_credit: f64,
    route_weight: Vec<f64>,
    failed_for: f64,
    loss_until: f64,
    latency_effects: Vec<(f64, f64)>,
    latency_penalty_ms: f64,
    base_loss: f64,
    control_pending: Vec<crate::replication::DelayLine>,
    backup_active: bool,
    backup_delay_s: f64,
}

#[derive(Debug, Clone)]
struct ClassStateData {
    source: Option<usize>,
    histogram: Histogram,
    tick_histogram: Histogram,
    requests: f64,
    served: f64,
    errors: f64,
    dropped: f64,
    retries: f64,
    green_ticks: u32,
    retry: Option<crate::delivery::RetryWheel>,
    attempts: f64,
    cache_hits: f64,
    served_reads: f64,
    tick_cache_hits: f64,
    tick_served_reads: f64,
    data_mismatches: f64,
}

#[derive(Clone, Copy, Debug)]
struct RootCause {
    tick: u32,
    part: usize,
    connection: Option<usize>,
    metric: &'static str,
    value: f64,
    threshold: f64,
    queue: f64,
}

pub struct Engine {
    input: SimInput,
    data: Arc<Resources>,
    check: BoardCheck,
    parts: Vec<PartStateData>,
    links: Vec<LinkStateData>,
    outgoing: Vec<Vec<usize>>,
    invalidations: crate::invalidation::Graph,
    derived: Option<derived_adapter::Adapter>,
    named_delivery: crate::ext::Gated<named_delivery::Adapter>,
    sagas: crate::ext::Gated<saga_adapter::Adapter>,
    schedulers: Option<scheduler_adapter::Adapter>,
    queue_weights: Vec<f64>,
    queue_path_time: Vec<f64>,
    queue_work: queue_adapter::WorkCache,
    routing_loads: Vec<crate::routing::ConnectionLoad>,
    routing_rates: Vec<f64>,
    routing_active: Vec<f64>,
    /// Fixed balancer route weights, by class and outgoing link. None keeps the equal split.
    route_rules: Vec<Option<Vec<f64>>>,
    key_placement: Option<crate::key_placement::Placement>,
    power_domains: Option<crate::power_domains::PowerDomains>,
    isolation_classes: Vec<u16>,
    isolation_seen: Vec<u16>,
    order: Vec<usize>,
    classes: Vec<ClassStateData>,
    tick: u32,
    frame: FrameSnapshot,
    frames: Vec<FrameSnapshot>,
    frame_stride: u32,
    visual_stride: u32,
    retain_visual: bool,
    retain_frames: bool,
    first_failed: Vec<Option<u32>>,
    correctness: Correctness,
    events: Vec<Event>,
    event_cursor: usize,
    injected_events: Vec<Event>,
    spike_factor: Vec<f64>,
    spike_until: Vec<f64>,
    first_cause: Option<RootCause>,
    fallback_latency_cause: Option<RootCause>,
    visual: VisualStream,
    visual_frame: VisualStream,
    fixed_cost: f64,
    initial_board: BoardSnapshot,
    timeline_parts: Vec<String>,
    timeline_links: Vec<String>,
    part_layout: Vec<usize>,
    link_layout: Vec<usize>,
    checkpoint_cursor: usize,
    resource_peaks: [f64; 4],
    external_attempts: f64,
    signed_attempts: f64,
    sample_read: bool,
    sample_hit: bool,
    sample_mismatch: f64,
    sample_mismatch_part: Option<usize>,
    sample_latency_cause: Option<RootCause>,
    quality: crate::quality::Quality,
    monitoring: crate::monitoring::Monitoring,
    rollout: crate::rollout::Rollout,
    destinations: crate::destination::Destinations,
    serving: crate::llm::Serving,
    chain: crate::chain::Chain,
    client: crate::client::Client,
    flow: crate::flow::Flow,
    integrity: crate::integrity::Integrity,
    bots: crate::bots::Bots,
    hosting: crate::hosting::Hosting,
    sessions: crate::sessions::Sessions,
    lake: crate::lake::Lake,
    access: crate::access::Access,
    ids: crate::ids::Ids,
}

/// A consumed engine's replay input. At most one engine is live while this
/// plan obtains an old display frame and restores the current run.
pub struct ReplayPlan {
    input: SimInput,
    data: Arc<Resources>,
    injected_events: Vec<Event>,
    ticks: u32,
    retain_visual: bool,
    retain_frames: bool,
}

impl ReplayPlan {
    pub fn snapshot_with_densities(
        &self,
        tick: u32,
        densities: &mut Vec<StreamDensity>,
    ) -> Result<FrameSnapshot, SimError> {
        if tick >= self.ticks {
            return Err(SimError::Invalid("This tick has not run yet.".into()));
        }
        let mut input = self.input.clone();
        input.options.timeline = false;
        input.options.visual = false;
        input.options.stop_on_fail = false;
        let mut replay = Engine::new(&input, Arc::clone(&self.data))?;
        for event in &self.injected_events {
            replay.queue_event(event.clone());
        }
        replay.step(tick + 1)?;
        replay.write_densities(densities);
        Ok(replay.frame)
    }

    pub fn restore(self) -> Result<Engine, SimError> {
        let mut engine = Engine::new_with_storage(
            &self.input,
            self.data,
            self.retain_visual,
            self.retain_frames,
            None,
        )?;
        for event in self.injected_events {
            engine.queue_event(event);
        }
        // A live caller can continue with step(1) after a failed target. A
        // single batch would stop early when the saved option is stopOnFail.
        for _ in 0..self.ticks {
            engine.step(1)?;
        }
        Ok(engine)
    }
}

impl Engine {
    pub fn into_replay_plan(self) -> ReplayPlan {
        let Self {
            mut input,
            initial_board,
            data,
            injected_events,
            tick,
            retain_visual,
            retain_frames,
            ..
        } = self;
        input.board = initial_board;
        ReplayPlan {
            input,
            data,
            injected_events,
            ticks: tick,
            retain_visual,
            retain_frames,
        }
    }

    fn new(input: &SimInput, data: Arc<Resources>) -> Result<Self, SimError> {
        Self::new_with_mode(input, data, true)
    }

    fn new_with_mode(
        input: &SimInput,
        data: Arc<Resources>,
        retain_visual: bool,
    ) -> Result<Self, SimError> {
        Self::new_with_queue_capacity(input, data, retain_visual, None)
    }

    fn new_with_queue_capacity(
        input: &SimInput,
        data: Arc<Resources>,
        retain_visual: bool,
        queue_flight_capacity: Option<usize>,
    ) -> Result<Self, SimError> {
        Self::new_with_storage(input, data, retain_visual, true, queue_flight_capacity)
    }

    fn new_with_storage(
        input: &SimInput,
        data: Arc<Resources>,
        retain_visual: bool,
        retain_frames: bool,
        queue_flight_capacity: Option<usize>,
    ) -> Result<Self, SimError> {
        crate::ext::check(&input.level)?;
        crate::physical_version::check(input)?;
        cogore_content::lab_scope::validate_lab_part_scope(&input.level, &input.board)
            .map_err(|error| SimError::Invalid(error.to_string()))?;
        if !board_check::path_parts_allowed(&input.level, &input.board, &data) {
            return Err(SimError::Invalid(
                "A Path part or host price item requires its checked Path source.".into(),
            ));
        }
        if input.options.sandbox {
            cogore_content::validate_sandbox(&input.level, &data.catalog, &input.board)
        } else {
            cogore_content::validate_level(&input.level, &data.catalog)
        }
        .map_err(|error| SimError::Invalid(error.to_string()))?;
        if input.level.sim_version.split('.').next() != Some("1") {
            return Err(SimError::Invalid("unsupported simulation version".into()));
        }
        if input.options.samples_per_class == 0 || input.options.samples_per_class > 256 {
            return Err(SimError::Invalid(
                "samplesPerClass must be between 1 and 256".into(),
            ));
        }
        if input.level.lab.is_some() {
            return Err(SimError::Unsupported("this game type or lab".into()));
        }
        if input
            .board
            .parts
            .iter()
            .any(|part| part.part_type == "queue.work")
        {
            return Err(SimError::Unsupported(
                "queue.work requires the work queue lab".into(),
            ));
        }
        for target in &input.level.targets {
            if !matches!(
                target.metric,
                Metric::P50
                    | Metric::P99
                    | Metric::ErrorRate
                    | Metric::Throughput
                    | Metric::Availability
                    | Metric::SloTime
                    | Metric::Durability
                    | Metric::Cost
                    | Metric::Parts
                    | Metric::Edits
                    | Metric::LostWrites
                    | Metric::Duplicates
                    | Metric::OutOfOrder
                    | Metric::CpuUtilization
                    | Metric::RamGb
                    | Metric::HitRatio
                    | Metric::DiskGb
                    | Metric::BandwidthMbps
                    | Metric::SecurityScore
                    | Metric::QueueLag
                    | Metric::CompletionTime
                    | Metric::StaleReads
                    | Metric::ReadYourWritesViolations
                    | Metric::SplitBrainWrites
                    | Metric::Freshness
                    | Metric::Rpo
                    | Metric::Rto
                    | Metric::ReplayTime
                    | Metric::ReplicaLag
                    | Metric::OriginEgressGb
                    | Metric::DataMismatches
                    | Metric::RemappedKeys
                    | Metric::Pages
                    | Metric::FalsePages
                    | Metric::ChangeExposure
                    | Metric::RollbackTime
                    | Metric::DeadLetters
                    | Metric::ForbiddenReach
                    | Metric::BlockRate
                    | Metric::CorruptedReads
                    | Metric::TopKError
                    | Metric::DuplicateIds
                    | Metric::IdDisorder
                    | Metric::ClaimDuplicates
                    | Metric::UnauthenticatedCalls
                    | Metric::CompromisedRows
            ) && !crate::quality::is_quality(target.metric)
                && !crate::llm::is_serving(target.metric)
                && !crate::chain::is_chain(target.metric)
                && target.metric != Metric::DoubleSpends
                && target.metric != Metric::LateEventsDropped
                && !crate::client::is_client(target.metric)
            {
                return Err(SimError::Unsupported(format!(
                    "target metric {:?}",
                    target.metric
                )));
            }
        }
        let mut input = input.clone();
        input.board = cogore_content::canonicalize(&input.board, &data.catalog)
            .map_err(|error| SimError::Invalid(error.to_string()))?;
        let quality = crate::quality::Quality::new(&input.level, &input.board)?;
        for (metric, class) in input
            .level
            .targets
            .iter()
            .map(|target| (target.metric, target.class.as_deref()))
            .chain(std::iter::once((
                input.level.stars.third.metric,
                input.level.stars.third.class.as_deref(),
            )))
            .filter(|(metric, _)| crate::quality::is_quality(*metric))
        {
            let classes = &input.level.traffic.classes;
            // Detection time also measures real incidents of a monitored class.
            let watched = |class: &TrafficClass| {
                class.labels.is_some()
                    || (metric == Metric::DetectionTime
                        && class
                            .monitoring
                            .as_ref()
                            .is_some_and(|monitoring| !monitoring.incidents.is_empty()))
            };
            let labeled = match class {
                Some("*") => classes.iter().any(watched),
                name => {
                    let wanted = name.unwrap_or(&input.level.traffic.primary_class);
                    classes
                        .iter()
                        .any(|class| class.id == wanted && watched(class))
                }
            };
            if !labeled {
                return Err(SimError::Invalid(format!(
                    "A {metric:?} target needs labels on its traffic class"
                )));
            }
        }
        for metric in input
            .level
            .targets
            .iter()
            .map(|target| target.metric)
            .chain(std::iter::once(input.level.stars.third.metric))
        {
            if crate::monitoring::is_monitoring(metric)
                && !input
                    .level
                    .traffic
                    .classes
                    .iter()
                    .any(|class| class.monitoring.is_some())
            {
                return Err(SimError::Invalid(format!(
                    "A {metric:?} target needs monitoring on a traffic class"
                )));
            }
        }
        for (metric, class) in input
            .level
            .targets
            .iter()
            .map(|target| (target.metric, target.class.as_deref()))
            .chain(std::iter::once((
                input.level.stars.third.metric,
                input.level.stars.third.class.as_deref(),
            )))
            .filter(|(metric, _)| {
                crate::llm::is_serving(*metric)
                    || crate::chain::is_chain(*metric)
                    || crate::client::is_client(*metric)
                    || *metric == Metric::DoubleSpends
                    || *metric == Metric::LateEventsDropped
            })
        {
            let classes = &input.level.traffic.classes;
            let fits = |class: &TrafficClass| match metric {
                Metric::Ttft => class.llm.is_some() || class.voice.is_some(),
                Metric::GasCost => class.chain.is_some(),
                Metric::DoubleSpends => class
                    .chain
                    .as_ref()
                    .is_some_and(|chain| !chain.reorgs.is_empty()),
                Metric::TheftRisk => class
                    .chain
                    .as_ref()
                    .is_some_and(|chain| chain.custody.is_some()),
                Metric::PriceError | Metric::PriceAge => class
                    .chain
                    .as_ref()
                    .is_some_and(|chain| chain.price_feed.is_some()),
                Metric::PrekeyExhaustion => {
                    class.e2e.as_ref().is_some_and(|e2e| e2e.prekeys.is_some())
                }
                Metric::KeyHolders => class.e2e.as_ref().is_some_and(|e2e| e2e.private),
                Metric::LateEventsDropped => class
                    .stream
                    .as_ref()
                    .is_some_and(|stream| !stream.late.is_empty()),
                Metric::SupersededUpdates => class
                    .client
                    .as_ref()
                    .is_some_and(|client| client.conflation.is_some()),
                Metric::TimeToFirstAudio => class.voice.is_some(),
                _ => class
                    .voice
                    .as_ref()
                    .is_some_and(|voice| voice.barge_in.is_some()),
            };
            let found = match class {
                Some("*") => classes.iter().any(fits),
                // Double spends have no class: any class with reorgs counts.
                None if metric == Metric::DoubleSpends
                    || metric == Metric::LateEventsDropped
                    || crate::client::is_client(metric) =>
                {
                    classes.iter().any(fits)
                }
                name => {
                    let wanted = name.unwrap_or(&input.level.traffic.primary_class);
                    classes
                        .iter()
                        .any(|class| class.id == wanted && fits(class))
                }
            };
            if !found {
                return Err(SimError::Invalid(format!(
                    "A {metric:?} target needs llm, voice, chain, e2e, client or stream facts on its traffic class"
                )));
            }
        }
        for metric in input
            .level
            .targets
            .iter()
            .map(|target| target.metric)
            .chain(std::iter::once(input.level.stars.third.metric))
        {
            let classes = &input.level.traffic.classes;
            if metric == Metric::BlockRate && !classes.iter().any(|class| class.automated) {
                return Err(SimError::Invalid(
                    "A BlockRate target needs an automated traffic class".into(),
                ));
            }
            let missing = match metric {
                Metric::TopKError => !classes.iter().any(|class| class.top_k.is_some()),
                Metric::DuplicateIds | Metric::IdDisorder => {
                    !classes.iter().any(|class| class.ids.is_some())
                }
                Metric::ClaimDuplicates => !classes.iter().any(|class| class.claims.is_some()),
                _ => false,
            };
            if missing {
                return Err(SimError::Invalid(format!(
                    "A {metric:?} target needs top-K, id or claim facts on a traffic class"
                )));
            }
            let corrupt = |event: &Event| matches!(event, Event::Corrupt { .. });
            if metric == Metric::CorruptedReads
                && !input.level.events.iter().any(corrupt)
                && !crate::ext::survive(&input.level).is_some_and(|survive| {
                    survive
                        .waves
                        .iter()
                        .any(|wave| wave.events.iter().any(corrupt))
                })
            {
                return Err(SimError::Invalid(
                    "A CorruptedReads target needs a corrupt event".into(),
                ));
            }
        }
        for item in &input.level.limits.billed_items {
            if !matches!(
                item.as_str(),
                "memory.cache"
                    | "storage.cdn"
                    | "probes.synthetic"
                    | "llm.tokens"
                    | "gpu.servers"
                    | "transfer.overage"
                    | "storage.warehouse"
            ) {
                return Err(SimError::Invalid(format!(
                    "Billed item {item} is not known"
                )));
            }
        }
        for class in &input.level.traffic.classes {
            if class
                .path
                .as_ref()
                .is_some_and(|path| !path.starts_with('/') || path.len() > 200)
            {
                return Err(SimError::Invalid(format!(
                    "Class {} needs a path that starts with /",
                    class.id
                )));
            }
        }
        let key_placement = crate::key_placement::Placement::new(&input, &data.catalog)?;
        let power_domains = crate::power_domains::PowerDomains::new(&input.board);
        let mut timeline_parts: Vec<_> = input
            .board
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect();
        let mut timeline_links: Vec<_> = input
            .board
            .connections
            .iter()
            .map(|link| link.id.clone())
            .collect();
        let mut previous = None;
        for checkpoint in &mut input.checkpoints {
            let at = checkpoint.tick as f64 * input.level.time.tick_seconds;
            let allowed = crate::ext::survive(&input.level).is_some_and(|survive| {
                survive
                    .waves
                    .iter()
                    .any(|wave| at >= wave.at && at <= wave.at + wave.build_seconds)
            });
            if !allowed
                || checkpoint.tick >= input.level.time.ticks
                || previous.is_some_and(|tick| checkpoint.tick <= tick)
            {
                return Err(SimError::Invalid("Checkpoint must be in a build window, in time order, and before the last tick.".into()));
            }
            checkpoint.board = cogore_content::canonicalize(&checkpoint.board, &data.catalog)
                .map_err(|error| SimError::Invalid(error.to_string()))?;
            timeline_parts.extend(checkpoint.board.parts.iter().map(|part| part.id.clone()));
            timeline_links.extend(
                checkpoint
                    .board
                    .connections
                    .iter()
                    .map(|link| link.id.clone()),
            );
            previous = Some(checkpoint.tick);
        }
        timeline_parts.sort();
        timeline_parts.dedup();
        timeline_links.sort();
        timeline_links.dedup();
        let part_layout = input
            .board
            .parts
            .iter()
            .map(|part| timeline_parts.binary_search(&part.id).expect("part layout"))
            .collect();
        let link_layout = input
            .board
            .connections
            .iter()
            .map(|link| timeline_links.binary_search(&link.id).expect("link layout"))
            .collect();
        let mut check = board_check::check(&input.level, &input.board, &data);
        if let Some(answer) = crate::puzzle::check(&input) {
            check.valid &= answer.pass;
            check.limits.push(answer);
        }
        if input.level.level_type == LevelType::Fix || input.options.sandbox {
            let given = cogore_content::canonicalize(&input.level.given, &data.catalog)
                .map_err(|error| SimError::Invalid(error.to_string()))?;
            input.options.edits = Some(
                input
                    .options
                    .edits
                    .unwrap_or(0)
                    .max(board_check::edit_count(&given, &input.board)),
            );
        }
        if let Some(maximum) = input.level.limits.max_edits {
            let edits = input.options.edits.unwrap_or(0);
            check.valid &= edits <= maximum;
            check.limits.push(LimitResult {
                kind: LimitKind::MaxEdits,
                pass: edits <= maximum,
                measured: Some(edits as f64),
                maximum: Some(maximum as f64),
                part_ids: vec![],
                text_key: "sim.limit.edits".into(),
            });
        }
        let count = input.level.traffic.classes.len();
        let mut parts = Vec::with_capacity(input.board.parts.len());
        let base_invoice = board_check::invoice_for(
            &input.board,
            &data,
            &input.level.limits.billed_items,
            &input.level.traffic.classes,
        );
        for part in &input.board.parts {
            let spec = &data.catalog.parts[&part.part_type];
            let mut model = Model::new(part, spec, &input.level.traffic.classes)?;
            let cache = matches!(model.kind, BehaviourKind::Cache | BehaviourKind::Cdn)
                .then(|| crate::cache::CacheState::new(part, &input.level.traffic.classes))
                .transpose()?;
            if let Some(cache) = &cache {
                model.base_ram_mb += cache.filter_memory_mb();
            }
            let mut replication = matches!(model.kind, BehaviourKind::SqlDb | BehaviourKind::KvDb)
                .then(|| {
                    crate::replication::ReplicationState::new(part, &input.level.traffic.classes)
                })
                .transpose()?;
            if let (Some(state), Some(timing)) = (
                &mut replication,
                crate::ext::replica_timing(&input.level, &part.id),
            ) && timing.apply_delay_seconds.len()
                == number(&part.props, "replicas", 1.0) as usize
            {
                // A changed group size is already a visible board limit. Do
                // not replace the authored timing with player data.
                state.set_apply_delays(&timing.apply_delay_seconds)?;
            }
            let cpu_factor = host_index(&input.board, part).map_or(1.0, |index| {
                1.0 - number(&input.board.zones[index].props, "cpuSteal", 0.0).clamp(0.0, 0.99)
            });
            parts.push(PartStateData {
                retention: crate::ext::Gated::new(
                    (part.part_type == "db.timeseries"
                        && input
                            .level
                            .traffic
                            .classes
                            .iter()
                            .any(|class| class.retention.is_some()))
                    .then(|| {
                        crate::retention::RetentionState::new(part, &input.level.traffic.classes)
                    })
                    .transpose()?,
                )?,
                retained_gb: 0.0,
                backup: if number(&part.props, "datasetGb", 0.0) > 0.0 {
                    Some(crate::backup::BackupState::new(
                        number(&part.props, "datasetGb", 0.0) * 1000.0,
                        number(&part.props, "backupIntervalS", 3600.0),
                        board_check::flag(&part.props, "wal", true),
                        number(&part.props, "restoreMbps", 100.0),
                    )?)
                } else {
                    None
                },
                replay: (model.kind == BehaviourKind::Log
                    && number(&part.props, "initialEntries", 0.0) > 0.0)
                    .then(|| {
                        crate::replay::ReplayState::new(
                            number(&part.props, "initialEntries", 0.0),
                            number(&part.props, "snapshotEveryEntries", 0.0),
                            number(&part.props, "snapshotBytes", 0.0),
                        )
                    })
                    .transpose()?,
                log: None,
                log_capacity: vec![],
                log_dispatch: vec![],
                replay_link: None,
                backup_link: None,
                disk_work_mb_s: 0.0,
                nic_work_mbps: 0.0,
                quorum_wire_mbps: 0.0,
                quorum_nic_mbps: 0.0,
                search_index: (model.kind == BehaviourKind::Search
                    || board_check::flag(&part.props, "shardedCounter", false))
                .then(|| {
                    crate::storage::SearchIndex::new(number(
                        &part.props,
                        if model.kind == BehaviourKind::Search {
                            "refreshIntervalS"
                        } else {
                            "aggregationIntervalS"
                        },
                        1.0,
                    ))
                }),
                index_lag_s: 0.0,
                derived_mismatch: vec![0.0; count],
                derived_mapped: vec![false; count],
                derived_freshness: vec![0.0; count],
                mismatched_reads: 0.0,
                compaction: (model.kind == BehaviourKind::KvDb).then(|| {
                    let replicas = number(&part.props, "replicas", 1.0);
                    crate::storage::Compaction::new(
                        number(&part.props, "writeAmplification", 1.0),
                        number(&part.props, "initialCompactionDebtMb", 0.0) * replicas,
                        number(&part.props, "compactionStallMb", 1024.0) * replicas,
                        number(&part.props, "compactionMbS", 100.0) * replicas,
                        model.disk_mb_s,
                    )
                }),
                model,
                settings: crate::runtime::Settings::new(part, spec, &data),
                rates: vec![0.0; count],
                read_rates: vec![0.0; count],
                codec_work: vec![0.0; count],
                codec_factor: vec![1.0; count],
                queued: vec![0.0; count],
                wait: vec![0.0; count],
                drop: vec![0.0; count],
                served: vec![0.0; count],
                state_reads: vec![0.0; count],
                state_writes: vec![0.0; count],
                cache_effects: vec![
                    crate::cache::CacheClassEffects::default();
                    if cache.is_some() { count } else { 0 }
                ],
                cache,
                cache_origin_available: true,
                replication_effects: vec![
                    crate::replication::ReplicationClassEffects::default();
                    if replication.is_some() { count } else { 0 }
                ],
                replica_recoveries: vec![
                    0.0;
                    if replication.is_some() {
                        number(&part.props, "replicas", 1.0) as usize
                    } else {
                        0
                    }
                ],
                replication,
                partition_until: 0.0,
                hot_until: vec![0.0; count],
                hot_share: vec![0.0; count],
                freshness_peak: vec![0.0; count],
                replica_lag_peak: vec![0.0; count],
                utilization: 0.0,
                ram: 0.0,
                failed_until: 0.0,
                power_failed_until: 0.0,
                slow: 1.0,
                slow_until: 0.0,
                latency_rng: Stream::new(input.seed, &part.id, "latency"),
                routing_rng: Stream::new(input.seed, &part.id, "routing"),
                event_rng: Stream::new(input.seed, &part.id, "failure"),
                cpu_factor,
                base_cpu_factor: cpu_factor,
                steal_until: 0.0,
                last_active: -1e15,
                cold_until: 0.0,
                log_gb: 0.0,
                disk_gb: number(&part.props, "diskUsedGb", 0.0),
                tokens: vec![number(&part.props, "burst", 1000.0); count],
                connection_drop: 0.0,
                rejects: vec![0.0; count],
                usage: crate::billing::Usage::default(),
                queues: vec![],
                queue_dispatch: vec![0.0; count],
                queue_blocked: vec![0.0; count],
                queue_service_weight: vec![0.0; count],
                queue_lag_peak: vec![0.0; count],
                delivery_time_ms: vec![0.0; count],
                delivery_probability: vec![1.0; count],
                mqtt: (part.part_type == "iot.mqtt").then(|| {
                    crate::delivery::SubscriberDelivery::new(
                        number(&part.props, "subscriberCount", 0.0),
                        number(&part.props, "offlineFraction", 0.0),
                        number(&part.props, "subscriberReconnectS", 0.0),
                        number(&part.props, "qos", 0.0) as u8,
                        board_check::flag(&part.props, "retainedCommands", false),
                    )
                }),
                dead_letters: 0.0,
                delivery_egress_mbps: 0.0,
                breaker: crate::control::Breaker::default(),
                breaker_allowance: 1.0,
                breaker_rng: Stream::new(input.seed, &part.id, "breaker"),
                scaler: crate::control::Autoscaler::new(number(&part.props, "replicas", 1.0)),
                base_replicas: number(&part.props, "replicas", 1.0),
                base_compute_cost: base_invoice
                    .iter()
                    .filter(|line| line.part_id.as_deref() == Some(&part.id))
                    .map(|line| line.cost_usd_month)
                    .sum(),
            });
        }
        let links: Vec<_> = input
            .board
            .connections
            .iter()
            .map(|link| {
                let mut model =
                    LinkModel::new(
                    link,
                    &input.board,
                    &data,
                    &input.level.traffic.classes,
                    crate::ext::region_rtt(&input.level),
                );
                let control = crate::invalidation::is_control(link);
                if control {
                    model.bytes.fill(
                        64.0 * model.protocol.payload_factor + model.protocol.header_bytes as f64,
                    );
                }
                LinkStateData {
                    backup_active: false,
                    backup_delay_s: 0.0,
                    base_loss: model.loss,
                    model,
                    rates: vec![0.0; count],
                    read_rates: vec![0.0; count],
                    wait_ms: 0.0,
                    queue: 0.0,
                    drop: 0.0,
                    utilization: 0.0,
                    cut_until: 0.0,
                    rng: Stream::new(input.seed, &link.id, "network"),
                    visual_rng: Stream::new(input.seed, &link.id, "visual"),
                    visual_credit: 0.0,
                    route_weight: vec![1.0; count],
                    failed_for: 0.0,
                    loss_until: 0.0,
                    latency_penalty_ms: 0.0,
                    latency_effects: Vec::with_capacity(8 + input.level.events.iter().filter(|event|
                        matches!(event, Event::LinkLatency { connection, .. } if connection == &link.id)).count()),
                    control_pending: (0..if control { count } else { 0 })
                        .map(|_| crate::replication::DelayLine::with_capacity(64))
                        .collect(),
                }
            })
            .collect();
        let mut outgoing = vec![vec![]; parts.len()];
        let invalidations = crate::invalidation::Graph::new(&input.board, &data)?;
        let mut indegree = vec![0_usize; parts.len()];
        for (index, link) in links.iter().enumerate() {
            if input.board.connections[index].from.port == "backup" {
                if parts[link.model.from].backup_link.replace(index).is_some() {
                    return Err(SimError::Unsupported(
                        "multiple backup destinations for one database".into(),
                    ));
                }
                continue;
            }
            if !link.control_pending.is_empty() {
                continue;
            }
            if parts[link.model.from].replay.is_some() {
                if input.board.parts[link.model.to].part_type != "svc.worker"
                    || parts[link.model.from].replay_link.replace(index).is_some()
                {
                    return Err(SimError::Unsupported(
                        "Replay needs one log-to-worker path".into(),
                    ));
                }
                continue;
            }
            outgoing[link.model.from].push(index);
            if parts[link.model.to].model.kind != BehaviourKind::Client {
                indegree[link.model.to] += 1;
            }
        }
        let mut order = Vec::with_capacity(parts.len());
        let mut ready = std::collections::BinaryHeap::new();
        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                ready.push(std::cmp::Reverse(index));
            }
        }
        while let Some(std::cmp::Reverse(next)) = ready.pop() {
            order.push(next);
            for edge in &outgoing[next] {
                let target = links[*edge].model.to;
                if parts[target].model.kind == BehaviourKind::Client {
                    continue;
                }
                indegree[target] -= 1;
                if indegree[target] == 0 {
                    ready.push(std::cmp::Reverse(target));
                }
            }
        }
        if order.len() != parts.len() {
            return Err(SimError::Unsupported(
                "routing cycle; use a lab for feedback loops".into(),
            ));
        }
        let mut reachable = vec![false; parts.len()];
        for class in &input.level.traffic.classes {
            if let Some(index) = input
                .board
                .parts
                .iter()
                .position(|part| part.id == class.from)
            {
                reachable[index] = true;
            }
        }
        for index in &order {
            if reachable[*index] {
                for link in &outgoing[*index] {
                    reachable[links[*link].model.to] = true;
                }
            }
        }
        for index in &invalidations.order {
            if reachable[*index] {
                for edge in &invalidations.outgoing[*index] {
                    reachable[links[*edge].model.to] = true;
                }
            }
        }
        for part in &parts {
            if let Some(edge) = part.backup_link.or(part.replay_link)
                && reachable[links[edge].model.from]
            {
                reachable[links[edge].model.to] = true;
            }
        }
        let disconnected: Vec<_> = input
            .board
            .parts
            .iter()
            .enumerate()
            .filter(|(index, part)| {
                !reachable[*index]
                    && input
                        .level
                        .given
                        .parts
                        .iter()
                        .any(|given| given.id == part.id && given.locked)
            })
            .map(|(_, part)| part.id.clone())
            .collect();
        check.valid &= disconnected.is_empty();
        check.limits.push(LimitResult {
            kind: LimitKind::BoardIntegrity,
            pass: disconnected.is_empty(),
            measured: None,
            maximum: None,
            part_ids: disconnected,
            text_key: "sim.limit.disconnected".into(),
        });
        let queue_count = parts
            .iter()
            .filter(|part| part.model.kind == BehaviourKind::Queue)
            .count()
            * count;
        let subscriber_count: usize = input
            .level
            .traffic
            .classes
            .iter()
            .map(|class| class.destinations.len())
            .sum();
        let queue_pool = if queue_count > 0 {
            Some(if let Some(slots) = queue_flight_capacity {
                crate::queue_state::RangePool::with_flight_capacity(
                    queue_count + subscriber_count,
                    slots,
                )?
            } else {
                crate::queue_state::RangePool::new(queue_count + subscriber_count)
            })
        } else {
            None
        };
        for (index, part) in parts.iter_mut().enumerate() {
            if part.model.kind == BehaviourKind::Log
                && part.replay.is_none()
                && !invalidations.buses[index]
            {
                let state = crate::log_state::LogState::new(
                    &input.board.parts[index],
                    &input.level.traffic.classes,
                    input.seed,
                )?;
                part.log_capacity = vec![0.0; state.groups() * count];
                part.log_dispatch = vec![0.0; state.groups() * count];
                part.log = Some(state);
            }
            if part.model.kind == BehaviourKind::Queue && !invalidations.buses[index] {
                let props = &input.board.parts[index].props;
                let mut reachable = vec![false; input.board.parts.len()];
                reachable[index] = true;
                for source in &order {
                    if reachable[*source] {
                        for edge in &outgoing[*source] {
                            reachable[links[*edge].model.to] = true;
                        }
                    }
                }
                let policy_link = input
                    .board
                    .connections
                    .iter()
                    .enumerate()
                    .filter(|(edge, _)| reachable[links[*edge].model.from])
                    .max_by_key(|(_, link)| link.retries)
                    .map(|(_, link)| link);
                let retries =
                    if board_check::text(props, "ackMode", "at_least_once") == "at_most_once" {
                        0
                    } else {
                        number(props, "maxDeliveries", 5.0).max(1.0) as usize - 1
                    };
                let idempotency = input
                    .board
                    .parts
                    .iter()
                    .enumerate()
                    .any(|(target, consumer)| {
                        reachable[target]
                            && target != index
                            && board_check::flag(&consumer.props, "idempotency", false)
                    });
                let policy = crate::queue_state::Policy {
                    capacity: number(props, "bufferSize", 10000.0),
                    durable: board_check::flag(props, "durable", true),
                    delayed: board_check::flag(props, "delayed", false),
                    max_deliveries: retries as u32 + 1,
                    visibility_s: number(props, "visibilityTimeoutS", 30.0),
                    heartbeats: board_check::flag(props, "heartbeats", false),
                    backoff_s: policy_link.map_or(number(props, "backoffMs", 100.0), |link| {
                        link.backoff.base_ms
                    }) / 1000.0,
                    max_backoff_s: policy_link.map_or(30000.0, |link| link.backoff.max_ms) / 1000.0,
                    jitter: policy_link.map_or(0.2, |link| link.jitter),
                    dead_letters: board_check::flag(props, "deadLetters", false),
                    idempotency,
                };
                part.queues = input
                    .level
                    .traffic
                    .classes
                    .iter()
                    .map(|class| {
                        let jobs = class.jobs.as_ref();
                        crate::queue_state::Queue::new_shared(
                            policy,
                            crate::queue_state::Workload {
                                duration_s: jobs.map_or(0.0, |jobs| jobs.duration_seconds),
                                delay_s: jobs.map_or(0.0, |jobs| jobs.delay_seconds),
                                poison_ratio: jobs.map_or(0.0, |jobs| jobs.poison_ratio),
                            },
                            input.seed,
                            &format!("{}:{}", input.board.parts[index].id, class.id),
                            queue_pool.as_ref().unwrap().clone(),
                        )
                    })
                    .collect::<Result<_, _>>()?;
            }
            for link in links.iter().filter(|link| link.model.to == index) {
                if link.model.protocol.ram_per_connection_kb >= 20.0 {
                    part.model.base_ram_mb +=
                        link.model.clients * link.model.protocol.ram_per_connection_kb / 1000.0;
                }
            }
            if matches!(part.model.kind, BehaviourKind::SqlDb | BehaviourKind::KvDb) {
                let opened: f64 = links
                    .iter()
                    .filter(|link| link.model.to == index)
                    .map(|link| {
                        let source = &input.board.parts[link.model.from];
                        number(&source.props, "connectionPool", 6.0)
                            * number(&source.props, "replicas", 1.0)
                    })
                    .sum();
                let maximum = number(&input.board.parts[index].props, "maxConnections", 200.0);
                part.connection_drop = (1.0 - maximum / opened.max(1.0)).clamp(0.0, 1.0);
            }
        }
        let classes = input
            .level
            .traffic
            .classes
            .iter()
            .map(|class| {
                let link = input
                    .board
                    .connections
                    .iter()
                    .filter(|link| link.from.node == class.from)
                    .max_by_key(|link| link.retries);
                let retry = link
                    .filter(|link| link.retries > 0)
                    .map(|link| {
                        crate::delivery::RetryWheel::new(
                            crate::delivery::RetryPolicy {
                                retries: link.retries as usize,
                                base_ms: link.backoff.base_ms,
                                maximum_ms: link.backoff.max_ms,
                                kind: link.backoff.kind,
                                jitter: link.jitter,
                                dt: input.level.time.tick_seconds,
                            },
                            input.seed,
                            &format!("client:{}", class.id),
                        )
                        .map_err(|message| SimError::Invalid(message.into()))
                        .map(|mut retry| {
                            if input.options.visual {
                                retry.enable_observer();
                            }
                            retry
                        })
                    })
                    .transpose()?;
                Ok(ClassStateData {
                    source: input
                        .board
                        .parts
                        .iter()
                        .position(|part| part.id == class.from),
                    histogram: Histogram::default(),
                    tick_histogram: Histogram::default(),
                    requests: 0.0,
                    served: 0.0,
                    errors: 0.0,
                    dropped: 0.0,
                    retries: 0.0,
                    green_ticks: 0,
                    retry,
                    attempts: 0.0,
                    cache_hits: 0.0,
                    served_reads: 0.0,
                    tick_cache_hits: 0.0,
                    tick_served_reads: 0.0,
                    data_mismatches: 0.0,
                })
            })
            .collect::<Result<Vec<_>, SimError>>()?;
        let target_template: Vec<_> = input
            .level
            .targets
            .iter()
            .map(|target| TargetResult {
                metric: target.metric,
                class: target.class.clone(),
                measured: 0.0,
                min: target.min,
                max: target.max,
                pass: false,
                first_failed_tick: None,
            })
            .collect();
        let frame = FrameSnapshot {
            tick: 0,
            parts: vec![PartGauge::default(); timeline_parts.len()],
            connections: vec![ConnectionGauge::default(); timeline_links.len()],
            classes: vec![ClassGauge::default(); count],
            targets: target_template,
            correctness: Correctness::default(),
            cost_usd_month: check.cost_usd_month,
        };
        let frame_bytes = timeline_parts.len() * std::mem::size_of::<PartGauge>()
            + timeline_links.len() * std::mem::size_of::<ConnectionGauge>()
            + count * std::mem::size_of::<ClassGauge>()
            + input.level.targets.len() * 128
            + 128;
        let required_stride = (frame_bytes.saturating_mul(input.level.time.ticks as usize)
            / (16 * 1024 * 1024))
            .saturating_add(1);
        let frame_stride = if required_stride > 1 {
            required_stride.div_ceil(50) as u32 * 50
        } else {
            1
        };
        let frames = if input.options.timeline && retain_frames {
            vec![frame.clone(); input.level.time.ticks.div_ceil(frame_stride) as usize]
        } else {
            vec![]
        };
        // A long simulated tick still has one display frame. Keep a bounded
        // sample of archived frames; live frames retain the full visual budget.
        let pulse_limit = libm::floor(
            input.level.time.tick_seconds.min(0.1)
                * input.options.visual_budget.global_per_second.min(1200) as f64,
        ) as usize;
        let density_capacity = input
            .checkpoints
            .iter()
            .map(|checkpoint| checkpoint.board.connections.len())
            .fold(links.len(), usize::max)
            * count
            * 2;
        let visual_bytes = pulse_limit * std::mem::size_of::<PulseSpawn>()
            + density_capacity * std::mem::size_of::<StreamDensity>();
        let visual_stride = visual_bytes
            .saturating_mul(input.level.time.ticks as usize)
            .div_ceil(8 * 1024 * 1024)
            .max(1) as u32;
        let visual_frames = if input.options.visual && retain_visual {
            input.level.time.ticks.div_ceil(visual_stride) as usize
        } else {
            0
        };
        let visual = VisualStream {
            pulses: Vec::with_capacity(visual_frames * pulse_limit),
            densities: Vec::with_capacity(visual_frames * density_capacity),
        };
        let visual_frame = VisualStream {
            pulses: Vec::with_capacity(1200),
            densities: Vec::with_capacity(density_capacity),
        };
        let mut events = input.level.events.clone();
        if let Some(survive) = crate::ext::survive(&input.level) {
            for wave in &survive.waves {
                for event in &wave.events {
                    events.push(crate::events::in_wave(event, wave.at));
                }
            }
        }
        events.sort_by(|a, b| a.at().total_cmp(&b.at()));
        let named_delivery = crate::ext::Gated::new(named_delivery::Adapter::new(
            &input, &parts, &links, &outgoing, &order,
        )?)?;
        let sagas = crate::ext::Gated::new(saga_adapter::Adapter::new(
            &input, &parts, &links, &outgoing, &order,
        )?)?;
        let schedulers =
            scheduler_adapter::Adapter::new(&input, &parts, &links, &outgoing, &order)?;
        for (class, traffic) in input.level.traffic.classes.iter().enumerate() {
            let initial = traffic
                .jobs
                .as_ref()
                .map_or(0.0, |jobs| jobs.initial_count as f64);
            if initial <= 0.0 {
                continue;
            }
            let mut reachable = vec![false; parts.len()];
            if let Some(source) = classes[class].source {
                reachable[source] = true;
            }
            for index in &order {
                if !reachable[*index] {
                    continue;
                }
                if !parts[*index].queues.is_empty() {
                    if named_delivery
                        .as_ref()
                        .is_some_and(|adapter| adapter.handles(*index, class))
                    {
                        break;
                    }
                    parts[*index].queues[class].admit(0.0, initial)?;
                    parts[*index].queues[class].mark_initial();
                    break;
                }
                for edge in &outgoing[*index] {
                    reachable[links[*edge].model.to] = true;
                }
            }
        }
        let derived =
            derived_adapter::Adapter::new(&input, &mut parts, &links, &outgoing, &invalidations)?;
        let monitoring =
            crate::monitoring::Monitoring::new(&input.level, &input.board, &outgoing, input.seed)?;
        let part_ids: Vec<String> = input
            .board
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect();
        let rollout = crate::rollout::Rollout::new(&input.level, &part_ids, input.seed)?;
        let serving = crate::llm::Serving::new(&input.level, &input.board, &data)?;
        let chain = crate::chain::Chain::new(&input.level, &input.board, &data)?;
        let client = crate::client::Client::new(&input.level, &input.board, &data)?;
        let flow = crate::flow::Flow::new(&input.level, &input.board, &data)?;
        let integrity = crate::integrity::Integrity::new(&input.level, &input.board, &data)?;
        let bots = crate::bots::Bots::new(&input.level, &input.board)?;
        let hosting =
            crate::hosting::Hosting::new(&input.board, &input.level.traffic.classes, &data);
        let sessions = crate::sessions::Sessions::new(&input.level, &input.board, &data)?;
        let lake = crate::lake::Lake::new(&input.level, &input.board, &data, &outgoing, |edge| {
            links[edge].model.to
        })?;
        if lake.enabled() {
            for (index, part) in parts.iter_mut().enumerate() {
                for class in 0..count {
                    if let Some(scan) = lake.scan_cost(index, class) {
                        part.model.read_cpu_ms[class] = scan.cpu_ms;
                        part.model.write_cpu_ms[class] = scan.cpu_ms;
                        part.model.cpu_ms[class] = scan.cpu_ms;
                        part.model.median_ms[class] = scan.own_ms;
                        part.model.iops[class] = 0.0;
                    }
                }
            }
        }
        let access = crate::access::Access::new(&input.level, &input.board, &data);
        let ids = {
            let edges: Vec<(usize, usize, f64)> = outgoing
                .iter()
                .flatten()
                .map(|edge| {
                    let model = &links[*edge].model;
                    (model.from, model.to, model.latency_ms)
                })
                .collect();
            let sources: Vec<Option<usize>> = classes.iter().map(|class| class.source).collect();
            crate::ids::Ids::new(&input.level, &input.board, &data, &edges, &sources)?
        };
        let destinations = crate::destination::Destinations::new(
            &input.board,
            &input.level.traffic.classes,
            &outgoing,
            |edge| links[edge].model.to,
        )?;
        let route_rules = (0..parts.len())
            .map(|index| {
                crate::route_rules::table(
                    &input.board,
                    index,
                    &outgoing[index],
                    &input.level.traffic.classes,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            monitoring,
            rollout,
            serving,
            chain,
            client,
            flow,
            integrity,
            bots,
            hosting,
            sessions,
            lake,
            access,
            ids,
            destinations,
            route_rules,
            isolation_classes: isolation::class_masks(&input.level),
            isolation_seen: if !crate::ext::isolation(&input.level) {
                Vec::new()
            } else {
                vec![0; timeline_parts.len()]
            },
            queue_weights: vec![0.0; parts.len()],
            queue_path_time: vec![0.0; parts.len()],
            queue_work: queue_adapter::WorkCache::new(
                parts.len(),
                links.len(),
                count > 1 && parts.iter().any(|part| !part.queues.is_empty()),
            ),
            routing_loads: vec![crate::routing::ConnectionLoad::default(); links.len()],
            routing_rates: vec![0.0; links.len()],
            routing_active: vec![0.0; links.len()],
            key_placement,
            power_domains,
            derived,
            named_delivery,
            sagas,
            schedulers,
            fixed_cost: check.cost_usd_month,
            initial_board: input.board.clone(),
            timeline_parts,
            timeline_links,
            part_layout,
            link_layout,
            checkpoint_cursor: 0,
            resource_peaks: [0.0; 4],
            external_attempts: 0.0,
            signed_attempts: 0.0,
            sample_read: false,
            sample_hit: false,
            sample_mismatch: 0.0,
            sample_mismatch_part: None,
            sample_latency_cause: None,
            quality,
            first_failed: vec![None; input.level.targets.len()],
            input,
            data,
            check,
            parts,
            links,
            outgoing,
            invalidations,
            order,
            classes,
            tick: 0,
            frame,
            frames,
            frame_stride,
            visual_stride,
            retain_visual,
            retain_frames,
            correctness: Correctness::default(),
            events,
            event_cursor: 0,
            injected_events: vec![],
            spike_factor: vec![1.0; count],
            spike_until: vec![0.0; count],
            first_cause: None,
            fallback_latency_cause: None,
            visual,
            visual_frame,
        })
    }

    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn complete(&self) -> bool {
        self.tick >= self.input.level.time.ticks
    }
    /// A scored batch can stop before the configured last tick. Live callers
    /// may still choose another explicit step after this failed target.
    pub fn batch_stopped(&self) -> bool {
        self.tick > 0
            && self.input.options.stop_on_fail
            && self.frame.targets.iter().any(|target| !target.pass)
    }
    pub fn frame(&self) -> &FrameSnapshot {
        &self.frame
    }

    /// Exact shared flight storage: capacity, used, peak, allocated bytes.
    /// This excludes all other engine and host memory.
    pub fn queue_flight_storage(&self) -> [usize; 4] {
        self.parts
            .iter()
            .find_map(|part| part.queues.first())
            .map_or([0; 4], |queue| {
                let usage = queue.range_pool().flight_usage();
                [
                    usage.capacity,
                    usage.used,
                    usage.peak,
                    usage.allocated_bytes,
                ]
            })
    }
    /// Visits every logical queue without allocating. This is a diagnostic
    /// view; it does not change queues, counters, reports, or simulation time.
    pub fn visit_queue_flights(&self, mut visit: impl FnMut(&str, &str, Option<&str>, usize, f64)) {
        for (part, state) in self.parts.iter().enumerate() {
            for (class, queue) in state.queues.iter().enumerate() {
                visit(
                    &self.input.board.parts[part].id,
                    &self.input.level.traffic.classes[class].id,
                    None,
                    queue.flight_count(),
                    queue.in_flight(),
                );
            }
        }
        if let Some(adapter) = self.named_delivery.as_ref() {
            adapter.visit_queue_flights(&self.input, &mut visit);
        }
    }
    pub fn visual_frame(&self) -> &VisualStream {
        &self.visual_frame
    }
    pub fn part_ids(&self) -> &[String] {
        &self.timeline_parts
    }
    pub fn connection_ids(&self) -> &[String] {
        &self.timeline_links
    }
    pub fn frame_at(&self, tick: u32) -> Option<&FrameSnapshot> {
        if tick < self.tick && tick.is_multiple_of(self.frame_stride) {
            self.frames.get((tick / self.frame_stride) as usize)
        } else {
            None
        }
    }
    /// Changes only when a board checkpoint has been applied.
    pub fn board_state_index(&self) -> usize {
        self.checkpoint_cursor
    }

    /// Scrub rates are replayed, not retained as a full tick history.
    pub fn snapshot_with_densities(
        &self,
        tick: u32,
        densities: &mut Vec<StreamDensity>,
    ) -> Result<FrameSnapshot, SimError> {
        if tick >= self.tick {
            return Err(SimError::Invalid("This tick has not run yet.".into()));
        }
        if tick + 1 == self.tick {
            self.write_densities(densities);
            return Ok(self.frame.clone());
        }
        let replay = self.replay_at(tick)?;
        replay.write_densities(densities);
        Ok(replay.frame)
    }

    pub fn snapshot_at(&self, tick: u32) -> Result<FrameSnapshot, SimError> {
        if tick >= self.tick {
            return Err(SimError::Invalid("This tick has not run yet.".into()));
        }
        if let Some(frame) = self.frame_at(tick) {
            return Ok(frame.clone());
        }
        if tick + 1 == self.tick {
            return Ok(self.frame.clone());
        }
        Ok(self.replay_at(tick)?.frame)
    }

    fn replay_at(&self, tick: u32) -> Result<Self, SimError> {
        let mut input = self.input.clone();
        input.board = self.initial_board.clone();
        input.options.timeline = false;
        input.options.visual = false;
        input.options.stop_on_fail = false;
        let mut replay = Engine::new(&input, Arc::clone(&self.data))?;
        for event in &self.injected_events {
            replay.queue_event(event.clone());
        }
        replay.step(tick + 1)?;
        Ok(replay)
    }
    /// The worker sends each visual frame immediately and does not keep a second copy.
    pub fn live_mode(&mut self) {
        self.retain_visual = false;
        self.visual = VisualStream::default();
    }
    pub fn inject(&mut self, event: Event) -> Result<(), SimError> {
        if !crate::ext::ON && crate::ext::changes(&event) {
            return Err(crate::ext::needed());
        }
        let mut context = self.input.level.clone();
        context.given = self.input.board.clone();
        cogore_content::validate::validate_event(&event, &context)
            .map_err(|error| SimError::Invalid(error.to_string()))?;
        if event.at() < self.tick as f64 * self.input.level.time.tick_seconds {
            return Err(SimError::Invalid("event is before the current tick".into()));
        }
        self.queue_event(event);
        Ok(())
    }
    fn queue_event(&mut self, event: Event) {
        // The core module rejects an injected change, so it never gets here.
        if crate::ext::ON && crate::ext::changes(&event) {
            let ids: Vec<String> = self
                .input
                .board
                .parts
                .iter()
                .map(|part| part.id.clone())
                .collect();
            self.rollout.enable(&ids, self.input.seed);
        }
        if let Event::LinkLatency { connection, .. } = &event
            && let Some(index) = self
                .input
                .board
                .connections
                .iter()
                .position(|link| &link.id == connection)
        {
            // A user action can reserve storage. Tick execution then only
            // changes the already allocated effect list.
            self.links[index]
                .latency_effects
                .reserve(self.events.len() + 1);
        }
        self.events.push(event.clone());
        self.events.sort_by(|a, b| a.at().total_cmp(&b.at()));
        self.injected_events.push(event);
    }
    pub fn step(&mut self, count: u32) -> Result<bool, SimError> {
        for _ in 0..count {
            if self.complete() {
                break;
            }
            self.step_tick()?;
            if self.batch_stopped() {
                break;
            }
        }
        Ok(self.complete())
    }

    fn step_tick(&mut self) -> Result<(), SimError> {
        let now = self.tick as f64 * self.input.level.time.tick_seconds;
        let dt = self.input.level.time.tick_seconds;
        // Derive the prior power state before a checkpoint or new event.
        // Replay restoration does not retain this scratch state.
        if let Some(domains) = &mut self.power_domains {
            domains.refresh(&self.events[..self.event_cursor], dt);
            for (index, part) in self.parts.iter_mut().enumerate() {
                part.power_failed_until = domains.unavailable_until(index, now);
            }
        }
        while self.checkpoint_cursor < self.input.checkpoints.len()
            && self.input.checkpoints[self.checkpoint_cursor].tick == self.tick
        {
            let board = self.input.checkpoints[self.checkpoint_cursor].board.clone();
            self.apply_board(board, now)?;
            self.checkpoint_cursor += 1;
        }
        while self.event_cursor < self.events.len()
            && self.events[self.event_cursor].at() <= now + 1e-9
        {
            let event = std::mem::replace(
                &mut self.events[self.event_cursor],
                Event::Recover {
                    at: 0.0,
                    part: None,
                    zone: None,
                },
            );
            let result = self.apply_event(&event, now);
            self.events[self.event_cursor] = event;
            result?;
            self.event_cursor += 1;
        }
        if let Some(domains) = &mut self.power_domains {
            domains.refresh(&self.events[..self.event_cursor], dt);
            for (index, part) in self.parts.iter_mut().enumerate() {
                let until = domains.unavailable_until(index, now);
                domains.newly_failed[index] = part.power_failed_until <= now && until > now;
                part.power_failed_until = until;
            }
            for source in 0..self.parts.len() {
                if let Some(edge) = self.parts[source].replay_link {
                    let target = self.links[edge].model.to;
                    if domains.newly_failed[target] {
                        self.parts[source].replay.as_mut().unwrap().restart(now)?;
                        self.links[edge].backup_active = false;
                    }
                }
            }
        }
        if self.rollout.enabled() {
            self.advance_rollout(now)?;
        }
        self.advance_controls(now, dt);
        for part in &mut self.parts {
            part.rates.fill(0.0);
            part.read_rates.fill(0.0);
            part.codec_work.fill(0.0);
            part.queue_dispatch.fill(0.0);
            part.queue_blocked.fill(0.0);
            if now >= part.slow_until {
                part.slow = 1.0;
            }
            if now >= part.steal_until {
                part.cpu_factor = part.base_cpu_factor;
            }
        }
        for link in &mut self.links {
            link.rates.fill(0.0);
            link.read_rates.fill(0.0);
            if now >= link.loss_until {
                link.model.loss = link.base_loss;
            }
            link.latency_effects
                .retain(|(until, _)| *until > now + 1e-9);
            let penalty: f64 = link.latency_effects.iter().map(|(_, ms)| ms).sum();
            let change = penalty - link.latency_penalty_ms;
            link.model.latency_ms += change;
            for latency in &mut link.model.class_latency_ms {
                *latency += change;
            }
            link.latency_penalty_ms = penalty;
            if link.cut_until > 0.0 && now >= link.cut_until {
                link.model.cut = false;
                link.cut_until = 0.0;
            }
        }
        for (index, class) in self.input.level.traffic.classes.iter().enumerate() {
            if now >= self.spike_until[index] {
                self.spike_factor[index] = 1.0;
            }
            let wave_factor = crate::ext::survive(&self.input.level)
                .and_then(|survive| {
                    survive
                        .waves
                        .iter()
                        .find(|wave| now >= wave.at && now < wave.at + wave.duration)
                })
                .map_or(1.0, |wave| wave.rate_factor);
            // A chat or voice turn over a stream is one request, not a poll.
            let streamed_turn = class.llm.is_some() || class.voice.is_some();
            let push_factor = self.classes[index].source.map_or(1.0, |source| {
                if streamed_turn {
                    return 1.0;
                }
                let push = self.outgoing[source].iter().any(|edge| {
                    matches!(
                        self.links[*edge].model.protocol.id,
                        cogore_content::Protocol::Sse | cogore_content::Protocol::Websocket
                    )
                });
                let props = &self.input.board.parts[source].props;
                if push {
                    number(props, "pollIntervalS", 2.0)
                        / number(props, "updateIntervalS", 2.0).max(0.001)
                } else {
                    1.0
                }
            });
            let rate = rate_at(class, now) * self.spike_factor[index] * wave_factor * push_factor;
            self.frame.classes[index].rate = rate;
            let retries = self.classes[index].retry.as_mut().map_or(0.0, |retry| {
                let due = retry.begin();
                retry.originals(rate * dt);
                due
            });
            self.classes[index].retries += retries;
            self.classes[index].attempts = rate * dt + retries;
            if let Some(source) = self.classes[index].source {
                self.parts[source].rates[index] += rate + retries / dt;
                self.parts[source].read_rates[index] += (rate + retries / dt) * class.read_ratio;
            }
        }
        if self.serving.enabled() {
            let frame = &self.frame.classes;
            self.serving.begin_tick(|class| frame[class].rate * dt);
        }
        self.flow.before_tick(now);
        if self.client.enabled() {
            let board = &self.input.board;
            self.client
                .cap_pools(|part| Some(number(&board.parts[part].props, "burst", 1000.0)));
        }
        if self.chain.enabled() {
            let parts = &self.parts;
            self.chain.before_tick(&self.input.board, now, |part| {
                parts[part].unavailable_until() > now
            });
        }
        for position in 0..self.order.len() {
            let index = self.order[position];
            self.prepare_state(index, now)?;
            let failed = self.parts[index].unavailable_until() > now;
            let mtbf = self.parts[index].settings.mtbf_hours;
            if !failed && mtbf > 0.0 && self.parts[index].event_rng.uniform() < dt / (mtbf * 3600.0)
            {
                self.parts[index].failed_until = now + self.parts[index].settings.recovery_s;
            }
            self.route_weights(index, now, dt);
            self.serve_part(index, now, dt);
            self.advance_state(index, now, dt)?;
            self.advance_queue(index, now, dt)?;
            self.advance_named(index, now, dt)?;
            self.advance_log(index, now, dt)?;
            let outgoing_count = self.outgoing[index].len();
            for edge_position in 0..outgoing_count {
                let edge = self.outgoing[index][edge_position];
                for class in 0..self.classes.len() {
                    if self.parts[index].model.kind == BehaviourKind::Client
                        && self.classes[class].source != Some(index)
                    {
                        self.links[edge].rates[class] = 0.0;
                        self.links[edge].read_rates[class] = 0.0;
                        continue;
                    }
                    let share = self.links[edge].route_weight[class];
                    let read = (self.parts[index].read_rates[class]
                        / self.parts[index].rates[class].max(0.000_001))
                    .clamp(0.0, 1.0);
                    let media_fanout = if self.input.board.parts[index].part_type == "rtc.sfu" {
                        Some(
                            self.outgoing[index]
                                .iter()
                                .filter(|edge| {
                                    Some(self.links[**edge].model.to) != self.classes[class].source
                                })
                                .count() as f64,
                        )
                    } else if self.parts[index].model.kind == BehaviourKind::Client
                        && outgoing_count > 1
                        && self.input.board.parts[index].part_type == "client.browser-rt"
                    {
                        Some(outgoing_count as f64)
                    } else {
                        None
                    };
                    let forward = media_fanout
                        .unwrap_or_else(|| self.parts[index].model.forward(class, read));
                    let misses = if matches!(
                        self.parts[index].model.kind,
                        BehaviourKind::Cache | BehaviourKind::Cdn
                    ) {
                        1.0 - self.parts[index].model.hit[class]
                    } else {
                        media_fanout.unwrap_or(self.parts[index].model.fanout)
                    };
                    let forwarded =
                        if self.parts[index].queues.is_empty() && self.parts[index].log.is_none() {
                            self.parts[index].served[class]
                        } else {
                            self.parts[index].queue_dispatch[class]
                        };
                    self.links[edge].rates[class] = forwarded * forward * share;
                    if self.client.enabled() {
                        self.links[edge].rates[class] *= self.client.forward(index, class);
                    }
                    if self
                        .sagas
                        .as_ref()
                        .is_some_and(|adapter| adapter.controls(index, class))
                    {
                        self.links[edge].rates[class] = 0.0;
                    }
                    if self
                        .schedulers
                        .as_ref()
                        .is_some_and(|adapter| adapter.controls(index, class))
                    {
                        self.links[edge].rates[class] = 0.0;
                    }
                    if let Some(log) = &self.parts[index].log {
                        self.links[edge].rates[class] = if outgoing_count == 1 {
                            (0..log.groups())
                                .map(|group| {
                                    self.parts[index].log_dispatch
                                        [group * self.classes.len() + class]
                                })
                                .sum()
                        } else {
                            self.parts[index].log_dispatch
                                [edge_position * self.classes.len() + class]
                        };
                    }
                    if let Some(rate) = self
                        .named_delivery
                        .as_ref()
                        .and_then(|adapter| adapter.dispatch(edge, class))
                    {
                        self.links[edge].rates[class] = rate;
                    }
                    self.links[edge].read_rates[class] =
                        self.parts[index].served[class] * read * misses * share;
                    if let Some(effect) = self.parts[index].cache_effects.get(class) {
                        self.links[edge].rates[class] = (effect.forward_reads
                            + effect.background_reads
                            + effect.forward_writes)
                            * share;
                        self.links[edge].read_rates[class] =
                            (effect.forward_reads + effect.background_reads) * share;
                    }
                    if self.lake.enabled() || self.ids.enabled() {
                        // A lake query sends one GET for each file; an id
                        // request goes on to a counter store only for its scheme.
                        let to = self.parts[self.links[edge].model.to].model.kind;
                        let factor = self.lake.link_factor(index, to, class)
                            * self.ids.forward(index, class);
                        self.links[edge].rates[class] *= factor;
                        self.links[edge].read_rates[class] *= factor;
                    }
                }
            }
            let output_bytes: f64 = self.outgoing[index]
                .iter()
                .map(|edge| {
                    self.links[*edge]
                        .rates
                        .iter()
                        .zip(&self.links[*edge].model.bytes)
                        .map(|(rate, bytes)| rate * bytes)
                        .sum::<f64>()
                })
                .sum();
            let nic = self.parts[index].settings.nic_mbps * self.parts[index].scaler.replicas
                / self.parts[index].base_replicas;
            for edge_position in 0..outgoing_count {
                let edge = self.outgoing[index][edge_position];
                let own_bytes: f64 = self.links[edge]
                    .rates
                    .iter()
                    .zip(&self.links[edge].model.bytes)
                    .map(|(rate, bytes)| rate * bytes)
                    .sum();
                self.links[edge].model.bandwidth_mbps = self.links[edge]
                    .model
                    .physical_bandwidth_mbps
                    .min(if own_bytes > 0.0 && output_bytes > 0.0 {
                        nic * own_bytes / output_bytes
                    } else {
                        // An idle link has no NIC contention. Keep its real
                        // capacity for a later cache fill or queued request.
                        nic
                    });
                self.serve_link(edge, dt)?;
            }
        }
        if self.flow.enabled() {
            let parts = &self.parts;
            let (late, duplicates) = self.flow.after_serve(
                dt,
                |part, class| parts[part].served[class],
                |part| parts[part].unavailable_until() > now,
            );
            self.correctness.late_events_dropped += late;
            self.correctness.duplicates += duplicates;
        }
        if self.ids.enabled() {
            let parts = &self.parts;
            self.ids
                .advance(now, dt, |part, class| parts[part].served[class]);
        }
        if self.access.enabled() {
            let (parts, links) = (&self.parts, &self.links);
            self.access.advance(now, dt, |link| {
                !links[link].model.cut && parts[links[link].model.to].unavailable_until() <= now
            });
        }
        if self.client.enabled() {
            let parts = &self.parts;
            self.correctness.duplicates += self.client.after_serve(
                &self.input.level.traffic.classes,
                |part| parts[part].model.fanout,
                |part, class| {
                    let state = &parts[part];
                    (
                        state.served[class],
                        (state.read_rates[class] / state.rates[class].max(0.000_001))
                            .clamp(0.0, 1.0),
                    )
                },
                dt,
            );
        }
        if self.chain.enabled() {
            let parts = &self.parts;
            self.correctness.double_spends += self.chain.after_serve(
                &self.input.board,
                &self.input.level.traffic.classes,
                now,
                dt,
                |part, class| {
                    let state = &parts[part];
                    (
                        state.served[class],
                        state.rates[class],
                        (state.read_rates[class] / state.rates[class].max(0.000_001))
                            .clamp(0.0, 1.0),
                    )
                },
            );
        }
        if self.serving.enabled() {
            for index in 0..self.parts.len() {
                self.serving.record_tokens(
                    index,
                    &self.parts[index].served,
                    dt,
                    &self.input.board,
                    &self.input.level.traffic.classes,
                );
            }
        }
        if self.derived.is_none() {
            self.advance_invalidations(now, dt)?;
        } else {
            for (index, link) in self.links.iter_mut().enumerate() {
                if crate::invalidation::is_control(&self.input.board.connections[index]) {
                    link.rates.fill(0.0);
                    link.utilization = 0.0;
                }
            }
        }
        self.advance_backups(now, dt)?;
        self.advance_replay(now, dt)?;
        self.advance_derived(now, dt)?;
        self.advance_sagas(now, dt)?;
        self.advance_schedulers(now, dt)?;
        self.finish_deliveries(now, dt);
        if self.rollout.enabled() {
            self.observe_rollout(now, dt)?;
        }
        if self.integrity.enabled() {
            let parts = &self.parts;
            self.integrity
                .advance(now, dt, |part| parts[part].unavailable_until() <= now);
        }
        if self.quality.enabled() {
            let parts = &self.parts;
            self.quality.advance(
                &self.input.board,
                now,
                |part, class| parts[part].rates[class] > 0.0,
                |part| parts[part].unavailable_until() <= now,
            );
        }
        for class in 0..self.classes.len() {
            self.classes[class].tick_histogram.clear();
            self.classes[class].tick_cache_hits = 0.0;
            self.classes[class].tick_served_reads = 0.0;
            let mut errors = 0_u32;
            let mut failure_latency = 0.0;
            let mut latency_cause: Option<RootCause> = None;
            let samples = self.input.options.samples_per_class as u32;
            if self.classes[class].attempts > 0.0 {
                for _ in 0..samples {
                    self.quality.begin();
                    self.destinations.begin_sample();
                    if self.serving.enabled() {
                        self.serving.begin_sample();
                    }
                    if self.chain.enabled() {
                        self.chain.begin_sample();
                    }
                    if self.client.enabled() {
                        self.client.begin_sample();
                    }
                    if self.flow.enabled() {
                        self.flow.begin_sample();
                    }
                    if self.integrity.enabled() {
                        self.integrity.begin_sample();
                    }
                    let (mut latency, success) = self.sample(class, now);
                    if self.integrity.enabled() && self.sample_read && success {
                        self.integrity
                            .finish_read(class, self.classes[class].attempts / samples as f64);
                    }
                    if self.client.enabled() && success {
                        latency += self
                            .client
                            .device_ms(class, self.input.level.traffic.classes[class].req_bytes);
                    }
                    if self.flow.enabled() && success {
                        self.classes[class].data_mismatches +=
                            self.flow.bad_share(class) * self.frame.classes[class].rate * dt
                                / samples as f64;
                    }
                    if self.chain.enabled() {
                        self.chain.finish_sample(
                            &self.input.board,
                            class,
                            self.sample_read,
                            success,
                            self.frame.classes[class].rate * dt / samples as f64,
                        );
                    }
                    if self.serving.enabled() {
                        self.serving.finish_sample(
                            class,
                            latency,
                            success,
                            self.frame.classes[class].rate * dt / samples as f64,
                        );
                    }
                    if success {
                        self.destinations
                            .finish_sample(class, self.classes[class].attempts / samples as f64);
                    }
                    if success && self.quality.enabled() {
                        self.quality
                            .finish(class, self.classes[class].attempts / samples as f64);
                    }
                    if let Some(cause) = self.sample_latency_cause
                        && latency_cause.is_none_or(|old| cause.value > old.value)
                    {
                        latency_cause = Some(cause);
                    }
                    let state = &mut self.classes[class];
                    if self.sample_read && success {
                        let reads = state.attempts / samples as f64;
                        state.served_reads += reads;
                        state.tick_served_reads += reads;
                        state.data_mismatches += reads * self.sample_mismatch;
                        if let Some(part) = self.sample_mismatch_part {
                            self.parts[part].mismatched_reads += reads * self.sample_mismatch;
                        }
                        if self.sample_hit {
                            state.cache_hits += reads;
                            state.tick_cache_hits += reads;
                        }
                    }
                    if let Some(retry) = &state.retry {
                        for attempt in 0..retry.active.len() {
                            if success || attempt + 1 == retry.active.len() {
                                let weight = retry.active[attempt] / samples as f64;
                                let total_latency = latency + retry.age(attempt);
                                state.histogram.record_weighted(total_latency, weight);
                                state.tick_histogram.record_weighted(total_latency, weight);
                            }
                        }
                    } else {
                        state.histogram.record_weighted(
                            latency,
                            self.frame.classes[class].rate * dt / samples as f64,
                        );
                        state.tick_histogram.record(latency);
                    }
                    if !success {
                        errors += 1;
                        failure_latency += latency;
                    }
                }
            }
            let attempt_error = if self.classes[class].attempts > 0.0 {
                errors as f64 / samples as f64
            } else {
                0.0
            };
            let state = &mut self.classes[class];
            let completed = state.attempts * (1.0 - attempt_error);
            let terminal_errors = if let Some(retry) = &mut state.retry {
                let exhausted = retry.finish_with_latency(
                    1.0 - attempt_error,
                    failure_latency / errors.max(1) as f64,
                );
                exhausted
                    + if self.tick + 1 == self.input.level.time.ticks {
                        retry.pending()
                    } else {
                        0.0
                    }
            } else {
                state.attempts * attempt_error
            };
            let error_rate = if state.retry.is_some() {
                terminal_errors / (completed + terminal_errors).max(0.000_001)
            } else {
                attempt_error
            };
            self.frame.classes[class].error_rate = error_rate;
            self.frame.classes[class].served_rate = completed / dt;
            self.frame.classes[class].p50_ms = state.tick_histogram.percentile(0.5);
            self.frame.classes[class].p99_ms = state.tick_histogram.percentile(0.99);
            let requests = self.frame.classes[class].rate * dt;
            state.requests += requests;
            state.errors += terminal_errors;
            state.served += completed;
            let id = &self.input.level.traffic.classes[class].id;
            let green = self
                .input
                .level
                .targets
                .iter()
                .filter(|target| {
                    target
                        .class
                        .as_deref()
                        .is_none_or(|name| name == "*" || name == id)
                })
                .all(|target| {
                    let value = match target.metric {
                        Metric::P50 => self.frame.classes[class].p50_ms,
                        Metric::P99 => self.frame.classes[class].p99_ms,
                        Metric::ErrorRate => error_rate,
                        Metric::Throughput => self.frame.classes[class].served_rate,
                        metric
                            if crate::quality::is_quality(metric)
                                && metric != Metric::BudgetLoss =>
                        {
                            match self.quality.tick_value(metric, class, now + dt) {
                                Some(value) => value,
                                None => return true,
                            }
                        }
                        _ => return true,
                    };
                    passes(value, target.min, target.max)
                });
            if green {
                self.classes[class].green_ticks += 1;
            }
            if self.fallback_latency_cause.is_none()
                && let Some(mut cause) = latency_cause
                && let Some(bound) = self
                    .input
                    .level
                    .targets
                    .iter()
                    .find(|target| {
                        target.metric == Metric::P99
                            && target
                                .class
                                .as_deref()
                                .map_or(id == &self.input.level.traffic.primary_class, |name| {
                                    name == "*" || name == id
                                })
                            && target
                                .max
                                .is_some_and(|maximum| self.frame.classes[class].p99_ms > maximum)
                    })
                    .and_then(|target| target.max)
            {
                cause.threshold = bound;
                self.fallback_latency_cause = Some(cause);
            }
        }
        if self.tick + 1 == self.input.level.time.ticks
            && let Some(scenario) = self
                .input
                .level
                .given
                .parts
                .iter()
                .find(|part| part.part_type == "iot.mqtt")
        {
            let expected: f64 = self
                .classes
                .iter()
                .zip(&self.input.level.traffic.classes)
                .map(|(state, class)| state.requests * (1.0 - class.read_ratio))
                .sum();
            let received: f64 = self
                .parts
                .iter()
                .filter_map(|part| part.mqtt.as_ref())
                .map(|state| state.published)
                .sum();
            if expected - received > 1e-9 {
                self.correctness.lost_writes +=
                    (expected - received) * number(&scenario.props, "subscriberCount", 0.0);
            }
        }
        if self.monitoring.enabled() {
            self.advance_monitoring(now, dt);
        }
        self.chain.end_tick();
        self.check.cost_usd_month = self.fixed_cost
            + self
                .parts
                .iter()
                .filter(|part| part.scaler.replica_seconds > 0.0)
                .map(|part| {
                    part.base_compute_cost
                        * (part.scaler.replica_seconds / ((now + dt) * part.base_replicas) - 1.0)
                })
                .sum::<f64>()
            + self
                .parts
                .iter()
                .enumerate()
                .map(|(index, part)| {
                    crate::billing::cost(
                        crate::billing::billed_kind(
                            part.model.kind,
                            &self.input.board.parts[index],
                        ),
                        &part.usage,
                        now + dt,
                        &self.data.prices,
                    )
                })
                .sum::<f64>();
        if self.serving.enabled() {
            self.check.cost_usd_month += self.serving.cost(&self.input.board, &self.data, now + dt);
        }
        if self.hosting.enabled() && self.bills_transfer() {
            let parts = &self.parts;
            self.check.cost_usd_month += self.hosting.cost(
                &self.data,
                |part| parts[part].usage.response_bytes,
                now + dt,
            );
        }
        self.frame.cost_usd_month = self.check.cost_usd_month;
        for (index, metric) in [
            Metric::CpuUtilization,
            Metric::RamGb,
            Metric::DiskGb,
            Metric::BandwidthMbps,
        ]
        .into_iter()
        .enumerate()
        {
            self.resource_peaks[index] =
                self.resource_peaks[index].max(self.metric(metric, None, false));
        }
        self.frame.tick = self.tick;
        self.frame.correctness = self.correctness.clone();
        for i in 0..self.frame.targets.len() {
            let metric = self.input.level.targets[i].metric;
            let class = self.input.level.targets[i].class.as_deref();
            let measured = self.metric(metric, class, false);
            let target = &mut self.frame.targets[i];
            target.measured = measured;
            target.pass = passes(measured, target.min, target.max);
            if !target.pass && self.first_failed[i].is_none() {
                self.first_failed[i] = Some(self.tick);
            }
            target.first_failed_tick = self.first_failed[i];
        }
        if self.input.options.visual {
            self.emit_visual(now, dt);
        }
        if self.retain_frames
            && self.input.options.timeline
            && self.tick.is_multiple_of(self.frame_stride)
        {
            let stored = &mut self.frames[(self.tick / self.frame_stride) as usize];
            stored.tick = self.frame.tick;
            stored.parts.clone_from_slice(&self.frame.parts);
            stored.connections.clone_from_slice(&self.frame.connections);
            stored.classes.clone_from_slice(&self.frame.classes);
            stored.correctness.clone_from(&self.frame.correctness);
            stored.cost_usd_month = self.frame.cost_usd_month;
            for (target, current) in stored.targets.iter_mut().zip(&self.frame.targets) {
                target.measured = current.measured;
                target.pass = current.pass;
                target.first_failed_tick = current.first_failed_tick;
            }
        }
        self.tick += 1;
        Ok(())
    }

    /// Alert rules read this tick's class results; probes read the delivery
    /// state of their link targets. Neither changes any request flow.
    fn advance_monitoring(&mut self, now: f64, dt: f64) {
        let frame = &self.frame.classes;
        let parts = &self.parts;
        let links = &self.links;
        let board = &self.input.board;
        self.monitoring.advance_rules(
            now,
            dt,
            |class| {
                let requests = frame[class].rate * dt;
                crate::monitoring::ClassTick {
                    requests,
                    errors: requests * frame[class].error_rate,
                    p99_ms: frame[class].p99_ms,
                }
            },
            |part| {
                (
                    parts[part].unavailable_until() <= now,
                    board_check::flag(&board.parts[part].props, "burnRateAlert", false),
                )
            },
        );
        self.monitoring.advance_probes(
            now,
            dt,
            |edge, class| {
                let link = &links[edge];
                if link.model.cut {
                    return (0.0, f64::MAX);
                }
                let target = &parts[link.model.to];
                let delivered = if target.queues.is_empty() && target.log.is_none() {
                    target.delivery_probability[class]
                } else {
                    1.0 - target.drop[class]
                };
                (
                    (1.0 - link.drop) * delivered,
                    link.model.class_latency_ms[class]
                        + link.wait_ms
                        + target.delivery_time_ms[class],
                )
            },
            |part| parts[part].unavailable_until() <= now,
            |part| number(&board.parts[part].props, "syntheticIntervalS", 60.0),
        );
    }

    /// Parts named by an event: a part ID, "type:<part type>" or "zone:<zone ID>".
    /// A selector keeps working when the player renames or adds parts.
    fn select_parts(&self, selector: &str) -> Vec<usize> {
        let board = &self.input.board;
        if let Some(kind) = selector.strip_prefix("type:") {
            (0..board.parts.len())
                .filter(|index| board.parts[*index].part_type == kind)
                .collect()
        } else if let Some(zone) = selector.strip_prefix("zone:") {
            (0..board.parts.len())
                .filter(|index| self.part_in_zone(*index, zone))
                .collect()
        } else {
            board
                .parts
                .iter()
                .position(|part| part.id == selector)
                .into_iter()
                .collect()
        }
    }

    /// Mean delivery time of a part, weighted by its traffic.
    fn part_delivery_ms(&self, part: usize) -> (f64, f64) {
        let state = &self.parts[part];
        let total: f64 = state.rates.iter().sum();
        if total <= 0.0 {
            return (0.0, 0.0);
        }
        let time = state
            .rates
            .iter()
            .zip(&state.delivery_time_ms)
            .map(|(rate, ms)| rate * ms)
            .sum::<f64>()
            / total;
        let delivered = state
            .rates
            .iter()
            .zip(&state.delivery_probability)
            .map(|(rate, probability)| rate * probability)
            .sum::<f64>()
            / total;
        (time, delivered)
    }

    fn start_change(&mut self, event: &Event, now: f64) -> Result<(), SimError> {
        use crate::rollout::{Change, ChangeKind};
        let (selector, rollout, kind) = match event {
            Event::Deploy {
                part,
                mode,
                error_rate,
                latency_factor,
                rollout,
                ..
            } => {
                let factor = latency_factor.unwrap_or(1.0);
                if !factor.is_finite() || factor < 0.0 || !(0.0..=1.0).contains(error_rate) {
                    return Err(SimError::Invalid(
                        "A deploy needs an error rate from 0 to 1 and a finite latency factor"
                            .into(),
                    ));
                }
                if *mode == cogore_content::DeployKind::Rollback {
                    let targets = self.select_parts(part);
                    let ids: Vec<String> = targets
                        .iter()
                        .map(|index| self.input.board.parts[*index].id.clone())
                        .collect();
                    for change in 0..self.rollout.changes.len() {
                        if self.rollout.changes[change].active()
                            && self.rollout.changes[change]
                                .targets
                                .iter()
                                .any(|id| ids.contains(id))
                        {
                            self.end_change(change, now)?;
                        }
                    }
                    return Ok(());
                }
                (
                    part,
                    rollout.as_ref(),
                    ChangeKind::Deploy {
                        error_rate: *error_rate,
                        latency_factor: factor,
                    },
                )
            }
            Event::ConfigChange {
                part,
                props,
                rollout,
                ..
            } => (
                part,
                rollout.as_ref(),
                ChangeKind::Config {
                    props: props.clone(),
                },
            ),
            _ => return Ok(()),
        };
        let targets = self.select_parts(selector);
        if targets.is_empty() {
            return Ok(());
        }
        if let ChangeKind::Config { props } = &kind {
            for target in &targets {
                let part = &self.input.board.parts[*target];
                let mut merged = part.props.clone();
                merged.extend(
                    props
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone())),
                );
                self.data.catalog.parts[&part.part_type]
                    .fill_and_validate(&mut merged)
                    .map_err(|error| SimError::Invalid(error.to_string()))?;
            }
        }
        let mut staged = false;
        let mut auto_rollback = false;
        for (index, part) in self.input.board.parts.iter().enumerate() {
            if part.part_type == "obs.alerts" && self.parts[index].unavailable_until() <= now {
                staged |= board_check::flag(&part.props, "stagedConfig", false);
                auto_rollback |= board_check::flag(&part.props, "automaticRollback", false);
            }
        }
        let count = if targets.len() == 1 {
            number(&self.input.board.parts[targets[0]].props, "replicas", 1.0) as usize
        } else {
            targets.len()
        };
        let steps = crate::rollout::steps(event, staged, rollout, count);
        if !crate::rollout::check_steps(&steps) {
            return Err(SimError::Invalid(
                "Rollout steps must rise from above 0 to 1, with at most 16 steps".into(),
            ));
        }
        let spec = rollout.cloned().unwrap_or_default();
        if !spec.bake_s.is_finite()
            || spec.bake_s < 0.0
            || !spec.gate_s.is_finite()
            || spec.gate_s < 0.0
            || !(0.0..=1.0).contains(&spec.max_error_rate)
            || spec
                .max_latency_factor
                .is_some_and(|factor| !factor.is_finite() || factor < 1.0)
        {
            return Err(SimError::Invalid(
                "Rollout bake, gate or limits are invalid".into(),
            ));
        }
        let ids: Vec<String> = targets
            .iter()
            .map(|index| self.input.board.parts[*index].id.clone())
            .collect();
        // A later change on a part replaces an earlier active change there.
        for change in 0..self.rollout.changes.len() {
            if self.rollout.changes[change].active()
                && self.rollout.changes[change]
                    .targets
                    .iter()
                    .any(|id| ids.contains(id))
            {
                self.end_change(change, now)?;
                self.rollout.changes[change].bad_at = -1.0;
            }
        }
        let baseline_ms = targets
            .iter()
            .map(|target| self.part_delivery_ms(*target).0)
            .collect();
        self.rollout.changes.push(Change {
            kind,
            start: now,
            targets: ids,
            steps,
            bake_s: spec.bake_s,
            max_error_rate: spec.max_error_rate,
            max_latency_factor: spec.max_latency_factor,
            gate_s: spec.gate_s,
            staged,
            auto_rollback,
            step: 0,
            next_at: now + spec.bake_s,
            breach_for: 0.0,
            bad_at: -1.0,
            ended_at: -1.0,
            baseline_ms,
        });
        self.apply_change_stage(self.rollout.changes.len() - 1)
    }

    /// Set the effect of one change on its targets at its current step.
    fn apply_change_stage(&mut self, change: usize) -> Result<(), SimError> {
        use crate::rollout::ChangeKind;
        let count = self.rollout.changes[change].targets.len();
        for position in 0..count {
            let id = &self.rollout.changes[change].targets[position];
            let Some(index) = self
                .input
                .board
                .parts
                .iter()
                .position(|part| &part.id == id)
            else {
                continue;
            };
            let share = self.rollout.changes[change].target_share(position);
            match &self.rollout.changes[change].kind {
                ChangeKind::Deploy {
                    error_rate,
                    latency_factor,
                } => {
                    self.rollout.share[index] = share;
                    self.rollout.error[index] = *error_rate;
                    self.rollout.factor[index] = *latency_factor;
                }
                ChangeKind::Config { props } => {
                    if share > 0.0 && self.rollout.config[index].is_none() {
                        let mut merged = self.input.board.parts[index].props.clone();
                        merged.extend(
                            props
                                .iter()
                                .map(|(key, value)| (key.clone(), value.clone())),
                        );
                        self.set_config(index, Some(merged))?;
                    } else if share <= 0.0 && self.rollout.config[index].is_some() {
                        self.set_config(index, None)?;
                    }
                }
            }
        }
        let exposure = self.rollout.changes[change].exposure();
        self.rollout.exposure_peak = self.rollout.exposure_peak.max(exposure);
        Ok(())
    }

    fn end_change(&mut self, change: usize, at: f64) -> Result<(), SimError> {
        self.rollout.changes[change].ended_at = at;
        self.apply_change_stage(change)
    }

    /// Swap the part model and settings to the props of a config change, or
    /// back to the board props. Live props, such as balancer rules, stay the
    /// board values. Autoscaled capacity keeps its current scale.
    fn set_config(
        &mut self,
        index: usize,
        props: Option<cogore_content::Properties>,
    ) -> Result<(), SimError> {
        let board_part = &self.input.board.parts[index];
        let spec = &self.data.catalog.parts[&board_part.part_type];
        let classes = &self.input.level.traffic.classes;
        let mut current = board_part.clone();
        if let Some(applied) = &self.rollout.config[index] {
            current.props = applied.clone();
        }
        let mut next = board_part.clone();
        if let Some(props) = &props {
            next.props = props.clone();
        }
        let old = Model::new(&current, spec, classes)?;
        let mut model = Model::new(&next, spec, classes)?;
        let live = &self.parts[index].model;
        let scale = if old.vcpu > 0.0 {
            live.vcpu / old.vcpu
        } else {
            1.0
        };
        let extra_ram = live.base_ram_mb - old.base_ram_mb * scale;
        model.vcpu *= scale;
        model.ram_mb *= scale;
        model.disk_iops *= scale;
        model.pool *= scale;
        model.base_ram_mb = model.base_ram_mb * scale + extra_ram;
        model.hit.clone_from(&live.hit);
        model.cpu_ms.clone_from(&live.cpu_ms);
        model.iops.clone_from(&live.iops);
        let settings = crate::runtime::Settings::new(&next, spec, &self.data);
        self.parts[index].model = model;
        self.parts[index].settings = settings;
        self.rollout.config[index] = props;
        Ok(())
    }

    /// Move staged changes to their next step after each bake time.
    fn advance_rollout(&mut self, now: f64) -> Result<(), SimError> {
        for change in 0..self.rollout.changes.len() {
            let state = &self.rollout.changes[change];
            if !state.active()
                || state.step + 1 >= state.steps.len()
                || now + 1e-9 < state.next_at
                || (state.staged && state.bad_at >= 0.0)
            {
                continue;
            }
            let state = &mut self.rollout.changes[change];
            state.step += 1;
            state.next_at += state.bake_s;
            self.apply_change_stage(change)?;
        }
        Ok(())
    }

    /// Gate: the error rate and latency of the changed traffic. A gate that
    /// stays failed for gateS marks the change bad; a controller with
    /// automaticRollback then rolls it back.
    fn observe_rollout(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        use crate::rollout::ChangeKind;
        for change in 0..self.rollout.changes.len() {
            if !self.rollout.changes[change].active() {
                continue;
            }
            let (mut weight, mut errors, mut slow) = (0.0, 0.0, false);
            let mut first = None;
            for position in 0..self.rollout.changes[change].targets.len() {
                let state = &self.rollout.changes[change];
                let Some(index) = self
                    .input
                    .board
                    .parts
                    .iter()
                    .position(|part| part.id == state.targets[position])
                else {
                    continue;
                };
                let share = state.target_share(position);
                let rate: f64 = self.parts[index].rates.iter().sum();
                if share <= 0.0 || rate <= 0.0 {
                    continue;
                }
                first.get_or_insert(index);
                let (time_ms, delivered) = self.part_delivery_ms(index);
                let error = match &state.kind {
                    ChangeKind::Deploy {
                        error_rate,
                        latency_factor,
                    } => {
                        slow |= state
                            .max_latency_factor
                            .is_some_and(|limit| *latency_factor > limit + 1e-12);
                        let rest = delivered / (1.0 - share * error_rate).max(1e-12);
                        1.0 - (1.0 - error_rate) * rest.min(1.0)
                    }
                    ChangeKind::Config { .. } => {
                        slow |= state.max_latency_factor.is_some_and(|limit| {
                            state.baseline_ms[position] > 0.0
                                && time_ms > state.baseline_ms[position] * limit + 1e-12
                        });
                        1.0 - delivered
                    }
                };
                weight += rate * share;
                errors += rate * share * error;
            }
            let state = &mut self.rollout.changes[change];
            let breach = slow || (weight > 0.0 && errors / weight > state.max_error_rate + 1e-12);
            state.breach_for = if breach { state.breach_for + dt } else { 0.0 };
            if state.bad_at < 0.0 && breach && state.breach_for + 1e-9 >= state.gate_s {
                state.bad_at = now + dt;
                let auto = state.auto_rollback;
                // The web names this step with the error rate label of the change.
                let metric = "errorRate";
                let value = if weight > 0.0 { errors / weight } else { 0.0 };
                let threshold = state.max_error_rate;
                if self.first_cause.is_none()
                    && let Some(part) = first
                {
                    self.first_cause = Some(RootCause {
                        tick: self.tick,
                        part: self.part_layout[part],
                        connection: None,
                        metric,
                        value,
                        threshold,
                        queue: 0.0,
                    });
                }
                if auto {
                    self.end_change(change, now + dt)?;
                }
            }
        }
        Ok(())
    }

    /// Rebuild the settings of parts that run a config change.
    #[cfg(feature = "replay-state")]
    fn refresh_config_settings(&mut self) {
        if !self.rollout.enabled() {
            return;
        }
        for index in 0..self.parts.len() {
            if let Some(props) = &self.rollout.config[index] {
                let mut part = self.input.board.parts[index].clone();
                part.props = props.clone();
                let spec = &self.data.catalog.parts[&part.part_type];
                self.parts[index].settings = crate::runtime::Settings::new(&part, spec, &self.data);
            }
        }
    }

    /// Apply active changes again after a checkpoint board.
    fn reapply_changes(&mut self) -> Result<(), SimError> {
        let parts = self.input.board.parts.len();
        self.rollout.share = vec![0.0; parts];
        self.rollout.error = vec![0.0; parts];
        self.rollout.factor = vec![1.0; parts];
        self.rollout.config = vec![None; parts];
        for change in 0..self.rollout.changes.len() {
            if self.rollout.changes[change].active() {
                self.apply_change_stage(change)?;
            }
        }
        Ok(())
    }

    fn apply_board(&mut self, board: BoardSnapshot, now: f64) -> Result<(), SimError> {
        let mut changed = self.input.clone();
        changed.board = board;
        changed.checkpoints.clear();
        changed.options.timeline = false;
        changed.options.visual = false;
        if let (Some(maximum), Some(survive)) = (
            &mut changed.level.limits.budget_usd_per_month,
            changed.level.survive.as_ref().filter(|_| crate::ext::ON),
        ) {
            *maximum += survive
                .waves
                .iter()
                .filter(|wave| wave.at <= now)
                .map(|wave| wave.budget_grant)
                .sum::<f64>();
        }
        let mut next = Engine::new(&changed, Arc::clone(&self.data))?;
        if let Some(old) = self.schedulers.take() {
            self.correctness.lost_writes += if let Some(adapter) = &mut next.schedulers {
                adapter.preserve(old)?
            } else {
                old.pending()
            };
        }
        if let Some(old) = self.sagas.take() {
            self.correctness.lost_writes += if let Some(adapter) = next.sagas.as_mut() {
                adapter.preserve(old, &self.input.board, &next.input.board)
            } else {
                old.pending()
            };
        }
        if let Some(old) = self.named_delivery.as_ref() {
            if let Some(adapter) = next.named_delivery.as_mut() {
                self.correctness.lost_writes +=
                    adapter.preserve(old, &self.input.board, &next.input.board)?;
            } else {
                self.correctness.lost_writes += old.missing();
            }
        }
        for (index, part) in next.parts.iter_mut().enumerate() {
            if let Some(old) = self.input.board.parts.iter().position(|old| {
                old.id == next.input.board.parts[index].id
                    && old.part_type == next.input.board.parts[index].part_type
            }) {
                let new_queues = std::mem::take(&mut part.queues);
                let model = part.model.clone();
                let settings = part.settings;
                let cpu_factor = part.cpu_factor;
                let connection_drop = part.connection_drop;
                let backup_link = part.backup_link;
                let replay_link = part.replay_link;
                // Queue::clone is a standalone copy with its own arena. A
                // checkpoint copies every queue into the one new graph pool.
                let old_queues = std::mem::take(&mut self.parts[old].queues);
                part.clone_from(&self.parts[old]);
                self.parts[old].queues = old_queues;
                if let Some(template) = new_queues.first() {
                    let pool = template.range_pool();
                    part.queues = self.parts[old]
                        .queues
                        .iter()
                        .map(|queue| queue.clone_into(&pool))
                        .collect::<Result<Vec<_>, _>>()?;
                    for (queue, policy) in part.queues.iter_mut().zip(&new_queues) {
                        queue.copy_policy(policy);
                    }
                }
                part.model = model;
                part.settings = settings;
                part.base_cpu_factor = cpu_factor;
                part.connection_drop = connection_drop;
                part.backup_link = backup_link;
                part.replay_link = replay_link;
                if part.steal_until <= now {
                    part.cpu_factor = cpu_factor;
                }
            }
        }
        for (index, old) in self.parts.iter().enumerate() {
            if !next.input.board.parts.iter().any(|part| {
                part.id == self.input.board.parts[index].id
                    && part.part_type == self.input.board.parts[index].part_type
            }) {
                self.correctness.lost_writes += old
                    .queues
                    .iter()
                    .map(crate::queue_state::Queue::pending)
                    .sum::<f64>();
            }
        }
        for (index, link) in next.links.iter_mut().enumerate() {
            if let Some(old) = self
                .input
                .board
                .connections
                .iter()
                .position(|old| old.id == next.input.board.connections[index].id)
            {
                let model = link.model.clone();
                link.clone_from(&self.links[old]);
                link.model = model;
                link.model.latency_ms += link.latency_penalty_ms;
                for latency in &mut link.model.class_latency_ms {
                    *latency += link.latency_penalty_ms;
                }
            }
            // Replay can queue an injected fault before its link is created.
            // Checkpoint construction is the allocation boundary for that link.
            let pending_latency = self
                .events
                .iter()
                .filter(|event| {
                    matches!(event, Event::LinkLatency { connection, .. }
                    if connection == &next.input.board.connections[index].id)
                })
                .count();
            link.latency_effects
                .reserve(pending_latency.saturating_sub(link.latency_effects.len()));
        }
        for (index, class) in self.classes.iter_mut().enumerate() {
            class.source = next.classes[index].source;
        }
        let prior_failures: Vec<_> = self
            .check
            .limits
            .iter()
            .filter(|limit| !limit.pass)
            .cloned()
            .collect();
        next.check.valid &= self.check.valid;
        next.check.limits.extend(prior_failures);
        self.check = next.check;
        self.fixed_cost = next.fixed_cost;
        self.queue_weights = next.queue_weights;
        self.queue_path_time = next.queue_path_time;
        #[cfg(test)]
        {
            next.queue_work.enabled = self.queue_work.enabled;
        }
        self.queue_work = next.queue_work;
        self.routing_loads = next.routing_loads;
        self.routing_rates = next.routing_rates;
        self.routing_active = next.routing_active;
        self.route_rules = next.route_rules;
        self.key_placement = next.key_placement;
        self.power_domains = next.power_domains;
        if self.power_domains.is_none() {
            for part in &mut self.parts {
                part.power_failed_until = 0.0;
            }
        }
        next.quality.carry_from(&self.quality);
        self.quality = next.quality;
        next.monitoring.carry_from(&self.monitoring);
        self.monitoring = next.monitoring;
        next.destinations.carry_from(&self.destinations);
        self.destinations = next.destinations;
        next.serving.carry_from(&self.serving);
        self.serving = next.serving;
        next.chain.carry_from(&self.chain);
        self.chain = next.chain;
        next.client.carry_from(&self.client);
        self.client = next.client;
        next.flow.carry_from(&self.flow);
        self.flow = next.flow;
        next.bots.carry_from(&self.bots);
        self.bots = next.bots;
        next.lake.carry_from(&self.lake);
        self.lake = next.lake;
        next.ids.carry_from(&self.ids);
        self.ids = next.ids;
        self.hosting = next.hosting;
        {
            let link_ids = |board: &BoardSnapshot, outgoing: &[usize]| -> Vec<String> {
                outgoing
                    .iter()
                    .map(|edge| board.connections[*edge].id.clone())
                    .collect()
            };
            let (old_board, old_outgoing) = (&self.input.board, &self.outgoing);
            let (new_board, new_outgoing) = (&next.input.board, &next.outgoing);
            next.sessions.carry_from(&self.sessions, |old, new| {
                link_ids(old_board, &old_outgoing[old]) == link_ids(new_board, &new_outgoing[new])
            });
        }
        self.sessions = next.sessions;
        let old_ids: Vec<String> = self
            .input
            .board
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect();
        let new_ids: Vec<String> = next
            .input
            .board
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect();
        next.rollout.carry_from(&self.rollout, &old_ids, &new_ids);
        self.rollout = next.rollout;
        next.integrity
            .carry_from(&self.integrity, &old_ids, &new_ids);
        self.integrity = next.integrity;
        {
            let link_ids = |board: &BoardSnapshot| -> Vec<String> {
                board
                    .connections
                    .iter()
                    .map(|link| link.id.clone())
                    .collect()
            };
            next.access.carry_from(
                &self.access,
                &link_ids(&self.input.board),
                &link_ids(&next.input.board),
                &old_ids,
                &new_ids,
            );
        }
        self.access = next.access;
        self.parts = next.parts;
        self.named_delivery = next.named_delivery;
        self.sagas = next.sagas;
        self.schedulers = next.schedulers;
        self.links = next.links;
        self.outgoing = next.outgoing;
        self.invalidations = next.invalidations;
        self.order = next.order;
        self.input.board = next.input.board;
        self.part_layout = self
            .input
            .board
            .parts
            .iter()
            .map(|part| {
                self.timeline_parts
                    .binary_search(&part.id)
                    .expect("checkpoint part layout")
            })
            .collect();
        self.link_layout = self
            .input
            .board
            .connections
            .iter()
            .map(|link| {
                self.timeline_links
                    .binary_search(&link.id)
                    .expect("checkpoint link layout")
            })
            .collect();
        self.frame.parts.fill(PartGauge::default());
        self.frame.connections.fill(ConnectionGauge::default());
        if self.rollout.enabled() {
            self.reapply_changes()?;
        }
        Ok(())
    }

    fn advance_controls(&mut self, now: f64, dt: f64) {
        for index in 0..self.parts.len() {
            self.parts[index].breaker.advance(now);
            let part = &self.input.board.parts[index];
            let props = &part.props;
            if !self.parts[index].settings.autoscale {
                continue;
            }
            let mut maximum = number(props, "maxReplicas", 10.0).max(1.0);
            if let Some(host) = host_index(&self.input.board, part) {
                let zone = &self.input.board.zones[host];
                let mut other_cpu = 0.0;
                let mut other_ram = 0.0;
                let mut other_disk = 0.0;
                for (other, state) in self.parts.iter().enumerate() {
                    if other != index
                        && host_index(&self.input.board, &self.input.board.parts[other])
                            == Some(host)
                    {
                        other_cpu += state.model.vcpu;
                        other_ram += state.model.ram_mb;
                        other_disk += number(&self.input.board.parts[other].props, "diskGb", 10.0)
                            * state.scaler.replicas;
                    }
                }
                let replicas = self.parts[index].scaler.replicas;
                let cpu = self.parts[index].model.vcpu / replicas;
                let ram = self.parts[index].model.ram_mb / replicas;
                let disk = number(props, "diskGb", 10.0);
                maximum = maximum
                    .min(libm::floor(
                        (number(&zone.props, "vcpu", 2.0) - other_cpu).max(0.0) / cpu.max(0.001),
                    ))
                    .min(libm::floor(
                        (number(&zone.props, "ramGb", 8.0) * 1000.0 - other_ram).max(0.0)
                            / ram.max(0.001),
                    ))
                    .min(libm::floor(
                        (number(&zone.props, "diskGb", 80.0) - other_disk).max(0.0)
                            / disk.max(0.001),
                    ))
                    .max(1.0);
            }
            let state = &mut self.parts[index];
            let policy = crate::control::ScalePolicy {
                minimum: number(props, "minReplicas", 1.0),
                maximum,
                target: number(props, "targetUtilization", 0.7),
                boot: number(props, "bootS", 90.0),
                cooldown: number(props, "cooldownS", 120.0),
            };
            let ratio = state.scaler.tick(
                now,
                dt,
                if now == 0.0 {
                    policy.target
                } else {
                    state.utilization
                },
                policy,
            );
            state.model.vcpu *= ratio;
            state.model.ram_mb *= ratio;
            state.model.base_ram_mb *= ratio;
            state.model.disk_iops *= ratio;
            state.model.pool *= ratio;
        }
    }

    fn prepare_state(&mut self, index: usize, now: f64) -> Result<(), SimError> {
        let part = &mut self.parts[index];
        let failed = part.unavailable_until() > now;
        if let Some(cache) = &mut part.cache {
            if failed {
                cache.fail();
            } else {
                cache.recover();
            }
            for (class, until) in part.hot_until.iter_mut().enumerate() {
                if *until > 0.0 && now >= *until {
                    cache.hot_key(class, 0.0)?;
                    part.hot_share[class] = 0.0;
                    *until = 0.0;
                }
            }
        }
        if let Some(replication) = &mut part.replication {
            for (replica, until) in part.replica_recoveries.iter_mut().enumerate() {
                if *until > 0.0 && now >= *until {
                    replication.recover_replica(replica)?;
                    *until = 0.0;
                }
            }
            if part.partition_until > 0.0 && now >= part.partition_until {
                replication.heal();
                part.partition_until = 0.0;
            }
        }
        Ok(())
    }

    fn advance_state(&mut self, index: usize, now: f64, dt: f64) -> Result<(), SimError> {
        let mut origin_available = false;
        let mut fill_seconds: f64 = 0.001;
        if self.parts[index].cache.is_some() {
            for edge in &self.outgoing[index] {
                let link = &self.links[*edge];
                let target = &self.parts[link.model.to];
                if !link.model.cut && target.unavailable_until() <= now {
                    origin_available = true;
                    let service = target.model.median_ms.iter().copied().fold(0.0, f64::max);
                    let wait = target.wait.iter().copied().fold(0.0, f64::max);
                    fill_seconds = fill_seconds
                        .max((link.model.latency_ms + link.wait_ms + service + wait) / 1000.0);
                }
            }
        }
        let part = &mut self.parts[index];
        let unavailable_until = part.unavailable_until();
        let unavailable_fraction = part.unavailable_fraction(now, dt);
        if part.cache.is_none()
            && part.replication.is_none()
            && part.search_index.is_none()
            && part.retention.as_ref().is_none()
        {
            return Ok(());
        }
        for class in 0..self.classes.len() {
            let read = (part.read_rates[class] / part.rates[class].max(0.000_001)).clamp(0.0, 1.0);
            part.state_reads[class] = part.served[class] * read;
            part.state_writes[class] = part.served[class] * (1.0 - read);
        }
        if let Some(state) = part.retention.as_mut() {
            let used_cpu_ms = part
                .served
                .iter()
                .zip(&part.model.cpu_ms)
                .map(|(rate, cpu)| rate * cpu * part.slow)
                .sum::<f64>();
            let up = 1.0 - unavailable_fraction;
            let cpu_seconds =
                (part.model.vcpu * part.cpu_factor * up - used_cpu_ms / 1000.0).max(0.0) * dt;
            let disk_bytes = (part.model.disk_mb_s - part.disk_work_mb_s).max(0.0) * 1e6 * dt * up;
            state.set_conversion_budget(cpu_seconds, disk_bytes)?;
            part.retained_gb = state.tick(now, dt, &part.state_writes)? / 1e9;
            let mut background_cpu = 0.0;
            let mut background_bytes = 0.0;
            for (effect, class) in state
                .effects()
                .iter()
                .zip(&self.input.level.traffic.classes)
            {
                background_cpu += effect.background_reads
                    / number(
                        &self.input.board.parts[index].props,
                        "readsPerVcpu",
                        30_000.0,
                    )
                    + effect.background_writes
                        / number(
                            &self.input.board.parts[index].props,
                            "writesPerVcpu",
                            10_000.0,
                        );
                background_bytes += (effect.background_reads + effect.background_writes)
                    * (class.req_bytes as f64 + crate::retention::POINT_METADATA_BYTES);
            }
            part.disk_work_mb_s += background_bytes / 1e6 / dt;
            part.utilization +=
                background_cpu / dt / (part.model.vcpu * part.cpu_factor).max(0.001);
            self.frame.parts[self.part_layout[index]].cpu = quantize(part.utilization);
            part.disk_gb = part.settings.disk_used_gb + part.log_gb + part.retained_gb;
            self.frame.parts[self.part_layout[index]].disk = self.frame.parts
                [self.part_layout[index]]
                .disk
                .max(quantize(part.disk_gb / part.settings.disk_gb.max(0.001)));
        }
        if let Some(cache) = &mut part.cache {
            part.cache_origin_available = origin_available;
            cache.set_origin(origin_available, fill_seconds.min(86_400.0))?;
            let effects = cache.tick(now, dt, &part.state_reads, &part.state_writes)?;
            part.cache_effects.clone_from_slice(effects);
            for (class, effect) in effects.iter().enumerate() {
                part.model.hit[class] = effect.hit_ratio;
                self.correctness.lost_writes += effect.lost_writes;
                self.correctness.stale_reads += effect.stale_reads;
                if !part.derived_mapped[class] {
                    part.freshness_peak[class] =
                        part.freshness_peak[class].max(effect.stale_age_ms);
                }
            }
        }
        if let Some(replication) = &mut part.replication {
            let effects = replication.tick(now, dt, &part.state_reads, &part.state_writes)?;
            part.replication_effects.clone_from_slice(effects);
            for (class, effect) in effects.iter().enumerate() {
                self.correctness.lost_writes += effect.lost_writes;
                self.correctness.stale_reads += effect.stale_reads;
                self.correctness.read_your_writes_violations += effect.read_your_writes_violations;
                self.correctness.split_brain_writes += effect.split_brain_writes;
                part.replica_lag_peak[class] = part.replica_lag_peak[class].max(effect.lag_s);
                if effect.stale_reads > 0.0 {
                    part.freshness_peak[class] =
                        part.freshness_peak[class].max(effect.lag_s * 1000.0);
                }
            }
        }
        let mut index_pending = 0.0;
        if let Some(index) = &mut part.search_index {
            let submitted: f64 = part
                .rates
                .iter()
                .zip(&part.read_rates)
                .zip(&part.drop)
                .map(|((all, reads), drop)| (all - reads).max(0.0) * (1.0 - drop) * dt)
                .sum();
            let completed = part.state_writes.iter().sum::<f64>() * dt;
            let effects = index.tick(now, dt, submitted, completed, unavailable_until <= now);
            part.index_lag_s = effects.lag_s;
            index_pending = effects.pending;
            for (class, peak) in part.freshness_peak.iter_mut().enumerate() {
                if !part.derived_mapped[class] {
                    *peak = peak.max(effects.lag_s * 1000.0);
                }
            }
        }
        let pending: f64 = part
            .cache_effects
            .iter()
            .map(|effect| effect.pending_writes)
            .sum::<f64>()
            + index_pending;
        if pending > 0.0 {
            self.frame.parts[self.part_layout[index]].queue =
                (part.queued.iter().sum::<f64>() + pending).min(u16::MAX as f64) as u16;
        }
        if self.first_cause.is_none() {
            for target in &self.input.level.targets {
                let (metric, value) = match target.metric {
                    Metric::StaleReads => (
                        "staleReads",
                        part.cache_effects
                            .iter()
                            .map(|effect| effect.stale_reads)
                            .sum::<f64>()
                            + part
                                .replication_effects
                                .iter()
                                .map(|effect| effect.stale_reads)
                                .sum::<f64>(),
                    ),
                    Metric::LostWrites => (
                        "lostWrites",
                        part.cache_effects
                            .iter()
                            .map(|effect| effect.lost_writes)
                            .sum::<f64>()
                            + part
                                .replication_effects
                                .iter()
                                .map(|effect| effect.lost_writes)
                                .sum::<f64>(),
                    ),
                    Metric::ReadYourWritesViolations => (
                        "readYourWritesViolations",
                        part.replication_effects
                            .iter()
                            .map(|effect| effect.read_your_writes_violations)
                            .sum(),
                    ),
                    Metric::SplitBrainWrites => (
                        "splitBrainWrites",
                        part.replication_effects
                            .iter()
                            .map(|effect| effect.split_brain_writes)
                            .sum(),
                    ),
                    Metric::Freshness => (
                        "freshness",
                        part.freshness_peak.iter().copied().fold(0.0, f64::max),
                    ),
                    Metric::ReplicaLag => (
                        "replicaLag",
                        part.replica_lag_peak.iter().copied().fold(0.0, f64::max),
                    ),
                    _ => continue,
                };
                if value > target.max.unwrap_or(0.0) {
                    self.first_cause = Some(RootCause {
                        tick: self.tick,
                        part: self.part_layout[index],
                        connection: None,
                        metric,
                        value,
                        threshold: target.max.unwrap_or(0.0),
                        queue: pending,
                    });
                    break;
                }
            }
        }
        Ok(())
    }

    fn route_weights(&mut self, index: usize, now: f64, dt: f64) {
        let props = &self.input.board.parts[index].props;
        let dns = self.parts[index].model.kind == BehaviourKind::Dns;
        let lb = dns || self.parts[index].model.kind == BehaviourKind::Lb;
        let anycast = dns && board_check::flag(props, "anycast", false);
        let geographic = dns && (anycast || board_check::flag(props, "geographic", false));
        let delay = if anycast {
            0.0
        } else {
            number(props, "healthIntervalS", 5.0) * number(props, "healthThreshold", 3.0)
                + if dns {
                    number(props, "ttlS", 60.0)
                } else {
                    0.0
                }
        };
        // A deep check also fails while the backend delivers less than half
        // of its calls (last tick), so it sees a dead dependency behind it.
        let deep = lb && !dns && board_check::flag(props, "deepHealthCheck", false);
        for edge in &self.outgoing[index] {
            let link = &mut self.links[*edge];
            let target = link.model.to;
            let deep_failed = deep && {
                let (mut sum, mut count) = (0.0, 0.0);
                for class in 0..self.classes.len() {
                    if self.parts[index].rates[class] > 0.0 {
                        sum += self.parts[target].delivery_probability[class];
                        count += 1.0;
                    }
                }
                if count == 0.0 {
                    sum = self.parts[target].delivery_probability.iter().sum();
                    count = self.classes.len() as f64;
                }
                count > 0.0 && sum / count < 0.5
            };
            if self.parts[target].unavailable_until() > now || link.model.cut || deep_failed {
                link.failed_for += dt;
            } else {
                link.failed_for = 0.0;
            }
        }
        // Fail-open: when a deep check fails every backend, route to all of them.
        let open = deep
            && !self.outgoing[index]
                .iter()
                .any(|edge| self.links[*edge].failed_for <= delay);
        let least =
            lb && board_check::text(props, "algorithm", "round_robin") == "least_connections";
        let edges = self.outgoing[index].len();
        if least {
            for (position, edge) in self.outgoing[index].iter().enumerate() {
                // Queued calls still hold connections. New fluid calls add rate ×
                // measured mean service time below; no cleared rate is used as history.
                self.routing_active[position] = self.parts[self.links[*edge].model.to]
                    .queued
                    .iter()
                    .sum::<f64>();
            }
        }
        // A DNS answer stops naming a target once its probe alert is older than the TTL.
        let probe_delay = if dns && !anycast {
            number(props, "ttlS", 60.0)
        } else {
            0.0
        };
        for class in 0..self.classes.len() {
            let nearest = self.outgoing[index]
                .iter()
                .filter(|edge| !lb || open || self.links[**edge].failed_for <= delay)
                .filter(|edge| !dns || self.monitoring.probe_down_for(**edge) <= probe_delay)
                .map(|edge| self.links[*edge].model.class_latency_ms[class])
                .fold(f64::MAX, f64::min);
            let offered = self.parts[index].rates[class];
            let mut total = 0.0;
            for (position, edge) in self.outgoing[index].iter().enumerate() {
                let link = &mut self.links[*edge];
                let mut eligible = !(self.input.board.parts[index].part_type == "rtc.sfu"
                    && Some(link.model.to) == self.classes[class].source)
                    && (!lb || open || link.failed_for <= delay)
                    && (!dns || self.monitoring.probe_down_for(*edge) <= probe_delay)
                    && (!geographic || link.model.class_latency_ms[class] <= nearest + 0.000_001);
                let mut weight = f64::from(eligible);
                if let Some(table) = &self.route_rules[index] {
                    weight *= table[class * edges + position];
                    eligible &= weight > 0.0;
                }
                if self.destinations.enabled() {
                    weight *= self.destinations.factor(class, index, link.model.to);
                    eligible &= weight > 0.0;
                }
                link.route_weight[class] = weight;
                total += weight;
                if least {
                    let target = &self.parts[link.model.to];
                    let mean_service_ms = target.model.median_ms[class]
                        * libm::exp(target.model.sigma * target.model.sigma * 0.5)
                        * target.slow
                        * target.codec_factor[class];
                    let cpu_ms =
                        target.model.cpu_ms[class] * target.slow / target.cpu_factor.max(0.000_001);
                    // Retain observed downstream occupancy from the previous step.
                    // Remove this backend's own median and queue wait, which are
                    // accounted for by mean_service_ms and held calls respectively.
                    let downstream_ms = (target.delivery_time_ms[class]
                        - target.model.median_ms[class] * target.slow
                        - target.wait[class])
                        .max(0.0);
                    let network_ms = link.model.class_latency_ms[class]
                        * (1.0 + link.model.handshake_rtt * link.model.connection_ratio(offered))
                        + link.wait_ms
                        + link.model.bytes[class] * 8.0
                            / (link.model.physical_bandwidth_mbps * 1000.0).max(0.000_001);
                    self.routing_loads[position] = crate::routing::ConnectionLoad {
                        active: self.routing_active[position],
                        seconds: (mean_service_ms.max(cpu_ms) + downstream_ms + network_ms)
                            .max(0.000_001)
                            / 1000.0,
                        eligible,
                    };
                }
            }
            if least && offered > 0.0 {
                crate::routing::least_connections(
                    offered,
                    &self.routing_loads[..edges],
                    &mut self.routing_rates[..edges],
                );
                for (position, edge) in self.outgoing[index].iter().enumerate() {
                    let rate = self.routing_rates[position];
                    self.links[*edge].route_weight[class] = rate / offered;
                    self.routing_active[position] += rate * self.routing_loads[position].seconds;
                }
            } else {
                for edge in &self.outgoing[index] {
                    self.links[*edge].route_weight[class] /= total.max(0.000_001);
                }
            }
        }
        if self.sessions.enabled() && lb && !dns {
            let mut weights = vec![0.0; edges];
            for class in 0..self.classes.len() {
                for (position, edge) in self.outgoing[index].iter().enumerate() {
                    weights[position] = self.links[*edge].route_weight[class];
                }
                self.sessions.route(index, class, &mut weights, dt);
                for (position, edge) in self.outgoing[index].iter().enumerate() {
                    self.links[*edge].route_weight[class] = weights[position];
                }
            }
        }
        let fallback_count = self.serving.fallbacks(index).len();
        if fallback_count > 0 {
            // Primary targets share the calls. Each fallback gets the calls
            // that the targets before it rejected in the last tick.
            for class in 0..self.classes.len() {
                let mut primary = 0.0;
                for edge in &self.outgoing[index] {
                    let target = self.links[*edge].model.to;
                    if self.serving.fallbacks(index).contains(&target) {
                        self.links[*edge].route_weight[class] = 0.0;
                    } else {
                        primary += self.links[*edge].route_weight[class];
                    }
                }
                let mut spill = if primary > 0.0 { 0.0 } else { 1.0 };
                for edge in &self.outgoing[index] {
                    let target = self.links[*edge].model.to;
                    if primary > 0.0 && !self.serving.fallbacks(index).contains(&target) {
                        self.links[*edge].route_weight[class] /= primary;
                        spill +=
                            self.links[*edge].route_weight[class] * self.parts[target].drop[class];
                    }
                }
                for position in 0..fallback_count {
                    let target = self.serving.fallbacks(index)[position];
                    if let Some(edge) = self.outgoing[index]
                        .iter()
                        .copied()
                        .find(|edge| self.links[*edge].model.to == target)
                    {
                        self.links[edge].route_weight[class] = spill;
                        spill *= self.parts[target].drop[class];
                    }
                }
            }
        }
    }

    fn advance_invalidations(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        // A committed write changes the origin even when there is no bus.
        // Only an explicit, delivered control message removes the stale key.
        for source in 0..self.parts.len() {
            for position in 0..self.invalidations.origin_caches[source].len() {
                let target = self.invalidations.origin_caches[source][position];
                for class in 0..self.classes.len() {
                    let committed = self.parts[source]
                        .replication_effects
                        .get(class)
                        .map_or(0.0, |effect| effect.committed_writes);
                    let own = self.parts[target].cache_effects[class].forward_writes;
                    if let Some(cache) = &mut self.parts[target].cache {
                        cache.observe_origin_writes(class, (committed - own).max(0.0) * dt)?;
                    }
                }
            }
        }
        for (index, bus) in self.invalidations.buses.iter().enumerate() {
            if *bus {
                self.parts[index].rates.fill(0.0);
                self.parts[index].read_rates.fill(0.0);
                self.parts[index].codec_work.fill(0.0);
            }
        }
        for position in 0..self.invalidations.order.len() {
            let source = self.invalidations.order[position];
            if self.invalidations.buses[source] {
                self.serve_part(source, now, dt);
            }
            let edges = self.invalidations.outgoing[source].len();
            let mut bytes_per_second = 0.0;
            for position in 0..edges {
                let edge = self.invalidations.outgoing[source][position];
                for class in 0..self.classes.len() {
                    let rate = if self.invalidations.buses[source] {
                        self.parts[source].served[class]
                    } else {
                        self.parts[source]
                            .replication_effects
                            .get(class)
                            .map_or(0.0, |effect| effect.committed_writes)
                    };
                    self.links[edge].rates[class] = rate;
                    self.links[edge].read_rates[class] = 0.0;
                    bytes_per_second += rate * self.links[edge].model.bytes[class];
                }
            }
            for position in 0..edges {
                let edge = self.invalidations.outgoing[source][position];
                let own: f64 = self.links[edge]
                    .rates
                    .iter()
                    .zip(&self.links[edge].model.bytes)
                    .map(|(rate, bytes)| rate * bytes)
                    .sum();
                self.links[edge].model.bandwidth_mbps =
                    self.links[edge].model.physical_bandwidth_mbps.min(
                        self.parts[source].settings.nic_mbps * own
                            / bytes_per_second.max(0.000_001),
                    );
                self.serve_link(edge, dt)?;
                let target = self.links[edge].model.to;
                let cut = self.links[edge].model.cut;
                for class in 0..self.classes.len() {
                    let pending = &mut self.links[edge].control_pending[class];
                    // In-flight messages wait through a cut. New messages also
                    // use the normal bounded connection queue and bandwidth.
                    let delivered = if cut { 0.0 } else { pending.release(now + dt) };
                    if let Some(cache) = &mut self.parts[target].cache {
                        cache.invalidate_keys(class, delivered)?;
                    } else {
                        self.parts[target].rates[class] += delivered / dt;
                    }
                }
            }
        }
        Ok(())
    }

    fn serve_part(&mut self, index: usize, now: f64, dt: f64) {
        let part = &mut self.parts[index];
        let unavailable_until = part.unavailable_until();
        let unavailable_fraction = part.unavailable_fraction(now, dt);
        let props = &self.input.board.parts[index].props;
        part.breaker_allowance = if part.settings.circuit_breaker {
            part.breaker.allowance(part.rates.iter().sum::<f64>() * dt)
        } else {
            1.0
        };
        let read_work = part.replication.as_ref().map(|state| state.read_work());
        let read_copies = read_work.map_or(1.0, |work| work.replies as f64);
        // Mutual TLS handshake CPU ms per second at this part.
        let mut handshake_ms = 0.0;
        for class in 0..self.classes.len() {
            let read = (part.read_rates[class] / part.rates[class].max(0.000_001)).clamp(0.0, 1.0);
            part.codec_factor[class] = if part.codec_work[class] > 0.0
                && matches!(
                    part.model.kind,
                    BehaviourKind::Service | BehaviourKind::Lb | BehaviourKind::EdgeFn
                ) {
                part.codec_work[class] / part.rates[class].max(0.000_001)
            } else {
                1.0
            };
            let lock = if matches!(part.model.kind, BehaviourKind::SqlDb | BehaviourKind::KvDb) {
                1.0 + part.settings.hot_row_share * (1.0 - read) * 10.0
                    / part.settings.counter_shards
            } else {
                1.0
            };
            let write_copies = part
                .replication
                .as_ref()
                .map_or(1.0, |state| state.live_replicas().max(1) as f64);
            part.model.cpu_ms[class] = (part.model.read_cpu_ms[class] * read * read_copies
                + part.model.write_cpu_ms[class] * (1.0 - read) * write_copies)
                * lock
                * part.codec_factor[class];
            part.model.cpu_ms[class] = part.model.cpu_ms[class] * part.breaker_allowance
                + 0.01 * (1.0 - part.breaker_allowance);
            if self.serving.enabled() {
                part.model.cpu_ms[class] *= self.serving.work_factor(index, class);
            }
            if self.access.enabled() {
                let extra = self.access.take_handshake(index, class, part.rates[class]);
                part.model.cpu_ms[class] += extra;
                handshake_ms += extra * part.rates[class];
            }
            if part.model.kind == BehaviourKind::Cache && !part.settings.local_hot_keys {
                let hot = part.hot_share[class] * read;
                part.model.cpu_ms[class] *= part.base_replicas * hot + (1.0 - hot);
            }
            if matches!(part.model.kind, BehaviourKind::SqlDb | BehaviourKind::KvDb) {
                part.model.iops[class] = part.model.read_iops * read * read_copies
                    + part.model.write_iops * (1.0 - read);
                if self.input.board.parts[index].part_type == "db.timeseries" {
                    // Sequential append pages hold payload and one 16-byte record header.
                    part.model.iops[class] = part.model.read_iops * read * read_copies
                        + (self.input.level.traffic.classes[class].req_bytes as f64
                            + crate::retention::POINT_METADATA_BYTES)
                            / 4096.0
                            * (1.0 - read);
                }
            }
        }
        let model = &part.model;
        let mut total: f64 = part.rates.iter().sum();
        part.rejects.fill(0.0);
        if model.kind == BehaviourKind::Security
            && self.input.board.parts[index].part_type == "svc.ratelimit"
        {
            let per_key = board_check::flag(props, "perKey", false);
            for class in 0..self.classes.len() {
                let keys = if per_key {
                    self.input.level.traffic.classes[class]
                        .keys
                        .as_ref()
                        .map_or(1.0, |keys| keys.count as f64)
                } else {
                    1.0
                };
                let rate = number(props, "rateLimit", 10000.0) * keys / self.classes.len() as f64;
                let burst = number(props, "burst", 1000.0) * keys;
                part.tokens[class] = (part.tokens[class] + rate * dt).min(burst.max(rate * dt));
                let accepted = (part.rates[class] * dt).min(part.tokens[class]);
                part.rejects[class] = 1.0 - accepted / (part.rates[class] * dt).max(0.000_001);
                part.tokens[class] -= accepted;
                part.read_rates[class] *= 1.0 - part.rejects[class];
                part.rates[class] = accepted / dt;
            }
            total = part.rates.iter().sum();
        }
        if self.bots.enabled() {
            let mut checked = false;
            for class in 0..self.classes.len() {
                if let Some(share) = self.bots.reject(index, class) {
                    let rejected = part.rates[class] * share;
                    self.bots.record(class, rejected * dt);
                    part.rejects[class] = 1.0 - (1.0 - part.rejects[class]) * (1.0 - share);
                    part.read_rates[class] *= 1.0 - share;
                    part.rates[class] -= rejected;
                    checked = true;
                }
            }
            if checked {
                total = part.rates.iter().sum();
            }
        }
        if matches!(model.kind, BehaviourKind::EdgeFn | BehaviourKind::Sandbox) && total > 0.0 {
            if now - part.last_active >= number(props, "idleTimeoutS", 300.0)
                && number(props, "warmPool", 0.0) < 1.0
            {
                part.cold_until = now + number(props, "coldStartMs", 5.0) / 1000.0;
            }
            part.last_active = now;
        }
        let log_rate = total * part.settings.log_bytes / 1e9;
        let retention = part.settings.retention_s.max(dt);
        let kept = if part.settings.ship_logs {
            dt
        } else {
            retention
        };
        part.log_gb = (part.log_gb + log_rate * dt - part.log_gb / kept * dt).max(0.0);
        part.disk_gb = part.settings.disk_used_gb + part.log_gb + part.retained_gb;
        if self.lake.enabled() {
            // A warehouse keeps its table on its own disk.
            part.disk_gb += self.lake.stored_gb(index);
        }
        let work: f64 = part
            .rates
            .iter()
            .zip(&part.queued)
            .map(|(rate, queue)| rate + queue / dt)
            .sum();
        let mut cpu = 0.0;
        let mut iops = 0.0;
        let mut disk_mb = 0.0;
        let mut write_mb = 0.0;
        let mut hot_write_cpu = 0.0;
        let mut own_ms = 0.0;
        let mut nic_bytes = 0.0;
        for class in 0..self.classes.len() {
            let weight = (part.rates[class] + part.queued[class] / dt) / work.max(0.000_001);
            cpu += model.cpu_ms[class] * weight;
            iops += model.iops[class] * weight;
            let reads = (part.read_rates[class] / part.rates[class].max(0.000_001)).clamp(0.0, 1.0);
            let copies = part
                .replication
                .as_ref()
                .map_or(1.0, |state| state.live_replicas().max(1) as f64);
            let writes = model.disk_write_mb[class] * (1.0 - reads) * copies;
            if matches!(model.kind, BehaviourKind::SqlDb | BehaviourKind::KvDb) {
                let hot_share = model.hottest_key_share[class].max(part.settings.hot_row_share);
                hot_write_cpu += model.write_cpu_ms[class] * (1.0 - reads) * hot_share
                    / part.settings.counter_shards
                    * weight;
            }
            write_mb += writes * weight;
            disk_mb += (model.disk_read_mb[class] * reads * read_copies + writes) * weight;
            own_ms += model.median_ms[class] * (1.0 + reads * (read_copies - 1.0)) * weight;
            if self.serving.holds(class) && model.kind == BehaviourKind::Service {
                // The worker waits for the downstream answer of the last tick.
                own_ms += (part.delivery_time_ms[class]
                    - model.median_ms[class] * part.slow
                    - part.wait[class])
                    .max(0.0)
                    * weight;
            }
            if let Some(quorum) = read_work.filter(|work| work.attempts > 1) {
                let traffic = &self.input.level.traffic.classes[class];
                let request = traffic.req_bytes as f64;
                let response = traffic.resp_bytes as f64;
                nic_bytes +=
                    (request + response + reads * quorum.internal_nic_bytes(request, response))
                        * weight;
            }
        }
        let client = model.kind == BehaviourKind::Client;
        let live_fraction = part.replication.as_ref().map_or(1.0, |state| {
            let live = read_work
                .filter(|work| work.attempts > 1)
                .map_or(state.live_replicas(), |work| work.reachable);
            live as f64 / part.base_replicas
        });
        // Table compaction is a background job that uses CPU first.
        let background = self.lake.background_cpu_ms(index, |class| {
            (part.rates[class] - part.read_rates[class]).max(0.0)
        });
        let cpu_capacity = if background > 0.0 {
            (model.vcpu * part.cpu_factor * live_fraction * 1000.0 - background).max(0.0)
                / (cpu * part.slow).max(0.000_001)
        } else {
            model.vcpu * part.cpu_factor * live_fraction * 1000.0 / (cpu * part.slow).max(0.000_001)
        };
        let disk_capacity = if iops > 0.0 {
            model.disk_iops * live_fraction / iops
        } else {
            f64::MAX
        };
        let disk_budget = part
            .compaction
            .as_ref()
            .map(|state| state.budget(dt, unavailable_until <= now));
        let foreground_disk =
            disk_budget.map_or(model.disk_mb_s, |budget| budget.foreground_mb_s) * live_fraction;
        let nic_capacity = if nic_bytes > 0.0 {
            part.settings.nic_mbps * live_fraction / (nic_bytes * 8e-6)
        } else {
            f64::MAX
        };
        let disk_bandwidth_capacity = if disk_mb > 0.0 {
            foreground_disk / disk_mb
        } else {
            f64::MAX
        };
        let compaction_capacity = disk_budget.map_or(f64::MAX, |budget| {
            if write_mb > 0.0 {
                budget.write_mb_s / write_mb
            } else {
                f64::MAX
            }
        });
        let pool_capacity = model.pool * 1000.0 / own_ms.max(0.000_001);
        let hot_key_capacity = if hot_write_cpu > 0.0 {
            1000.0 / hot_write_cpu
        } else {
            f64::MAX
        };
        let commit_capacity = if model.kind == BehaviourKind::SqlDb {
            commit_capacity(
                props,
                (0..self.classes.len())
                    .filter(|class| self.input.level.traffic.classes[*class].durable_commits)
                    .map(|class| {
                        let reads = (part.read_rates[class] / part.rates[class].max(0.000_001))
                            .clamp(0.0, 1.0);
                        (part.rates[class] + part.queued[class] / dt) / work.max(0.000_001)
                            * (1.0 - reads)
                    })
                    .sum(),
                work,
            )
        } else {
            f64::MAX
        };
        let packet_capacity = if self.hosting.enabled() {
            self.hosting.packet_capacity(index, |class| {
                (part.rates[class] + part.queued[class] / dt) / work.max(0.000_001)
            })
        } else {
            f64::MAX
        };
        let mut capacity = cpu_capacity
            .min(disk_capacity)
            .min(pool_capacity)
            .min(disk_bandwidth_capacity)
            .min(compaction_capacity)
            .min(hot_key_capacity)
            .min(commit_capacity)
            .min(packet_capacity)
            .min(nic_capacity);
        if client {
            capacity = 1e15;
        }
        let queue: f64 = part.queued.iter().sum();
        part.ram = model.base_ram_mb
            + (queue + total * own_ms / 1000.0) * model.ram_per_request_kb / 1000.0;
        if self.lake.enabled() {
            // Top-K counting state of the classes that this part counts.
            part.ram += self.lake.state_mb(index, |class| part.rates[class]);
        }
        if part.ram > model.ram_mb && !client {
            capacity *= (model.ram_mb / part.ram).clamp(0.0, 1.0);
        }
        let hard_failed = part.disk_gb > part.settings.disk_gb
            || part
                .backup
                .as_ref()
                .is_some_and(crate::backup::BackupState::recovering);
        let unavailable = if hard_failed {
            1.0
        } else {
            unavailable_fraction
        };
        let failed = unavailable >= 1.0;
        capacity *= 1.0 - unavailable;
        part.utilization = if client || failed {
            0.0
        } else {
            total / cpu_capacity.max(0.000_001)
        };
        let servers = libm::ceil(model.vcpu).clamp(1.0, 512.0) as u32;
        let admitted = total * (1.0 - unavailable);
        let flow = fluid::serve(
            admitted,
            capacity,
            queue,
            model.buffer,
            dt,
            servers,
            model.cs2,
        );
        if let (Some(state), Some(budget)) = (&mut part.compaction, disk_budget) {
            state.advance(dt, flow.served * write_mb, budget);
        }
        part.disk_work_mb_s =
            flow.served * disk_mb + disk_budget.map_or(0.0, |budget| budget.background_mb_s);
        part.quorum_wire_mbps = 0.0;
        part.quorum_nic_mbps = 0.0;
        let change_error = self.rollout.error_at(index);
        for class in 0..self.classes.len() {
            let weight = (part.rates[class] + part.queued[class] / dt) / work.max(0.000_001);
            part.served[class] = flow.served * weight * part.breaker_allowance;
            isolation::record(
                &mut self.isolation_seen,
                self.part_layout[index],
                &self.isolation_classes,
                class,
                part.model.kind,
                part.served[class],
            );
            let reads = (part.read_rates[class] / part.rates[class].max(0.000_001)).clamp(0.0, 1.0);
            if let Some(quorum) = read_work {
                let traffic = &self.input.level.traffic.classes[class];
                let request = traffic.req_bytes as f64;
                let response = traffic.resp_bytes as f64;
                part.quorum_wire_mbps += part.served[class]
                    * reads
                    * quorum.internal_wire_bytes(request, response)
                    * 8e-6;
                part.quorum_nic_mbps += part.served[class]
                    * reads
                    * quorum.internal_nic_bytes(request, response)
                    * 8e-6;
            }
            part.usage.requests += part.served[class] * dt;
            part.usage.reads += part.served[class] * dt * reads;
            part.usage.response_bytes += part.served[class]
                * dt
                * self.input.level.traffic.classes[class].resp_bytes as f64
                * self.client.egress_factor(index, class);
            part.queued[class] = flow.queue * weight;
            part.wait[class] = flow.wait_ms;
            part.drop[class] = (unavailable + flow.dropped / total.max(0.000_001)).clamp(0.0, 1.0);
            part.drop[class] = 1.0
                - (1.0 - part.drop[class])
                    * (1.0 - part.rejects[class])
                    * (1.0 - part.connection_drop)
                    * (1.0 - part.settings.error_rate)
                    * part.breaker_allowance;
            if change_error > 0.0 {
                part.drop[class] = 1.0 - (1.0 - part.drop[class]) * (1.0 - change_error);
            }
            let chain_reject = 1.0
                - (1.0 - self.chain.reject(index, class))
                    * (1.0 - self.flow.reject(index, class))
                    * (1.0 - self.client.reject(index, class));
            if chain_reject > 0.0 {
                part.drop[class] = 1.0 - (1.0 - part.drop[class]) * (1.0 - chain_reject);
            }
            self.lake
                .record(index, class, part.rates[class], part.drop[class]);
        }
        if !client && total > 0.0 && self.first_cause.is_none() {
            let resource = if part.disk_gb > part.settings.disk_gb {
                Some(("disk", part.disk_gb, part.settings.disk_gb))
            } else if unavailable_until > now {
                Some(("failure", 1.0, 0.0))
            } else if part.ram > model.ram_mb {
                Some(("memory", part.ram / 1000.0, model.ram_mb / 1000.0))
            } else if part.connection_drop > 0.0 {
                Some((
                    "connections",
                    part.settings.max_connections / (1.0 - part.connection_drop),
                    part.settings.max_connections,
                ))
            } else if total >= disk_capacity {
                Some(("iops", total * iops, model.disk_iops))
            } else if total >= compaction_capacity {
                part.compaction
                    .as_ref()
                    .map(|state| ("compaction", state.debt_mb, state.stall_mb))
            } else if total >= disk_bandwidth_capacity {
                Some(("diskBandwidth", total * disk_mb, foreground_disk))
            } else if total >= nic_capacity {
                Some((
                    "bandwidth",
                    total * nic_bytes * 8e-6,
                    part.settings.nic_mbps * live_fraction,
                ))
            } else if total >= pool_capacity {
                Some(("pool", total, pool_capacity))
            } else if total >= hot_key_capacity {
                Some(("hotKey", total, hot_key_capacity))
            } else if total >= commit_capacity {
                Some(("fsync", total, commit_capacity))
            } else if total >= packet_capacity {
                Some(("pps", total, packet_capacity))
            } else if part.utilization >= 0.95 && handshake_ms > 0.25 * cpu * total {
                Some(("handshakeCpu", part.utilization, 1.0))
            } else if part.utilization >= 0.95 {
                Some(("cpu", part.utilization, 1.0))
            } else if part.cold_until > now {
                Some(("coldStart", (part.cold_until - now) * 1000.0, 0.0))
            } else {
                None
            };
            if let Some((metric, value, threshold)) = resource {
                self.first_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[index],
                    connection: None,
                    metric,
                    value,
                    threshold,
                    queue: flow.queue,
                });
            }
        }
        self.frame.parts[self.part_layout[index]] = PartGauge {
            cpu: quantize(part.utilization),
            ram: quantize(part.ram / model.ram_mb.max(0.000_001)),
            disk: quantize(
                (total * iops / model.disk_iops.max(0.000_001))
                    .max(
                        (total * disk_mb
                            + disk_budget.map_or(0.0, |budget| budget.background_mb_s))
                            / model.disk_mb_s.max(0.000_001),
                    )
                    .max(part.disk_gb / part.settings.disk_gb.max(0.001)),
            ),
            queue: flow.queue.min(u16::MAX as f64) as u16,
            err: quantize(
                part.drop
                    .iter()
                    .zip(&part.rates)
                    .map(|(drop, rate)| drop * rate)
                    .sum::<f64>()
                    / total.max(0.000_001),
            ),
            state: if failed {
                PartState::Failed
            } else if part.utilization >= 1.0 {
                PartState::Saturated
            } else if part.utilization >= 0.7 {
                PartState::Busy
            } else {
                PartState::Ready
            },
        };
        if let Some(delivery) = &mut part.mqtt {
            let before = delivery.missing;
            let commands = part.served.iter().sum::<f64>() * dt;
            let bytes = self
                .input
                .level
                .traffic
                .classes
                .iter()
                .map(|class| class.req_bytes as f64)
                .fold(128.0, f64::max);
            let qos = number(props, "qos", 0.0);
            let cpu_ms = number(props, "cpuMs", 0.3) * (1.0 + qos * 0.1);
            let nic = number(props, "nicMbps", self.data.network.default_nic_mbps);
            part.ram +=
                number(props, "subscriberCount", 0.0) * 0.02 + delivery.pending() * bytes / 1e6;
            let capacity = (model.vcpu * part.cpu_factor * 1000.0 / cpu_ms)
                .min(nic * 1e6 / ((bytes + 2.0 + 4.0 * qos) * 8.0))
                * dt
                * (model.ram_mb / part.ram.max(0.001)).min(1.0);
            let attempts = delivery.tick(
                now,
                commands,
                0.0,
                !failed,
                if failed { 0.0 } else { capacity },
            );
            self.correctness.lost_writes += delivery.missing - before;
            if self.tick + 1 == self.input.level.time.ticks {
                self.correctness.lost_writes += delivery.final_missing() - delivery.missing;
            }
            part.utilization += attempts / dt * cpu_ms / (model.vcpu * 1000.0);
            part.delivery_egress_mbps = attempts / dt * (bytes + 2.0 + 4.0 * qos) * 8e-6;
            self.frame.parts[self.part_layout[index]].cpu = quantize(part.utilization);
            self.frame.parts[self.part_layout[index]].ram =
                quantize(part.ram / model.ram_mb.max(0.000_001));
            self.frame.parts[self.part_layout[index]].queue =
                delivery.pending().min(u16::MAX as f64) as u16;
            self.frame.parts[self.part_layout[index]].state = if failed {
                PartState::Failed
            } else if part.utilization >= 1.0 {
                PartState::Saturated
            } else if part.utilization >= 0.7 {
                PartState::Busy
            } else {
                PartState::Ready
            };
            if delivery.missing > 0.0 && self.first_cause.is_none() {
                self.first_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[index],
                    connection: None,
                    metric: "lostWrites",
                    value: delivery.missing,
                    threshold: 0.0,
                    queue: delivery.pending(),
                });
            }
        }
    }

    fn finish_deliveries(&mut self, now: f64, dt: f64) {
        for position in (0..self.order.len()).rev() {
            let index = self.order[position];
            for class in 0..self.classes.len() {
                let downstream = if self.outgoing[index].is_empty()
                    || (self.parts[index].model.kind == BehaviourKind::Client
                        && self.classes[class].source != Some(index))
                    || self.destinations.of(class) == Some(index)
                {
                    1.0
                } else {
                    self.outgoing[index]
                        .iter()
                        .map(|edge| {
                            let link = &self.links[*edge];
                            link.route_weight[class]
                                * (1.0 - link.drop)
                                * if self.parts[link.model.to].queues.is_empty()
                                    && self.parts[link.model.to].log.is_none()
                                {
                                    self.parts[link.model.to].delivery_probability[class]
                                } else {
                                    1.0 - self.parts[link.model.to].drop[class]
                                }
                        })
                        .sum::<f64>()
                };
                self.parts[index].delivery_probability[class] =
                    (1.0 - self.parts[index].drop[class]) * downstream;
                let latency = self.outgoing[index]
                    .iter()
                    .map(|edge| {
                        let link = &self.links[*edge];
                        link.model.class_latency_ms[class]
                            + link.wait_ms
                            + link.model.bytes[class] * 8.0
                                / (link.model.usable_bandwidth() * 1000.0).max(1e-9)
                            + self.parts[link.model.to].delivery_time_ms[class]
                    })
                    .fold(0.0, f64::max);
                self.parts[index].delivery_time_ms[class] = latency
                    + self.parts[index].model.median_ms[class] * self.parts[index].slow
                    + self.parts[index].wait[class];
            }
        }
        for index in 0..self.parts.len() {
            let props = &self.input.board.parts[index].props;
            if self.parts[index].settings.circuit_breaker {
                let total: f64 = self.parts[index].rates.iter().sum();
                let downstream = (0..self.classes.len())
                    .map(|class| {
                        self.parts[index].rates[class] / total.max(0.000_001)
                            * self.outgoing[index]
                                .iter()
                                .map(|edge| {
                                    let link = &self.links[*edge];
                                    link.route_weight[class]
                                        * (1.0 - link.drop)
                                        * if self.parts[link.model.to].queues.is_empty()
                                            && self.parts[link.model.to].log.is_none()
                                        {
                                            self.parts[link.model.to].delivery_probability[class]
                                        } else {
                                            1.0 - self.parts[link.model.to].drop[class]
                                        }
                                })
                                .sum::<f64>()
                    })
                    .sum::<f64>();
                let part = &mut self.parts[index];
                let samples = total * dt * part.breaker_allowance;
                let errors = if part.breaker.state == crate::control::BreakerState::HalfOpen
                    && samples > 0.0
                {
                    f64::from(part.breaker_rng.uniform() > downstream)
                } else {
                    samples * (1.0 - downstream)
                };
                part.breaker.observe(
                    now,
                    dt,
                    errors,
                    samples,
                    crate::control::BreakerPolicy {
                        threshold: number(props, "breakerThreshold", 0.5),
                        window: number(props, "breakerWindowS", 10.0),
                        cooldown: number(props, "breakerCooldownS", 30.0),
                    },
                );
            }
        }
        for link in &self.links {
            if self.input.board.parts[link.model.to]
                .part_type
                .starts_with("ext.")
            {
                let attempts = link.rates.iter().sum::<f64>() * dt;
                self.external_attempts += attempts;
                if board_check::flag(
                    &self.input.board.parts[link.model.from].props,
                    "signRequests",
                    false,
                ) {
                    self.signed_attempts += attempts;
                }
            }
        }
    }

    fn advance_backups(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        use crate::backup::BackupDirection;
        for part in &mut self.parts {
            part.nic_work_mbps = part.quorum_nic_mbps;
        }
        // Request and control traffic has priority over background copies.
        for (index, link) in self.links.iter().enumerate() {
            if self.input.board.connections[index].from.port == "backup"
                || self.parts[link.model.from].replay_link == Some(index)
            {
                continue;
            }
            let work = link
                .rates
                .iter()
                .zip(&link.model.bytes)
                .map(|(rate, bytes)| rate * bytes * 8e-6)
                .sum::<f64>();
            self.parts[link.model.from].nic_work_mbps += work;
            self.parts[link.model.to].nic_work_mbps += work;
        }
        for source in 0..self.parts.len() {
            let bytes = self.parts[source]
                .state_writes
                .iter()
                .zip(&self.input.level.traffic.classes)
                .map(|(rate, class)| rate * dt * class.req_bytes as f64)
                .sum::<f64>();
            let Some(state) = &mut self.parts[source].backup else {
                continue;
            };
            state.record_writes(now, bytes)?;
            let plan = state.plan(now)?;
            let initial_snapshot = !state.has_snapshot();
            let Some(edge) = self.parts[source].backup_link else {
                continue;
            };
            let target = self.links[edge].model.to;
            let restore = plan.direction == BackupDirection::Restore;
            let active = plan.direction != BackupDirection::None;
            if !active {
                self.links[edge].backup_active = false;
                continue;
            }
            if !self.links[edge].backup_active {
                self.links[edge].backup_active = true;
                self.links[edge].backup_delay_s = self.links[edge].model.latency_ms
                    * (1.0 + self.links[edge].model.handshake_rtt)
                    / 1000.0;
            }
            let available = !self.links[edge].model.cut
                && self.parts[source].unavailable_until() <= now
                && self.parts[target].unavailable_until() <= now
                && number(&self.input.board.parts[target].props, "storageGb", 0.0)
                    >= number(&self.input.board.parts[source].props, "datasetGb", 0.0);
            let nic = [source, target]
                .iter()
                .map(|index| {
                    (self.parts[*index].settings.nic_mbps - self.parts[*index].nic_work_mbps)
                        .max(0.0)
                })
                .fold(f64::MAX, f64::min);
            let disk = [source, target]
                .iter()
                .map(|index| {
                    (self.parts[*index].model.disk_mb_s - self.parts[*index].disk_work_mb_s)
                        .max(0.0)
                })
                .fold(f64::MAX, f64::min);
            let mb_s = self.links[edge].model.usable_bandwidth().min(nic) / 8.0;
            let chunk_mb = number(
                &self.input.board.parts[target].props,
                "chunkBytes",
                4_194_304.0,
            ) / 1e6;
            let object_cpu_ms = if restore {
                self.parts[target].model.read_cpu_ms[0]
            } else {
                self.parts[target].model.write_cpu_ms[0]
            };
            let free_cpu_ms = self.parts[target].model.vcpu
                * self.parts[target].cpu_factor
                * (1.0 - self.parts[target].utilization).max(0.0)
                * 1000.0;
            let rate = mb_s
                .min(disk)
                .min(free_cpu_ms / object_cpu_ms.max(0.001) * chunk_mb);
            let delay = if available {
                self.links[edge].backup_delay_s.min(dt)
            } else {
                0.0
            };
            self.links[edge].backup_delay_s -= delay;
            let transfer_dt = dt - delay;
            let moved = if transfer_dt > 0.0 {
                self.parts[source].backup.as_mut().unwrap().advance(
                    now + delay,
                    transfer_dt,
                    rate,
                    available,
                )?
            } else {
                0.0
            };
            if moved + 1e-9 >= plan.pending_mb {
                self.links[edge].backup_active = false;
            }
            for index in [source, target] {
                self.parts[index].nic_work_mbps += moved / dt * 8.0;
                self.parts[index].disk_work_mb_s += moved / dt;
                let gauge = &mut self.frame.parts[self.part_layout[index]];
                gauge.disk = gauge.disk.max(quantize(
                    self.parts[index].disk_work_mb_s / self.parts[index].model.disk_mb_s.max(0.001),
                ));
            }
            self.parts[target].utilization += moved / chunk_mb / dt * object_cpu_ms
                / (self.parts[target].model.vcpu * self.parts[target].cpu_factor * 1000.0)
                    .max(0.001);
            self.frame.parts[self.part_layout[target]].cpu =
                quantize(self.parts[target].utilization);
            if restore || initial_snapshot {
                self.parts[target].usage.one_off_requests += moved / chunk_mb;
                if restore {
                    self.parts[target].usage.one_off_reads += moved / chunk_mb;
                    self.parts[target].usage.one_off_response_bytes += moved * 1e6;
                }
            } else {
                self.parts[target].usage.requests += moved / chunk_mb;
            }
            let link = &mut self.links[edge];
            if !link.rates.is_empty() {
                link.model.bytes.fill(chunk_mb * 1e6);
                link.rates[0] = moved / chunk_mb / dt;
            }
            link.utilization = moved / dt * 8.0 / link.model.physical_bandwidth_mbps.max(0.001);
            self.frame.connections[self.link_layout[edge]] = ConnectionGauge {
                util: quantize(link.utilization),
                latency_log2: crate::gauge::encode_latency_ms(link.model.latency_ms)?,
                queue: 0,
                cut: link.model.cut,
            };
            if restore && self.first_cause.is_none() {
                let rto = self.parts[source].backup.as_ref().unwrap().rto_s(now + dt);
                if self.input.level.targets.iter().any(|target| {
                    target.metric == Metric::Rto && target.max.is_some_and(|bound| rto > bound)
                }) {
                    self.first_cause = Some(RootCause {
                        tick: self.tick,
                        part: self.part_layout[source],
                        connection: Some(self.link_layout[edge]),
                        metric: "restore",
                        value: rto,
                        threshold: self
                            .input
                            .level
                            .targets
                            .iter()
                            .find(|target| target.metric == Metric::Rto)
                            .and_then(|target| target.max)
                            .unwrap_or(0.0),
                        queue: plan.pending_mb,
                    });
                }
            }
        }
        Ok(())
    }

    fn serve_link(&mut self, index: usize, dt: f64) -> Result<(), SimError> {
        let link = &mut self.links[index];
        let total: f64 = link.rates.iter().sum();
        let average_bytes: f64 = link
            .rates
            .iter()
            .zip(&link.model.bytes)
            .map(|(rate, bytes)| rate * bytes / total.max(0.000_001))
            .sum();
        let bandwidth = link.model.usable_bandwidth();
        let wire_capacity = bandwidth * 1e6 / (average_bytes.max(1.0) * 8.0);
        let pool_capacity = link.model.pool_capacity(total, average_bytes);
        let capacity = wire_capacity.min(pool_capacity);
        let servers = if pool_capacity < wire_capacity {
            link.model.connections.clamp(1.0, 512.0) as u32
        } else {
            1
        };
        let flow = fluid::serve(total, capacity, link.queue, 10_000.0, dt, servers, 0.0);
        link.wait_ms = flow.wait_ms;
        link.queue = flow.queue;
        link.drop = if link.model.cut {
            1.0
        } else {
            flow.dropped / total.max(0.000_001)
        }
        .clamp(0.0, 1.0);
        link.utilization = total / capacity.max(0.000_001);
        if total > 0.0 && self.first_cause.is_none() && (link.model.cut || link.utilization >= 1.0)
        {
            self.first_cause = Some(RootCause {
                tick: self.tick,
                part: self.part_layout[link.model.to],
                connection: Some(self.link_layout[index]),
                metric: if link.model.cut {
                    "cut"
                } else if pool_capacity < wire_capacity {
                    "pool"
                } else {
                    "bandwidth"
                },
                value: if link.model.cut {
                    1.0
                } else {
                    if pool_capacity < wire_capacity {
                        total
                    } else {
                        total * average_bytes * 8e-6
                    }
                },
                threshold: if pool_capacity < wire_capacity {
                    pool_capacity
                } else {
                    bandwidth
                },
                queue: flow.queue,
            });
        }
        let blocks = self.access.blocks_writes(index);
        let mut rejected = 0.0;
        for class in 0..self.classes.len() {
            if let Some(pending) = link.control_pending.get_mut(class) {
                let now = self.tick as f64 * dt;
                let source_service = self.parts[link.model.from].model.median_ms[class];
                let delay = (link.model.class_latency_ms[class]
                    + source_service
                    + link.model.bytes[class] * 8.0
                        / (link.model.bandwidth_mbps * 1000.0).max(0.000_001))
                    / 1000.0;
                let delivered = flow.served * link.rates[class] / total.max(0.000_001);
                pending.push(now + delay, now + dt + delay, delivered);
                continue;
            }
            if self.lake.blocks(
                self.parts[link.model.from].model.kind,
                self.parts[link.model.to].model.kind,
                class,
            ) {
                continue;
            }
            if blocks {
                // A read grant: the data part rejects the writes of this link.
                let reads = flow.served * link.read_rates[class] / total.max(0.000_001);
                rejected += flow.served * link.rates[class] / total.max(0.000_001) - reads;
                self.parts[link.model.to].rates[class] += reads;
                self.parts[link.model.to].read_rates[class] += reads;
                self.parts[link.model.to].codec_work[class] +=
                    reads * link.model.protocol.cpu_factor;
                continue;
            }
            self.parts[link.model.to].rates[class] +=
                flow.served * link.rates[class] / total.max(0.000_001);
            self.parts[link.model.to].read_rates[class] +=
                flow.served * link.read_rates[class] / total.max(0.000_001);
            self.parts[link.model.to].codec_work[class] += flow.served * link.rates[class]
                / total.max(0.000_001)
                * link.model.protocol.cpu_factor;
        }
        if self.access.enabled() && link.control_pending.is_empty() {
            let ratio = link.model.connection_ratio(total);
            let rates = &link.rates;
            self.access.on_link(
                index,
                |class| flow.served * rates[class] / total.max(0.000_001),
                rejected,
                ratio,
                dt,
            );
            if rejected > 1e-9 && self.first_cause.is_none() {
                self.first_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[link.model.to],
                    connection: Some(self.link_layout[index]),
                    metric: "readGrant",
                    value: rejected,
                    threshold: 0.0,
                    queue: 0.0,
                });
            }
        }
        self.frame.connections[self.link_layout[index]] = ConnectionGauge {
            util: quantize(link.utilization),
            latency_log2: crate::gauge::encode_latency_ms(link.model.latency_ms + link.wait_ms)?,
            queue: link.queue.min(u16::MAX as f64) as u16,
            cut: link.model.cut,
        };
        Ok(())
    }

    fn sample(&mut self, class: usize, now: f64) -> (f64, bool) {
        self.sample_read = false;
        self.sample_hit = false;
        self.sample_mismatch = 0.0;
        self.sample_mismatch_part = None;
        self.sample_latency_cause = None;
        let Some(mut node) = self.classes[class].source else {
            return (10_000.0, false);
        };
        let mut timeout = self.parts[node].settings.timeout_ms;
        let mut latency: f64 = 0.0;
        let mut personalized = false;
        let wrong_user =
            1.0 - 1.0 / number(&self.input.board.parts[node].props, "connections", 1000.0).max(1.0);
        let read = self.parts[node].routing_rng.uniform()
            < self.input.level.traffic.classes[class].read_ratio;
        self.sample_read = read;
        // A router with fallbacks and the next fallback to try.
        let mut spill: Option<(usize, usize)> = None;
        for _ in 0..=self.parts.len() {
            self.quality.visit(node);
            if self.chain.enabled() {
                self.chain.on_part(node, class);
            }
            if self.client.enabled() {
                latency += self.client.on_part(node, class);
            }
            if self.flow.enabled() {
                self.flow.on_part(node);
                latency += self.flow.extra_ms(node, class);
            }
            if read && self.integrity.enabled() {
                self.integrity.visit(node);
            }
            let part = &mut self.parts[node];
            personalized |=
                part.model.kind == BehaviourKind::EdgeFn && part.settings.personalize_header;
            let admission_draw = part.routing_rng.uniform();
            if admission_draw < part.queue_blocked[class] {
                return (timeout, false);
            }
            if admission_draw < part.drop[class] {
                // A router with fallbacks sends a rejected call to its next fallback.
                if let Some((router, position)) = spill
                    && let Some(next) = self.serving.fallbacks(router).get(position).copied()
                    && let Some(edge) = self.outgoing[router]
                        .iter()
                        .copied()
                        .find(|edge| self.links[*edge].model.to == next)
                {
                    spill = Some((router, position + 1));
                    let link = &mut self.links[edge];
                    if link.model.cut {
                        return (latency.max(1.0), false);
                    }
                    latency += link.model.class_latency_ms[class]
                        * (1.0 + link.model.protocol.ack_round_trips as f64);
                    if latency > timeout {
                        return (timeout, false);
                    }
                    node = next;
                    continue;
                }
                return (latency.max(1.0), false);
            }
            if let Some(effect) = part.replication_effects.get(class) {
                if read && !effect.read_available {
                    return (latency.max(1.0), false);
                }
                if !read {
                    let rejected = effect.rejected_writes / part.state_writes[class].max(0.000_001);
                    if part.routing_rng.uniform() < rejected {
                        return (latency.max(1.0), false);
                    }
                    latency += effect.write_delay_ms;
                }
            }
            if part.model.kind == BehaviourKind::Client && Some(node) != self.classes[class].source
            {
                return (latency, true);
            }
            if part.cold_until > now {
                latency += (part.cold_until - now) * 1000.0;
            }
            let service_draw = part.latency_rng.lognormal(
                part.model.median_ms[class] * part.slow * part.codec_factor[class],
                part.model.sigma,
            );
            let queue_draw = part.latency_rng.exponential(part.wait[class]);
            let mut own_latency = service_draw + queue_draw;
            if read
                && let Some(quorum) = part.replication.as_ref().map(|state| state.read_work())
                && quorum.attempts > 1
            {
                let mut replies = [None; 100];
                replies[0] = Some(own_latency);
                let traffic = &self.input.level.traffic.classes[class];
                // Grouped replicas have no separate board path. Charge the
                // real payload transfer and NIC serialization, not a fake link.
                let nic_per_replica = part.settings.nic_mbps / part.base_replicas;
                let transfer_ms = (traffic.req_bytes + traffic.resp_bytes) as f64 * 8.0
                    / (nic_per_replica * 1000.0).max(1e-9);
                for reply in replies.iter_mut().take(quorum.replies).skip(1) {
                    *reply = Some(
                        part.latency_rng.lognormal(
                            part.model.median_ms[class] * part.slow * part.codec_factor[class],
                            part.model.sigma,
                        ) + part.latency_rng.exponential(part.wait[class])
                            + transfer_ms,
                    );
                }
                let Some(completion) = quorum.completion_ms(&replies[..quorum.attempts]) else {
                    return (latency.max(1.0), false);
                };
                own_latency = completion;
            }
            if self.rollout.enabled() {
                own_latency *= self.rollout.latency_draw(node);
            }
            if read && self.hosting.enabled() {
                own_latency += self.hosting.disk_read_ms(node);
            }
            if self.chain.enabled() && !read {
                // A write waits in the mempool for free block space.
                own_latency += self.chain.inclusion_ms(node, class);
            }
            if self.serving.enabled() {
                self.serving.on_part(
                    node,
                    class,
                    latency,
                    queue_draw.min(own_latency),
                    (own_latency - queue_draw).max(0.0),
                );
            }
            latency += own_latency;
            if self
                .sample_latency_cause
                .is_none_or(|cause| own_latency > cause.value)
            {
                self.sample_latency_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[node],
                    connection: None,
                    metric: "serviceLatency",
                    value: own_latency,
                    threshold: 0.0,
                    queue: part.queued[class],
                });
            }
            if latency > timeout {
                return (timeout, false);
            }
            if self.destinations.of(class) == Some(node) {
                self.destinations.mark_reached();
                return (latency, true);
            }
            if self.ids.enabled() {
                // An id request ends at its minter unless its scheme calls a
                // counter store: always (counter) or once per block.
                let onward = self.ids.forward(node, class);
                if onward <= 0.0 || (onward < 1.0 && part.routing_rng.uniform() >= onward) {
                    return (latency, true);
                }
            }
            if read && part.model.kind == BehaviourKind::Search {
                self.sample_mismatch = self.sample_mismatch.max(part.derived_mismatch[class]);
                if part.derived_mismatch[class] > 0.0 {
                    self.sample_mismatch_part = Some(node);
                }
            }
            let hit = if read { part.model.hit[class] } else { 0.0 };
            if let Some(effect) = part.cache_effects.get(class) {
                if read {
                    let draw = part.routing_rng.uniform();
                    if draw < hit {
                        self.sample_hit = true;
                        self.quality.semantic_hit(node);
                        self.sample_mismatch = part.derived_mismatch[class];
                        if part.derived_mismatch[class] > 0.0 {
                            self.sample_mismatch_part = Some(node);
                        }
                        if self.input.level.traffic.classes[class].personalized && !personalized {
                            self.sample_mismatch = wrong_user;
                            if wrong_user > 0.0 && self.first_cause.is_none() {
                                self.first_cause = Some(RootCause {
                                    tick: self.tick,
                                    part: self.part_layout[node],
                                    connection: None,
                                    metric: "dataMismatches",
                                    value: wrong_user,
                                    threshold: 0.0,
                                    queue: 0.0,
                                });
                            }
                        }
                        self.quality_fill(node, class);
                        return (latency, true);
                    }
                    if draw < hit + effect.filtered_reads / part.state_reads[class].max(0.000_001) {
                        return (latency, true);
                    }
                    if draw
                        < hit
                            + (effect.filtered_reads + effect.waiting_reads)
                                / part.state_reads[class].max(0.000_001)
                    {
                        latency += effect.wait_ms;
                        let success = part.cache_origin_available && latency <= timeout;
                        self.quality_fill(node, class);
                        return (latency.min(timeout), success);
                    }
                } else if board_check::text(
                    &self.input.board.parts[node].props,
                    "writePolicy",
                    "aside",
                ) == "back"
                {
                    return (latency, true);
                }
            }
            if !read
                && (!part.queues.is_empty()
                    || part.log.is_some()
                    || self
                        .sagas
                        .as_ref()
                        .is_some_and(|adapter| adapter.controls(node, class))
                    || self
                        .schedulers
                        .as_ref()
                        .is_some_and(|adapter| adapter.controls(node, class)))
            {
                return (latency, true);
            }
            let outgoing = &self.outgoing[node];
            if outgoing.is_empty() {
                // A terminal cache can be a session/key-value store. A missing
                // key is a valid empty response, not a failed network request.
                return (latency, part.model.kind != BehaviourKind::Client);
            }
            let mut draw = part.routing_rng.uniform();
            let mut selected = None;
            let fallbacks = self.serving.fallbacks(node);
            for edge in outgoing {
                if !fallbacks.is_empty() && fallbacks.contains(&self.links[*edge].model.to) {
                    continue;
                }
                draw -= self.links[*edge].route_weight[class];
                if draw < 0.0 {
                    selected = Some(*edge);
                    break;
                }
            }
            let Some(edge) = selected else {
                return (latency.max(1.0), false);
            };
            spill = (!fallbacks.is_empty()).then_some((node, 0));
            if self.client.enabled() {
                latency += self.client.on_miss(
                    node,
                    class,
                    self.input.level.traffic.classes[class].resp_bytes,
                );
            }
            if self.serving.enabled() {
                self.serving
                    .on_link(class, self.links[edge].model.protocol.id);
            }
            if part.model.kind == BehaviourKind::Lb {
                let lost = outgoing
                    .iter()
                    .filter(|edge| {
                        let backend = self.links[**edge].model.to;
                        self.parts[backend].unavailable_until() > now
                            && !board_check::flag(
                                &self.input.board.parts[backend].props,
                                "stateless",
                                true,
                            )
                            && board_check::text(
                                &self.input.board.parts[backend].props,
                                "sessionStore",
                                "local",
                            ) == "local"
                    })
                    .count();
                if lost > 0
                    && self.parts[node].routing_rng.uniform() < lost as f64 / outgoing.len() as f64
                {
                    return (latency.max(1.0), false);
                }
                if self.sessions.enabled() {
                    let position = outgoing
                        .iter()
                        .position(|other| *other == edge)
                        .unwrap_or(0);
                    let away =
                        self.sessions
                            .lost_share(node, class, position, self.links[edge].model.to);
                    if away > 0.0 && self.parts[node].routing_rng.uniform() < away {
                        return (latency.max(1.0), false);
                    }
                }
            }
            if !read && self.access.blocks_writes(edge) {
                // A read grant: the data part rejects this write.
                return (latency.max(1.0), false);
            }
            if self.lake.blocks(
                self.parts[node].model.kind,
                self.parts[self.links[edge].model.to].model.kind,
                class,
            ) {
                return (latency.max(1.0), false);
            }
            let link = &mut self.links[edge];
            timeout = timeout.min(latency + self.input.board.connections[edge].timeout_ms);
            if link.model.cut || link.rng.uniform() < link.drop {
                return (latency.max(1.0), false);
            }
            let rtt = link.model.class_latency_ms[class];
            let before_link = latency;
            let mut network_cause = "networkLatency";
            latency += rtt * (1.0 + link.model.protocol.ack_round_trips as f64)
                + link.rng.exponential(link.wait_ms);
            if self.hosting.enabled() {
                latency += self.hosting.link_ms(node, link.model.to);
            }
            latency +=
                link.model.bytes[class] * 8.0 / (link.model.bandwidth_mbps * 1000.0).max(0.000_001);
            if link.rng.uniform() < link.model.connection_ratio(link.rates.iter().sum()) {
                latency += rtt * link.model.handshake_rtt;
                if link.model.handshake_rtt > 0.0 {
                    network_cause = "handshake";
                }
            }
            let packets = libm::ceil(link.model.bytes[class] / 1460.0).max(1.0);
            let packet_loss = 1.0 - libm::pow(1.0 - link.model.loss, packets);
            if link.rng.uniform() < packet_loss {
                if matches!(
                    link.model.protocol.transport,
                    cogore_content::Transport::Udp | cogore_content::Transport::UdpSrtp
                ) {
                    return (latency, false);
                }
                network_cause = "lossRecovery";
                latency += rtt
                    * if link.model.protocol.head_of_line {
                        2.0
                    } else {
                        1.0
                    };
            }
            if self
                .sample_latency_cause
                .is_none_or(|cause| latency - before_link > cause.value)
            {
                self.sample_latency_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[link.model.to],
                    connection: Some(self.link_layout[edge]),
                    metric: network_cause,
                    value: latency - before_link,
                    threshold: 0.0,
                    queue: link.queue,
                });
            }
            if latency > timeout {
                return (timeout, false);
            }
            node = link.model.to;
        }
        (timeout, false)
    }

    /// A cache hit returns an answer that an earlier fill made. For quality
    /// only, record the stages of the fill path: the heaviest route from the
    /// cache, with no random draw.
    fn quality_fill(&mut self, start: usize, class: usize) {
        if !self.quality.enabled() || !self.quality.labeled(class) {
            return;
        }
        let mut node = start;
        for _ in 0..self.parts.len() {
            let Some(edge) = self.outgoing[node].iter().copied().max_by(|a, b| {
                self.links[*a].route_weight[class]
                    .total_cmp(&self.links[*b].route_weight[class])
                    .then(b.cmp(a))
            }) else {
                break;
            };
            let next = self.links[edge].model.to;
            if self.parts[next].model.kind == BehaviourKind::Client {
                break;
            }
            self.quality.visit(next);
            node = next;
        }
    }

    fn apply_event(&mut self, event: &Event, now: f64) -> Result<(), SimError> {
        match event {
            Event::Fail {
                part,
                zone,
                duration,
                ..
            } => {
                let selected = part
                    .as_deref()
                    .filter(|name| name.contains(':'))
                    .map(|name| self.select_parts(name));
                let named = |engine: &Self, index: usize| match &selected {
                    Some(list) => list.contains(&index),
                    None => part.as_deref() == Some(engine.input.board.parts[index].id.as_str()),
                };
                for i in 0..self.parts.len() {
                    if named(self, i) || zone.as_ref().is_some_and(|id| self.part_in_zone(i, id)) {
                        let until = now + duration.unwrap_or(f64::MAX / 4.0);
                        let state = &mut self.parts[i];
                        if zone.is_none()
                            && state.base_replicas > 1.0
                            && let Some(replication) = &mut state.replication
                        {
                            if let Some(primary) = replication.primary_index() {
                                state.replica_recoveries[primary] = until;
                                replication.fail_primary(now)?;
                            }
                            continue;
                        }
                        state.failed_until = until;
                        if let Some(cache) = &mut state.cache {
                            cache.fail();
                        }
                    }
                }
                for source in 0..self.parts.len() {
                    if let Some(edge) = self.parts[source].replay_link {
                        let target = self.links[edge].model.to;
                        if named(self, target)
                            || zone
                                .as_ref()
                                .is_some_and(|id| self.part_in_zone(target, id))
                        {
                            self.parts[source].replay.as_mut().unwrap().restart(now)?;
                            self.links[edge].backup_active = false;
                        }
                    }
                }
            }
            Event::Delete {
                part,
                class,
                fraction,
                ..
            } => {
                self.delete_dataset(part, class, *fraction, now)?;
            }
            Event::Recover { part, zone, .. } => {
                let selected = part
                    .as_deref()
                    .filter(|name| name.contains(':'))
                    .map(|name| self.select_parts(name));
                for i in 0..self.parts.len() {
                    let named = match &selected {
                        Some(list) => list.contains(&i),
                        None => part.as_deref() == Some(self.input.board.parts[i].id.as_str()),
                    };
                    if named || zone.as_ref().is_some_and(|id| self.part_in_zone(i, id)) {
                        self.parts[i].failed_until = 0.0;
                        if let Some(cache) = &mut self.parts[i].cache {
                            cache.recover();
                        }
                        let state = &mut self.parts[i];
                        if let Some(replication) = &mut state.replication {
                            for (replica, until) in state.replica_recoveries.iter_mut().enumerate()
                            {
                                replication.recover_replica(replica)?;
                                *until = 0.0;
                            }
                        }
                    }
                }
            }
            Event::Slow {
                part,
                factor,
                duration,
                ..
            } => {
                if part.contains(':') {
                    for i in self.select_parts(part) {
                        self.parts[i].slow = *factor;
                        self.parts[i].slow_until = now + duration;
                    }
                } else if let Some(i) = self
                    .input
                    .board
                    .parts
                    .iter()
                    .position(|item| &item.id == part)
                {
                    self.parts[i].slow = *factor;
                    self.parts[i].slow_until = now + duration;
                }
            }
            Event::GcPause { part, ms, .. } => {
                if part.contains(':') {
                    for i in self.select_parts(part) {
                        self.parts[i].failed_until = now + ms / 1000.0;
                    }
                } else if let Some(i) = self
                    .input
                    .board
                    .parts
                    .iter()
                    .position(|item| &item.id == part)
                {
                    self.parts[i].failed_until = now + ms / 1000.0;
                }
            }
            Event::Spike {
                class,
                factor,
                duration,
                ..
            } => {
                for (i, item) in self.input.level.traffic.classes.iter().enumerate() {
                    if &item.id == class || class == "*" {
                        self.spike_factor[i] = *factor;
                        self.spike_until[i] = now + duration;
                    }
                }
            }
            Event::LinkLatency {
                connection,
                ms,
                duration,
                ..
            } => {
                let Some(index) = self
                    .input
                    .board
                    .connections
                    .iter()
                    .position(|link| &link.id == connection)
                else {
                    // With requireEventTargets the board check already names
                    // the missing link, so the run reports that limit.
                    if self.input.level.limits.require_event_targets {
                        return Ok(());
                    }
                    return Err(SimError::Invalid(
                        "Latency event link does not exist at this tick".into(),
                    ));
                };
                self.links[index]
                    .latency_effects
                    .push((now + duration.unwrap_or(f64::MAX / 4.0), *ms));
            }
            Event::Cut {
                connection,
                duration,
                ..
            } => {
                if let Some(i) = self
                    .input
                    .board
                    .connections
                    .iter()
                    .position(|item| &item.id == connection)
                {
                    self.links[i].model.cut = true;
                    self.links[i].cut_until = now + duration.unwrap_or(f64::MAX / 4.0);
                }
            }
            Event::Heal { connection, .. } => {
                if let Some(i) = self
                    .input
                    .board
                    .connections
                    .iter()
                    .position(|item| &item.id == connection)
                {
                    self.links[i].model.cut = false;
                    self.links[i].cut_until = 0.0;
                }
            }
            Event::Partition { a, b, duration, .. } => {
                if let Some(adapter) = &mut self.schedulers {
                    adapter.partition(a, b, now + duration);
                }
                if self.ids.enabled() {
                    let side = |name: &str| -> Vec<bool> {
                        (0..self.parts.len())
                            .map(|index| {
                                self.input.board.parts[index].id == name
                                    || self.part_in_zone(index, name)
                            })
                            .collect()
                    };
                    let (first, second) = (side(a), side(b));
                    self.ids.partition(now, now + duration, first, second);
                }
                for (index, part) in self.input.board.parts.iter().enumerate() {
                    if (&part.id == a || &part.id == b)
                        && self.parts[index].base_replicas > 1.0
                        && let Some(replication) = &mut self.parts[index].replication
                    {
                        replication.partition(1)?;
                        self.parts[index].partition_until = now + duration;
                    }
                }
                for i in 0..self.links.len() {
                    let link = &self.links[i].model;
                    let a_from = self.input.board.parts[link.from].id == *a
                        || self.part_in_zone(link.from, a);
                    let b_to =
                        self.input.board.parts[link.to].id == *b || self.part_in_zone(link.to, b);
                    let b_from = self.input.board.parts[link.from].id == *b
                        || self.part_in_zone(link.from, b);
                    let a_to =
                        self.input.board.parts[link.to].id == *a || self.part_in_zone(link.to, a);
                    if a_from && b_to || b_from && a_to {
                        self.links[i].model.cut = true;
                        self.links[i].cut_until = now + duration;
                    }
                }
            }
            Event::RegionOutage {
                region, duration, ..
            } => {
                for i in 0..self.parts.len() {
                    if board_check::text(&self.input.board.parts[i].props, "region", "eu-central")
                        == region.as_str()
                    {
                        self.parts[i].failed_until = now + duration.unwrap_or(f64::MAX / 4.0);
                    }
                }
            }
            Event::NoisyNeighbor {
                host,
                factor,
                duration,
                ..
            } => {
                for i in 0..self.parts.len() {
                    if self.part_in_zone(i, host)
                        && host_index(&self.input.board, &self.input.board.parts[i]).is_some_and(
                            |host| {
                                board_check::text(
                                    &self.input.board.zones[host].props,
                                    "cpuClass",
                                    "shared",
                                ) != "dedicated"
                            },
                        )
                    {
                        self.parts[i].cpu_factor =
                            self.parts[i].base_cpu_factor * (1.0 - factor).clamp(0.0, 1.0);
                        self.parts[i].steal_until = now + duration;
                    }
                }
            }
            Event::Loss {
                connection,
                p,
                duration,
                ..
            } => {
                if let Some(i) = self
                    .input
                    .board
                    .connections
                    .iter()
                    .position(|link| &link.id == connection)
                {
                    self.links[i].model.loss = *p;
                    self.links[i].loss_until = now + duration;
                }
            }
            Event::HotKey {
                class,
                share,
                duration,
                ..
            } => {
                for part in &mut self.parts {
                    if let Some(cache) = &mut part.cache {
                        for (index, traffic) in self.input.level.traffic.classes.iter().enumerate()
                        {
                            if class == "*" || *class == traffic.id {
                                cache.hot_key(index, *share)?;
                                cache.expire(index)?;
                                part.hot_until[index] = now + duration;
                                part.hot_share[index] = *share;
                            }
                        }
                    }
                }
            }
            Event::ClockSkew { part, ms, .. } => {
                if let Some(index) = self
                    .input
                    .board
                    .parts
                    .iter()
                    .position(|item| item.id == *part)
                {
                    if let Some(cache) = &mut self.parts[index].cache {
                        cache.clock_skew(*ms)?;
                    }
                    if let Some(replication) = &mut self.parts[index].replication {
                        replication.clock_skew(replication.primary_index().unwrap_or(0), *ms)?;
                    }
                }
            }
            Event::DataLoss { part, .. } => {
                if let Some(index) = self
                    .input
                    .board
                    .parts
                    .iter()
                    .position(|item| item.id == *part)
                {
                    let state = self.parts[index].backup.as_mut().ok_or_else(|| {
                        SimError::Invalid(
                            "Data loss requires a fixed database dataset size.".into(),
                        )
                    })?;
                    let lost = state.data_loss(now)?;
                    let rpo = state.rpo_s();
                    if self.first_cause.is_none()
                        && let Some(bound) = self
                            .input
                            .level
                            .targets
                            .iter()
                            .find(|target| target.metric == Metric::Rpo)
                            .and_then(|target| target.max)
                        && rpo > bound
                    {
                        self.first_cause = Some(RootCause {
                            tick: self.tick,
                            part: self.part_layout[index],
                            connection: None,
                            metric: "rpo",
                            value: rpo,
                            threshold: bound,
                            queue: 0.0,
                        });
                    }
                    let bytes_per_write = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .map(|class| class.req_bytes as f64)
                        .fold(1.0, f64::max);
                    self.correctness.lost_writes += lost / bytes_per_write;
                    if let Some(edge) = self.parts[index].backup_link {
                        self.links[edge].backup_active = false;
                    }
                }
            }
            Event::Deploy { .. } | Event::ConfigChange { .. } if !crate::ext::ON => {
                return Err(crate::ext::needed());
            }
            Event::Deploy { .. } => self.start_change(event, now)?,
            Event::PriceChange { .. } => {
                return Err(SimError::Unsupported("event \"price_change\"".into()));
            }
            Event::ConfigChange { .. } => self.start_change(event, now)?,
            Event::Corrupt { part, share, .. } => {
                for index in self.select_parts(part) {
                    self.integrity.corrupt(index, *share);
                }
            }
            Event::Compromise { part, rate, .. } => {
                for index in self.select_parts(part) {
                    self.access.compromise(index, now, *rate);
                }
            }
        }
        Ok(())
    }

    fn part_in_zone(&self, part: usize, zone: &str) -> bool {
        let mut parent = self.input.board.parts[part].parent.as_deref();
        for _ in 0..self.input.board.zones.len() {
            if parent == Some(zone) {
                return true;
            }
            parent = self
                .input
                .board
                .zones
                .iter()
                .find(|item| Some(item.id.as_str()) == parent)
                .and_then(|item| item.parent.as_deref());
        }
        false
    }

    fn class_value(&self, index: usize, metric: Metric, aggregate: bool) -> f64 {
        let class = &self.classes[index];
        let frame = &self.frame.classes[index];
        match metric {
            Metric::P50 => {
                if aggregate {
                    class.histogram.percentile(0.5)
                } else {
                    frame.p50_ms
                }
            }
            Metric::P99 => {
                if aggregate {
                    class.histogram.percentile(0.99)
                } else {
                    frame.p99_ms
                }
            }
            Metric::ErrorRate => {
                if aggregate {
                    class.errors / class.requests.max(1.0)
                } else {
                    frame.error_rate
                }
            }
            Metric::Throughput => {
                if aggregate {
                    class.served
                        / (self.tick as f64 * self.input.level.time.tick_seconds).max(0.000_001)
                } else {
                    frame.served_rate
                }
            }
            Metric::Availability => {
                if aggregate {
                    1.0 - class.errors / class.requests.max(1.0)
                } else {
                    1.0 - frame.error_rate
                }
            }
            Metric::SloTime => {
                class.green_ticks as f64 / (self.tick + u32::from(!aggregate)).max(1) as f64
            }
            Metric::Durability => {
                (1.0 - self.correctness.lost_writes / class.requests.max(1.0)).clamp(0.0, 1.0)
            }
            Metric::HitRatio => {
                if aggregate {
                    class.cache_hits / class.served_reads.max(0.000_001)
                } else {
                    class.tick_cache_hits / class.tick_served_reads.max(0.000_001)
                }
            }
            Metric::DataMismatches => class.data_mismatches,
            Metric::Freshness => self
                .parts
                .iter()
                .map(|part| {
                    if aggregate {
                        part.freshness_peak[index]
                    } else if part.derived_mapped[index] {
                        part.derived_freshness[index]
                    } else {
                        part.cache_effects
                            .get(index)
                            .map_or(0.0, |effect| effect.stale_age_ms)
                            .max(
                                part.replication_effects
                                    .get(index)
                                    .filter(|effect| effect.stale_reads > 0.0)
                                    .map_or(0.0, |effect| effect.lag_s * 1000.0),
                            )
                            .max(part.index_lag_s * 1000.0)
                    }
                })
                .fold(0.0, f64::max),
            Metric::ReplicaLag => self
                .parts
                .iter()
                .map(|part| {
                    if aggregate {
                        part.replica_lag_peak[index]
                    } else {
                        part.replication_effects
                            .get(index)
                            .map_or(0.0, |effect| effect.lag_s)
                    }
                })
                .fold(0.0, f64::max),
            _ => 0.0,
        }
    }

    fn metric(&self, metric: Metric, class: Option<&str>, aggregate: bool) -> f64 {
        if crate::quality::is_quality(metric) {
            let now =
                (self.tick + u32::from(!aggregate)) as f64 * self.input.level.time.tick_seconds;
            let index = match class {
                Some("*") => None,
                name => {
                    let wanted = name.unwrap_or(&self.input.level.traffic.primary_class);
                    let Some(index) = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == wanted)
                    else {
                        return 0.0;
                    };
                    Some(index)
                }
            };
            if metric == Metric::DetectionTime && self.monitoring.has_incidents(index) {
                let quality = if self.quality.enabled()
                    && index.is_none_or(|class| self.quality.labeled(class))
                {
                    self.quality.metric(metric, index, aggregate, now)
                } else {
                    0.0
                };
                return quality.max(self.monitoring.detection_time(index, now));
            }
            return self.quality.metric(metric, index, aggregate, now);
        }
        if crate::llm::is_serving(metric) {
            let index = match class {
                Some("*") => None,
                name => {
                    let wanted = name.unwrap_or(&self.input.level.traffic.primary_class);
                    let Some(index) = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == wanted)
                    else {
                        return 0.0;
                    };
                    Some(index)
                }
            };
            return self.serving.metric(metric, index, aggregate);
        }
        if crate::client::is_client(metric) {
            let index = match class {
                None | Some("*") => None,
                Some(wanted) => {
                    let Some(index) = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == wanted)
                    else {
                        return 0.0;
                    };
                    Some(index)
                }
            };
            return self.client.metric(metric, index);
        }
        if crate::chain::is_chain(metric) {
            let index = match class {
                None | Some("*") => None,
                Some(wanted) => {
                    let Some(index) = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == wanted)
                    else {
                        return 0.0;
                    };
                    Some(index)
                }
            };
            return self.chain.metric(metric, index);
        }
        match metric {
            Metric::DuplicateIds => return self.ids.duplicate_ids(),
            Metric::IdDisorder => return self.ids.disorder_ms(),
            Metric::ClaimDuplicates => return self.ids.claim_duplicates(),
            Metric::UnauthenticatedCalls => return self.access.unauthenticated_calls(),
            Metric::CompromisedRows => return self.access.compromised_rows(),
            _ => {}
        }
        if matches!(
            metric,
            Metric::BlockRate | Metric::CorruptedReads | Metric::TopKError
        ) {
            let index = match class {
                None | Some("*") => None,
                Some(wanted) => {
                    let Some(index) = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == wanted)
                    else {
                        return 0.0;
                    };
                    Some(index)
                }
            };
            return match metric {
                Metric::BlockRate => self
                    .bots
                    .block_rate(index, |class| self.classes[class].requests),
                Metric::TopKError => self.lake.top_k_error(index),
                _ => self.integrity.corrupted_reads(index),
            };
        }
        if crate::monitoring::is_monitoring(metric) {
            let index = match class {
                None | Some("*") => None,
                Some(wanted) => {
                    let Some(index) = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == wanted)
                    else {
                        return 0.0;
                    };
                    Some(index)
                }
            };
            return self.monitoring.pages(index, metric == Metric::FalsePages);
        }
        if aggregate
            && let Some(index) = [
                Metric::CpuUtilization,
                Metric::RamGb,
                Metric::DiskGb,
                Metric::BandwidthMbps,
            ]
            .iter()
            .position(|value| *value == metric)
        {
            return self.resource_peaks[index];
        }
        match metric {
            Metric::RemappedKeys => {
                return self
                    .key_placement
                    .as_ref()
                    .expect("The remap target requires checked key ownership.")
                    .fraction(&self.input, class);
            }
            Metric::Cost => return self.check.cost_usd_month,
            Metric::ChangeExposure => return self.rollout.exposure(),
            Metric::ForbiddenReach => {
                let wanted = class.filter(|id| *id != "*").map(|id| {
                    self.input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == id)
                });
                return match wanted {
                    None => self.destinations.reached(None),
                    Some(None) => 0.0,
                    Some(Some(index)) => self.destinations.reached(Some(index)),
                };
            }
            Metric::DeadLetters => {
                let wanted = class.filter(|id| *id != "*").map(|id| {
                    self.input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .position(|class| class.id == id)
                });
                return match wanted {
                    None => self.parts.iter().map(|part| part.dead_letters).sum(),
                    Some(None) => 0.0,
                    Some(Some(index)) => self
                        .parts
                        .iter()
                        .filter_map(|part| part.queues.get(index))
                        .map(|queue| queue.dead_letters)
                        .sum(),
                };
            }
            Metric::RollbackTime => {
                return self.rollout.rollback_time(
                    (self.tick + u32::from(!aggregate)) as f64 * self.input.level.time.tick_seconds,
                );
            }
            Metric::Parts => {
                return board_check::player_parts(&self.input.level, &self.input.board) as f64;
            }
            Metric::Edits => return self.input.options.edits.unwrap_or(0) as f64,
            Metric::LostWrites => {
                return self.correctness.lost_writes
                    + self
                        .named_delivery
                        .as_ref()
                        .map_or(0.0, named_delivery::Adapter::lost);
            }
            Metric::SecurityScore => {
                return if self.external_attempts > 0.0 {
                    self.signed_attempts / self.external_attempts
                } else {
                    0.0
                };
            }
            Metric::CompletionTime => {
                let now =
                    (self.tick + u32::from(!aggregate)) as f64 * self.input.level.time.tick_seconds;
                let queue_time = self
                    .parts
                    .iter()
                    .flat_map(|part| part.queues.iter().enumerate())
                    .filter(|(index, _)| {
                        class.is_none_or(|id| {
                            id == "*" || self.input.level.traffic.classes[*index].id == id
                        })
                    })
                    .map(|(_, state)| state.completion_time(now))
                    .fold(0.0, f64::max);
                return queue_time
                    .max(
                        self.named_delivery
                            .as_ref()
                            .map_or(0.0, |adapter| adapter.completion(class, &self.input, now)),
                    )
                    .max(
                        self.sagas
                            .as_ref()
                            .map_or(0.0, |adapter| adapter.completion(class, &self.input, now)),
                    )
                    .max(
                        self.schedulers
                            .as_ref()
                            .map_or(0.0, |adapter| adapter.completion(class, &self.input, now)),
                    );
            }
            Metric::QueueLag => {
                return self
                    .parts
                    .iter()
                    .flat_map(|part| part.queue_lag_peak.iter().enumerate())
                    .filter(|(index, _)| {
                        class.is_none_or(|id| {
                            id == "*" || self.input.level.traffic.classes[*index].id == id
                        })
                    })
                    .map(|(_, age)| *age)
                    .fold(0.0, f64::max);
            }
            Metric::StaleReads => return self.correctness.stale_reads,
            Metric::ReadYourWritesViolations => {
                return self.correctness.read_your_writes_violations;
            }
            Metric::Duplicates => return self.correctness.duplicates,
            Metric::DoubleSpends => return self.correctness.double_spends,
            Metric::DoubleBookings => return self.correctness.double_bookings,
            Metric::OutOfOrder => return self.correctness.out_of_order,
            Metric::LateEventsDropped => return self.correctness.late_events_dropped,
            Metric::SplitBrainWrites => return self.correctness.split_brain_writes,
            Metric::CpuUtilization => {
                return self
                    .parts
                    .iter()
                    .map(|part| part.utilization)
                    .fold(0.0, f64::max);
            }
            Metric::RamGb => return self.parts.iter().map(|part| part.ram / 1000.0).sum(),
            Metric::DiskGb => return self.parts.iter().map(|part| part.disk_gb).sum(),
            Metric::BandwidthMbps => {
                return self
                    .links
                    .iter()
                    .map(|link| {
                        link.rates
                            .iter()
                            .zip(&link.model.bytes)
                            .map(|(rate, bytes)| rate * bytes * 8e-6)
                            .sum::<f64>()
                    })
                    .sum::<f64>()
                    + self
                        .parts
                        .iter()
                        .map(|part| part.delivery_egress_mbps + part.quorum_wire_mbps)
                        .sum::<f64>();
            }
            Metric::OriginEgressGb => {
                return self
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(index, part)| {
                        self.outgoing[*index].is_empty()
                            && !matches!(
                                part.model.kind,
                                BehaviourKind::Client | BehaviourKind::Cache | BehaviourKind::Cdn
                            )
                    })
                    .map(|(_, part)| part.usage.response_bytes / 1e9)
                    .sum();
            }
            Metric::ReplayTime => {
                return self
                    .parts
                    .iter()
                    .filter_map(|part| part.replay.as_ref())
                    .map(|state| {
                        state.replay_time_s(
                            (self.tick + u32::from(!aggregate)) as f64
                                * self.input.level.time.tick_seconds,
                        )
                    })
                    .fold(0.0, f64::max);
            }
            Metric::Rpo => {
                return self
                    .parts
                    .iter()
                    .filter_map(|part| part.backup.as_ref())
                    .map(crate::backup::BackupState::rpo_s)
                    .fold(0.0, f64::max);
            }
            Metric::Rto => {
                return self
                    .parts
                    .iter()
                    .filter_map(|part| part.backup.as_ref())
                    .map(|state| {
                        state.rto_s(
                            (self.tick + u32::from(!aggregate)) as f64
                                * self.input.level.time.tick_seconds,
                        )
                    })
                    .fold(0.0, f64::max);
            }
            _ => {}
        }
        if class == Some("*") {
            if metric == Metric::HitRatio {
                let (hits, reads) = self
                    .classes
                    .iter()
                    .fold((0.0, 0.0), |(hits, reads), class| {
                        if aggregate {
                            (hits + class.cache_hits, reads + class.served_reads)
                        } else {
                            (
                                hits + class.tick_cache_hits,
                                reads + class.tick_served_reads,
                            )
                        }
                    });
                return hits / reads.max(0.000_001);
            }
            if matches!(metric, Metric::Throughput | Metric::DataMismatches) {
                return (0..self.classes.len())
                    .map(|index| self.class_value(index, metric, aggregate))
                    .sum();
            }
            if matches!(
                metric,
                Metric::Availability | Metric::Durability | Metric::SloTime
            ) {
                return (0..self.classes.len())
                    .map(|index| self.class_value(index, metric, aggregate))
                    .fold(1.0, f64::min);
            }
            return (0..self.classes.len())
                .map(|index| self.class_value(index, metric, aggregate))
                .fold(0.0, f64::max);
        }
        let wanted = class.unwrap_or(&self.input.level.traffic.primary_class);
        self.input
            .level
            .traffic
            .classes
            .iter()
            .position(|class| class.id == wanted)
            .map_or(0.0, |index| self.class_value(index, metric, aggregate))
    }

    fn bills_transfer(&self) -> bool {
        self.input
            .level
            .limits
            .billed_items
            .iter()
            .any(|item| item == "transfer.overage")
    }

    fn invoice(&self) -> Vec<crate::report::CostLine> {
        let mut lines = board_check::invoice_for(
            &self.input.board,
            &self.data,
            &self.input.level.limits.billed_items,
            &self.input.level.traffic.classes,
        );
        for line in &mut lines {
            if let Some(index) = self
                .input
                .board
                .parts
                .iter()
                .position(|part| line.part_id.as_deref() == Some(&part.id))
            {
                let part = &self.parts[index];
                if part.scaler.replica_seconds > 0.0 {
                    let scale = part.scaler.replica_seconds
                        / ((self.tick as f64 * self.input.level.time.tick_seconds).max(0.001)
                            * part.base_replicas);
                    line.quantity *= scale;
                    line.cost_usd_month *= scale;
                }
            }
        }
        for (index, part) in self.parts.iter().enumerate() {
            for (item, quantity, unit) in crate::billing::quantities(
                crate::billing::billed_kind(part.model.kind, &self.input.board.parts[index]),
                &part.usage,
                self.tick as f64 * self.input.level.time.tick_seconds,
            ) {
                if !item.is_empty() {
                    lines.push(crate::billing::line(
                        &self.data.prices,
                        item,
                        &self.input.board.parts[index].id,
                        quantity,
                        unit,
                    ));
                }
            }
        }
        if self.serving.enabled() {
            lines.extend(self.serving.lines(
                &self.input.board,
                &self.data,
                self.tick as f64 * self.input.level.time.tick_seconds,
            ));
        }
        if self.hosting.enabled() && self.bills_transfer() {
            lines.extend(self.hosting.lines(
                &self.input.board,
                &self.data,
                |part| self.parts[part].usage.response_bytes,
                self.tick as f64 * self.input.level.time.tick_seconds,
            ));
        }
        lines.sort_by(|a, b| a.part_id.cmp(&b.part_id).then(a.item.cmp(&b.item)));
        lines
    }

    pub fn output(&self) -> SimOutput {
        if !self.retain_frames && self.input.options.timeline {
            // Native callers still receive a full, exact output. The browser
            // summary host has no export that can reach this costly path.
            let mut input = self.input.clone();
            input.board.clone_from(&self.initial_board);
            let mut full = Engine::new(&input, Arc::clone(&self.data))
                .expect("an existing run has a valid initial input");
            for event in &self.injected_events {
                full.queue_event(event.clone());
            }
            for _ in 0..self.tick {
                full.step(1)
                    .expect("an existing run has valid completed ticks");
            }
            return full.output_internal(true);
        }
        self.output_internal(true)
    }

    pub fn summary(&self) -> crate::SimOutputSummary {
        let frame_count = if self.input.options.timeline {
            self.tick.div_ceil(self.frame_stride)
        } else {
            0
        };
        let output = self.output_internal(false);
        let mut summary = output.into_summary();
        summary.timeline.frame_count = frame_count;
        summary.final_frame = (self.tick > 0).then(|| self.frame.clone());
        summary
    }

    fn output_internal(&self, full: bool) -> SimOutput {
        let classes: Vec<_> = self
            .classes
            .iter()
            .enumerate()
            .map(|(index, class)| ClassReport {
                id: self.input.level.traffic.classes[index].id.clone(),
                requests: round(class.requests),
                served: round(class.served),
                errors: round(class.errors),
                retries: round(class.retries),
                dropped: round(class.dropped),
                throughput: round(self.class_value(index, Metric::Throughput, true)),
                error_rate: round(self.class_value(index, Metric::ErrorRate, true)),
                availability: round(self.class_value(index, Metric::Availability, true)),
                p50_ms: round(class.histogram.percentile(0.5)),
                p95_ms: round(class.histogram.percentile(0.95)),
                p99_ms: round(class.histogram.percentile(0.99)),
                freshness_ms: round(self.class_value(index, Metric::Freshness, true)),
                durability: round(self.class_value(index, Metric::Durability, true)),
            })
            .collect();
        let targets: Vec<_> = self
            .input
            .level
            .targets
            .iter()
            .enumerate()
            .map(|(index, target)| {
                let measured = round(self.metric(target.metric, target.class.as_deref(), true));
                TargetResult {
                    metric: target.metric,
                    class: target.class.clone(),
                    measured,
                    min: target.min,
                    max: target.max,
                    pass: passes(measured, target.min, target.max),
                    first_failed_tick: self.first_failed[index],
                }
            })
            .collect();
        let mut limits = self.check.limits.clone();
        if crate::ext::isolation(&self.input.level) {
            let part_ids: Vec<_> = self
                .timeline_parts
                .iter()
                .zip(&self.isolation_seen)
                .filter(|(_, mask)| isolation::failed(**mask))
                .map(|(id, _)| id.clone())
                .collect();
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: part_ids.is_empty(),
                measured: Some(part_ids.len() as f64),
                maximum: Some(0.0),
                part_ids,
                text_key: "sim.limit.workerIsolation".into(),
            });
        }
        for limit in &mut limits {
            if limit.kind == LimitKind::Budget {
                limit.measured = Some(self.check.cost_usd_month);
                limit.pass = limit
                    .maximum
                    .is_none_or(|maximum| self.check.cost_usd_month <= maximum + 1e-6);
            }
        }
        if let Some(survive) = crate::ext::survive(&self.input.level) {
            let fraction = self.metric(Metric::SloTime, Some("*"), true);
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: fraction >= survive.required_slo_fraction,
                measured: Some(fraction),
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.surviveSlo".into(),
            });
        }
        if self
            .input
            .level
            .targets
            .iter()
            .any(|target| matches!(target.metric, Metric::Rpo | Metric::Rto))
        {
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: self.parts.iter().any(|part| {
                    part.backup
                        .as_ref()
                        .is_some_and(crate::backup::BackupState::recovery_complete)
                }) && self.parts.iter().all(|part| {
                    !part
                        .backup
                        .as_ref()
                        .is_some_and(crate::backup::BackupState::recovering)
                }),
                measured: None,
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.restoreComplete".into(),
            });
        }
        if self
            .input
            .level
            .targets
            .iter()
            .any(|target| target.metric == Metric::ReplayTime)
        {
            let states: Vec<_> = self
                .parts
                .iter()
                .filter_map(|part| part.replay.as_ref())
                .collect();
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: !states.is_empty() && states.iter().all(|state| state.complete()),
                measured: None,
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.replayComplete".into(),
            });
        }
        if self
            .input
            .level
            .targets
            .iter()
            .any(|target| target.metric == Metric::CompletionTime)
        {
            let admitted: f64 = self
                .parts
                .iter()
                .flat_map(|part| &part.queues)
                .map(|state| state.admitted)
                .sum::<f64>()
                + self
                    .named_delivery
                    .as_ref()
                    .map_or(0.0, named_delivery::Adapter::required)
                + self.sagas.as_ref().map_or(0.0, |adapter| {
                    (0..self.classes.len())
                        .map(|class| adapter.admitted(class))
                        .sum()
                })
                + self.schedulers.as_ref().map_or(0.0, |adapter| {
                    (0..self.classes.len())
                        .map(|class| adapter.admitted(class))
                        .sum()
                });
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: admitted > 0.0
                    && self
                        .parts
                        .iter()
                        .flat_map(|part| &part.queues)
                        .all(|state| state.complete()),
                measured: None,
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.deliveryComplete".into(),
            });
        }
        if self
            .input
            .level
            .traffic
            .classes
            .iter()
            .any(|class| !class.destinations.is_empty())
        {
            let adapter = self.named_delivery.as_ref();
            let all_classes = self
                .input
                .level
                .traffic
                .classes
                .iter()
                .enumerate()
                .filter(|(_, class)| !class.destinations.is_empty())
                .all(|(class, _)| adapter.is_some_and(|adapter| adapter.admitted(class) > 0.0));
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: all_classes && adapter.is_some_and(named_delivery::Adapter::complete),
                measured: adapter.map(named_delivery::Adapter::missing),
                maximum: Some(0.0),
                part_ids: adapter
                    .map_or_else(Vec::new, named_delivery::Adapter::missing_destinations),
                text_key: "sim.limit.namedDestinations".into(),
            });
        }
        if self
            .input
            .level
            .traffic
            .classes
            .iter()
            .any(|class| class.saga.is_some())
        {
            let adapter = self.sagas.as_ref();
            let admitted = self
                .input
                .level
                .traffic
                .classes
                .iter()
                .enumerate()
                .filter(|(_, class)| class.saga.is_some())
                .all(|(class, _)| adapter.is_some_and(|adapter| adapter.admitted(class) > 0.0));
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: admitted
                    && adapter.is_some_and(|adapter| {
                        adapter.complete() && adapter.valid_paths(&self.input)
                    }),
                measured: None,
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.sagaComplete".into(),
            });
        }
        if self.parts.iter().any(|part| part.log.is_some()) {
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: self
                    .parts
                    .iter()
                    .filter_map(|part| part.log.as_ref())
                    .all(crate::log_state::LogState::retention_valid),
                measured: None,
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.logRetention".into(),
            });
        }
        if let Some(adapter) = &self.schedulers {
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: adapter.valid_paths(),
                measured: None,
                maximum: None,
                part_ids: adapter.member_ids().to_vec(),
                text_key: "sim.limit.schedulerMembers".into(),
            });
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: adapter.complete(),
                measured: Some(adapter.pending()),
                maximum: Some(0.0),
                part_ids: adapter.member_ids().to_vec(),
                text_key: "sim.limit.schedulerComplete".into(),
            });
        }
        let early: f64 = self
            .parts
            .iter()
            .flat_map(|part| &part.queues)
            .map(|queue| queue.early)
            .sum::<f64>()
            + self
                .schedulers
                .as_ref()
                .map_or(0.0, scheduler_adapter::Adapter::early);
        if self.input.level.traffic.classes.iter().any(|class| {
            class
                .jobs
                .as_ref()
                .is_some_and(|jobs| jobs.delay_seconds > 0.0)
        }) {
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: early <= 1e-8,
                measured: Some(early),
                maximum: Some(0.0),
                part_ids: vec![],
                text_key: "sim.limit.noEarlyDelivery".into(),
            });
        }
        let initial: f64 = self
            .input
            .level
            .traffic
            .classes
            .iter()
            .filter_map(|class| class.jobs.as_ref())
            .map(|jobs| jobs.initial_count as f64)
            .sum();
        if initial > 0.0 {
            let admitted: f64 = self
                .parts
                .iter()
                .flat_map(|part| &part.queues)
                .map(|queue| queue.admitted)
                .sum::<f64>()
                + self
                    .named_delivery
                    .as_ref()
                    .map_or(0.0, named_delivery::Adapter::required)
                + self.sagas.as_ref().map_or(0.0, |adapter| {
                    (0..self.classes.len())
                        .map(|class| adapter.admitted(class))
                        .sum()
                })
                + self.schedulers.as_ref().map_or(0.0, |adapter| {
                    (0..self.classes.len())
                        .map(|class| adapter.admitted(class))
                        .sum()
                });
            limits.push(LimitResult {
                kind: LimitKind::BoardIntegrity,
                pass: self.input.level.traffic.classes.iter().enumerate().all(
                    |(class, traffic)| {
                        let required = traffic
                            .jobs
                            .as_ref()
                            .map_or(0.0, |jobs| jobs.initial_count as f64);
                        let actual: f64 = self
                            .parts
                            .iter()
                            .filter_map(|part| part.queues.get(class))
                            .map(|queue| queue.admitted)
                            .sum();
                        actual
                            + self
                                .named_delivery
                                .as_ref()
                                .map_or(0.0, |adapter| adapter.admitted(class))
                            + self
                                .sagas
                                .as_ref()
                                .map_or(0.0, |adapter| adapter.admitted(class))
                            + self
                                .schedulers
                                .as_ref()
                                .map_or(0.0, |adapter| adapter.admitted(class))
                            + 1e-8
                            >= required
                    },
                ),
                measured: Some(admitted),
                maximum: None,
                part_ids: vec![],
                text_key: "sim.limit.acceptedJobs".into(),
            });
        }
        let pass = self.check.valid
            && limits.iter().all(|limit| limit.pass)
            && self.tick == self.input.level.time.ticks
            && targets.iter().all(|target| target.pass);
        let mut report = TestReport {
            sim_version: crate::SIM_VERSION.into(),
            pass,
            targets,
            limits,
            cost_usd_month: round(self.check.cost_usd_month),
            invoice: self.invoice(),
            p50_ms: round(self.metric(Metric::P50, None, true)),
            p99_ms: round(self.metric(Metric::P99, None, true)),
            parts: board_check::player_parts(&self.input.level, &self.input.board),
            availability: round(self.metric(Metric::Availability, None, true)),
            correctness: self.correctness.clone(),
            classes,
            edits: self.input.options.edits,
            stars: u8::from(pass),
            composite_score: 0,
            bottleneck: None,
            ticks_completed: self.tick,
        };
        report.correctness.lost_writes += self
            .named_delivery
            .as_ref()
            .map_or(0.0, named_delivery::Adapter::lost);
        if let Some(par) = &self.input.par {
            if pass && report.cost_usd_month <= par.cost_usd_month + 1e-6 {
                report.stars = 2;
                let objective = &self.input.level.stars.third;
                let measured = self.metric(objective.metric, objective.class.as_deref(), true);
                let par_value = match objective.metric {
                    Metric::Cost => par.cost_usd_month,
                    Metric::Parts => par.parts as f64,
                    _ => par.p99_ms,
                };
                let bound = |value: &Option<ParBound>| {
                    value.as_ref().map(|value| match value {
                        ParBound::Number(value) => *value,
                        ParBound::Par(_) => par_value,
                    })
                };
                // Par is a rounded report value. Compare the rounded measure too,
                // so a board at its own par earns the star. A raw pass still counts.
                if passes(measured, bound(&objective.min), bound(&objective.max))
                    || passes(
                        round(measured),
                        bound(&objective.min),
                        bound(&objective.max),
                    )
                {
                    report.stars = 3;
                }
            }
            if pass {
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
                            + 0.2 * term(report.parts as f64, par.parts as f64)),
                ) as u16;
            }
        }
        if pass
            && let (Some(puzzle), Some(cogore_content::PlayerAnswer::Estimate { value, .. })) =
                (&self.input.level.estimate, &self.input.answer)
        {
            let error = (value - puzzle.answer).abs() / puzzle.answer.abs().max(1e-12);
            report.stars = if error <= puzzle.bands[0] + 1e-12 {
                3
            } else if error <= puzzle.bands[1] + 1e-12 {
                2
            } else {
                1
            };
        }
        if self.input.options.hint_tier >= 3 {
            report.stars = report.stars.min(2);
        }
        if self.input.options.sandbox {
            report.stars = 0;
            report.composite_score = 0;
        }
        let postmortem = self.postmortem(&report);
        if let Some(index) = report.targets.iter().position(|target| !target.pass) {
            report.bottleneck = Some(Bottleneck {
                target_index: index as u32,
                tick: report.targets[index]
                    .first_failed_tick
                    .unwrap_or(self.tick.saturating_sub(1)),
                chain: postmortem.clone(),
            });
        }
        let hash = crate::canonical_hash::hash(
            &self.input,
            &self.initial_board,
            &self.injected_events,
            &report,
        );
        SimOutput {
            report,
            timeline: Timeline {
                tick_seconds: self.input.level.time.tick_seconds,
                part_ids: self.timeline_parts.clone(),
                connection_ids: self.timeline_links.clone(),
                class_ids: self
                    .input
                    .level
                    .traffic
                    .classes
                    .iter()
                    .map(|class| class.id.clone())
                    .collect(),
                frames: if full && self.input.options.timeline {
                    self.frames[..self.tick.div_ceil(self.frame_stride) as usize].to_vec()
                } else {
                    vec![]
                },
                keyframe_ticks: (0..self.tick)
                    .step_by(self.frame_stride.max(50) as usize)
                    .collect(),
            },
            postmortem,
            visual: (full && self.input.options.visual).then(|| self.visual.clone()),
            hash,
        }
    }

    /// The D3 postmortem step for a failed target: part, link, step name and
    /// a value (none: the target value).
    #[allow(clippy::type_complexity)]
    fn d3_cause(
        &self,
        metric: Metric,
        class: Option<usize>,
    ) -> Option<(Option<usize>, Option<usize>, &'static str, Option<f64>)> {
        match metric {
            Metric::TopKError => Some((self.lake.top_cause(class), None, "topKError", None)),
            Metric::DuplicateIds => Some((self.ids.cause(metric), None, "duplicateIds", None)),
            Metric::IdDisorder => Some((self.ids.cause(metric), None, "idDisorder", None)),
            Metric::ClaimDuplicates => {
                Some((self.ids.cause(metric), None, "claimDuplicates", None))
            }
            Metric::UnauthenticatedCalls | Metric::CompromisedRows => {
                let name = if metric == Metric::CompromisedRows {
                    "compromisedRows"
                } else {
                    "unauthenticatedCalls"
                };
                let (link, part, _) = self.access.cause(metric)?;
                Some((Some(part), Some(link), name, None))
            }
            _ => {
                let (part, name, files) = self
                    .lake
                    .scan_cause(|part, class| self.parts[part].rates[class] > 0.0)?;
                Some((Some(part), None, name, Some(files)))
            }
        }
    }

    fn postmortem(&self, report: &TestReport) -> Vec<CauseStep> {
        let mut result = vec![];
        if let Some(target) = report.targets.iter().find(|target| !target.pass) {
            let metric = serde_json::to_value(target.metric)
                .expect("metric")
                .as_str()
                .expect("metric id")
                .to_owned();
            result.push(CauseStep {
                tick: target
                    .first_failed_tick
                    .unwrap_or(self.tick.saturating_sub(1)),
                part_id: None,
                connection_id: None,
                metric,
                value: target.measured,
                threshold: target.max.or(target.min).unwrap_or(0.0),
                text_key: "sim.cause.target".into(),
                params: BTreeMap::new(),
            });
            let target_class = match target.class.as_deref() {
                None | Some("*") => None,
                Some(wanted) => self
                    .input
                    .level
                    .traffic
                    .classes
                    .iter()
                    .position(|class| class.id == wanted),
            };
            if crate::monitoring::is_monitoring(target.metric)
                || (target.metric == Metric::DetectionTime
                    && self.monitoring.has_incidents(target_class))
            {
                let false_only = target.metric == Metric::FalsePages;
                let (part, rule) = if target.metric == Metric::DetectionTime {
                    (
                        self.monitoring
                            .alerts_parts()
                            .first()
                            .copied()
                            .or_else(|| self.monitoring.prober()),
                        None,
                    )
                } else {
                    self.monitoring
                        .noisiest(target_class, false_only)
                        .map_or((None, None), |(part, rule)| (Some(part), Some(rule)))
                };
                let part_id = part.map(|part| self.input.board.parts[part].id.clone());
                let mut params = BTreeMap::new();
                if let Some(id) = &part_id {
                    params.insert("part".into(), CauseParam::Text(id.clone()));
                }
                if let Some(rule) = rule {
                    params.insert("rule".into(), CauseParam::Text(rule));
                }
                let metric = match target.metric {
                    Metric::Pages => "pages",
                    Metric::FalsePages => "falsePages",
                    _ => "detectionTime",
                };
                result.push(CauseStep {
                    tick: target
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id,
                    connection_id: None,
                    metric: metric.into(),
                    value: target.measured,
                    threshold: target.max.or(target.min).unwrap_or(0.0),
                    text_key: format!("sim.cause.{metric}"),
                    params,
                });
            }
            if matches!(target.metric, Metric::ChangeExposure | Metric::RollbackTime)
                && let Some(change) = self.rollout.worst(
                    target.metric == Metric::RollbackTime,
                    self.tick as f64 * self.input.level.time.tick_seconds,
                )
            {
                let metric = if target.metric == Metric::RollbackTime {
                    "rollbackTime"
                } else {
                    "changeExposure"
                };
                let part_id = change.targets.first().cloned();
                result.push(CauseStep {
                    tick: target
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: part_id.clone(),
                    connection_id: None,
                    metric: metric.into(),
                    value: target.measured,
                    threshold: target.max.or(target.min).unwrap_or(0.0),
                    text_key: format!(
                        "sim.cause.{}",
                        if change.staged { metric } else { "noRollout" }
                    ),
                    params: part_id
                        .map(|id| [("part".into(), CauseParam::Text(id))].into())
                        .unwrap_or_default(),
                });
            }
            if crate::quality::is_quality(target.metric) && self.quality.enabled() {
                let class = match target.class.as_deref() {
                    Some("*") => None,
                    name => {
                        let wanted = name.unwrap_or(&self.input.level.traffic.primary_class);
                        self.input
                            .level
                            .traffic
                            .classes
                            .iter()
                            .position(|class| class.id == wanted)
                    }
                };
                let now = self.tick as f64 * self.input.level.time.tick_seconds;
                let drift = (target.metric != Metric::DetectionTime)
                    .then(|| self.quality.drift_cause(class, now))
                    .flatten();
                for cause in self
                    .quality
                    .cause(target.metric, class, now)
                    .into_iter()
                    .chain(drift)
                {
                    let part_id = cause
                        .part
                        .map(|part| self.input.board.parts[part].id.clone());
                    result.push(CauseStep {
                        tick: target
                            .first_failed_tick
                            .unwrap_or(self.tick.saturating_sub(1)),
                        part_id: part_id.clone(),
                        connection_id: None,
                        metric: cause.metric.into(),
                        value: round(cause.value),
                        threshold: 0.0,
                        text_key: format!("sim.cause.{}", cause.metric),
                        params: part_id
                            .map(|id| [("part".into(), CauseParam::Text(id))].into())
                            .unwrap_or_default(),
                    });
                }
            }
            if let Some((part, metric)) = (crate::chain::is_chain(target.metric)
                || target.metric == Metric::DoubleSpends)
                .then(|| self.chain.cause(target.metric))
                .flatten()
                .or_else(|| {
                    (crate::client::is_client(target.metric) || target.metric == Metric::Duplicates)
                        .then(|| self.client.cause(target.metric))
                        .flatten()
                })
            {
                let part_id = part.map(|part| self.input.board.parts[part].id.clone());
                result.push(CauseStep {
                    tick: target
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: part_id.clone(),
                    connection_id: None,
                    metric: metric.into(),
                    value: target.measured,
                    threshold: target.max.or(target.min).unwrap_or(0.0),
                    text_key: format!("sim.cause.{metric}"),
                    params: part_id
                        .map(|id| [("part".into(), CauseParam::Text(id))].into())
                        .unwrap_or_default(),
                });
            }
            if crate::llm::is_serving(target.metric)
                && let Some((part, metric, value)) = self.serving.cause(target.metric, target_class)
            {
                let part_id = part.map(|part| self.input.board.parts[part].id.clone());
                result.push(CauseStep {
                    tick: target
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: part_id.clone(),
                    connection_id: None,
                    metric: metric.into(),
                    value: round(value),
                    threshold: 0.0,
                    text_key: format!("sim.cause.{metric}"),
                    params: part_id
                        .map(|id| [("part".into(), CauseParam::Text(id))].into())
                        .unwrap_or_default(),
                });
            }
            if let Some((part, metric)) = match target.metric {
                Metric::CorruptedReads => self
                    .integrity
                    .cause(target_class)
                    .map(|(part, _)| (Some(part), "corruptedReads")),
                Metric::BlockRate => Some((self.bots.checker(), "blockRate")),
                _ => None,
            } {
                let part_id = part.map(|part| self.input.board.parts[part].id.clone());
                result.push(CauseStep {
                    tick: target
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: part_id.clone(),
                    connection_id: None,
                    metric: metric.into(),
                    value: target.measured,
                    threshold: target.max.or(target.min).unwrap_or(0.0),
                    text_key: format!("sim.cause.{metric}"),
                    params: part_id
                        .map(|id| [("part".into(), CauseParam::Text(id))].into())
                        .unwrap_or_default(),
                });
            }
            if let Some((part, link, metric, value)) = self.d3_cause(target.metric, target_class) {
                let part_id = part.map(|part| self.input.board.parts[part].id.clone());
                result.push(CauseStep {
                    tick: target
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: part_id.clone(),
                    connection_id: link.map(|link| self.input.board.connections[link].id.clone()),
                    metric: metric.into(),
                    value: value.map_or(target.measured, round),
                    threshold: target.max.or(target.min).unwrap_or(0.0),
                    text_key: format!("sim.cause.{metric}"),
                    params: part_id
                        .map(|id| [("part".into(), CauseParam::Text(id))].into())
                        .unwrap_or_default(),
                });
            }
            if let Some(storage) = report
                .targets
                .iter()
                .find(|target| target.metric == Metric::DiskGb && !target.pass)
                && let Some((index, part)) = self
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(_, part)| part.log.is_some() && part.retained_gb > 0.0)
                    .max_by(|(_, a), (_, b)| a.retained_gb.total_cmp(&b.retained_gb))
            {
                result.push(CauseStep {
                    tick: storage
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: Some(self.input.board.parts[index].id.clone()),
                    connection_id: None,
                    metric: "disk".into(),
                    value: round(part.retained_gb),
                    threshold: storage.max.unwrap_or(0.0),
                    text_key: "sim.cause.disk".into(),
                    params: BTreeMap::new(),
                });
            }
            if let Some(mismatch) = report
                .targets
                .iter()
                .find(|target| target.metric == Metric::DataMismatches && !target.pass)
                && let Some((index, part)) = self
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(_, part)| part.mismatched_reads > 0.0)
                    .max_by(|(_, a), (_, b)| a.mismatched_reads.total_cmp(&b.mismatched_reads))
            {
                result.push(CauseStep {
                    tick: mismatch
                        .first_failed_tick
                        .unwrap_or(self.tick.saturating_sub(1)),
                    part_id: Some(self.input.board.parts[index].id.clone()),
                    connection_id: None,
                    metric: "dataMismatches".into(),
                    value: round(part.mismatched_reads),
                    threshold: mismatch.max.unwrap_or(0.0),
                    text_key: "sim.cause.dataMismatches".into(),
                    params: BTreeMap::new(),
                });
            }
            if let Some(cause) = self.first_cause.or_else(|| {
                (target.metric == Metric::P99)
                    .then_some(self.fallback_latency_cause)
                    .flatten()
            }) {
                let part_id = self.timeline_parts[cause.part].clone();
                result.push(CauseStep {
                    tick: cause.tick,
                    part_id: Some(part_id.clone()),
                    connection_id: cause
                        .connection
                        .map(|index| self.timeline_links[index].clone()),
                    metric: cause.metric.into(),
                    value: round(cause.value),
                    threshold: cause.threshold,
                    text_key: format!("sim.cause.{}", cause.metric),
                    params: [("part".into(), CauseParam::Text(part_id.clone()))].into(),
                });
                if let Some(part) = self
                    .input
                    .board
                    .parts
                    .iter()
                    .find(|part| part.id == part_id)
                    && matches!(
                        self.data.catalog.parts[&part.part_type].behaviour,
                        BehaviourKind::SqlDb | BehaviourKind::KvDb
                    )
                {
                    let work = self
                        .input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .filter(|class| class.read_ratio > 0.0)
                        .map(|class| crate::model::database_read_work(part, class))
                        .fold(1.0, f64::max);
                    if work > 1.0 {
                        result.push(CauseStep {
                            tick: cause.tick,
                            part_id: Some(part_id.clone()),
                            connection_id: None,
                            metric: "readWork".into(),
                            value: work,
                            threshold: 1.0,
                            text_key: "sim.cause.readWork".into(),
                            params: [("part".into(), CauseParam::Text(part_id.clone()))].into(),
                        });
                    }
                }
                if cause.queue > 0.0 {
                    result.push(CauseStep {
                        tick: cause.tick,
                        part_id: Some(part_id),
                        connection_id: None,
                        metric: "queue".into(),
                        value: round(cause.queue),
                        threshold: 0.0,
                        text_key: "sim.cause.queue".into(),
                        params: BTreeMap::new(),
                    });
                }
            }
        } else if let Some(limit) = report.limits.iter().find(|limit| !limit.pass) {
            result.push(CauseStep {
                tick: 0,
                part_id: limit.part_ids.first().cloned(),
                connection_id: None,
                metric: "limit".into(),
                value: limit.measured.unwrap_or(0.0),
                threshold: limit.maximum.unwrap_or(0.0),
                text_key: limit.text_key.clone(),
                params: BTreeMap::new(),
            });
        }
        result
    }
}

/// Requests per second that the commit log can flush. `share` is the share
/// of requests that are durable commits and `work` the offered requests per
/// second. One flush takes fsyncMs and carries the commits of one
/// groupCommitMs window, at least one.
fn commit_capacity(props: &cogore_content::Properties, share: f64, work: f64) -> f64 {
    if share <= 0.0 {
        return f64::MAX;
    }
    let fsync = number(props, "fsyncMs", 0.4).max(0.001);
    let window = number(props, "groupCommitMs", 0.0).max(0.0);
    let batch = (work * share * window / 1000.0).max(1.0);
    1000.0 / fsync * batch / share
}

fn rate_at(class: &TrafficClass, time: f64) -> f64 {
    let rate = &class.rate;
    match rate.curve {
        Curve::Flat => rate.base,
        Curve::Spike => {
            if time >= rate.spike_at.unwrap_or(0.0)
                && time < rate.spike_at.unwrap_or(0.0) + rate.duration.unwrap_or(10.0)
            {
                rate.base * rate.factor.unwrap_or(2.0)
            } else {
                rate.base
            }
        }
        Curve::Step => {
            if time >= rate.spike_at.unwrap_or(0.0) {
                rate.base * rate.factor.unwrap_or(2.0)
            } else {
                rate.base
            }
        }
        Curve::Ramp => {
            rate.base
                * (1.0
                    + (rate.factor.unwrap_or(2.0) - 1.0)
                        * (time / rate.duration.unwrap_or(60.0).max(0.001)).clamp(0.0, 1.0))
        }
        Curve::Sine => (rate.base
            * (1.0
                + (rate.factor.unwrap_or(2.0) - 1.0)
                    * libm::sin(
                        time / rate.duration.unwrap_or(60.0).max(0.001) * core::f64::consts::TAU,
                    )))
        .max(0.0),
        Curve::Points => {
            let mut previous = (0.0, rate.base);
            for point in &rate.points {
                if time < point.at {
                    let progress = (time - previous.0) / (point.at - previous.0).max(0.001);
                    return previous.1 + (point.rate - previous.1) * progress.clamp(0.0, 1.0);
                }
                previous = (point.at, point.rate);
            }
            previous.1
        }
    }
}

fn quantize(value: f64) -> u8 {
    libm::round(value.clamp(0.0, 1.0) * 255.0) as u8
}
fn round(value: f64) -> f64 {
    libm::round(value * 1e6) / 1e6
}
fn passes(value: f64, min: Option<f64>, max: Option<f64>) -> bool {
    value.is_finite()
        && min.is_none_or(|min| value + 1e-9 >= min)
        && max.is_none_or(|max| value <= max + 1e-9)
}

pub fn run(input: &SimInput) -> SimOutput {
    match Simulator::default().run(input) {
        Ok(output) => output,
        Err(error) => {
            let step = CauseStep {
                tick: 0,
                part_id: None,
                connection_id: None,
                metric: "input".into(),
                value: 0.0,
                threshold: 0.0,
                text_key: "sim.input.invalid".into(),
                params: [("reason".into(), CauseParam::Text(error.to_string()))].into(),
            };
            let report = TestReport {
                sim_version: crate::SIM_VERSION.into(),
                limits: vec![LimitResult {
                    kind: LimitKind::BoardIntegrity,
                    pass: false,
                    measured: None,
                    maximum: None,
                    part_ids: vec![],
                    text_key: "sim.input.invalid".into(),
                }],
                ..Default::default()
            };
            let mut hash_input = input.clone();
            hash_input.options.normalize_display_for_hash();
            let hash =
                *blake3::hash(&serde_json::to_vec(&(&hash_input, &report)).unwrap_or_default())
                    .as_bytes();
            SimOutput {
                report,
                timeline: Timeline::default(),
                postmortem: vec![step],
                visual: None,
                hash,
            }
        }
    }
}

pub fn verify(input: &SimInput, claimed: &TestReport) -> Verdict {
    let mut verdict = compare_report(run(input), claimed);
    verdict.accepted &= !input.options.sandbox;
    verdict
}

fn compare_report(output: SimOutput, claimed: &TestReport) -> Verdict {
    let actual = serde_json::to_value(&output.report).expect("report");
    let claimed = serde_json::to_value(claimed).unwrap_or_default();
    let mut differences = vec![];
    if let (Some(actual), Some(claimed)) = (actual.as_object(), claimed.as_object()) {
        for (path, value) in actual {
            if claimed.get(path) != Some(value) {
                differences.push(ReportDifference {
                    path: path.clone(),
                    claimed: claimed
                        .get(path)
                        .unwrap_or(&serde_json::Value::Null)
                        .to_string(),
                    actual: value.to_string(),
                });
            }
        }
    } else {
        differences.push(ReportDifference {
            path: "report".into(),
            claimed: claimed.to_string(),
            actual: actual.to_string(),
        });
    }
    Verdict {
        accepted: differences.is_empty() && output.report.pass,
        report: output.report,
        hash: output.hash,
        differences,
    }
}
