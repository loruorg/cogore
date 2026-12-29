//! Private exact alpha scheduler. Public output codecs and hosts are separate.
use super::{
    alpha_cost::{
        Interval, PathTimingTerms, Term, checked, compile_costs, error, observe_cost, zero,
    },
    compile_bulk::{BulkOperation, BulkPlan},
    compile_design::{CompiledDesign, WorkPlan},
};
use crate::physical_timing::RatioPs;
use cogore_content::{Ps, path::*};
use std::{
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BinaryHeap},
    ops::Range,
    sync::Arc,
};

const MAX_EVENTS: u64 = 524_288;
const MAX_TRACE: usize = 131_072;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TaskStatus {
    Blocked,
    Ready,
    Running,
    Completed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RunStatus {
    Ready,
    Running,
    AllTerminal,
    Horizon,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EventAction {
    Release(u16),
    Start(u32),
    Complete(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Event {
    pub time_ps: Ps,
    pub exact_time: RatioPs,
    pub serial: u64,
    pub message_index: u16,
    pub action: EventAction,
}
impl Event {
    fn key(self) -> (u64, u8, u32, u16, u64) {
        let (phase, task) = match self.action {
            EventAction::Complete(task) => (0, task),
            EventAction::Start(task) => (1, task),
            EventAction::Release(_) => (1, 0),
        };
        (
            self.time_ps.get(),
            phase,
            task,
            self.message_index,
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
pub(super) struct TaskState {
    pub status: TaskStatus,
    pub remaining_dependencies: u32,
    pub ready_at: Option<RatioPs>,
    pub start_at: Option<RatioPs>,
    pub finish_at: Option<RatioPs>,
}
// Task times are fixed at compilation. Only status and dependency count change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RuntimeTask {
    status: TaskStatus,
    remaining_dependencies: u32,
}
impl RuntimeTask {
    fn observed(self, bounds: Bounds) -> TaskState {
        let ready = self.status != TaskStatus::Blocked;
        let started = matches!(self.status, TaskStatus::Running | TaskStatus::Completed);
        TaskState {
            status: self.status,
            remaining_dependencies: self.remaining_dependencies,
            ready_at: ready.then_some(bounds.start),
            start_at: started.then_some(bounds.start),
            finish_at: started.then_some(bounds.finish),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MessageState {
    pub released: bool,
    pub terminal_ps: Option<Ps>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ResourceState {
    pub resource_id: PathId,
    pub planned_transfers: u64,
    pub started_transfers: u64,
    pub completed_transfers: u64,
    pub planned_bytes: u64,
    pub started_bytes: u64,
    pub completed_bytes: u64,
    pub planned_service_ps: RatioPs,
    pub completed_service_ps: RatioPs,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TraceAction {
    Release,
    Completed,
    ComputeStart,
    ComputeComplete,
    CollectivePhaseStart,
    CollectivePhaseComplete,
    BulkTransferStart,
    BulkTransferComplete,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Trace {
    pub index: u32,
    pub cursor: u32,
    pub time_ps: Ps,
    pub action: TraceAction,
    pub message_index: u16,
    pub task_index: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TaskObservation {
    pub state: TaskState,
    pub critical_path: PathTimingTerms,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MessageObservation {
    pub state: MessageState,
    pub latency_ps: Option<Ps>,
    pub critical_path: PathTimingTerms,
}
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AlphaSnapshot {
    /// Private replay guard. This is not the public Path inputHash contract.
    pub design_digest: [u8; 32],
    pub path_set_id: PathId,
    pub time_ps: Ps,
    pub cursor: u32,
    pub next_serial: u64,
    pub status: RunStatus,
    pub tasks: Vec<TaskObservation>,
    pub messages: Vec<MessageObservation>,
    pub resources: Vec<ResourceState>,
    pub events: Vec<Event>,
}
/// Read-only projection access. Owned snapshots remain the validation oracle.
#[cfg_attr(
    test,
    allow(
        dead_code,
        reason = "Some source tests use only owned Alpha snapshots."
    )
)]
pub(super) trait AlphaState {
    fn design_digest(&self) -> [u8; 32];
    fn path_set_id(&self) -> &PathId;
    fn time_ps(&self) -> Ps;
    fn cursor(&self) -> u32;
    fn next_serial(&self) -> u64;
    fn status(&self) -> RunStatus;
    fn task_count(&self) -> usize;
    fn task(&self, index: usize) -> TaskObservation;
    fn messages(&self) -> &[MessageObservation];
    fn resources(&self) -> &[ResourceState];
    fn events(&self) -> &[Event];
    fn tasks(&self) -> impl ExactSizeIterator<Item = TaskObservation> {
        (0..self.task_count()).map(|index| self.task(index))
    }
}
#[cfg(test)]
impl AlphaState for AlphaSnapshot {
    fn design_digest(&self) -> [u8; 32] {
        self.design_digest
    }
    fn path_set_id(&self) -> &PathId {
        &self.path_set_id
    }
    fn time_ps(&self) -> Ps {
        self.time_ps
    }
    fn cursor(&self) -> u32 {
        self.cursor
    }
    fn next_serial(&self) -> u64 {
        self.next_serial
    }
    fn status(&self) -> RunStatus {
        self.status
    }
    fn task_count(&self) -> usize {
        self.tasks.len()
    }
    fn task(&self, index: usize) -> TaskObservation {
        self.tasks[index].clone()
    }
    fn messages(&self) -> &[MessageObservation] {
        &self.messages
    }
    fn resources(&self) -> &[ResourceState] {
        &self.resources
    }
    fn events(&self) -> &[Event] {
        &self.events
    }
}

#[cfg_attr(
    test,
    allow(
        dead_code,
        reason = "Some source tests use only owned Alpha snapshots."
    )
)]
pub(super) struct AlphaView<'a> {
    session: &'a AlphaSession,
    paths: Vec<ObservedPath>,
    messages: Vec<MessageObservation>,
    events: Vec<Event>,
}
impl AlphaState for AlphaView<'_> {
    fn design_digest(&self) -> [u8; 32] {
        self.session.design_digest
    }
    fn path_set_id(&self) -> &PathId {
        &self.session.source().path_set_id
    }
    fn time_ps(&self) -> Ps {
        self.session.time_ps
    }
    fn cursor(&self) -> u32 {
        self.session.cursor
    }
    fn next_serial(&self) -> u64 {
        self.session.next_serial
    }
    fn status(&self) -> RunStatus {
        self.session.status
    }
    fn task_count(&self) -> usize {
        self.session.tasks.len()
    }
    fn task(&self, index: usize) -> TaskObservation {
        TaskObservation {
            state: self.session.tasks[index].observed(self.session.fixed.bounds[index]),
            critical_path: self.paths[index].terms,
        }
    }
    fn messages(&self) -> &[MessageObservation] {
        &self.messages
    }
    fn resources(&self) -> &[ResourceState] {
        &self.session.resources
    }
    fn events(&self) -> &[Event] {
        &self.events
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Step {
    pub processed: u16,
    pub status: RunStatus,
    pub first_trace: usize,
    pub trace_count: usize,
}
#[derive(Clone, Copy, Debug)]
struct Bounds {
    start: RatioPs,
    finish: RatioPs,
}
#[derive(Clone, Copy, Debug)]
struct Charge {
    resource: usize,
    bytes: u64,
}
#[derive(Clone, Copy, Debug)]
struct ObservedPath {
    end: RatioPs,
    terms: PathTimingTerms,
    last: Option<Term>,
}

// These tables depend only on the checked design and never change during a run.
// A command candidate shares them while it owns all mutable runtime state.
struct FixedPlan {
    costs: Vec<Vec<Interval>>,
    bounds: Vec<Bounds>,
    service_rates: Vec<RatioPs>,
    charges: Vec<Vec<Charge>>,
    successor_offsets: Vec<usize>,
    successors: Vec<u32>,
    message_tasks: Vec<Range<usize>>,
    phase_first: Vec<bool>,
}

pub(super) struct AlphaSession {
    design: Arc<CompiledDesign>,
    design_digest: [u8; 32],
    set_index: usize,
    fixed: Arc<FixedPlan>,
    tasks: Vec<RuntimeTask>,
    messages: Vec<MessageState>,
    resources: Vec<ResourceState>,
    heap: BinaryHeap<Reverse<Event>>,
    trace: Vec<Trace>,
    time_ps: Ps,
    cursor: u32,
    next_serial: u64,
    status: RunStatus,
    #[cfg(test)]
    command_fault_cursor: Option<u32>,
}

fn plan(design: &CompiledDesign, set: usize) -> Result<&BulkPlan, PathError> {
    match design.work_plan() {
        WorkPlan::Bulk(sets) => sets
            .plans
            .get(set)
            .ok_or_else(|| error("The path set does not exist.")),
        WorkPlan::Frames(_) => Err(error(
            "The alpha runtime requires a collective or pipeline.",
        )),
    }
}
fn add_count(target: &mut u64, value: u64) -> Result<(), PathError> {
    *target = target
        .checked_add(value)
        .ok_or_else(|| error("A resource counter overflowed."))?;
    Ok(())
}

pub(super) fn design_digest_for(design: &CompiledDesign) -> Result<[u8; 32], PathError> {
    let input_bytes = serde_json::to_vec(&(
        design.source(),
        design.resolved(),
        design.selection(),
        design.board(),
        design.board_binding(),
    ))
    .map_err(|_| error("The bound design cannot be encoded for private replay."))?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"cogore/path/private-alpha-design/v1\0");
    hasher.update(&input_bytes);
    Ok(*hasher.finalize().as_bytes())
}

impl AlphaSession {
    pub fn new(design: Arc<CompiledDesign>, set_index: usize) -> Result<Self, PathError> {
        let source = plan(&design, set_index)?;
        let design_digest = design_digest_for(&design)?;
        let count = source.tasks.len();
        let message_count = usize::from(source.messages);
        let trace_limit = count
            .checked_add(message_count)
            .and_then(|n| n.checked_mul(2))
            .ok_or_else(|| error("The trace count overflowed."))?;
        if trace_limit > MAX_TRACE || message_count as u64 + 2 * count as u64 > MAX_EVENTS {
            return Err(error("The event or trace capacity is exceeded."));
        }
        let costs = compile_costs(&design, source)?;
        let release = RatioPs::integer(source.release_ps);
        let mut bounds: Vec<Bounds> = Vec::with_capacity(count);
        let mut tasks = Vec::with_capacity(count);
        let mut offsets = vec![0usize; count + 1];
        let mut message_tasks = vec![0..0; message_count];
        let mut phase_first = vec![false; count];
        let mut phases = BTreeMap::new();
        for (at, task) in source.tasks.iter().enumerate() {
            let dependencies = &source.dependencies
                [task.dependencies.start as usize..task.dependencies.end as usize];
            let mut start = release;
            for &parent in dependencies {
                if parent as usize >= at {
                    return Err(error("A dependency is not an earlier task."));
                }
                start = checked(start.checked_max(bounds[parent as usize].finish))?;
                offsets[parent as usize + 1] += 1;
            }
            let operation = &source.operations[task.operation_index as usize];
            let finish = checked(start.checked_add(operation.duration()))?;
            checked(finish.ceil())?;
            bounds.push(Bounds { start, finish });
            tasks.push(RuntimeTask {
                status: TaskStatus::Blocked,
                remaining_dependencies: dependencies.len() as u32,
            });
            let range = &mut message_tasks[usize::from(task.message_index)];
            if range.start == range.end {
                range.start = at;
            }
            range.end = at + 1;
            if matches!(
                operation,
                BulkOperation::Transfer {
                    alpha_ps: Some(_),
                    ..
                }
            ) {
                let key = (task.message_index, task.stage_index, task.phase_index);
                if phases.insert(key, at).is_none() {
                    phase_first[at] = true;
                }
            }
        }
        for at in 1..offsets.len() {
            offsets[at] += offsets[at - 1];
        }
        let mut fill = offsets.clone();
        let mut successors = vec![0; source.dependencies.len()];
        for (at, task) in source.tasks.iter().enumerate() {
            for &parent in &source.dependencies
                [task.dependencies.start as usize..task.dependencies.end as usize]
            {
                successors[fill[parent as usize]] = at as u32;
                fill[parent as usize] += 1;
            }
        }
        let mut resources: Vec<_> = design
            .resources()
            .resources
            .keys()
            .map(|id| ResourceState {
                resource_id: id.clone(),
                planned_transfers: 0,
                started_transfers: 0,
                completed_transfers: 0,
                planned_bytes: 0,
                started_bytes: 0,
                completed_bytes: 0,
                planned_service_ps: zero(),
                completed_service_ps: zero(),
            })
            .collect();
        let mut rates = vec![None; resources.len()];
        let mut charges = Vec::with_capacity(source.operations.len());
        for operation in &source.operations {
            let mut entries = Vec::new();
            if let BulkOperation::Transfer {
                route_index, bytes, ..
            } = operation
            {
                for (id, rate) in &source.routes[usize::from(*route_index)].resources {
                    let resource = resources
                        .binary_search_by(|row| row.resource_id.cmp(id))
                        .map_err(|_| error("The route resource is missing."))?;
                    if rates[resource].is_some_and(|previous| previous != *rate) {
                        return Err(error("A physical resource has conflicting service rates."));
                    }
                    rates[resource] = Some(*rate);
                    entries.push(Charge {
                        resource,
                        bytes: *bytes,
                    });
                }
            }
            charges.push(entries);
        }
        for task in &source.tasks {
            for charge in &charges[task.operation_index as usize] {
                let row = &mut resources[charge.resource];
                add_count(&mut row.planned_transfers, 1)?;
                add_count(&mut row.planned_bytes, charge.bytes)?;
            }
        }
        let service_rates: Vec<_> = rates
            .into_iter()
            .map(|rate| rate.unwrap_or_else(zero))
            .collect();
        for (row, rate) in resources.iter_mut().zip(&service_rates) {
            // The unreduced product proves every completion prefix fits, in any order.
            rate.numerator()
                .checked_mul(u128::from(row.planned_bytes))
                .ok_or_else(|| error("The exact service numerator exceeds its bound."))?;
            row.planned_service_ps = checked(rate.checked_mul(row.planned_bytes))?;
        }
        let mut heap = BinaryHeap::with_capacity(count + message_count);
        for message in 0..source.messages {
            heap.push(Reverse(Event {
                time_ps: source.release_ps,
                exact_time: release,
                serial: u64::from(message),
                message_index: message,
                action: EventAction::Release(message),
            }));
        }
        Ok(Self {
            design,
            design_digest,
            set_index,
            fixed: Arc::new(FixedPlan {
                costs,
                bounds,
                service_rates,
                charges,
                successor_offsets: offsets,
                successors,
                message_tasks,
                phase_first,
            }),
            tasks,
            resources,
            messages: vec![
                MessageState {
                    released: false,
                    terminal_ps: None
                };
                message_count
            ],
            heap,
            trace: Vec::with_capacity(trace_limit),
            time_ps: Ps::new(0),
            cursor: 0,
            next_serial: message_count as u64,
            status: RunStatus::Ready,
            #[cfg(test)]
            command_fault_cursor: None,
        })
    }

    /// Copy private dynamic state without accepting a saved state as authority.
    #[allow(dead_code)]
    pub(super) fn fork_command(&self) -> Result<Self, PathError> {
        use super::fork::{copy_heap, copy_id, copy_vec, vector};
        let mut resources = vector(self.resources.capacity())?;
        for row in &self.resources {
            resources.push(ResourceState {
                resource_id: copy_id(&row.resource_id)?,
                planned_transfers: row.planned_transfers,
                started_transfers: row.started_transfers,
                completed_transfers: row.completed_transfers,
                planned_bytes: row.planned_bytes,
                started_bytes: row.started_bytes,
                completed_bytes: row.completed_bytes,
                planned_service_ps: row.planned_service_ps,
                completed_service_ps: row.completed_service_ps,
            });
        }
        Ok(Self {
            design: self.design.clone(),
            design_digest: self.design_digest,
            set_index: self.set_index,
            fixed: Arc::clone(&self.fixed),
            tasks: copy_vec(&self.tasks)?,
            messages: copy_vec(&self.messages)?,
            resources,
            heap: copy_heap(&self.heap)?,
            trace: copy_vec(&self.trace)?,
            time_ps: self.time_ps,
            cursor: self.cursor,
            next_serial: self.next_serial,
            status: self.status,
            #[cfg(test)]
            command_fault_cursor: self.command_fault_cursor,
        })
    }
    #[cfg(test)]
    #[allow(dead_code)]
    pub(super) fn fail_after_for_test(&mut self, events: u32) {
        self.command_fault_cursor = self.cursor.checked_add(events);
    }
    fn source(&self) -> &BulkPlan {
        // Construction checks the variant and set; the owned design is immutable.
        match self.design.work_plan() {
            WorkPlan::Bulk(sets) => &sets.plans[self.set_index],
            WorkPlan::Frames(_) => unreachable!("The constructor rejects frame plans."),
        }
    }
    fn push_event(&mut self, action: EventAction, message: u16, exact: RatioPs) {
        // All times, total event count and heap space were checked at construction.
        self.heap.push(Reverse(Event {
            time_ps: exact.ceil().expect("The compiled time fits."),
            exact_time: exact,
            serial: self.next_serial,
            message_index: message,
            action,
        }));
        self.next_serial += 1;
    }
    fn emit(&mut self, action: TraceAction, message: u16, task: Option<u32>) {
        self.trace.push(Trace {
            index: self.trace.len() as u32,
            cursor: self.cursor,
            time_ps: self.time_ps,
            action,
            message_index: message,
            task_index: task,
        });
    }
    fn ready(&mut self, index: usize) {
        let start = self.fixed.bounds[index].start;
        let message = self.source().tasks[index].message_index;
        self.tasks[index].status = TaskStatus::Ready;
        self.push_event(EventAction::Start(index as u32), message, start);
    }

    /// Validate all fallible work before removing or mutating the next event.
    fn preflight(&self, event: Event) -> Result<(), PathError> {
        match event.action {
            EventAction::Release(message) => {
                if self.messages[usize::from(message)].released {
                    return Err(error("A message was already released."));
                }
            }
            EventAction::Start(index) => {
                let state = self.tasks[index as usize];
                if state.status != TaskStatus::Ready || state.remaining_dependencies != 0 {
                    return Err(error("The task is not ready."));
                }
            }
            EventAction::Complete(index) => {
                let at = index as usize;
                if self.tasks[at].status != TaskStatus::Running {
                    return Err(error("The task is not running."));
                }
                for &next in &self.fixed.successors
                    [self.fixed.successor_offsets[at]..self.fixed.successor_offsets[at + 1]]
                {
                    if self.tasks[next as usize].remaining_dependencies == 0 {
                        return Err(error("A dependency was already completed."));
                    }
                }
                for charge in &self.fixed.charges[self.source().tasks[at].operation_index as usize]
                {
                    let row = &self.resources[charge.resource];
                    let next = row
                        .completed_bytes
                        .checked_add(charge.bytes)
                        .ok_or_else(|| error("The completed byte counter overflowed."))?;
                    if next > row.started_bytes
                        || next > row.planned_bytes
                        || row.completed_transfers >= row.started_transfers
                    {
                        return Err(error("The completed work exceeds accepted work."));
                    }
                }
            }
        }
        Ok(())
    }

    fn process(&mut self, event: Event) {
        self.cursor += 1;
        self.time_ps = event.time_ps;
        self.status = RunStatus::Running;
        match event.action {
            EventAction::Release(message) => {
                self.messages[usize::from(message)].released = true;
                self.emit(TraceAction::Release, message, None);
                for index in self.fixed.message_tasks[usize::from(message)].clone() {
                    if self.tasks[index].remaining_dependencies == 0 {
                        self.ready(index);
                    }
                }
            }
            EventAction::Start(index) => {
                let at = index as usize;
                let bounds = self.fixed.bounds[at];
                self.tasks[at].status = TaskStatus::Running;
                let operation = self.source().tasks[at].operation_index as usize;
                let action = match self.source().operations[operation] {
                    BulkOperation::Compute { .. } => Some(TraceAction::ComputeStart),
                    BulkOperation::Transfer { .. } => Some(TraceAction::BulkTransferStart),
                    BulkOperation::Barrier => None,
                };
                if self.fixed.phase_first[at] {
                    self.emit(
                        TraceAction::CollectivePhaseStart,
                        event.message_index,
                        Some(index),
                    );
                }
                if let Some(action) = action {
                    self.emit(action, event.message_index, Some(index));
                }
                for charge in &self.fixed.charges[operation] {
                    let row = &mut self.resources[charge.resource];
                    row.started_transfers += 1;
                    row.started_bytes += charge.bytes;
                }
                self.push_event(
                    EventAction::Complete(index),
                    event.message_index,
                    bounds.finish,
                );
            }
            EventAction::Complete(index) => {
                let at = index as usize;
                self.tasks[at].status = TaskStatus::Completed;
                let operation = self.source().tasks[at].operation_index as usize;
                let action = match self.source().operations[operation] {
                    BulkOperation::Compute { .. } => TraceAction::ComputeComplete,
                    BulkOperation::Transfer { .. } => TraceAction::BulkTransferComplete,
                    BulkOperation::Barrier => TraceAction::CollectivePhaseComplete,
                };
                self.emit(action, event.message_index, Some(index));
                for charge in &self.fixed.charges[operation] {
                    let row = &mut self.resources[charge.resource];
                    row.completed_transfers += 1;
                    row.completed_bytes += charge.bytes;
                    row.completed_service_ps = self.fixed.service_rates[charge.resource]
                        .checked_mul(row.completed_bytes)
                        .expect("Construction proved every exact service prefix fits.");
                }
                if self.source().message_last_tasks[usize::from(event.message_index)] == index {
                    self.messages[usize::from(event.message_index)].terminal_ps =
                        Some(event.time_ps);
                    self.emit(TraceAction::Completed, event.message_index, None);
                }
                for pos in self.fixed.successor_offsets[at]..self.fixed.successor_offsets[at + 1] {
                    let next = self.fixed.successors[pos] as usize;
                    self.tasks[next].remaining_dependencies -= 1;
                    let message = self.source().tasks[next].message_index;
                    if self.tasks[next].remaining_dependencies == 0
                        && self.messages[usize::from(message)].released
                    {
                        self.ready(next);
                    }
                }
            }
        }
    }

    pub fn step(&mut self, max_events: u16) -> Result<Step, PathError> {
        if !(1..=256).contains(&max_events) {
            return Err(error("A step needs 1 to 256 events."));
        }
        let first_trace = self.trace.len();
        let mut processed = 0;
        if matches!(self.status, RunStatus::AllTerminal | RunStatus::Horizon) {
            return Ok(Step {
                processed,
                status: self.status,
                first_trace,
                trace_count: 0,
            });
        }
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
            self.preflight(event)?;
            self.heap.pop();
            self.process(event);
            processed += 1;
        }
        if self.heap.is_empty() {
            self.status = RunStatus::AllTerminal;
        } else if self
            .heap
            .peek()
            .is_some_and(|row| row.0.time_ps > self.source().horizon_ps)
        {
            self.status = RunStatus::Horizon;
            self.time_ps = self.source().horizon_ps;
        }
        Ok(Step {
            processed,
            status: self.status,
            first_trace,
            trace_count: self.trace.len() - first_trace,
        })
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
    pub(super) fn into_trace(self) -> (u32, Ps, Vec<Trace>) {
        (self.cursor, self.time_ps, self.trace)
    }
    pub fn trace(&self) -> &[Trace] {
        &self.trace
    }

    /// Fault injection is absent from production builds and public restore.
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub(super) fn inject_completed_bytes_for_test(&mut self, resource: usize, value: u64) {
        self.resources[resource].completed_bytes = value;
    }

    fn observed_paths(&self) -> Result<Vec<ObservedPath>, PathError> {
        let source = self.source();
        let release = RatioPs::integer(source.release_ps);
        let observed = RatioPs::integer(self.time_ps);
        let mut paths: Vec<ObservedPath> = super::fork::vector(self.tasks.len())?;
        for (at, task) in source.tasks.iter().enumerate() {
            let mut selected = ObservedPath {
                end: release,
                terms: PathTimingTerms::ZERO,
                last: None,
            };
            let mut selected_index = u32::MAX;
            if self.messages[usize::from(task.message_index)].released {
                for &parent in &source.dependencies
                    [task.dependencies.start as usize..task.dependencies.end as usize]
                {
                    let candidate = paths[parent as usize];
                    let order = checked(candidate.end.checked_cmp(selected.end))?;
                    let priority = candidate.last.map_or(8, |term| term as u8);
                    let selected_priority = selected.last.map_or(8, |term| term as u8);
                    if order.is_gt()
                        || (order.is_eq()
                            && (priority, parent) < (selected_priority, selected_index))
                    {
                        selected = candidate;
                        selected_index = parent;
                    }
                }
                if matches!(
                    self.tasks[at].status,
                    TaskStatus::Running | TaskStatus::Completed
                ) {
                    selected.end = observe_cost(
                        &self.fixed.costs[task.operation_index as usize],
                        self.fixed.bounds[at].start,
                        observed,
                        &mut selected.terms,
                        &mut selected.last,
                    )?;
                }
            }
            paths.push(selected);
        }
        Ok(paths)
    }

    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some source tests use only owned Alpha snapshots."
        )
    )]
    pub(super) fn view(&self) -> Result<AlphaView<'_>, PathError> {
        let paths = self.observed_paths()?;
        let source = self.source();
        let mut messages = super::fork::vector(self.messages.len())?;
        for (at, state) in self.messages.iter().enumerate() {
            messages.push(MessageObservation {
                state: *state,
                latency_ps: state
                    .terminal_ps
                    .map(|end| Ps::new(end.get() - source.release_ps.get())),
                critical_path: if state.released {
                    paths[source.message_last_tasks[at] as usize].terms
                } else {
                    PathTimingTerms::ZERO
                },
            });
        }
        let mut events = super::fork::vector(self.heap.len())?;
        events.extend(self.heap.iter().map(|entry| entry.0));
        // Event keys contain a unique serial, so there are no equal-key rows.
        // The same exact order needs no temporary sort allocation.
        events.sort_unstable();
        Ok(AlphaView {
            session: self,
            paths,
            messages,
            events,
        })
    }

    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some source tests use only owned Alpha snapshots."
        )
    )]
    pub(super) fn at_cursor<T>(
        &self,
        cursor: u32,
        read: impl FnOnce(&Self) -> Result<T, PathError>,
    ) -> Result<T, PathError> {
        if cursor > self.cursor {
            return Err(error("The scrub cursor is in the future."));
        }
        if cursor == self.cursor {
            return read(self);
        }
        let mut replay = self.replay_from_start()?;
        replay.replay_to(cursor)?;
        read(&replay)
    }

    #[cfg(test)]
    pub fn snapshot(&self) -> Result<AlphaSnapshot, PathError> {
        let paths = self.observed_paths()?;
        let source = self.source();
        let tasks = self
            .tasks
            .iter()
            .zip(&paths)
            .zip(&self.fixed.bounds)
            .map(|((state, path), bounds)| TaskObservation {
                state: state.observed(*bounds),
                critical_path: path.terms,
            })
            .collect();
        let messages = self
            .messages
            .iter()
            .enumerate()
            .map(|(at, state)| MessageObservation {
                state: *state,
                latency_ps: state
                    .terminal_ps
                    .map(|end| Ps::new(end.get() - source.release_ps.get())),
                critical_path: if state.released {
                    paths[source.message_last_tasks[at] as usize].terms
                } else {
                    PathTimingTerms::ZERO
                },
            })
            .collect();
        let mut events: Vec<_> = self.heap.iter().map(|entry| entry.0).collect();
        events.sort();
        Ok(AlphaSnapshot {
            design_digest: self.design_digest,
            path_set_id: source.path_set_id.clone(),
            time_ps: self.time_ps,
            cursor: self.cursor,
            next_serial: self.next_serial,
            status: self.status,
            tasks,
            messages,
            resources: self.resources.clone(),
            events,
        })
    }

    /// Bounded deterministic replay validates every dynamic field, not just a hash.
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub fn restore(
        design: Arc<CompiledDesign>,
        set: usize,
        state: &AlphaSnapshot,
    ) -> Result<Self, PathError> {
        let mut session = Self::new(design, set)?;
        session.replay_to(state.cursor)?;
        if session.snapshot()? != *state {
            return Err(error("The saved state does not match exact replay."));
        }
        Ok(session)
    }
    fn replay_to(&mut self, cursor: u32) -> Result<(), PathError> {
        if u64::from(cursor) > MAX_EVENTS {
            return Err(error("The replay cursor exceeds its bound."));
        }
        while self.cursor < cursor {
            let step = self.step((cursor - self.cursor).min(256) as u16)?;
            if step.processed == 0 {
                return Err(error("The replay cursor is beyond the run."));
            }
        }
        Ok(())
    }
    fn replay_from_start(&self) -> Result<Self, PathError> {
        use super::fork::{copy_id, vector};
        let source = self.source();
        let mut tasks = vector(source.tasks.len())?;
        for task in &source.tasks {
            tasks.push(RuntimeTask {
                status: TaskStatus::Blocked,
                remaining_dependencies: task.dependencies.end - task.dependencies.start,
            });
        }
        let mut resources = vector(self.resources.len())?;
        for row in &self.resources {
            resources.push(ResourceState {
                resource_id: copy_id(&row.resource_id)?,
                planned_transfers: row.planned_transfers,
                started_transfers: 0,
                completed_transfers: 0,
                planned_bytes: row.planned_bytes,
                started_bytes: 0,
                completed_bytes: 0,
                planned_service_ps: row.planned_service_ps,
                completed_service_ps: zero(),
            });
        }
        let mut messages = vector(usize::from(source.messages))?;
        let mut heap = BinaryHeap::new();
        heap.try_reserve_exact(source.tasks.len() + usize::from(source.messages))
            .map_err(|_| error("Replay event storage is unavailable."))?;
        for message in 0..source.messages {
            messages.push(MessageState {
                released: false,
                terminal_ps: None,
            });
            heap.push(Reverse(Event {
                time_ps: source.release_ps,
                exact_time: RatioPs::integer(source.release_ps),
                serial: u64::from(message),
                message_index: message,
                action: EventAction::Release(message),
            }));
        }
        Ok(Self {
            design: Arc::clone(&self.design),
            design_digest: self.design_digest,
            set_index: self.set_index,
            fixed: Arc::clone(&self.fixed),
            tasks,
            messages,
            resources,
            heap,
            trace: vector(self.trace.capacity())?,
            time_ps: Ps::new(0),
            cursor: 0,
            next_serial: u64::from(source.messages),
            status: RunStatus::Ready,
            #[cfg(test)]
            command_fault_cursor: None,
        })
    }
    #[cfg_attr(
        test,
        allow(dead_code, reason = "Some source tests use only owned snapshots.")
    )]
    pub(super) fn terminal_position(&self) -> Option<(u32, Ps)> {
        matches!(self.status, RunStatus::AllTerminal | RunStatus::Horizon)
            .then_some((self.cursor, self.time_ps))
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Alpha replay comparison tests.")]
    pub fn scrub(&self, cursor: u32) -> Result<AlphaSnapshot, PathError> {
        if cursor > self.cursor {
            return Err(error("The scrub cursor is in the future."));
        }
        // The accepted state already names this cursor. Keep replay storage for
        // earlier cursors only; snapshot and projection checks remain unchanged.
        if cursor == self.cursor {
            return self.snapshot();
        }
        let mut replay = self.replay_from_start()?;
        replay.replay_to(cursor)?;
        replay.snapshot()
    }
}
