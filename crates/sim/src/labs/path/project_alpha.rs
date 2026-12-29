//! Read-only alpha output. These records cannot restore or authorize a run.
use super::{
    alpha_cost::{PathTimingTerms as NativeTerms, Term},
    compile_bulk::{BulkOperation, BulkPlan},
    compile_design::WorkPlan,
    identity,
    input::PreparedPathRun,
    output as out,
    runtime_alpha::{self as native, AlphaState, TaskStatus},
};
use crate::physical_timing::RatioPs;
use cogore_content::{
    Ps,
    path::{Count64, PathError, PathId},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

fn error(message: &str) -> PathError {
    PathError::at("projection", message)
}
fn check(value: bool, message: &str) -> Result<(), PathError> {
    if value { Ok(()) } else { Err(error(message)) }
}
fn terms(value: NativeTerms) -> Result<out::PathTimingTerms, PathError> {
    value.total()?;
    Ok(out::PathTimingTerms {
        propagation_ps: value.get(Term::Propagation),
        serialization_ps: value.get(Term::Serialization),
        switching_ps: value.get(Term::Switching),
        stack_ps: value.get(Term::Stack),
        queue_ps: value.get(Term::Queue),
        device_ps: value.get(Term::Device),
        compute_ps: value.get(Term::Compute),
        setup_ps: value.get(Term::Setup),
    })
}
fn add(target: &mut u64, amount: u64) -> Result<(), PathError> {
    *target = target
        .checked_add(amount)
        .ok_or_else(|| error("A planned count overflowed."))?;
    Ok(())
}
fn resource(row: &native::ResourceState) -> Result<out::BulkResourceTotals, PathError> {
    Ok(out::BulkResourceTotals {
        resource_id: row.resource_id.clone(),
        planned_transfers: Count64::new(row.planned_transfers),
        started_transfers: Count64::new(row.started_transfers),
        completed_transfers: Count64::new(row.completed_transfers),
        planned_bytes: Count64::new(row.planned_bytes),
        started_bytes: Count64::new(row.started_bytes),
        completed_bytes: Count64::new(row.completed_bytes),
        planned_service_ps: row.planned_service_ps.try_into()?,
        completed_service_ps: row.completed_service_ps.try_into()?,
    })
}
struct ResourcePlan {
    transfers: u64,
    bytes: u64,
    rate: Option<RatioPs>,
}
#[derive(Clone, Copy)]
pub(super) enum Detail {
    Full,
    Summary,
}

/// Task indices name compiled tasks. They never name heap positions.
pub(super) struct AlphaProjection<'a> {
    prepared: &'a PreparedPathRun,
    plan: &'a BulkPlan,
    design_digest: [u8; 32],
    logical_bytes: u64,
    resources: BTreeMap<PathId, ResourcePlan>,
    phase_first: Vec<bool>,
}
impl<'a> AlphaProjection<'a> {
    pub fn new(prepared: &'a PreparedPathRun) -> Result<Self, PathError> {
        let WorkPlan::Bulk(sets) = prepared.design().work_plan() else {
            return Err(error("Alpha output requires a bulk design."));
        };
        let plan = sets
            .plans
            .get(prepared.set_index())
            .ok_or_else(|| error("The selected plan is missing."))?;
        check(
            &plan.path_set_id == prepared.path_set_id()
                && usize::from(plan.path_set_index) == prepared.set_index(),
            "The selected plan ID differs.",
        )?;
        check(
            plan.tasks.len() <= 131_072
                && plan.counts.tasks == plan.tasks.len() as u64
                && plan.messages <= 1024
                && plan.message_last_tasks.len() == usize::from(plan.messages),
            "The alpha plan exceeds output shape bounds.",
        )?;
        let mut resources: BTreeMap<_, _> = prepared
            .design()
            .resources()
            .resources
            .keys()
            .map(|id| {
                (
                    id.clone(),
                    ResourcePlan {
                        transfers: 0,
                        bytes: 0,
                        rate: None,
                    },
                )
            })
            .collect();
        let mut logical_bytes = 0;
        let mut phases = BTreeSet::new();
        let mut phase_first = Vec::with_capacity(plan.tasks.len());
        for task in &plan.tasks {
            check(
                task.message_index < plan.messages,
                "A task owner is outside the selected plan.",
            )?;
            let operation = plan
                .operations
                .get(task.operation_index as usize)
                .ok_or_else(|| error("The compiled operation is missing."))?;
            let first = if let BulkOperation::Transfer {
                route_index,
                bytes,
                alpha_ps,
                ..
            } = operation
            {
                add(&mut logical_bytes, *bytes)?;
                let route = plan
                    .routes
                    .get(usize::from(*route_index))
                    .ok_or_else(|| error("The compiled route is missing."))?;
                for (id, rate) in &route.resources {
                    let row = resources
                        .get_mut(id)
                        .ok_or_else(|| error("The route resource is missing."))?;
                    check(
                        row.rate.is_none_or(|previous| previous == *rate),
                        "A resource has conflicting exact rates.",
                    )?;
                    row.rate = Some(*rate);
                    add(&mut row.transfers, 1)?;
                    add(&mut row.bytes, *bytes)?;
                }
                alpha_ps.is_some()
                    && phases.insert((task.message_index, task.stage_index, task.phase_index))
            } else {
                false
            };
            phase_first.push(first);
        }
        Ok(Self {
            prepared,
            plan,
            design_digest: native::design_digest_for(prepared.design())?,
            logical_bytes,
            resources,
            phase_first,
        })
    }
    fn operation(
        &self,
        index: u32,
    ) -> Result<(&super::compile_bulk::BulkTask, &BulkOperation), PathError> {
        let task = self
            .plan
            .tasks
            .get(index as usize)
            .ok_or_else(|| error("The task is not in the selected plan."))?;
        let operation = self
            .plan
            .operations
            .get(task.operation_index as usize)
            .ok_or_else(|| error("The compiled operation is missing."))?;
        Ok((task, operation))
    }
    fn check(&self, state: &impl AlphaState) -> Result<(), PathError> {
        check(
            state.design_digest() == self.design_digest
                && state.path_set_id() == self.prepared.path_set_id(),
            "The snapshot belongs to another design or path set.",
        )?;
        check(
            state.cursor() <= 524_288
                && state.events().len() <= 524_288
                && state.next_serial() <= 524_288
                && state.time_ps() <= self.plan.horizon_ps
                && state.messages().len() == usize::from(self.plan.messages)
                && state.task_count() == self.plan.tasks.len()
                && state.resources().len() == self.resources.len(),
            "The snapshot shape differs from its plan.",
        )?;
        for (index, (planned, row)) in self.plan.tasks.iter().zip(state.tasks()).enumerate() {
            let task = row.state;
            let dependencies = planned
                .dependencies
                .end
                .checked_sub(planned.dependencies.start)
                .ok_or_else(|| error("The dependency range is invalid."))?;
            check(
                task.remaining_dependencies <= dependencies,
                "The remaining dependency count is invalid.",
            )?;
            let ready = task.status != TaskStatus::Blocked;
            let started = matches!(task.status, TaskStatus::Running | TaskStatus::Completed);
            check(
                task.ready_at.is_some() == ready
                    && task.start_at.is_some() == started
                    && task.finish_at.is_some() == started
                    && (!ready || task.remaining_dependencies == 0),
                "The task timing shape differs from its status.",
            )?;
            if let Some(time) = task.ready_at {
                check(
                    time.ceil().map_err(|e| error(&e.to_string()))? <= state.time_ps(),
                    "A task is ready beyond the observed time.",
                )?;
            }
            if let (Some(start), Some(finish)) = (task.start_at, task.finish_at) {
                check(
                    task.ready_at == Some(start)
                        && start
                            .checked_add(self.operation(index as u32)?.1.duration())
                            .map_err(|e| error(&e.to_string()))?
                            == finish,
                    "The task boundaries differ from the compiled duration.",
                )?;
                if task.status == TaskStatus::Completed {
                    check(
                        finish.ceil().map_err(|e| error(&e.to_string()))? <= state.time_ps(),
                        "A task completion is not observed.",
                    )?;
                }
            }
        }
        for (row, (id, planned)) in state.resources().iter().zip(&self.resources) {
            check(
                &row.resource_id == id,
                "Resource rows must keep their exact sorted order.",
            )?;
            check(
                row.planned_transfers == planned.transfers
                    && row.planned_bytes == planned.bytes
                    && row.completed_transfers <= row.started_transfers
                    && row.started_transfers <= row.planned_transfers
                    && row.completed_bytes <= row.started_bytes
                    && row.started_bytes <= row.planned_bytes,
                "The resource counters differ from planned or observed work.",
            )?;
            let rate = planned.rate.unwrap_or_else(|| RatioPs::integer(Ps::new(0)));
            check(
                row.planned_service_ps
                    == rate
                        .checked_mul(row.planned_bytes)
                        .map_err(|e| error(&e.to_string()))?
                    && row.completed_service_ps
                        == rate
                            .checked_mul(row.completed_bytes)
                            .map_err(|e| error(&e.to_string()))?,
                "The exact resource service differs from its byte count.",
            )?;
        }
        check(
            state
                .events()
                .windows(2)
                .all(|events| events[0] < events[1]),
            "Pending events must keep native order.",
        )?;
        for event in state.events() {
            check(
                event.time_ps >= state.time_ps()
                    && event.serial < state.next_serial()
                    && event.exact_time.ceil().map_err(|e| error(&e.to_string()))? == event.time_ps,
                "A pending event time or serial is invalid.",
            )?;
            self.event(*event)?;
        }
        if state.status() == native::RunStatus::AllTerminal {
            check(
                state.events().is_empty()
                    && state
                        .tasks()
                        .all(|row| row.state.status == TaskStatus::Completed)
                    && state
                        .messages()
                        .iter()
                        .all(|row| row.state.terminal_ps.is_some()),
                "The terminal snapshot has unfinished work.",
            )?;
        }
        Ok(())
    }
    fn totals(&self, state: &impl AlphaState) -> out::PathLogicalTotals {
        let released = state
            .messages()
            .iter()
            .filter(|row| row.state.released)
            .count() as u64;
        let completed = state
            .messages()
            .iter()
            .filter(|row| row.state.terminal_ps.is_some())
            .count() as u64;
        out::PathLogicalTotals {
            scheduled_messages: Count64::new(u64::from(self.plan.messages)),
            not_released_messages: Count64::new(u64::from(self.plan.messages) - released),
            released_messages: Count64::new(released),
            completed_messages: Count64::new(completed),
            failed_messages: Count64::new(0),
            pending_messages: Count64::new(released - completed),
            logical_payload_bytes: Count64::new(self.logical_bytes),
            logical_complete_frame_bytes: Count64::new(0),
        }
    }
    fn messages(&self, state: &impl AlphaState) -> Result<Vec<out::MessageIdentity>, PathError> {
        state
            .messages()
            .iter()
            .enumerate()
            .map(|(index, row)| {
                check(
                    row.latency_ps.is_some() == row.state.terminal_ps.is_some()
                        && (row.state.terminal_ps.is_none() || row.state.released),
                    "The message completion state is inconsistent.",
                )?;
                if let (Some(latency), Some(time)) = (row.latency_ps, row.state.terminal_ps) {
                    check(
                        time <= state.time_ps()
                            && time.get().checked_sub(self.plan.release_ps.get())
                                == Some(latency.get())
                            && row.critical_path.total()? == latency,
                        "The completed latency differs from its causal path.",
                    )?;
                }
                check(
                    !row.state.released || self.plan.release_ps <= state.time_ps(),
                    "A message release is not observed.",
                )?;
                Ok(out::MessageIdentity {
                    path_set_id: self.prepared.path_set_id().clone(),
                    message_index: index as u32,
                    release_ps: self.plan.release_ps,
                    outcome: if row.state.terminal_ps.is_some() {
                        out::MessageOutcome::Completed
                    } else if row.state.released {
                        out::MessageOutcome::Pending
                    } else {
                        out::MessageOutcome::NotReleased
                    },
                    terminal_ps: row.state.terminal_ps,
                    latency_ps: row.latency_ps,
                    cause: None,
                    critical_path: terms(row.critical_path)?,
                })
            })
            .collect()
    }
    pub fn observation(&self, state: &impl AlphaState) -> Result<out::PathObservation, PathError> {
        self.check(state)?;
        self.messages(state)?;
        Ok(out::PathObservation {
            input_hash: self.prepared.input_hash().clone(),
            path_set_id: self.prepared.path_set_id().clone(),
            cursor: state.cursor(),
            time_ps: state.time_ps(),
            model: out::PathModel::AlphaBeta,
            status: match state.status() {
                native::RunStatus::Ready => out::PathStatus::Ready,
                native::RunStatus::Running => out::PathStatus::Running,
                native::RunStatus::AllTerminal => out::PathStatus::AllTerminal,
                native::RunStatus::Horizon => out::PathStatus::Horizon,
            },
            complete: state.status() == native::RunStatus::AllTerminal,
            totals: self.totals(state),
            resources: out::ResourceIdentity::AlphaBeta {
                rows: state
                    .resources()
                    .iter()
                    .map(resource)
                    .collect::<Result<_, _>>()?,
            },
        })
    }
    pub fn pending(&self, state: &impl AlphaState) -> Result<out::AlphaPendingIdentity, PathError> {
        self.check(state)?;
        let messages = self.messages(state)?;
        let tasks = self.task_rows(state).collect::<Result<_, PathError>>()?;
        Ok(out::AlphaPendingIdentity {
            input_hash: self.prepared.input_hash().clone(),
            path_set_id: self.prepared.path_set_id().clone(),
            time_ps: state.time_ps(),
            next_serial: Count64::new(state.next_serial()),
            messages,
            resources: state
                .resources()
                .iter()
                .map(resource)
                .collect::<Result<_, _>>()?,
            tasks,
            events: state
                .events()
                .iter()
                .map(|event| self.event(*event))
                .collect::<Result<_, _>>()?,
        })
    }
    fn task_rows<'b>(
        &'b self,
        state: &'b impl AlphaState,
    ) -> impl Iterator<Item = Result<out::AlphaTaskIdentity, PathError>> + 'b {
        self.plan
            .tasks
            .iter()
            .zip(state.tasks())
            .enumerate()
            .map(|(index, (planned, row))| {
                Ok(out::AlphaTaskIdentity {
                    task_index: index as u32,
                    message_index: u32::from(planned.message_index),
                    status: match row.state.status {
                        TaskStatus::Blocked => out::AlphaTaskStatus::Blocked,
                        TaskStatus::Ready => out::AlphaTaskStatus::Ready,
                        TaskStatus::Running => out::AlphaTaskStatus::Running,
                        TaskStatus::Completed => out::AlphaTaskStatus::Completed,
                    },
                    remaining_dependencies: row.state.remaining_dependencies,
                    ready_at: row.state.ready_at.map(TryInto::try_into).transpose()?,
                    start_at: row.state.start_at.map(TryInto::try_into).transpose()?,
                    finish_at: row.state.finish_at.map(TryInto::try_into).transpose()?,
                    critical_path: terms(row.critical_path)?,
                })
            })
    }
    pub fn pending_fields(
        &self,
        state: &impl AlphaState,
        object: &mut identity::stream::Object<'_>,
    ) -> Result<(), PathError> {
        self.check(state)?;
        object.array(
            "events",
            state.events().iter().map(|event| self.event(*event)),
        )?;
        object.field("inputHash", self.prepared.input_hash())?;
        object.field("kind", "alphaBeta")?;
        object.field("messages", &self.messages(state)?)?;
        object.field("nextSerial", &Count64::new(state.next_serial()))?;
        object.field("pathSetId", self.prepared.path_set_id())?;
        object.array("resources", state.resources().iter().map(resource))?;
        object.array("tasks", self.task_rows(state))?;
        object.field("timePs", &state.time_ps())
    }
    fn event(&self, event: native::Event) -> Result<out::AlphaEventIdentity, PathError> {
        let action = match event.action {
            native::EventAction::Release(index) => {
                check(
                    index < self.plan.messages
                        && index == event.message_index
                        && event.exact_time == RatioPs::integer(self.plan.release_ps),
                    "The pending release is not declared.",
                )?;
                out::AlphaEventAction::Release {
                    message_index: u32::from(index),
                }
            }
            native::EventAction::Start(index) | native::EventAction::Complete(index) => {
                check(
                    self.operation(index)?.0.message_index == event.message_index,
                    "The pending task belongs to another message.",
                )?;
                if matches!(event.action, native::EventAction::Start(_)) {
                    out::AlphaEventAction::TaskStart { task_index: index }
                } else {
                    out::AlphaEventAction::TaskComplete { task_index: index }
                }
            }
        };
        Ok(out::AlphaEventIdentity {
            time_ps: event.time_ps,
            exact_time: event.exact_time.try_into()?,
            serial: Count64::new(event.serial),
            action,
        })
    }
    fn trace_row(&self, row: native::Trace) -> Result<out::PathTraceEvent, PathError> {
        use native::TraceAction as A;
        use out::PathTraceAction as B;
        check(
            row.message_index < self.plan.messages,
            "The trace message is not declared.",
        )?;
        let message_index = u32::from(row.message_index);
        let action = match row.action {
            A::Release | A::Completed => {
                check(
                    row.task_index.is_none(),
                    "A message trace cannot contain a task.",
                )?;
                if row.action == A::Release {
                    B::Release { message_index }
                } else {
                    B::Completed { message_index }
                }
            }
            action => {
                let task_index = row
                    .task_index
                    .ok_or_else(|| error("The trace task is missing."))?;
                let (task, operation) = self.operation(task_index)?;
                check(
                    task.message_index == row.message_index,
                    "The trace task belongs to another message.",
                )?;
                match (action, operation) {
                    (A::ComputeStart, BulkOperation::Compute { .. }) => B::ComputeStart {
                        task_index,
                        message_index,
                    },
                    (A::ComputeComplete, BulkOperation::Compute { .. }) => B::ComputeComplete {
                        task_index,
                        message_index,
                    },
                    (A::BulkTransferStart, BulkOperation::Transfer { .. }) => {
                        B::BulkTransferStart {
                            task_index,
                            message_index,
                        }
                    }
                    (A::BulkTransferComplete, BulkOperation::Transfer { .. }) => {
                        B::BulkTransferComplete {
                            task_index,
                            message_index,
                        }
                    }
                    (
                        A::CollectivePhaseStart,
                        BulkOperation::Transfer {
                            alpha_ps: Some(_), ..
                        },
                    ) if self.phase_first[task_index as usize] => B::CollectivePhaseStart {
                        task_index,
                        message_index,
                    },
                    (A::CollectivePhaseComplete, BulkOperation::Barrier) => {
                        B::CollectivePhaseComplete {
                            task_index,
                            message_index,
                        }
                    }
                    _ => {
                        return Err(error(
                            "The trace action differs from its compiled operation.",
                        ));
                    }
                }
            }
        };
        Ok(out::PathTraceEvent {
            index: row.index,
            cursor: row.cursor,
            time_ps: row.time_ps,
            action,
            queue: None,
        })
    }
    fn check_trace_range(
        &self,
        cursor: u32,
        time_ps: cogore_content::Ps,
        trace: &[native::Trace],
        range: Range<usize>,
    ) -> Result<usize, PathError> {
        check(
            trace.len() <= 131_072
                && trace.windows(2).all(|rows| {
                    rows[0].cursor <= rows[1].cursor && rows[0].time_ps <= rows[1].time_ps
                }),
            "The trace exceeds its bound or is out of order.",
        )?;
        let observed = trace.partition_point(|row| row.cursor <= cursor);
        check(
            range.start <= range.end && range.end <= observed,
            "The trace range is outside this cursor.",
        )?;
        for (index, row) in trace[..observed].iter().enumerate() {
            check(
                row.index as usize == index && row.time_ps <= time_ps,
                "The trace index or time is not observed.",
            )?;
        }
        Ok(observed)
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only owned output."
        )
    )]
    pub fn trace_fields(
        &self,
        cursor: u32,
        time_ps: cogore_content::Ps,
        trace: &[native::Trace],
        object: &mut identity::stream::Object<'_>,
    ) -> Result<(), PathError> {
        let count = trace.partition_point(|row| row.cursor <= cursor);
        let observed = self.check_trace_range(cursor, time_ps, trace, 0..count)?;
        object.field("observedRecords", &(observed as u32))?;
        object.array(
            "records",
            trace[..count].iter().map(|row| self.trace_row(*row)),
        )
    }
    pub fn trace(
        &self,
        state: &impl AlphaState,
        trace: &[native::Trace],
        range: Range<usize>,
    ) -> Result<out::PathTimeline, PathError> {
        self.check(state)?;
        let observed =
            self.check_trace_range(state.cursor(), state.time_ps(), trace, range.clone())?;
        Ok(out::PathTimeline {
            observed_records: observed as u32,
            records: trace[range]
                .iter()
                .map(|row| self.trace_row(*row))
                .collect::<Result<_, _>>()?,
        })
    }
    pub fn result(
        &self,
        state: &impl AlphaState,
        trace: &[native::Trace],
        detail: Detail,
    ) -> Result<Option<out::SinglePathResult>, PathError> {
        self.check(state)?;
        let stop_reason = match state.status() {
            native::RunStatus::Ready | native::RunStatus::Running => return Ok(None),
            native::RunStatus::AllTerminal => out::PathStopReason::AllTerminal,
            native::RunStatus::Horizon => out::PathStopReason::Horizon,
        };
        let pending_state_hash = identity::stream::digest(identity::Domain::Pending, |output| {
            let mut object = identity::stream::Object::new(output)?;
            self.pending_fields(state, &mut object)?;
            object.finish()
        })?;
        let complete = state.status() == native::RunStatus::AllTerminal;
        let identity = out::PathResultIdentity {
            schema: 1,
            input_hash: self.prepared.input_hash().clone(),
            path_set_id: self.prepared.path_set_id().clone(),
            model: out::PathModel::AlphaBeta,
            complete,
            pass: complete,
            stop_reason,
            observed_until_ps: state.time_ps(),
            totals: self.totals(state),
            messages: self.messages(state)?,
            resources: out::ResourceIdentity::AlphaBeta {
                rows: state
                    .resources()
                    .iter()
                    .map(resource)
                    .collect::<Result<_, _>>()?,
            },
            pending_state_hash,
        };
        let result_hash = identity::result_hash(&identity)?;
        Ok(Some(match detail {
            Detail::Summary => out::SinglePathResult::Summary {
                kind: out::SingleKind::Single,
                identity,
                result_hash,
            },
            Detail::Full => out::SinglePathResult::Full {
                kind: out::SingleKind::Single,
                identity,
                result_hash,
                timeline: self.trace(
                    state,
                    trace,
                    0..trace.partition_point(|row| row.cursor <= state.cursor()),
                )?,
            },
        }))
    }
}
