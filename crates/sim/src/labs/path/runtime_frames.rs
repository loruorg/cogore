//! Private frame scheduler. Public identities and host integration are separate.
use super::{
    alpha_cost::{PathTimingTerms, Term, checked, error, zero},
    compile_design::{CompiledDesign, WorkPlan},
    compile_frames::{CompiledAction, CompiledFramePlan, FrameKey, FrameLeg},
    compile_resources::{FixedTerm, ServiceLaw},
};
use crate::physical_timing::{RatioPs, cut_through_eligible};
use cogore_content::{EthernetForward, Ps, path::*};
use std::{
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BinaryHeap, VecDeque},
    sync::Arc,
};

#[path = "visit_pages.rs"]
mod visit_pages;
use visit_pages::VisitPages;

const MAX_EVENTS: u64 = 524_288;
const MAX_TRACE: usize = 131_072;
const NO_PATH: u32 = u32::MAX;

// One growth request keeps no more than 64 KiB of spare array storage. The
// lifetime bounds remain independent of the allocated capacity.
const STORAGE_GROWTH_BYTES: usize = 65_536;
#[cfg(test)]
thread_local! {
    static FAIL_GROWTH_AFTER: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
#[allow(dead_code, reason = "Used by external frame storage failure tests.")]
pub(super) fn with_growth_failure_for_test<T>(after: usize, operation: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FAIL_GROWTH_AFTER.set(None);
        }
    }
    FAIL_GROWTH_AFTER.set(Some(after));
    let _reset = Reset;
    operation()
}
fn before_storage_growth(_cursor: u32) -> Result<(), PathError> {
    #[cfg(test)]
    if FAIL_GROWTH_AFTER.with(|counter| match counter.get() {
        Some(0) => true,
        Some(value) => {
            counter.set(Some(value - 1));
            false
        }
        None => false,
    }) {
        return Err(error(&format!(
            "Injected frame growth storage failure at cursor {_cursor}."
        )));
    }
    Ok(())
}
fn growth_capacity<T>(
    needed: usize,
    capacity: usize,
    limit: usize,
) -> Result<Option<usize>, PathError> {
    if needed > limit {
        return Err(error("The event storage preflight failed."));
    }
    if needed <= capacity {
        return Ok(None);
    }
    let spare = (STORAGE_GROWTH_BYTES / std::mem::size_of::<T>().max(1)).max(1);
    Ok(Some(needed.saturating_add(spare).min(limit)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RunStatus {
    Ready,
    Running,
    AllTerminal,
    Horizon,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    NotReleased,
    Pending,
    Completed,
    Dropped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameOutcome {
    NotReleased,
    Active,
    Delivered,
    Dropped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DropCause {
    QueueBytes,
    QueueFrames,
    Both,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EventAction {
    Release(u16),
    ReplyRelease(u16),
    Eligible(u32),
    HeaderReady(u32),
    TransmitTail(u32),
    ReceiveTail(u32),
    PortFree(u32),
    DelayStart(u32),
    DelayComplete(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Event {
    pub time_ps: Ps,
    pub serial: u64,
    pub owner_index: u16,
    pub message_index: u16,
    pub frame_index: u16,
    pub action: EventAction,
}
impl Event {
    fn key(self) -> (u64, u8, u16, u16, u16, u64) {
        (
            self.time_ps.get(),
            u8::from(!matches!(self.action, EventAction::PortFree(_))),
            self.owner_index,
            self.message_index,
            self.frame_index,
            self.serial,
        )
    }
}
impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}
impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TraceAction {
    Release,
    ReplyRelease,
    Completed,
    Failed,
    Enqueue,
    TransmitStart,
    HeaderReady,
    TransmitTail,
    ReceiveTail,
    PortFree,
    Dropped(DropCause),
    DelayStart,
    DelayComplete,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Trace {
    pub index: u32,
    pub cursor: u32,
    pub time_ps: Ps,
    pub action: TraceAction,
    pub message_index: u16,
    pub visit: Option<u32>,
    pub queue: Option<(u64, u16)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameState {
    pub outcome: FrameOutcome,
    pub next_action_index: u16,
    pub terminal_ps: Option<Ps>,
    path: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MessageState {
    pub outcome: Outcome,
    pub terminal_ps: Option<Ps>,
    pub cause: Option<(u16, DropCause)>,
    pub request_delivered: u16,
    pub response_delivered: u16,
    pub reply_active: bool,
    path: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VisitPhase {
    Scheduled,
    Waiting,
    Service,
    Delay,
    Done,
    Dropped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Signal {
    header: u32,
    tail: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct VisitState {
    pub frame: u16,
    pub action_index: u16,
    pub phase: VisitPhase,
    pub eligibility_ps: Ps,
    pub upstream_header_at: RatioPs,
    pub upstream_tail_at: RatioPs,
    pub tx_start_ps: Option<Ps>,
    pub tx_tail_at: Option<RatioPs>,
    pub port_free_at: Option<RatioPs>,
    pub receive_tail_at: Option<RatioPs>,
    pub tail_sent: bool,
    pub tail_received: bool,
    pub port_free: bool,
    input: Signal,
    output: Option<Signal>,
    eligible_path: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ResourceTotals {
    pub offered_frames: u64,
    pub admitted_frames: u64,
    pub dropped_frames: u64,
    pub queued_frames: u64,
    pub in_service_frames: u64,
    pub service_completed_frames: u64,
    pub offered_reservation_bytes: u64,
    pub dropped_reservation_bytes: u64,
    pub queued_reservation_bytes: u64,
    pub in_service_reservation_bytes: u64,
    pub service_completed_reservation_bytes: u64,
    pub tails_sent_frames: u64,
    pub tails_received_frames: u64,
    pub in_propagation_frames: u64,
    pub tails_sent_bytes: u64,
    pub tails_received_bytes: u64,
    pub in_propagation_bytes: u64,
    pub wire_occupancy_bits_completed: u64,
    pub wire_occupancy_bits_in_service: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ResourceState {
    pub resource_id: PathId,
    pub waiting: VecDeque<u32>,
    pub in_service: Option<u32>,
    pub port_free_ps: Option<Ps>,
    pub totals: ResourceTotals,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MessageObservation {
    pub state: MessageState,
    pub latency_ps: Option<Ps>,
    pub critical_path: PathTimingTerms,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LogicalTotals {
    pub scheduled_messages: u64,
    pub not_released_messages: u64,
    pub released_messages: u64,
    pub completed_messages: u64,
    pub failed_messages: u64,
    pub pending_messages: u64,
    pub logical_payload_bytes: u64,
    pub logical_complete_frame_bytes: u64,
}
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FrameSnapshot {
    pub design_digest: [u8; 32],
    pub path_set_id: PathId,
    pub time_ps: Ps,
    pub cursor: u32,
    pub next_serial: u64,
    pub status: RunStatus,
    pub complete: bool,
    pub pass: bool,
    pub totals: LogicalTotals,
    pub messages: Vec<MessageObservation>,
    pub frames: Vec<FrameState>,
    pub frame_paths: Vec<PathTimingTerms>,
    pub visit_paths: Vec<Option<PathTimingTerms>>,
    pub visits: Vec<Option<VisitState>>,
    pub resources: Vec<ResourceState>,
    pub events: Vec<Event>,
}
/// One checked row view serves both the live pages and the owned test oracle.
#[derive(Clone, Copy)]
#[cfg_attr(
    test,
    allow(dead_code, reason = "Some source tests use only owned snapshots.")
)]
pub(super) enum VisitRows<'a> {
    #[cfg(test)]
    Snapshot(&'a [Option<VisitState>]),
    Pages(&'a VisitPages<Option<VisitState>>),
}
#[cfg_attr(
    test,
    allow(dead_code, reason = "Some source tests use only owned snapshots.")
)]
impl VisitRows<'_> {
    pub fn len(&self) -> usize {
        match self {
            #[cfg(test)]
            Self::Snapshot(rows) => rows.len(),
            Self::Pages(rows) => rows.len(),
        }
    }
    pub fn get(&self, index: usize) -> Option<&Option<VisitState>> {
        match self {
            #[cfg(test)]
            Self::Snapshot(rows) => rows.get(index),
            Self::Pages(rows) => rows.get(index),
        }
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Option<VisitState>> + DoubleEndedIterator {
        (0..self.len()).map(move |index| self.get(index).unwrap())
    }
}

/// Borrowed state for open and step output. Timing arrays are reserved for full
/// snapshots. The runtime still checks resource and completed-message totals.
#[cfg_attr(
    test,
    allow(
        dead_code,
        reason = "Some private source tests use only full snapshots."
    )
)]
pub(super) struct FrameObservationView<'a> {
    pub design_digest: [u8; 32],
    pub path_set_id: &'a PathId,
    pub time_ps: Ps,
    pub cursor: u32,
    pub next_serial: u64,
    pub status: RunStatus,
    pub complete: bool,
    pub pass: bool,
    pub totals: LogicalTotals,
    pub messages_len: usize,
    pub frames: &'a [FrameState],
    pub visits: VisitRows<'a>,
    pub resources: Vec<ResourceState>,
    pub events: Vec<Event>,
}

/// Output rows borrow the retained history. Only active visit timing is materialized.
#[cfg_attr(
    test,
    allow(
        dead_code,
        reason = "Some private source targets use only the other output form."
    )
)]
pub(super) struct FrameOutputView<'a> {
    pub common: FrameObservationView<'a>,
    pub messages: Vec<MessageObservation>,
    pub frame_paths: Vec<PathTimingTerms>,
    pub visit_paths: Vec<(usize, PathTimingTerms)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameStep {
    pub processed: u16,
    pub status: RunStatus,
    pub first_trace: usize,
    pub trace_count: usize,
}

// Parent records are immutable. Max/clip preserve the causal prefix at each observation.
#[derive(Clone, Copy, Debug)]
enum PathKind {
    Root,
    Add {
        parent: u32,
        term: Term,
    },
    Clip {
        parent: u32,
    },
    Max {
        left: u32,
        right: u32,
        prefer_right: bool,
    },
}
#[derive(Clone, Copy, Debug)]
struct PathNode {
    end: RatioPs,
    kind: PathKind,
}

/// Append-only causal and trace rows. Command forks share all accepted rows.
/// Preflight makes the pages to be appended private before commit starts.
pub(super) struct AppendStore<T: Copy> {
    rows: VisitPages<T>,
    len: usize,
    fill: T,
}
impl<T: Copy> AppendStore<T> {
    fn new(fill: T) -> Result<Self, PathError> {
        Ok(Self {
            rows: VisitPages::filled(0, fill)?,
            len: 0,
            fill,
        })
    }
    fn len(&self) -> usize {
        self.len
    }
    fn capacity(&self) -> usize {
        self.rows.len()
    }
    fn fork(&self) -> Result<Self, PathError> {
        Ok(Self {
            rows: self.rows.fork()?,
            len: self.len,
            fill: self.fill,
        })
    }
    fn prepare_append(
        &mut self,
        needed: usize,
        limit: usize,
        cursor: u32,
    ) -> Result<(), PathError> {
        if needed > limit {
            return Err(error("The event storage preflight failed."));
        }
        if needed > self.capacity() {
            before_storage_growth(cursor)?;
            // Both stored row types fit within 64 bytes. At most 1023 spare
            // rows keep each array below the existing 64 KiB growth bound.
            let target = needed.div_ceil(1024).saturating_mul(1024).min(limit);
            self.rows.extend_filled(target, self.fill)?;
        }
        for index in self.len..needed {
            self.rows.prepare_write(index)?;
        }
        Ok(())
    }
    fn append_prepared(&mut self, values: &mut Vec<T>) {
        for value in values.drain(..) {
            self.rows.set_prepared(self.len, value);
            self.len += 1;
        }
    }
    fn get(&self, index: usize) -> Option<&T> {
        (index < self.len).then(|| &self.rows[index])
    }
}
impl<T: Copy> std::ops::Index<usize> for AppendStore<T> {
    type Output = T;
    fn index(&self, index: usize) -> &Self::Output {
        self.get(index)
            .expect("The history index is outside its accepted rows.")
    }
}

pub(super) type TraceStore = AppendStore<Trace>;
impl TraceStore {
    pub(super) fn rows(&self) -> TraceRows<'_> {
        TraceRows::Paged(self)
    }
}
#[derive(Clone, Copy)]
pub(super) enum TraceRows<'a> {
    #[cfg(test)]
    #[allow(dead_code, reason = "Owned trace byte oracles use this variant.")]
    Slice(&'a [Trace]),
    Paged(&'a TraceStore),
}
impl<'a> TraceRows<'a> {
    pub(super) fn len(self) -> usize {
        match self {
            #[cfg(test)]
            Self::Slice(rows) => rows.len(),
            Self::Paged(rows) => rows.len(),
        }
    }
    pub(super) fn get(self, index: usize) -> Option<&'a Trace> {
        match self {
            #[cfg(test)]
            Self::Slice(rows) => rows.get(index),
            Self::Paged(rows) => rows.get(index),
        }
    }
    pub(super) fn range(
        self,
        range: std::ops::Range<usize>,
    ) -> impl ExactSizeIterator<Item = &'a Trace> + DoubleEndedIterator {
        assert!(range.start <= range.end && range.end <= self.len());
        range.map(move |index| self.get(index).expect("The checked trace row exists."))
    }
    pub(super) fn iter(self) -> impl ExactSizeIterator<Item = &'a Trace> + DoubleEndedIterator {
        self.range(0..self.len())
    }
    pub(super) fn partition_point(self, mut predicate: impl FnMut(&Trace) -> bool) -> usize {
        let (mut low, mut high) = (0, self.len());
        while low < high {
            let middle = low + (high - low) / 2;
            if predicate(self.get(middle).expect("The trace midpoint exists.")) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "External trace byte oracles use this copy.")]
    pub(super) fn to_vec(self) -> Vec<Trace> {
        self.iter().copied().collect()
    }
}
impl std::ops::Index<usize> for TraceRows<'_> {
    type Output = Trace;
    fn index(&self, index: usize) -> &Self::Output {
        self.get(index)
            .expect("The trace index is outside its accepted rows.")
    }
}
#[cfg(test)]
impl std::fmt::Debug for TraceRows<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
#[cfg(test)]
impl PartialEq for TraceRows<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}
#[cfg(test)]
impl PartialEq<Vec<Trace>> for TraceRows<'_> {
    fn eq(&self, other: &Vec<Trace>) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}
#[derive(Clone, Copy, Debug)]
struct Observed {
    end: RatioPs,
    terms: PathTimingTerms,
    last: Option<Term>,
}
// Two 128-action RTT legs, at most 16 causal records per action, plus
// balanced message joins. The iterative walk allows one deferred sibling per level.
const MAX_OBSERVE_WALK: usize = 2 * (2 * 128 * 16 + 32);
#[derive(Clone, Copy)]
struct WalkItem {
    id: u32,
    until: RatioPs,
    finish: bool,
}
struct ObservationScratch {
    memo: BTreeMap<(u32, u128, u128), Observed>,
    walk: Vec<WalkItem>,
    walk_limit: usize,
}
impl ObservationScratch {
    fn new(nodes: usize) -> Result<Self, PathError> {
        let walk_limit = nodes
            .saturating_mul(2)
            .saturating_add(2)
            .min(MAX_OBSERVE_WALK);
        let mut walk = Vec::new();
        walk.try_reserve_exact(walk_limit)
            .map_err(|_| error("Observation walk storage is unavailable."))?;
        Ok(Self {
            memo: BTreeMap::new(),
            walk,
            walk_limit,
        })
    }
}
#[derive(Clone, Copy)]
enum QueueEdit {
    Keep,
    Push(u32),
    Pop(u32),
}
#[derive(Clone, Copy)]
struct ResourceEdit {
    totals: ResourceTotals,
    in_service: Option<u32>,
    port_free_ps: Option<Ps>,
    queue: QueueEdit,
}
#[derive(Default)]
struct Effects {
    paths: Vec<PathNode>,
    events: Vec<Event>,
    traces: Vec<Trace>,
    frames: Vec<(usize, FrameState)>,
    visits: Vec<(usize, VisitState)>,
    messages: Vec<(usize, MessageState)>,
    resource: Option<(usize, ResourceEdit)>,
    merge: Vec<u32>,
}
impl Effects {
    fn new(frames: usize) -> Result<Self, PathError> {
        let mut value = Self::default();
        fn reserve<T>(rows: &mut Vec<T>, count: usize) -> Result<(), PathError> {
            rows.try_reserve_exact(count)
                .map_err(|_| error("Event scratch storage is unavailable."))
        }
        reserve(&mut value.paths, frames + 32)?;
        reserve(&mut value.events, frames + 8)?;
        reserve(&mut value.traces, 4)?;
        reserve(&mut value.frames, frames + 2)?;
        reserve(&mut value.visits, frames + 2)?;
        reserve(&mut value.messages, 1)?;
        reserve(&mut value.merge, frames)?;
        Ok(value)
    }
    fn clear(&mut self) {
        self.paths.clear();
        self.events.clear();
        self.traces.clear();
        self.frames.clear();
        self.visits.clear();
        self.messages.clear();
        self.resource = None;
        self.merge.clear();
    }
}

pub(super) struct FrameSession {
    design_digest: [u8; 32],
    design: Arc<CompiledDesign>,
    set_index: usize,
    offsets: Arc<Vec<usize>>,
    visit_frame: Arc<Vec<u16>>,
    visit_action: Arc<Vec<u16>>,
    resource_indices: Arc<BTreeMap<PathId, u16>>,
    frames: Vec<FrameState>,
    visits: VisitPages<Option<VisitState>>,
    messages: Vec<MessageState>,
    resources: Vec<ResourceState>,
    paths: AppendStore<PathNode>,
    heap: BinaryHeap<Reverse<Event>>,
    trace: TraceStore,
    time_ps: Ps,
    cursor: u32,
    next_serial: u64,
    status: RunStatus,
    #[cfg(test)]
    command_fault_cursor: Option<u32>,
    event_limit: u64,
    trace_limit: usize,
    path_limit: usize,
    scratch: Effects,
}
fn plan(design: &CompiledDesign, set: usize) -> Result<&CompiledFramePlan, PathError> {
    match design.work_plan() {
        WorkPlan::Frames(sets) => sets
            .plans
            .get(set)
            .ok_or_else(|| error("The path set does not exist.")),
        WorkPlan::Bulk(_) => Err(error("The frame runtime requires oneWay, rtt or burst.")),
    }
}
fn fixed(term: FixedTerm) -> Term {
    match term {
        FixedTerm::Switching => Term::Switching,
        FixedTerm::Device => Term::Device,
        FixedTerm::Stack => Term::Stack,
    }
}
fn count(a: u64, b: u64) -> Result<u64, PathError> {
    a.checked_add(b)
        .ok_or_else(|| error("A frame count overflowed."))
}
fn ceil(value: RatioPs) -> Result<Ps, PathError> {
    checked(value.ceil())
}
fn min(a: RatioPs, b: RatioPs) -> Result<RatioPs, PathError> {
    Ok(if checked(a.checked_cmp(b))?.is_lt() {
        a
    } else {
        b
    })
}

/// Bind projections to the exact same private design identity as replay.
pub(super) fn design_digest_for(design: &CompiledDesign) -> Result<[u8; 32], PathError> {
    let bytes = serde_json::to_vec(&(
        design.source(),
        design.resolved(),
        design.selection(),
        design.board(),
        design.board_binding(),
    ))
    .map_err(|_| error("The bound design cannot be encoded for private replay."))?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"cogore/path/private-frame-design/v1\0");
    hasher.update(&bytes);
    Ok(*hasher.finalize().as_bytes())
}

impl FrameSession {
    pub fn new(design: Arc<CompiledDesign>, set_index: usize) -> Result<Self, PathError> {
        let source = plan(&design, set_index)?;
        let design_digest = design_digest_for(&design)?;

        let mut events = source.messages.len() as u64;
        let mut traces = 2 * events;
        let mut offsets = Vec::with_capacity(source.frames.len() + 1);
        let mut visit_frame = Vec::new();
        let mut visit_action = Vec::new();
        let mut paths = source.messages.len() as u64 + 2 * source.frames.len() as u64;
        let mut resource_bytes: BTreeMap<PathId, u64> = BTreeMap::new();
        let mut resource_bits: BTreeMap<PathId, u64> = BTreeMap::new();
        for message in &source.messages {
            if message.response.is_some() {
                events = count(events, 1)?;
                traces = count(traces, 1)?;
                paths = count(paths, 2)?;
            }
        }
        // Count every visit, including a response which might never be released.
        for frame in &source.frames {
            for action in &source.templates[usize::from(frame.template_index)].actions {
                match action {
                    CompiledAction::Transfer { service, .. } => {
                        events = count(events, 4 + u64::from(service.header_ps.is_some()))?;
                        traces = count(traces, 6)?;
                        paths = count(paths, 16)?;
                        let bytes = resource_bytes
                            .entry(service.resource_id.clone())
                            .or_default();
                        *bytes = count(*bytes, service.reservation_bytes)?;
                        let bits = Self::occupancy_bits_for(
                            &design,
                            &service.resource_id,
                            service.reservation_bytes,
                        )?;
                        let total = resource_bits
                            .entry(service.resource_id.clone())
                            .or_default();
                        *total = count(*total, bits)?;
                    }
                    CompiledAction::Delay { .. } => {
                        events = count(events, 2)?;
                        traces = count(traces, 2)?;
                        paths = count(paths, 4)?;
                    }
                }
            }
        }
        if source.frames.len() > 8192
            || source.counts.action_visits > 131072
            || events > MAX_EVENTS
            || traces > MAX_TRACE as u64
        {
            return Err(error("The frame event or trace capacity is exceeded."));
        }
        for (frame_index, frame) in source.frames.iter().enumerate() {
            offsets.push(visit_frame.len());
            for action_index in 0..source.templates[usize::from(frame.template_index)]
                .actions
                .len()
            {
                visit_frame.push(frame_index as u16);
                visit_action.push(action_index as u16);
            }
        }
        offsets.push(visit_frame.len());
        if visit_frame.len() as u64 != source.counts.action_visits {
            return Err(error("The compiled action count is inconsistent."));
        }
        let resources: Vec<_> = design
            .resources()
            .resources
            .keys()
            .map(|id| ResourceState {
                resource_id: id.clone(),
                waiting: VecDeque::new(),
                in_service: None,
                port_free_ps: None,
                totals: ResourceTotals::default(),
            })
            .collect();
        let resource_indices = resources
            .iter()
            .enumerate()
            .map(|(index, row)| (row.resource_id.clone(), index as u16))
            .collect();
        let scratch = Effects::new(source.frames.len())?;
        let mut result = Self {
            scratch,
            design_digest,
            frames: vec![
                FrameState {
                    outcome: FrameOutcome::NotReleased,
                    next_action_index: 0,
                    terminal_ps: None,
                    path: NO_PATH
                };
                source.frames.len()
            ],
            visits: VisitPages::filled(visit_frame.len(), None)?,
            messages: vec![
                MessageState {
                    outcome: Outcome::NotReleased,
                    terminal_ps: None,
                    cause: None,
                    request_delivered: 0,
                    response_delivered: 0,
                    reply_active: false,
                    path: NO_PATH
                };
                source.messages.len()
            ],
            design,
            set_index,
            offsets: Arc::new(offsets),
            visit_frame: Arc::new(visit_frame),
            visit_action: Arc::new(visit_action),
            resource_indices: Arc::new(resource_indices),
            resources,
            paths: AppendStore::new(PathNode {
                end: zero(),
                kind: PathKind::Root,
            })?,
            heap: BinaryHeap::new(),
            trace: AppendStore::new(Trace {
                index: 0,
                cursor: 0,
                time_ps: Ps::new(0),
                action: TraceAction::Release,
                message_index: 0,
                visit: None,
                queue: None,
            })?,
            time_ps: Ps::new(0),
            cursor: 0,
            next_serial: 0,
            status: RunStatus::Ready,
            #[cfg(test)]
            command_fault_cursor: None,
            event_limit: events,
            trace_limit: traces as usize,
            path_limit: paths as usize,
        };
        // Only the release events exist at open. Path and trace storage grows
        // after event preparation and before any event changes runtime state.
        result
            .heap
            .try_reserve_exact(result.source().messages.len())
            .map_err(|_| error("Event storage is unavailable."))?;
        for resource in &mut result.resources {
            let capacity = result.design.resources().resources[&resource.resource_id]
                .queue
                .max_frames as usize;
            resource
                .waiting
                .try_reserve(capacity)
                .map_err(|_| error("Queue storage is unavailable."))?;
        }
        for at in 0..result.source().messages.len() {
            let message = &result.source().messages[at];
            let event = Event {
                time_ps: message.release_ps,
                serial: result.next_serial,
                owner_index: result.source().workload_owner_index,
                message_index: at as u16,
                frame_index: 0,
                action: EventAction::Release(at as u16),
            };
            result.next_serial += 1;
            result.heap.push(Reverse(event));
        }
        Ok(result)
    }
    /// Copy private dynamic state. No caller state or replay bytes enter this path.
    #[allow(dead_code)]
    pub(super) fn fork_command(&self) -> Result<Self, PathError> {
        use super::fork::{copy_heap, copy_id, copy_queue, copy_vec, vector};
        let mut resources = vector(self.resources.capacity())?;
        for row in &self.resources {
            resources.push(ResourceState {
                resource_id: copy_id(&row.resource_id)?,
                waiting: copy_queue(&row.waiting)?,
                in_service: row.in_service,
                port_free_ps: row.port_free_ps,
                totals: row.totals,
            });
        }
        let scratch = Effects {
            paths: copy_vec(&self.scratch.paths)?,
            events: copy_vec(&self.scratch.events)?,
            traces: copy_vec(&self.scratch.traces)?,
            frames: copy_vec(&self.scratch.frames)?,
            visits: copy_vec(&self.scratch.visits)?,
            messages: copy_vec(&self.scratch.messages)?,
            resource: self.scratch.resource,
            merge: copy_vec(&self.scratch.merge)?,
        };
        Ok(Self {
            design_digest: self.design_digest,
            design: self.design.clone(),
            set_index: self.set_index,
            offsets: Arc::clone(&self.offsets),
            visit_frame: Arc::clone(&self.visit_frame),
            visit_action: Arc::clone(&self.visit_action),
            resource_indices: self.resource_indices.clone(),
            frames: copy_vec(&self.frames)?,
            visits: self.visits.fork()?,
            messages: copy_vec(&self.messages)?,
            resources,
            paths: self.paths.fork()?,
            heap: copy_heap(&self.heap)?,
            trace: self.trace.fork()?,
            time_ps: self.time_ps,
            cursor: self.cursor,
            next_serial: self.next_serial,
            status: self.status,
            #[cfg(test)]
            command_fault_cursor: self.command_fault_cursor,
            event_limit: self.event_limit,
            trace_limit: self.trace_limit,
            path_limit: self.path_limit,
            scratch,
        })
    }
    #[cfg(test)]
    #[allow(dead_code)]
    pub(super) fn fail_after_for_test(&mut self, events: u32) {
        self.command_fault_cursor = self.cursor.checked_add(events);
    }
    fn source(&self) -> &CompiledFramePlan {
        plan(&self.design, self.set_index).expect("The session owns a checked frame plan.")
    }
    fn action(&self, visit: u32) -> &CompiledAction {
        let frame = &self.source().frames[usize::from(self.visit_frame[visit as usize])];
        &self.source().templates[usize::from(frame.template_index)].actions
            [usize::from(self.visit_action[visit as usize])]
    }
    fn key(&self, visit: u32) -> FrameKey {
        self.source().frames[usize::from(self.visit_frame[visit as usize])].key
    }
    fn resource(&self, visit: u32) -> usize {
        match self.action(visit) {
            CompiledAction::Transfer { service, .. } => {
                usize::from(self.resource_indices[&service.resource_id])
            }
            _ => unreachable!("A delay has no queue."),
        }
    }
    pub(super) fn occupancy_bits_for(
        design: &CompiledDesign,
        id: &PathId,
        bytes: u64,
    ) -> Result<u64, PathError> {
        let bytes = if matches!(
            design.resources().resources[id].service,
            ServiceLaw::Ethernet { .. }
        ) {
            count(bytes, 20)?
        } else {
            bytes
        };
        bytes
            .checked_mul(8)
            .ok_or_else(|| error("The wire occupancy count overflowed."))
    }
    fn node<'a>(&'a self, effects: &'a Effects, id: u32) -> &'a PathNode {
        if (id as usize) < self.paths.len() {
            &self.paths[id as usize]
        } else {
            &effects.paths[id as usize - self.paths.len()]
        }
    }
    fn node_add(
        &self,
        effects: &mut Effects,
        kind: PathKind,
        end: RatioPs,
    ) -> Result<u32, PathError> {
        ceil(end)?;
        let id = self.paths.len() + effects.paths.len();
        if id >= self.path_limit {
            return Err(error("Causal path storage is exceeded."));
        }
        effects.paths.push(PathNode { end, kind });
        Ok(id as u32)
    }
    fn append(
        &self,
        effects: &mut Effects,
        parent: u32,
        duration: RatioPs,
        term: Term,
    ) -> Result<u32, PathError> {
        if duration.numerator() == 0 {
            return Ok(parent);
        }
        let end = checked(self.node(effects, parent).end.checked_add(duration))?;
        self.node_add(effects, PathKind::Add { parent, term }, end)
    }
    fn clip(&self, effects: &mut Effects, parent: u32, end: RatioPs) -> Result<u32, PathError> {
        self.node_add(effects, PathKind::Clip { parent }, end)
    }
    fn maximum(
        &self,
        effects: &mut Effects,
        left: u32,
        right: u32,
        prefer_right: bool,
    ) -> Result<u32, PathError> {
        let end = checked(
            self.node(effects, left)
                .end
                .checked_max(self.node(effects, right).end),
        )?;
        self.node_add(
            effects,
            PathKind::Max {
                left,
                right,
                prefer_right,
            },
            end,
        )
    }
    fn rounded(&self, effects: &mut Effects, path: u32, term: Term) -> Result<u32, PathError> {
        let exact = self.node(effects, path).end;
        let rounded = RatioPs::integer(ceil(exact)?);
        self.append(effects, path, checked(rounded.checked_sub(exact))?, term)
    }
    fn schedule(
        &self,
        effects: &mut Effects,
        action: EventAction,
        time: Ps,
        visit: Option<u32>,
        message: u16,
    ) -> Result<(), PathError> {
        let serial = count(self.next_serial, effects.events.len() as u64)?;
        if serial >= self.event_limit {
            return Err(error("The event capacity is exceeded."));
        }
        let (owner, frame) = if let Some(visit) = visit {
            let owner = match self.action(visit) {
                CompiledAction::Transfer { owner_index, .. }
                | CompiledAction::Delay { owner_index, .. } => *owner_index,
            };
            (owner, self.key(visit).frame_index)
        } else {
            (self.source().workload_owner_index, 0)
        };
        effects.events.push(Event {
            time_ps: time,
            serial,
            owner_index: owner,
            message_index: message,
            frame_index: frame,
            action,
        });
        Ok(())
    }
    fn emit(
        &self,
        effects: &mut Effects,
        event: Event,
        action: TraceAction,
        visit: Option<u32>,
        resource: Option<&ResourceTotals>,
    ) -> Result<(), PathError> {
        let index = self.trace.len() + effects.traces.len();
        if index >= self.trace_limit || effects.traces.len() >= 4 {
            return Err(error("The trace capacity is exceeded."));
        }
        effects.traces.push(Trace {
            index: index as u32,
            cursor: self.cursor + 1,
            time_ps: event.time_ps,
            action,
            message_index: event.message_index,
            visit,
            queue: resource.map(|row| (row.queued_reservation_bytes, row.queued_frames as u16)),
        });
        Ok(())
    }
    fn next_cut_through(&self, frame: usize, action: usize) -> bool {
        let row = &self.source().frames[frame];
        self.source().templates[usize::from(row.template_index)].actions[action..]
            .iter()
            .find_map(|row| match row {
                CompiledAction::Transfer { service, .. } => Some(matches!(
                    self.design.resources().resources[&service.resource_id].service,
                    ServiceLaw::Ethernet {
                        forward: EthernetForward::CutThrough { .. },
                        ..
                    }
                )),
                _ => None,
            })
            .unwrap_or(false)
    }
    fn prepare_action(
        &self,
        effects: &mut Effects,
        frame: usize,
        action: usize,
        input: Signal,
    ) -> Result<(), PathError> {
        let visit = (self.offsets[frame] + action) as u32;
        let h = self.node(effects, input.header).end;
        let t = self.node(effects, input.tail).end;
        let (path, kind) = match self.action(visit) {
            CompiledAction::Delay { .. } => {
                let path = if self.next_cut_through(frame, action + 1) {
                    input.header
                } else {
                    input.tail
                };
                (path, EventAction::DelayStart(visit))
            }
            CompiledAction::Transfer {
                service,
                previous_transfer_action_index,
                ..
            } => {
                let term = fixed(service.fixed_term);
                let header = self.append(
                    effects,
                    input.header,
                    RatioPs::integer(service.fixed_ps),
                    term,
                )?;
                let path = if previous_transfer_action_index.is_some()
                    && self.next_cut_through(frame, action)
                {
                    let expected = checked(cut_through_eligible(
                        h,
                        t,
                        service.tail_ps,
                        service.fixed_ps,
                    ))?;
                    let tail_gate = if checked(t.checked_cmp(service.tail_ps))?.is_lt() {
                        zero()
                    } else {
                        checked(t.checked_sub(service.tail_ps))?
                    };
                    let tail = self.clip(effects, input.tail, tail_gate)?;
                    let gate = self.maximum(effects, header, tail, true)?;
                    debug_assert_eq!(self.node(effects, gate).end, expected);
                    let gate_term = if checked(
                        tail_gate.checked_cmp(self.node(effects, header).end),
                    )?
                    .is_ge()
                    {
                        Term::Serialization
                    } else {
                        term
                    };
                    self.rounded(effects, gate, gate_term)?
                } else {
                    let tail = if input.header == input.tail {
                        header
                    } else {
                        self.append(
                            effects,
                            input.tail,
                            RatioPs::integer(service.fixed_ps),
                            term,
                        )?
                    };
                    self.rounded(effects, tail, term)?
                };
                (path, EventAction::Eligible(visit))
            }
        };
        let at = ceil(self.node(effects, path).end)?;
        effects.visits.push((
            visit as usize,
            VisitState {
                frame: frame as u16,
                action_index: action as u16,
                phase: VisitPhase::Scheduled,
                eligibility_ps: at,
                upstream_header_at: h,
                upstream_tail_at: t,
                tx_start_ps: None,
                tx_tail_at: None,
                port_free_at: None,
                receive_tail_at: None,
                tail_sent: false,
                tail_received: false,
                port_free: false,
                input,
                output: None,
                eligible_path: path,
            },
        ));
        self.schedule(
            effects,
            kind,
            at,
            Some(visit),
            self.key(visit).message_index,
        )
    }
    fn after(&self, effects: &mut Effects, visit: u32, output: Signal) -> Result<(), PathError> {
        let frame = usize::from(self.visit_frame[visit as usize]);
        let next = usize::from(self.visit_action[visit as usize]) + 1;
        if self.offsets[frame] + next < self.offsets[frame + 1] {
            self.prepare_action(effects, frame, next, output)?;
        }
        Ok(())
    }
    fn service_start(
        &self,
        effects: &mut Effects,
        event: Event,
        visit: u32,
        mut state: VisitState,
        row: &mut ResourceEdit,
    ) -> Result<VisitState, PathError> {
        let CompiledAction::Transfer {
            service, geometry, ..
        } = self.action(visit)
        else {
            unreachable!()
        };
        let wait = event
            .time_ps
            .get()
            .checked_sub(state.eligibility_ps.get())
            .ok_or_else(|| error("Service starts before eligibility."))?;
        let start = self.append(
            effects,
            state.eligible_path,
            RatioPs::integer(Ps::new(wait)),
            Term::Queue,
        )?;
        let tx = self.append(effects, start, service.tail_ps, Term::Serialization)?;
        let tail_switch = self.append(
            effects,
            tx,
            RatioPs::integer(geometry.switching_ps),
            Term::Switching,
        )?;
        let tail = self.append(
            effects,
            tail_switch,
            RatioPs::integer(geometry.propagation_ps),
            Term::Propagation,
        )?;
        let header = if let Some(duration) = service.header_ps {
            let header = self.append(effects, start, duration, Term::Serialization)?;
            let header = self.append(
                effects,
                header,
                RatioPs::integer(geometry.switching_ps),
                Term::Switching,
            )?;
            self.append(
                effects,
                header,
                RatioPs::integer(geometry.propagation_ps),
                Term::Propagation,
            )?
        } else {
            tail
        };
        let port_free = checked(RatioPs::integer(event.time_ps).checked_add(service.occupancy_ps))?;
        let free = ceil(port_free)?;
        if free <= event.time_ps {
            return Err(error("A positive service must free after its start."));
        }
        state.phase = VisitPhase::Service;
        state.tx_start_ps = Some(event.time_ps);
        state.tx_tail_at = Some(self.node(effects, tx).end);
        state.port_free_at = Some(port_free);
        state.receive_tail_at = Some(self.node(effects, tail).end);
        state.output = Some(Signal { header, tail });
        row.in_service = Some(visit);
        row.port_free_ps = Some(free);
        row.totals.in_service_frames = 1;
        row.totals.in_service_reservation_bytes = service.reservation_bytes;
        self.emit(
            effects,
            event,
            TraceAction::TransmitStart,
            Some(visit),
            Some(&row.totals),
        )?;
        // Keep serial order stable even when header and tail share one integer bucket.
        if service.header_ps.is_some() {
            self.schedule(
                effects,
                EventAction::HeaderReady(visit),
                ceil(self.node(effects, header).end)?,
                Some(visit),
                event.message_index,
            )?;
        }
        self.schedule(
            effects,
            EventAction::TransmitTail(visit),
            ceil(self.node(effects, tx).end)?,
            Some(visit),
            event.message_index,
        )?;
        self.schedule(
            effects,
            EventAction::ReceiveTail(visit),
            ceil(self.node(effects, tail).end)?,
            Some(visit),
            event.message_index,
        )?;
        self.schedule(
            effects,
            EventAction::PortFree(visit),
            free,
            Some(visit),
            event.message_index,
        )?;
        self.after(effects, visit, Signal { header, tail })?;
        Ok(state)
    }
    fn finish_frame(
        &self,
        effects: &mut Effects,
        event: Event,
        visit: u32,
        path: u32,
    ) -> Result<(), PathError> {
        let frame_index = usize::from(self.visit_frame[visit as usize]);
        if self.offsets[frame_index] + usize::from(self.visit_action[visit as usize]) + 1
            != self.offsets[frame_index + 1]
        {
            return Ok(());
        }
        let mut frame = self.frames[frame_index];
        // An earlier accepted visit can finish after a later visit has dropped.
        if frame.outcome == FrameOutcome::Dropped {
            return Ok(());
        }
        frame.outcome = FrameOutcome::Delivered;
        frame.terminal_ps = Some(event.time_ps);
        frame.path = path;
        effects.frames.push((frame_index, frame));
        let message_index = usize::from(event.message_index);
        let mut message = self.messages[message_index];
        if message.outcome == Outcome::Dropped {
            return Ok(());
        }
        let source = &self.source().messages[message_index];
        let response = self.source().frames[frame_index].leg == FrameLeg::Response;
        if response {
            message.response_delivered += 1;
        } else {
            message.request_delivered += 1;
        }
        let (start, len) = if response {
            (
                source.frame_start + usize::from(source.request_frame_count),
                source.response_frame_count,
            )
        } else {
            (source.frame_start, source.request_frame_count)
        };
        let delivered = if response {
            message.response_delivered
        } else {
            message.request_delivered
        };
        if delivered == len {
            effects.merge.clear();
            for at in start..start + usize::from(len) {
                effects.merge.push(if at == frame_index {
                    path
                } else {
                    self.frames[at].path
                });
            }
            // Pairwise reduction retains source order without a deep tree or new allocation.
            while effects.merge.len() > 1 {
                let next_len = effects.merge.len().div_ceil(2);
                for at in 0..next_len {
                    let left = effects.merge[at * 2];
                    let selected = if let Some(&right) = effects.merge.get(at * 2 + 1) {
                        self.maximum(effects, left, right, false)?
                    } else {
                        left
                    };
                    effects.merge[at] = selected;
                }
                effects.merge.truncate(next_len);
            }
            let selected = effects.merge[0];
            if !response && source.response.is_some() {
                let rounded = self.rounded(effects, selected, Term::Device)?;
                message.path = self.append(
                    effects,
                    rounded,
                    RatioPs::integer(source.reply_delay_ps.expect("RTT has a reply delay.")),
                    Term::Device,
                )?;
                self.schedule(
                    effects,
                    EventAction::ReplyRelease(event.message_index),
                    ceil(self.node(effects, message.path).end)?,
                    None,
                    event.message_index,
                )?;
            } else {
                message.outcome = Outcome::Completed;
                message.terminal_ps = Some(event.time_ps);
                message.path = selected;
                self.emit(effects, event, TraceAction::Completed, None, None)?;
            }
        }
        effects.messages.push((message_index, message));
        Ok(())
    }
    fn resource_edit(&self, index: usize) -> ResourceEdit {
        let row = &self.resources[index];
        ResourceEdit {
            totals: row.totals,
            in_service: row.in_service,
            port_free_ps: row.port_free_ps,
            queue: QueueEdit::Keep,
        }
    }
    fn prepare(&self, event: Event, effects: &mut Effects) -> Result<(), PathError> {
        if u64::from(self.cursor) >= self.event_limit {
            return Err(error("The event cursor exceeds its bound."));
        }
        match event.action {
            EventAction::Release(index) | EventAction::ReplyRelease(index) => {
                let at = usize::from(index);
                let source = &self.source().messages[at];
                let mut message = self.messages[at];
                let reply = matches!(event.action, EventAction::ReplyRelease(_));
                let (start, len, base) = if reply {
                    if message.outcome != Outcome::Pending || message.reply_active {
                        return Err(error(
                            "The response cannot activate twice or after failure.",
                        ));
                    }
                    message.reply_active = true;
                    (
                        source.frame_start + usize::from(source.request_frame_count),
                        source.response_frame_count,
                        message.path,
                    )
                } else {
                    if message.outcome != Outcome::NotReleased {
                        return Err(error("The message is already released."));
                    }
                    message.outcome = Outcome::Pending;
                    let base = self.node_add(
                        effects,
                        PathKind::Root,
                        RatioPs::integer(source.release_ps),
                    )?;
                    message.path = base;
                    (source.frame_start, source.request_frame_count, base)
                };
                self.emit(
                    effects,
                    event,
                    if reply {
                        TraceAction::ReplyRelease
                    } else {
                        TraceAction::Release
                    },
                    None,
                    None,
                )?;
                for frame in start..start + usize::from(len) {
                    effects.frames.push((
                        frame,
                        FrameState {
                            outcome: FrameOutcome::Active,
                            next_action_index: 0,
                            terminal_ps: None,
                            path: base,
                        },
                    ));
                    self.prepare_action(
                        effects,
                        frame,
                        0,
                        Signal {
                            header: base,
                            tail: base,
                        },
                    )?;
                }
                effects.messages.push((at, message));
            }
            EventAction::Eligible(visit) => {
                let mut state =
                    self.visits[visit as usize].ok_or_else(|| error("The visit is missing."))?;
                if state.phase != VisitPhase::Scheduled {
                    return Err(error("The visit is already admitted."));
                }
                let index = self.resource(visit);
                let mut row = self.resource_edit(index);
                let CompiledAction::Transfer { service, .. } = self.action(visit) else {
                    unreachable!()
                };
                let bytes = service.reservation_bytes;
                let limits =
                    &self.design.resources().resources[&self.resources[index].resource_id].queue;
                row.totals.offered_frames += 1;
                row.totals.offered_reservation_bytes += bytes;
                let mut frame = self.frames[usize::from(state.frame)];
                frame.next_action_index = state.action_index + 1;
                if row.in_service.is_none() && self.resources[index].waiting.is_empty() {
                    row.totals.admitted_frames += 1;
                    state = self.service_start(effects, event, visit, state, &mut row)?;
                } else {
                    let byte_fail =
                        row.totals.queued_reservation_bytes + bytes > limits.capacity_bytes;
                    let frame_fail = row.totals.queued_frames + 1 > limits.max_frames;
                    if byte_fail || frame_fail {
                        let cause = match (byte_fail, frame_fail) {
                            (true, true) => DropCause::Both,
                            (true, false) => DropCause::QueueBytes,
                            _ => DropCause::QueueFrames,
                        };
                        row.totals.dropped_frames += 1;
                        row.totals.dropped_reservation_bytes += bytes;
                        state.phase = VisitPhase::Dropped;
                        frame.outcome = FrameOutcome::Dropped;
                        frame.terminal_ps = Some(event.time_ps);
                        frame.path = state.eligible_path;
                        self.emit(
                            effects,
                            event,
                            TraceAction::Dropped(cause),
                            Some(visit),
                            Some(&row.totals),
                        )?;
                        let mi = usize::from(event.message_index);
                        let mut message = self.messages[mi];
                        if message.outcome != Outcome::Dropped {
                            message.outcome = Outcome::Dropped;
                            message.terminal_ps = Some(event.time_ps);
                            message.cause = Some((index as u16, cause));
                            message.path = state.eligible_path;
                            effects.messages.push((mi, message));
                            self.emit(effects, event, TraceAction::Failed, None, None)?;
                        }
                    } else {
                        row.totals.admitted_frames += 1;
                        row.totals.queued_frames += 1;
                        row.totals.queued_reservation_bytes += bytes;
                        row.queue = QueueEdit::Push(visit);
                        state.phase = VisitPhase::Waiting;
                        self.emit(
                            effects,
                            event,
                            TraceAction::Enqueue,
                            Some(visit),
                            Some(&row.totals),
                        )?;
                    }
                }
                effects.frames.push((usize::from(state.frame), frame));
                effects.visits.push((visit as usize, state));
                effects.resource = Some((index, row));
            }
            EventAction::PortFree(visit) => {
                let index = self.resource(visit);
                let mut row = self.resource_edit(index);
                let mut state = self.visits[visit as usize].unwrap();
                if row.in_service != Some(visit) || state.port_free {
                    return Err(error("The service owner is inconsistent."));
                }
                let CompiledAction::Transfer { service, .. } = self.action(visit) else {
                    unreachable!()
                };
                row.in_service = None;
                row.port_free_ps = None;
                row.totals.in_service_frames = 0;
                row.totals.in_service_reservation_bytes = 0;
                row.totals.service_completed_frames += 1;
                row.totals.service_completed_reservation_bytes += service.reservation_bytes;
                row.totals.wire_occupancy_bits_completed += Self::occupancy_bits_for(
                    &self.design,
                    &self.resources[index].resource_id,
                    service.reservation_bytes,
                )?;
                state.port_free = true;
                if state.tail_received {
                    state.phase = VisitPhase::Done;
                }
                self.emit(
                    effects,
                    event,
                    TraceAction::PortFree,
                    Some(visit),
                    Some(&row.totals),
                )?;
                if let Some(&next) = self.resources[index].waiting.front() {
                    row.queue = QueueEdit::Pop(next);
                    let next_state = self.visits[next as usize].unwrap();
                    let CompiledAction::Transfer { service, .. } = self.action(next) else {
                        unreachable!()
                    };
                    row.totals.queued_frames -= 1;
                    row.totals.queued_reservation_bytes -= service.reservation_bytes;
                    let mut next_event = event;
                    next_event.message_index = self.key(next).message_index;
                    next_event.frame_index = self.key(next).frame_index;
                    let started =
                        self.service_start(effects, next_event, next, next_state, &mut row)?;
                    effects.visits.push((next as usize, started));
                }
                effects.visits.push((visit as usize, state));
                effects.resource = Some((index, row));
            }
            EventAction::HeaderReady(visit) => {
                self.emit(
                    effects,
                    event,
                    TraceAction::HeaderReady,
                    Some(visit),
                    Some(&self.resources[self.resource(visit)].totals),
                )?;
            }
            EventAction::TransmitTail(visit) | EventAction::ReceiveTail(visit) => {
                let index = self.resource(visit);
                let mut row = self.resource_edit(index);
                let mut state = self.visits[visit as usize].unwrap();
                let CompiledAction::Transfer { service, .. } = self.action(visit) else {
                    unreachable!()
                };
                let bytes = service.reservation_bytes;
                if matches!(event.action, EventAction::TransmitTail(_)) {
                    if state.tail_sent {
                        return Err(error("The tail was sent twice."));
                    }
                    state.tail_sent = true;
                    row.totals.tails_sent_frames += 1;
                    row.totals.tails_sent_bytes += bytes;
                    row.totals.in_propagation_frames += 1;
                    row.totals.in_propagation_bytes += bytes;
                    self.emit(
                        effects,
                        event,
                        TraceAction::TransmitTail,
                        Some(visit),
                        Some(&row.totals),
                    )?;
                } else {
                    if !state.tail_sent || state.tail_received {
                        return Err(error("The receive-tail state is inconsistent."));
                    }
                    state.tail_received = true;
                    if state.port_free {
                        state.phase = VisitPhase::Done;
                    }
                    row.totals.tails_received_frames += 1;
                    row.totals.tails_received_bytes += bytes;
                    row.totals.in_propagation_frames -= 1;
                    row.totals.in_propagation_bytes -= bytes;
                    self.emit(
                        effects,
                        event,
                        TraceAction::ReceiveTail,
                        Some(visit),
                        Some(&row.totals),
                    )?;
                    self.finish_frame(effects, event, visit, state.output.unwrap().tail)?;
                }
                effects.visits.push((visit as usize, state));
                effects.resource = Some((index, row));
            }
            EventAction::DelayStart(visit) => {
                let mut state = self.visits[visit as usize].unwrap();
                if state.phase != VisitPhase::Scheduled {
                    return Err(error("The delay already started."));
                }
                let CompiledAction::Delay { delay, .. } = self.action(visit) else {
                    unreachable!()
                };
                let header = self.append(
                    effects,
                    state.input.header,
                    RatioPs::integer(delay.fixed_ps),
                    fixed(delay.fixed_term),
                )?;
                let tail = if state.input.header == state.input.tail {
                    header
                } else {
                    self.append(
                        effects,
                        state.input.tail,
                        RatioPs::integer(delay.fixed_ps),
                        fixed(delay.fixed_term),
                    )?
                };
                state.output = Some(Signal { header, tail });
                state.phase = VisitPhase::Delay;
                // Header-side progress may activate the next hop, but this visit
                // retains its shifted tail until the whole frame has passed.
                let end = self.node(effects, tail).end;
                self.after(effects, visit, Signal { header, tail })?;
                self.schedule(
                    effects,
                    EventAction::DelayComplete(visit),
                    ceil(end)?,
                    Some(visit),
                    event.message_index,
                )?;
                self.emit(effects, event, TraceAction::DelayStart, Some(visit), None)?;
                let mut frame = self.frames[usize::from(state.frame)];
                frame.next_action_index = state.action_index + 1;
                effects.frames.push((usize::from(state.frame), frame));
                effects.visits.push((visit as usize, state));
            }
            EventAction::DelayComplete(visit) => {
                let mut state = self.visits[visit as usize].unwrap();
                if state.phase != VisitPhase::Delay {
                    return Err(error("The delay is not active."));
                }
                state.phase = VisitPhase::Done;
                let signal = state.output.unwrap();
                self.emit(
                    effects,
                    event,
                    TraceAction::DelayComplete,
                    Some(visit),
                    None,
                )?;
                self.finish_frame(effects, event, visit, signal.tail)?;
                effects.visits.push((visit as usize, state));
            }
        }
        if self.paths.len() + effects.paths.len() > self.path_limit
            || self.next_serial + effects.events.len() as u64 > self.event_limit
            || self.trace.len() + effects.traces.len() > self.trace_limit
        {
            return Err(error("The event storage preflight failed."));
        }
        Ok(())
    }
    fn reserve_effects(&mut self, effects: &Effects) -> Result<(), PathError> {
        for (index, _) in &effects.visits {
            self.visits.prepare_write(*index)?;
        }
        let paths_needed = self.paths.len() + effects.paths.len();
        let traces_needed = self.trace.len() + effects.traces.len();
        self.paths
            .prepare_append(paths_needed, self.path_limit, self.cursor)?;
        self.trace
            .prepare_append(traces_needed, self.trace_limit, self.cursor)?;
        let heap_needed = self.heap.len() - 1 + effects.events.len();
        if let Some(target) = growth_capacity::<Reverse<Event>>(
            heap_needed,
            self.heap.capacity(),
            self.event_limit as usize,
        )? {
            before_storage_growth(self.cursor)?;
            self.heap
                .try_reserve_exact(target - self.heap.len())
                .map_err(|_| error("Event storage is unavailable."))?;
        }
        Ok(())
    }
    fn commit(&mut self, event: Event, effects: &mut Effects) {
        self.heap.pop();
        self.time_ps = event.time_ps;
        self.cursor += 1;
        self.status = RunStatus::Running;
        self.paths.append_prepared(&mut effects.paths);
        self.next_serial += effects.events.len() as u64;
        self.heap.extend(effects.events.drain(..).map(Reverse));
        self.trace.append_prepared(&mut effects.traces);
        for (index, state) in effects.frames.drain(..) {
            self.frames[index] = state;
        }
        for (index, state) in effects.visits.drain(..) {
            self.visits.set_prepared(index, Some(state));
        }
        for (index, state) in effects.messages.drain(..) {
            self.messages[index] = state;
        }
        if let Some((index, state)) = effects.resource.take() {
            let row = &mut self.resources[index];
            row.totals = state.totals;
            row.in_service = state.in_service;
            row.port_free_ps = state.port_free_ps;
            match state.queue {
                QueueEdit::Keep => {}
                QueueEdit::Push(visit) => row.waiting.push_back(visit),
                QueueEdit::Pop(visit) => {
                    let removed = row.waiting.pop_front();
                    debug_assert_eq!(removed, Some(visit));
                }
            }
        }
        effects.merge.clear();
    }
    pub fn step(&mut self, max_events: u16) -> Result<FrameStep, PathError> {
        if !(1..=256).contains(&max_events) {
            return Err(error("A step needs 1 to 256 events."));
        }
        let first_trace = self.trace.len();
        let mut processed = 0;
        if !matches!(self.status, RunStatus::AllTerminal | RunStatus::Horizon) {
            while processed < max_events {
                let Some(&Reverse(event)) = self.heap.peek() else {
                    break;
                };
                if event.time_ps > self.source().horizon_ps {
                    break;
                }
                #[cfg(test)]
                if self.command_fault_cursor == Some(self.cursor) {
                    return Err(error("Injected command event failure."));
                }
                let mut effects = std::mem::take(&mut self.scratch);
                if let Err(error) = self
                    .prepare(event, &mut effects)
                    .and_then(|()| self.reserve_effects(&effects))
                {
                    effects.clear();
                    self.scratch = effects;
                    return Err(error);
                }
                self.commit(event, &mut effects);
                self.scratch = effects;
                processed += 1;
            }
            if self.heap.is_empty() {
                self.status = RunStatus::AllTerminal;
            } else if self
                .heap
                .peek()
                .is_some_and(|event| event.0.time_ps > self.source().horizon_ps)
            {
                self.time_ps = self.source().horizon_ps;
                self.status = RunStatus::Horizon;
            }
        }
        Ok(FrameStep {
            processed,
            status: self.status,
            first_trace,
            trace_count: self.trace.len() - first_trace,
        })
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path memory tests.")]
    pub(super) fn shared_storage_for_test(&self, other: &Self) -> ((usize, usize), bool) {
        (
            self.visits.shared_pages(&other.visits),
            Arc::ptr_eq(&self.offsets, &other.offsets)
                && Arc::ptr_eq(&self.visit_frame, &other.visit_frame)
                && Arc::ptr_eq(&self.visit_action, &other.visit_action),
        )
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "External frame allocation tests use these sizes.")]
    pub(super) fn history_row_bytes_for_test() -> (usize, usize) {
        (
            std::mem::size_of::<PathNode>(),
            std::mem::size_of::<Trace>(),
        )
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "External command isolation tests compare these pages."
    )]
    pub(super) fn shared_history_for_test(&self, other: &Self) -> ((usize, usize), (usize, usize)) {
        (
            self.paths.rows.shared_pages(&other.paths.rows),
            self.trace.rows.shared_pages(&other.trace.rows),
        )
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path memory tests.")]
    pub(super) fn storage_for_test(&self) -> Vec<(&'static str, usize, usize)> {
        fn row<T>(name: &'static str, value: &Vec<T>) -> (&'static str, usize, usize) {
            (
                name,
                value.len() * std::mem::size_of::<T>(),
                value.capacity() * std::mem::size_of::<T>(),
            )
        }
        vec![
            row("offsets", &self.offsets),
            row("visit_frame", &self.visit_frame),
            row("visit_action", &self.visit_action),
            row("frames", &self.frames),
            {
                let (used, capacity) = self.visits.storage_bytes();
                ("visits", used, capacity)
            },
            row("messages", &self.messages),
            (
                "paths",
                self.paths.len() * std::mem::size_of::<PathNode>(),
                self.paths.capacity() * std::mem::size_of::<PathNode>(),
            ),
            (
                "trace",
                self.trace.len() * std::mem::size_of::<Trace>(),
                self.trace.capacity() * std::mem::size_of::<Trace>(),
            ),
            (
                "heap",
                self.heap.len() * std::mem::size_of::<Reverse<Event>>(),
                self.heap.capacity() * std::mem::size_of::<Reverse<Event>>(),
            ),
        ]
    }
    /// Move only the retained trace out after a checked terminal result.
    /// All dynamic state and replay tables are dropped before reply encoding.
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only owned output."
        )
    )]
    pub(super) fn into_trace(self) -> (u32, Ps, TraceStore) {
        (self.cursor, self.time_ps, self.trace)
    }
    pub(super) fn trace_rows(&self) -> TraceRows<'_> {
        self.trace.rows()
    }
    fn observe_path(
        &self,
        id: u32,
        until: RatioPs,
        scratch: &mut ObservationScratch,
    ) -> Result<Observed, PathError> {
        fn key(id: u32, until: RatioPs) -> (u32, u128, u128) {
            (id, until.numerator(), until.denominator())
        }
        let wanted = key(id, until);
        if let Some(row) = scratch.memo.get(&wanted) {
            return Ok(*row);
        }
        scratch.walk.clear();
        scratch.walk.push(WalkItem {
            id,
            until,
            finish: false,
        });
        let limit = self
            .path_limit
            .checked_mul(4)
            .ok_or_else(|| error("The observation scratch bound overflowed."))?;
        while let Some(item) = scratch.walk.pop() {
            let slot = key(item.id, item.until);
            if scratch.memo.contains_key(&slot) {
                continue;
            }
            let node = self.paths[item.id as usize];
            if !item.finish {
                // Check before expansion. No native or WASM call-stack recursion is used.
                if scratch.walk.len() + 3 > scratch.walk_limit
                    || scratch.memo.len() + scratch.walk.len() + 3 > limit
                {
                    return Err(error("Causal observation scratch is exceeded."));
                }
                scratch.walk.push(WalkItem {
                    finish: true,
                    ..item
                });
                let mut push = |parent, until| {
                    scratch.walk.push(WalkItem {
                        id: parent,
                        until,
                        finish: false,
                    });
                };
                match node.kind {
                    PathKind::Root => {}
                    PathKind::Add { parent, .. } => {
                        push(parent, min(item.until, self.paths[parent as usize].end)?)
                    }
                    PathKind::Clip { parent } => push(parent, min(item.until, node.end)?),
                    PathKind::Max { left, right, .. } => {
                        push(right, item.until);
                        push(left, item.until);
                    }
                }
                continue;
            }
            let get = |parent, until| {
                scratch
                    .memo
                    .get(&key(parent, until))
                    .copied()
                    .ok_or_else(|| error("A causal parent was not observed."))
            };
            let result = match node.kind {
                PathKind::Root => Observed {
                    end: node.end,
                    terms: PathTimingTerms::ZERO,
                    last: None,
                },
                PathKind::Add { parent, term } => {
                    let start = self.paths[parent as usize].end;
                    let mut row = get(parent, min(item.until, start)?)?;
                    if checked(item.until.checked_cmp(start))?.is_gt() {
                        let end = min(item.until, node.end)?;
                        let increment = ceil(end)?
                            .get()
                            .checked_sub(ceil(start)?.get())
                            .ok_or_else(|| error("A causal interval is reversed."))?;
                        row.terms.values[term as usize] =
                            count(row.terms.values[term as usize], increment)?;
                        row.end = end;
                        if checked(end.checked_cmp(start))?.is_gt() {
                            row.last = Some(term);
                        }
                    }
                    row
                }
                PathKind::Clip { parent } => get(parent, min(item.until, node.end)?)?,
                PathKind::Max {
                    left,
                    right,
                    prefer_right,
                } => {
                    let left = get(left, item.until)?;
                    let right = get(right, item.until)?;
                    let order = checked(right.end.checked_cmp(left.end))?;
                    if order.is_gt()
                        || (order.is_eq()
                            && (prefer_right
                                || right.last.map_or(8, |v| v as u8)
                                    < left.last.map_or(8, |v| v as u8)))
                    {
                        right
                    } else {
                        left
                    }
                }
            };
            if scratch.memo.len() >= limit {
                return Err(error("Causal observation scratch is exceeded."));
            }
            scratch.memo.insert(slot, result);
        }
        scratch
            .memo
            .get(&wanted)
            .copied()
            .ok_or_else(|| error("The causal path was not observed."))
    }
    fn observed_frame(
        &self,
        at: usize,
        cache: &mut ObservationScratch,
    ) -> Result<Observed, PathError> {
        let frame = self.frames[at];
        let until = RatioPs::integer(frame.terminal_ps.unwrap_or(self.time_ps));
        let mut selected = self.observe_path(frame.path, until, cache)?;
        if matches!(
            frame.outcome,
            FrameOutcome::Delivered | FrameOutcome::Dropped
        ) {
            return Ok(selected);
        }
        for visit in self
            .visits
            .range(self.offsets[at]..self.offsets[at + 1])
            .flatten()
        {
            let path = visit
                .output
                .map_or(visit.eligible_path, |output| output.tail);
            let mut candidate = self.observe_path(path, until, cache)?;
            if visit.phase == VisitPhase::Waiting && self.time_ps >= visit.eligibility_ps {
                candidate = self.observe_path(visit.eligible_path, until, cache)?;
                candidate.terms.values[Term::Queue as usize] = count(
                    candidate.terms.values[Term::Queue as usize],
                    self.time_ps.get() - visit.eligibility_ps.get(),
                )?;
                candidate.end = until;
                if self.time_ps > visit.eligibility_ps {
                    candidate.last = Some(Term::Queue);
                }
            }
            let order = checked(candidate.end.checked_cmp(selected.end))?;
            if order.is_gt()
                || (order.is_eq()
                    && candidate.last.map_or(8, |v| v as u8) < selected.last.map_or(8, |v| v as u8))
            {
                selected = candidate;
            }
        }
        Ok(selected)
    }
    fn occupancy_observed(&self, visit: u32) -> Result<u64, PathError> {
        let state = self.visits[visit as usize].unwrap();
        let elapsed = self.time_ps.get() - state.tx_start_ps.unwrap().get();
        let CompiledAction::Transfer { service, .. } = self.action(visit) else {
            unreachable!()
        };
        let bits = Self::occupancy_bits_for(
            &self.design,
            &service.resource_id,
            service.reservation_bytes,
        )?;
        // bits / exact occupancy time is the exact effective rate, including PCIe coding.
        let numerator = u128::from(bits)
            .checked_mul(u128::from(elapsed))
            .and_then(|v| v.checked_mul(service.occupancy_ps.denominator()))
            .ok_or_else(|| error("The wire observation product overflowed."))?;
        Ok((numerator / service.occupancy_ps.numerator()).min(u128::from(bits)) as u64)
    }
    fn conserve(row: &ResourceTotals) -> Result<(), PathError> {
        if row.offered_frames != row.admitted_frames + row.dropped_frames
            || row.admitted_frames
                != row.queued_frames + row.in_service_frames + row.service_completed_frames
            || row.offered_reservation_bytes
                != row.dropped_reservation_bytes
                    + row.queued_reservation_bytes
                    + row.in_service_reservation_bytes
                    + row.service_completed_reservation_bytes
            || row.tails_sent_frames != row.tails_received_frames + row.in_propagation_frames
            || row.tails_sent_bytes != row.tails_received_bytes + row.in_propagation_bytes
            || row.in_service_frames > 1
        {
            return Err(error("Frame resource conservation failed."));
        }
        Ok(())
    }
    /// Open and step need counters, queue ownership and event identity. Borrow
    /// visit storage and validate completed critical paths one message at a time.
    /// This does not compute or retain timing for every historical visit.
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source tests use only full snapshots."
        )
    )]
    pub(super) fn observation_view(&self) -> Result<FrameObservationView<'_>, PathError> {
        let mut resources = self.resources.clone();
        for row in &mut resources {
            row.totals.wire_occupancy_bits_in_service = if let Some(visit) = row.in_service {
                self.occupancy_observed(visit)?
            } else {
                0
            };
            Self::conserve(&row.totals)?;
            if row.waiting.len() as u64 != row.totals.queued_frames
                || row.in_service.is_some() != row.port_free_ps.is_some()
            {
                return Err(error("The queue ownership is inconsistent."));
            }
        }
        let source = self.source();
        let mut totals = LogicalTotals {
            scheduled_messages: self.messages.len() as u64,
            logical_payload_bytes: source.logical_bytes.logical_payload_bytes,
            logical_complete_frame_bytes: source.logical_bytes.logical_complete_frame_bytes,
            ..LogicalTotals::default()
        };
        let mut cache = None;
        for (at, state) in self.messages.iter().copied().enumerate() {
            match state.outcome {
                Outcome::NotReleased => totals.not_released_messages += 1,
                Outcome::Completed => {
                    totals.completed_messages += 1;
                    let terminal = state
                        .terminal_ps
                        .ok_or_else(|| error("A completed message has no terminal time."))?;
                    let latency = terminal
                        .get()
                        .checked_sub(source.messages[at].release_ps.get())
                        .ok_or_else(|| error("The completed latency precedes its release."))?;
                    if cache.is_none() {
                        cache = Some(ObservationScratch::new(self.paths.len())?);
                    }
                    let scratch = cache.as_mut().unwrap();
                    // The same exact causal evaluator and conservation check as
                    // snapshot(), with no accumulated cache across messages.
                    scratch.memo.clear();
                    let terms = self
                        .observe_path(state.path, RatioPs::integer(terminal), scratch)?
                        .terms;
                    if terms.total()?.get() != latency {
                        return Err(error("The completed critical path does not conserve time."));
                    }
                }
                Outcome::Dropped => totals.failed_messages += 1,
                Outcome::Pending => totals.pending_messages += 1,
            }
        }
        totals.released_messages =
            totals.completed_messages + totals.failed_messages + totals.pending_messages;
        if totals.scheduled_messages != totals.not_released_messages + totals.released_messages {
            return Err(error("Logical message conservation failed."));
        }
        let complete = self.status == RunStatus::AllTerminal;
        if complete
            && (totals.pending_messages != 0
                || totals.not_released_messages != 0
                || self
                    .frames
                    .iter()
                    .any(|frame| frame.outcome == FrameOutcome::Active))
        {
            return Err(error("The terminal state retains active work."));
        }
        let mut events: Vec<_> = self.heap.iter().map(|row| row.0).collect();
        events.sort();
        Ok(FrameObservationView {
            design_digest: self.design_digest,
            path_set_id: &source.path_set_id,
            time_ps: self.time_ps,
            cursor: self.cursor,
            next_serial: self.next_serial,
            status: self.status,
            complete,
            pass: complete && totals.failed_messages == 0,
            totals,
            messages_len: self.messages.len(),
            frames: &self.frames,
            visits: VisitRows::Pages(&self.visits),
            resources,
            events,
        })
    }

    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    pub(super) fn output_view(&self) -> Result<FrameOutputView<'_>, PathError> {
        let common = self.observation_view()?;
        let source = self.source();
        let mut cache = ObservationScratch::new(self.paths.len())?;
        let mut messages = Vec::with_capacity(self.messages.len());
        for (at, state) in self.messages.iter().copied().enumerate() {
            cache.memo.clear();
            let planned = &source.messages[at];
            let terms = if state.outcome == Outcome::NotReleased {
                PathTimingTerms::ZERO
            } else {
                let until = RatioPs::integer(state.terminal_ps.unwrap_or(self.time_ps));
                let mut observed = self.observe_path(state.path, until, &mut cache)?;
                if state.outcome == Outcome::Pending {
                    for frame in planned.frame_start
                        ..planned.frame_start
                            + usize::from(planned.request_frame_count)
                            + usize::from(planned.response_frame_count)
                    {
                        if self.frames[frame].outcome == FrameOutcome::NotReleased {
                            continue;
                        }
                        let candidate = self.observed_frame(frame, &mut cache)?;
                        let order = checked(candidate.end.checked_cmp(observed.end))?;
                        if order.is_gt()
                            || (order.is_eq()
                                && candidate.last.map_or(8, |v| v as u8)
                                    < observed.last.map_or(8, |v| v as u8))
                        {
                            observed = candidate;
                        }
                    }
                }
                observed.terms
            };
            let latency = if state.outcome == Outcome::Completed {
                Some(Ps::new(
                    state.terminal_ps.unwrap().get() - planned.release_ps.get(),
                ))
            } else {
                None
            };
            if let Some(latency) = latency
                && terms.total()? != latency
            {
                return Err(error("The completed critical path does not conserve time."));
            }
            messages.push(MessageObservation {
                state,
                latency_ps: latency,
                critical_path: terms,
            });
        }
        let mut frame_paths = Vec::with_capacity(self.frames.len());
        for (at, frame) in self.frames.iter().enumerate() {
            cache.memo.clear();
            frame_paths.push(if frame.outcome == FrameOutcome::NotReleased {
                PathTimingTerms::ZERO
            } else {
                self.observed_frame(at, &mut cache)?.terms
            });
        }
        let mut visit_paths = Vec::new();
        for (index, visit) in self.visits.iter().enumerate() {
            let Some(visit) = visit else { continue };
            if matches!(visit.phase, VisitPhase::Done | VisitPhase::Dropped) {
                continue;
            }
            cache.memo.clear();
            let terms = {
                let until = RatioPs::integer(self.time_ps);
                let path = visit
                    .output
                    .map_or(visit.eligible_path, |output| output.tail);
                let mut observed = self.observe_path(path, until, &mut cache)?;
                if visit.phase == VisitPhase::Waiting && self.time_ps >= visit.eligibility_ps {
                    observed = self.observe_path(visit.eligible_path, until, &mut cache)?;
                    observed.terms.values[Term::Queue as usize] = count(
                        observed.terms.values[Term::Queue as usize],
                        self.time_ps.get() - visit.eligibility_ps.get(),
                    )?;
                }
                observed.terms
            };
            visit_paths.push((index, terms));
        }
        Ok(FrameOutputView {
            common,
            messages,
            frame_paths,
            visit_paths,
        })
    }

    #[cfg(test)]
    pub fn snapshot(&self) -> Result<FrameSnapshot, PathError> {
        let mut resources = self.resources.clone();
        for row in &mut resources {
            row.totals.wire_occupancy_bits_in_service = if let Some(visit) = row.in_service {
                self.occupancy_observed(visit)?
            } else {
                0
            };
            Self::conserve(&row.totals)?;
            if row.waiting.len() as u64 != row.totals.queued_frames
                || row.in_service.is_some() != row.port_free_ps.is_some()
            {
                return Err(error("The queue ownership is inconsistent."));
            }
        }
        let source = self.source();
        let mut cache = ObservationScratch::new(self.paths.len())?;
        let mut messages = Vec::with_capacity(self.messages.len());
        let mut totals = LogicalTotals {
            scheduled_messages: self.messages.len() as u64,
            logical_payload_bytes: source.logical_bytes.logical_payload_bytes,
            logical_complete_frame_bytes: source.logical_bytes.logical_complete_frame_bytes,
            ..LogicalTotals::default()
        };
        for (at, state) in self.messages.iter().copied().enumerate() {
            let planned = &source.messages[at];
            match state.outcome {
                Outcome::NotReleased => totals.not_released_messages += 1,
                Outcome::Completed => totals.completed_messages += 1,
                Outcome::Dropped => totals.failed_messages += 1,
                Outcome::Pending => totals.pending_messages += 1,
            }
            let terms = if state.outcome == Outcome::NotReleased {
                PathTimingTerms::ZERO
            } else {
                let until = RatioPs::integer(state.terminal_ps.unwrap_or(self.time_ps));
                let mut observed = self.observe_path(state.path, until, &mut cache)?;
                if state.outcome == Outcome::Pending {
                    for frame in planned.frame_start
                        ..planned.frame_start
                            + usize::from(planned.request_frame_count)
                            + usize::from(planned.response_frame_count)
                    {
                        if self.frames[frame].outcome == FrameOutcome::NotReleased {
                            continue;
                        }
                        let candidate = self.observed_frame(frame, &mut cache)?;
                        let order = checked(candidate.end.checked_cmp(observed.end))?;
                        if order.is_gt()
                            || (order.is_eq()
                                && candidate.last.map_or(8, |v| v as u8)
                                    < observed.last.map_or(8, |v| v as u8))
                        {
                            observed = candidate;
                        }
                    }
                }
                observed.terms
            };
            let latency = if state.outcome == Outcome::Completed {
                Some(Ps::new(
                    state.terminal_ps.unwrap().get() - planned.release_ps.get(),
                ))
            } else {
                None
            };
            if let Some(latency) = latency
                && terms.total()? != latency
            {
                return Err(error("The completed critical path does not conserve time."));
            }
            messages.push(MessageObservation {
                state,
                latency_ps: latency,
                critical_path: terms,
            });
        }
        totals.released_messages =
            totals.completed_messages + totals.failed_messages + totals.pending_messages;
        if totals.scheduled_messages != totals.not_released_messages + totals.released_messages {
            return Err(error("Logical message conservation failed."));
        }
        let mut events: Vec<_> = self.heap.iter().map(|row| row.0).collect();
        events.sort();
        let complete = self.status == RunStatus::AllTerminal;
        if complete
            && (totals.pending_messages != 0
                || totals.not_released_messages != 0
                || self
                    .frames
                    .iter()
                    .any(|frame| frame.outcome == FrameOutcome::Active))
        {
            return Err(error("The terminal state retains active work."));
        }
        let mut frame_paths = Vec::with_capacity(self.frames.len());
        for (at, frame) in self.frames.iter().enumerate() {
            frame_paths.push(if frame.outcome == FrameOutcome::NotReleased {
                PathTimingTerms::ZERO
            } else {
                self.observed_frame(at, &mut cache)?.terms
            });
        }
        let mut visit_paths = Vec::with_capacity(self.visits.len());
        for visit in self.visits.iter() {
            let terms = if let Some(visit) = visit {
                let until = RatioPs::integer(self.time_ps);
                let path = visit
                    .output
                    .map_or(visit.eligible_path, |output| output.tail);
                let mut observed = self.observe_path(path, until, &mut cache)?;
                if visit.phase == VisitPhase::Waiting && self.time_ps >= visit.eligibility_ps {
                    observed = self.observe_path(visit.eligible_path, until, &mut cache)?;
                    observed.terms.values[Term::Queue as usize] = count(
                        observed.terms.values[Term::Queue as usize],
                        self.time_ps.get() - visit.eligibility_ps.get(),
                    )?;
                }
                Some(observed.terms)
            } else {
                None
            };
            visit_paths.push(terms);
        }
        Ok(FrameSnapshot {
            design_digest: self.design_digest,
            path_set_id: source.path_set_id.clone(),
            time_ps: self.time_ps,
            cursor: self.cursor,
            next_serial: self.next_serial,
            status: self.status,
            complete,
            pass: complete && totals.failed_messages == 0,
            totals,
            messages,
            frames: self.frames.clone(),
            frame_paths,
            visit_paths,
            visits: self.visits.iter().copied().collect(),
            resources,
            events,
        })
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub fn restore(
        design: Arc<CompiledDesign>,
        set: usize,
        state: &FrameSnapshot,
    ) -> Result<Self, PathError> {
        let mut session = Self::new(design, set)?;
        if session.design_digest != state.design_digest {
            return Err(error(
                "The saved frame state belongs to a different bound design.",
            ));
        }
        session.replay_to(state.cursor)?;
        if session.snapshot()? != *state {
            return Err(error("The saved frame state does not match exact replay."));
        }
        Ok(session)
    }
    fn replay_to(&mut self, cursor: u32) -> Result<(), PathError> {
        if u64::from(cursor) > self.event_limit {
            return Err(error("The replay cursor exceeds its bound."));
        }
        while self.cursor < cursor {
            if self.step((cursor - self.cursor).min(256) as u16)?.processed == 0 {
                return Err(error("The replay cursor is beyond the run."));
            }
        }
        Ok(())
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external frame replay comparison tests.")]
    pub fn scrub(&self, cursor: u32) -> Result<FrameSnapshot, PathError> {
        if cursor > self.cursor {
            return Err(error("The scrub cursor is in the future."));
        }
        self.replay_at(cursor)?.snapshot()
    }
    #[cfg_attr(
        test,
        allow(dead_code, reason = "Some source tests use only owned snapshots.")
    )]
    pub(super) fn at_cursor<T>(
        &self,
        cursor: u32,
        observe: impl FnOnce(&Self) -> Result<T, PathError>,
    ) -> Result<T, PathError> {
        if cursor == self.cursor {
            observe(self)
        } else {
            observe(&self.replay_at(cursor)?)
        }
    }
    #[cfg_attr(
        test,
        allow(dead_code, reason = "Some source tests use only owned snapshots.")
    )]
    pub(super) fn terminal_position(&self) -> Option<(u32, Ps)> {
        matches!(self.status, RunStatus::AllTerminal | RunStatus::Horizon)
            .then_some((self.cursor, self.time_ps))
    }
    pub(super) fn replay_at(&self, cursor: u32) -> Result<Self, PathError> {
        if cursor > self.cursor {
            return Err(error("The scrub cursor is in the future."));
        }
        let mut session = Self::new(Arc::clone(&self.design), self.set_index)?;
        session.replay_to(cursor)?;
        Ok(session)
    }
}
