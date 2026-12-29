//! Read-only frame output. These records cannot restore or authorize a run.
#[cfg(test)]
use super::runtime_frames::FrameSnapshot;
use super::{
    alpha_cost::{PathTimingTerms as NativeTerms, Term},
    compile_design::WorkPlan,
    compile_frames::{CompiledAction, CompiledFramePlan, FrameLeg},
    identity,
    input::PreparedPathRun,
    output as out,
    runtime_frames::{self as native, FrameSession, VisitPhase},
};
use crate::physical_timing::RatioPs;
use cogore_content::path::{Count64, PathError, PathId};
use std::ops::Range;

fn error(message: &str) -> PathError {
    PathError::at("projection", message)
}
fn check(value: bool, message: &str) -> Result<(), PathError> {
    if value { Ok(()) } else { Err(error(message)) }
}
fn terms(value: NativeTerms) -> Result<out::PathTimingTerms, PathError> {
    check(
        value.get(Term::Setup).get() == 0,
        "Frame setup must be zero.",
    )?;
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
fn drop_cause(value: native::DropCause) -> out::DropCause {
    match value {
        native::DropCause::QueueBytes => out::DropCause::QueueBytes,
        native::DropCause::QueueFrames => out::DropCause::QueueFrames,
        native::DropCause::Both => out::DropCause::Both,
    }
}
fn logical(value: native::LogicalTotals) -> out::PathLogicalTotals {
    let native::LogicalTotals {
        scheduled_messages,
        not_released_messages,
        released_messages,
        completed_messages,
        failed_messages,
        pending_messages,
        logical_payload_bytes,
        logical_complete_frame_bytes,
    } = value;
    out::PathLogicalTotals {
        scheduled_messages: Count64::new(scheduled_messages),
        not_released_messages: Count64::new(not_released_messages),
        released_messages: Count64::new(released_messages),
        completed_messages: Count64::new(completed_messages),
        failed_messages: Count64::new(failed_messages),
        pending_messages: Count64::new(pending_messages),
        logical_payload_bytes: Count64::new(logical_payload_bytes),
        logical_complete_frame_bytes: Count64::new(logical_complete_frame_bytes),
    }
}
fn resource(row: &native::ResourceState) -> out::PathResourceTotals {
    let native::ResourceTotals {
        offered_frames,
        admitted_frames,
        dropped_frames,
        queued_frames,
        in_service_frames,
        service_completed_frames,
        offered_reservation_bytes,
        dropped_reservation_bytes,
        queued_reservation_bytes,
        in_service_reservation_bytes,
        service_completed_reservation_bytes,
        tails_sent_frames,
        tails_received_frames,
        in_propagation_frames,
        tails_sent_bytes,
        tails_received_bytes,
        in_propagation_bytes,
        wire_occupancy_bits_completed,
        wire_occupancy_bits_in_service,
    } = row.totals;
    out::PathResourceTotals {
        resource_id: row.resource_id.clone(),
        offered_frames: Count64::new(offered_frames),
        admitted_frames: Count64::new(admitted_frames),
        dropped_frames: Count64::new(dropped_frames),
        queued_frames: Count64::new(queued_frames),
        in_service_frames: Count64::new(in_service_frames),
        service_completed_frames: Count64::new(service_completed_frames),
        offered_reservation_bytes: Count64::new(offered_reservation_bytes),
        dropped_reservation_bytes: Count64::new(dropped_reservation_bytes),
        queued_reservation_bytes: Count64::new(queued_reservation_bytes),
        in_service_reservation_bytes: Count64::new(in_service_reservation_bytes),
        service_completed_reservation_bytes: Count64::new(service_completed_reservation_bytes),
        tails_sent_frames: Count64::new(tails_sent_frames),
        tails_received_frames: Count64::new(tails_received_frames),
        in_propagation_frames: Count64::new(in_propagation_frames),
        tails_sent_bytes: Count64::new(tails_sent_bytes),
        tails_received_bytes: Count64::new(tails_received_bytes),
        in_propagation_bytes: Count64::new(in_propagation_bytes),
        wire_occupancy_bits_completed: Count64::new(wire_occupancy_bits_completed),
        wire_occupancy_bits_in_service: Count64::new(wire_occupancy_bits_in_service),
    }
}

/// Fields whose consistency is required by every output form. Full snapshots
/// also validate their owned timing arrays before they enter this shared check.
struct CheckedState<'a> {
    design_digest: [u8; 32],
    path_set_id: &'a PathId,
    time_ps: cogore_content::Ps,
    cursor: u32,
    next_serial: u64,
    status: native::RunStatus,
    complete: bool,
    pass: bool,
    totals: native::LogicalTotals,
    messages_len: usize,
    frames_len: usize,
    visits: native::VisitRows<'a>,
    resources: &'a [native::ResourceState],
    events: &'a [native::Event],
}
impl<'a> CheckedState<'a> {
    #[cfg(test)]
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    fn snapshot(state: &'a FrameSnapshot) -> Self {
        Self {
            design_digest: state.design_digest,
            path_set_id: &state.path_set_id,
            time_ps: state.time_ps,
            cursor: state.cursor,
            next_serial: state.next_serial,
            status: state.status,
            complete: state.complete,
            pass: state.pass,
            totals: state.totals,
            messages_len: state.messages.len(),
            frames_len: state.frames.len(),
            visits: native::VisitRows::Snapshot(&state.visits),
            resources: &state.resources,
            events: &state.events,
        }
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source tests use only snapshot output."
        )
    )]
    fn live(state: &'a native::FrameObservationView<'_>) -> Self {
        Self {
            design_digest: state.design_digest,
            path_set_id: state.path_set_id,
            time_ps: state.time_ps,
            cursor: state.cursor,
            next_serial: state.next_serial,
            status: state.status,
            complete: state.complete,
            pass: state.pass,
            totals: state.totals,
            messages_len: state.messages_len,
            frames_len: state.frames.len(),
            visits: state.visits,
            resources: &state.resources,
            events: &state.events,
        }
    }
}

enum VisitTiming<'a> {
    #[cfg(test)]
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    Snapshot(&'a [Option<NativeTerms>]),
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    Active(&'a [(usize, NativeTerms)]),
}
impl VisitTiming<'_> {
    fn get(&self, index: usize) -> Option<NativeTerms> {
        match self {
            #[cfg(test)]
            Self::Snapshot(rows) => rows.get(index).copied().flatten(),
            Self::Active(rows) => rows
                .binary_search_by_key(&index, |row| row.0)
                .ok()
                .map(|at| rows[at].1),
        }
    }
}
struct OutputState<'a> {
    common: CheckedState<'a>,
    messages: &'a [native::MessageObservation],
    frames: &'a [native::FrameState],
    frame_paths: &'a [NativeTerms],
    visit_paths: VisitTiming<'a>,
}
impl<'a> std::ops::Deref for OutputState<'a> {
    type Target = CheckedState<'a>;
    fn deref(&self) -> &Self::Target {
        &self.common
    }
}
impl<'a> OutputState<'a> {
    #[cfg(test)]
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    fn snapshot(state: &'a FrameSnapshot) -> Self {
        Self {
            common: CheckedState::snapshot(state),
            messages: &state.messages,
            frames: &state.frames,
            frame_paths: &state.frame_paths,
            visit_paths: VisitTiming::Snapshot(&state.visit_paths),
        }
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    fn live(state: &'a native::FrameOutputView<'_>) -> Self {
        Self {
            common: CheckedState::live(&state.common),
            messages: &state.messages,
            frames: state.common.frames,
            frame_paths: &state.frame_paths,
            visit_paths: VisitTiming::Active(&state.visit_paths),
        }
    }
}

struct VisitPlan<'a> {
    key: out::VisitKey,
    frame_slot: usize,
    action: &'a CompiledAction,
    occupancy_bits: u64,
}
impl VisitPlan<'_> {
    fn resource(&self) -> Result<&PathId, PathError> {
        match self.action {
            CompiledAction::Transfer { service, .. } => Ok(&service.resource_id),
            _ => Err(error("A delay cannot name a queue resource.")),
        }
    }
    fn delay(&self) -> Result<&PathId, PathError> {
        match self.action {
            CompiledAction::Delay { delay, .. } => Ok(&delay.id),
            _ => Err(error("A transfer cannot name a delay segment.")),
        }
    }
    fn owner(&self) -> u16 {
        match self.action {
            CompiledAction::Transfer { owner_index, .. }
            | CompiledAction::Delay { owner_index, .. } => *owner_index,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Detail {
    Full,
    Summary,
}

/// One immutable plan supplies all keys. No runtime array index becomes a wire ID.
pub(super) struct FrameProjection<'a> {
    prepared: &'a PreparedPathRun,
    plan: &'a CompiledFramePlan,
    design_digest: [u8; 32],
    offsets: Vec<usize>,
}
impl<'a> FrameProjection<'a> {
    pub fn new(prepared: &'a PreparedPathRun) -> Result<Self, PathError> {
        let WorkPlan::Frames(sets) = prepared.design().work_plan() else {
            return Err(error("Frame output requires a frame design."));
        };
        let plan = sets
            .plans
            .get(prepared.set_index())
            .ok_or_else(|| error("The selected plan is missing."))?;
        check(
            &plan.path_set_id == prepared.path_set_id(),
            "The selected plan ID differs.",
        )?;
        check(
            plan.counts.action_visits <= 131_072
                && plan.frames.len() <= 8192
                && plan.messages.len() <= 1024,
            "The frame plan exceeds output shape bounds.",
        )?;
        let mut offsets = Vec::new();
        let mut visit_count = 0usize;
        offsets
            .try_reserve_exact(plan.frames.len() + 1)
            .map_err(|_| error("Visit key storage is unavailable."))?;
        for frame in &plan.frames {
            offsets.push(visit_count);
            let template = plan
                .templates
                .get(usize::from(frame.template_index))
                .ok_or_else(|| error("The frame template is missing."))?;
            for (index, action) in template.actions.iter().enumerate() {
                let _key = plan.action_key(
                    frame,
                    u16::try_from(index).map_err(|_| error("The action index is too large."))?,
                )?;
                let _occupancy_bits = match action {
                    CompiledAction::Transfer { service, .. } => FrameSession::occupancy_bits_for(
                        prepared.design(),
                        &service.resource_id,
                        service.reservation_bytes,
                    )?,
                    CompiledAction::Delay { .. } => 0,
                };
                visit_count += 1;
            }
        }
        offsets.push(visit_count);
        check(
            visit_count as u64 == plan.counts.action_visits,
            "The visit count differs from the plan.",
        )?;
        Ok(Self {
            prepared,
            plan,
            design_digest: native::design_digest_for(prepared.design())?,
            offsets,
        })
    }

    fn visit_count(&self) -> usize {
        *self.offsets.last().unwrap_or(&0)
    }
    fn visit(&self, index: u32) -> Result<VisitPlan<'a>, PathError> {
        let index = index as usize;
        check(
            index < self.visit_count(),
            "The visit is not in the selected plan.",
        )?;
        let frame_slot = self.offsets.partition_point(|start| *start <= index) - 1;
        let frame = &self.plan.frames[frame_slot];
        let action_index = index - self.offsets[frame_slot];
        let action = self.plan.templates[usize::from(frame.template_index)]
            .actions
            .get(action_index)
            .ok_or_else(|| error("The frame action is missing."))?;
        let key = self.plan.action_key(
            frame,
            u16::try_from(action_index).map_err(|_| error("The action index is too large."))?,
        )?;
        let occupancy_bits = match action {
            CompiledAction::Transfer { service, .. } => FrameSession::occupancy_bits_for(
                self.prepared.design(),
                &service.resource_id,
                service.reservation_bytes,
            )?,
            CompiledAction::Delay { .. } => 0,
        };
        Ok(VisitPlan {
            key: out::VisitKey {
                message_index: u32::from(key.frame.message_index),
                frame_index: u32::from(key.frame.frame_index),
                action_index: u32::from(key.route_action_index),
            },
            frame_slot,
            action,
            occupancy_bits,
        })
    }
    #[cfg(test)]
    fn check(&self, state: &FrameSnapshot) -> Result<(), PathError> {
        check(
            state.frame_paths.len() == state.frames.len()
                && state.visit_paths.len() == state.visits.len(),
            "The snapshot shape differs from its plan.",
        )?;
        for (visit, path) in state.visits.iter().zip(&state.visit_paths) {
            check(
                visit.is_some() == path.is_some(),
                "The visit timing row is missing.",
            )?;
        }
        self.check_common(&CheckedState::snapshot(state))
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    fn check_output(&self, state: &native::FrameOutputView<'_>) -> Result<(), PathError> {
        check(
            state.messages.len() == state.common.messages_len
                && state.frame_paths.len() == state.common.frames.len(),
            "The output shape differs from its plan.",
        )?;
        let mut paths = state.visit_paths.iter();
        for (index, visit) in state.common.visits.iter().enumerate() {
            if visit.is_some_and(|row| !matches!(row.phase, VisitPhase::Done | VisitPhase::Dropped))
            {
                check(
                    paths.next().is_some_and(|row| row.0 == index),
                    "The active visit timing row is missing or out of order.",
                )?;
            }
        }
        check(
            paths.next().is_none(),
            "The output has an extra visit timing row.",
        )?;
        self.check_common(&CheckedState::live(&state.common))
    }
    fn check_common(&self, state: &CheckedState<'_>) -> Result<(), PathError> {
        check(
            state.design_digest == self.design_digest
                && state.path_set_id == self.prepared.path_set_id(),
            "The snapshot belongs to another design or path set.",
        )?;
        check(
            state.cursor <= 524_288
                && state.events.len() <= 524_288
                && state.next_serial <= 524_288
                && state.time_ps <= self.plan.horizon_ps
                && state.messages_len == self.plan.messages.len()
                && state.frames_len == self.plan.frames.len()
                && state.visits.len() == self.visit_count()
                && state.resources.len() == self.prepared.design().resources().resources.len(),
            "The snapshot shape differs from its plan.",
        )?;
        check(
            state.complete == (state.status == native::RunStatus::AllTerminal)
                && state.pass == (state.complete && state.totals.failed_messages == 0),
            "The snapshot terminal flags are inconsistent.",
        )?;
        let totals = state.totals;
        check(
            totals.scheduled_messages == self.plan.messages.len() as u64
                && totals.logical_payload_bytes == self.plan.logical_bytes.logical_payload_bytes
                && totals.logical_complete_frame_bytes
                    == self.plan.logical_bytes.logical_complete_frame_bytes
                && u128::from(totals.scheduled_messages)
                    == u128::from(totals.not_released_messages)
                        + u128::from(totals.released_messages)
                && u128::from(totals.released_messages)
                    == u128::from(totals.completed_messages)
                        + u128::from(totals.failed_messages)
                        + u128::from(totals.pending_messages),
            "The logical totals do not conserve the declared workload.",
        )?;
        for (row, id) in state
            .resources
            .iter()
            .zip(self.prepared.design().resources().resources.keys())
        {
            check(
                &row.resource_id == id,
                "Resource rows must keep their exact sorted order.",
            )?;
            check(
                row.waiting.len() <= 8192
                    && row.waiting.len() as u64 == row.totals.queued_frames
                    && row.in_service.is_some() == row.port_free_ps.is_some(),
                "The resource queue shape is inconsistent.",
            )?;
            for (visit, expected) in row
                .waiting
                .iter()
                .map(|id| (*id, VisitPhase::Waiting))
                .chain(row.in_service.map(|id| (id, VisitPhase::Service)))
            {
                let plan = self.visit(visit)?;
                check(
                    plan.resource()? == id
                        && state
                            .visits
                            .get(visit as usize)
                            .and_then(|v| *v)
                            .is_some_and(|v| v.phase == expected),
                    "A queue visit does not belong to its resource or phase.",
                )?;
            }
        }
        for (index, visit) in state.visits.iter().enumerate() {
            if let Some(visit) = visit {
                let planned = self.visit(index as u32)?;
                check(
                    usize::from(visit.frame) == planned.frame_slot
                        && u32::from(visit.action_index) == planned.key.action_index,
                    "The visit fields differ from its derived key.",
                )?;
            }
        }
        check(
            state.events.windows(2).all(|pair| pair[0] <= pair[1]),
            "Pending events must keep native order.",
        )?;
        for event in state.events {
            check(
                event.time_ps >= state.time_ps && event.serial < state.next_serial,
                "A pending event time or serial is invalid.",
            )?;
            self.event(*event)?;
        }
        Ok(())
    }

    fn messages(&self, state: &OutputState<'_>) -> Result<Vec<out::MessageIdentity>, PathError> {
        self.plan
            .messages
            .iter()
            .zip(state.messages)
            .map(|(planned, row)| {
                let terminal = matches!(
                    row.state.outcome,
                    native::Outcome::Completed | native::Outcome::Dropped
                );
                check(
                    row.state.terminal_ps.is_some() == terminal
                        && row
                            .state
                            .terminal_ps
                            .is_none_or(|time| time <= state.time_ps),
                    "A message terminal time is not observed.",
                )?;
                let completed = row.state.outcome == native::Outcome::Completed;
                check(
                    row.latency_ps.is_some() == completed,
                    "Only a completed message can have latency.",
                )?;
                if let (Some(latency), Some(time)) = (row.latency_ps, row.state.terminal_ps) {
                    check(
                        time.get().checked_sub(planned.release_ps.get()) == Some(latency.get()),
                        "The completed latency differs from release and terminal time.",
                    )?;
                }
                check(
                    row.state.cause.is_some() == (row.state.outcome == native::Outcome::Dropped),
                    "The message drop cause is inconsistent.",
                )?;
                Ok(out::MessageIdentity {
                    path_set_id: self.prepared.path_set_id().clone(),
                    message_index: u32::from(planned.message_index),
                    release_ps: planned.release_ps,
                    outcome: match row.state.outcome {
                        native::Outcome::NotReleased => out::MessageOutcome::NotReleased,
                        native::Outcome::Pending => out::MessageOutcome::Pending,
                        native::Outcome::Completed => out::MessageOutcome::Completed,
                        native::Outcome::Dropped => out::MessageOutcome::Dropped,
                    },
                    terminal_ps: row.state.terminal_ps,
                    latency_ps: row.latency_ps,
                    cause: row
                        .state
                        .cause
                        .map(|(resource, code)| {
                            state
                                .resources
                                .get(usize::from(resource))
                                .map(|row| out::MessageCause {
                                    resource_id: row.resource_id.clone(),
                                    code: drop_cause(code),
                                })
                                .ok_or_else(|| error("The drop resource does not exist."))
                        })
                        .transpose()?,
                    critical_path: terms(row.critical_path)?,
                })
            })
            .collect()
    }
    fn observation_checked(&self, state: &CheckedState<'_>) -> out::PathObservation {
        out::PathObservation {
            input_hash: self.prepared.input_hash().clone(),
            path_set_id: self.prepared.path_set_id().clone(),
            cursor: state.cursor,
            time_ps: state.time_ps,
            model: out::PathModel::FrameEvents,
            status: match state.status {
                native::RunStatus::Ready => out::PathStatus::Ready,
                native::RunStatus::Running => out::PathStatus::Running,
                native::RunStatus::AllTerminal => out::PathStatus::AllTerminal,
                native::RunStatus::Horizon => out::PathStatus::Horizon,
            },
            complete: state.complete,
            totals: logical(state.totals),
            resources: out::ResourceIdentity::FrameEvents {
                rows: state.resources.iter().map(resource).collect(),
            },
        }
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "Retained for external snapshot byte comparison tests."
    )]
    pub fn observation(&self, state: &FrameSnapshot) -> Result<out::PathObservation, PathError> {
        self.check(state)?;
        Ok(self.observation_checked(&CheckedState::snapshot(state)))
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source tests use only snapshot output."
        )
    )]
    pub fn observation_live(
        &self,
        runtime: &FrameSession,
    ) -> Result<out::PathObservation, PathError> {
        let view = runtime.observation_view()?;
        let state = CheckedState::live(&view);
        self.check_common(&state)?;
        Ok(self.observation_checked(&state))
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source tests use only snapshot output."
        )
    )]
    pub fn step_output_live(
        &self,
        runtime: &FrameSession,
        range: Range<usize>,
    ) -> Result<(out::PathTimeline, out::PathObservation), PathError> {
        let view = runtime.observation_view()?;
        let state = CheckedState::live(&view);
        self.check_common(&state)?;
        let timeline =
            self.trace_checked(state.cursor, state.time_ps, runtime.trace_rows(), range)?;
        Ok((timeline, self.observation_checked(&state)))
    }
    #[cfg(test)]
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    pub fn pending(&self, state: &FrameSnapshot) -> Result<out::FramePendingIdentity, PathError> {
        self.check(state)?;
        self.pending_checked(&OutputState::snapshot(state))
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    pub fn pending_live(
        &self,
        session: &FrameSession,
    ) -> Result<out::FramePendingIdentity, PathError> {
        let state = session.output_view()?;
        self.check_output(&state)?;
        self.pending_checked(&OutputState::live(&state))
    }
    fn pending_checked(
        &self,
        state: &OutputState<'_>,
    ) -> Result<out::FramePendingIdentity, PathError> {
        let frames = self
            .plan
            .frames
            .iter()
            .zip(state.frames)
            .zip(state.frame_paths)
            .map(|((frame, row), path)| {
                let actions = self.plan.templates[usize::from(frame.template_index)]
                    .actions
                    .len();
                check(
                    usize::from(row.next_action_index) <= actions,
                    "The next action is outside the route.",
                )?;
                Ok(out::FrameIdentity {
                    message_index: u32::from(frame.key.message_index),
                    frame_index: u32::from(frame.key.frame_index),
                    leg: match frame.leg {
                        FrameLeg::OneWay => out::FrameLeg::OneWay,
                        FrameLeg::Request => out::FrameLeg::Request,
                        FrameLeg::Response => out::FrameLeg::Response,
                    },
                    outcome: match row.outcome {
                        native::FrameOutcome::NotReleased => out::FrameOutcome::NotReleased,
                        native::FrameOutcome::Active => out::FrameOutcome::Active,
                        native::FrameOutcome::Delivered => out::FrameOutcome::Delivered,
                        native::FrameOutcome::Dropped => out::FrameOutcome::Dropped,
                    },
                    next_action_index: u32::from(row.next_action_index),
                    critical_path: terms(*path)?,
                })
            })
            .collect::<Result<Vec<_>, PathError>>()?;
        let queues = state
            .resources
            .iter()
            .map(|row| {
                Ok(out::QueueIdentity {
                    resource_id: row.resource_id.clone(),
                    waiting: row
                        .waiting
                        .iter()
                        .map(|index| self.visit(*index).map(|plan| plan.key))
                        .collect::<Result<Vec<_>, PathError>>()?,
                    in_service: row
                        .in_service
                        .map(|index| self.visit(index).map(|plan| plan.key))
                        .transpose()?,
                    port_free_ps: row.port_free_ps,
                })
            })
            .collect::<Result<Vec<_>, PathError>>()?;
        let mut visits = Vec::new();
        for (index, row) in state.visits.iter().enumerate() {
            let Some(row) = row else { continue };
            if matches!(row.phase, VisitPhase::Done | VisitPhase::Dropped) {
                continue;
            }
            let planned = self.visit(index as u32)?;
            let critical_path = terms(
                state
                    .visit_paths
                    .get(index)
                    .ok_or_else(|| error("A pending visit has no timing."))?,
            )?;
            match planned.action {
                CompiledAction::Transfer { service, .. } => {
                    let phase = match row.phase {
                        VisitPhase::Scheduled => out::ServiceVisitState::Scheduled,
                        VisitPhase::Waiting => out::ServiceVisitState::Waiting,
                        VisitPhase::Service if row.port_free => out::ServiceVisitState::Propagation,
                        VisitPhase::Service if row.tail_sent && !row.tail_received => {
                            out::ServiceVisitState::ServiceAndPropagation
                        }
                        VisitPhase::Service => out::ServiceVisitState::Service,
                        _ => return Err(error("The transfer has a delay phase.")),
                    };
                    visits.push(out::PathVisitIdentity::Service(out::ServiceVisitIdentity {
                        key: planned.key,
                        resource_id: service.resource_id.clone(),
                        reservation_bytes: Count64::new(service.reservation_bytes),
                        occupancy_bits: Count64::new(planned.occupancy_bits),
                        eligibility_ps: row.eligibility_ps,
                        upstream_header_at: row.upstream_header_at.try_into()?,
                        upstream_tail_at: row.upstream_tail_at.try_into()?,
                        tx_start_ps: row.tx_start_ps,
                        tx_tail_at: row.tx_tail_at.map(TryInto::try_into).transpose()?,
                        port_free_at: row.port_free_at.map(TryInto::try_into).transpose()?,
                        receive_tail_at: row.receive_tail_at.map(TryInto::try_into).transpose()?,
                        critical_path,
                        state: phase,
                    }));
                }
                CompiledAction::Delay { delay, .. } => {
                    check(
                        matches!(row.phase, VisitPhase::Scheduled | VisitPhase::Delay),
                        "The delay has a service phase.",
                    )?;
                    let boundary = |value: RatioPs| -> Result<Option<out::RatioPs>, PathError> {
                        if row.phase == VisitPhase::Scheduled {
                            return Ok(None);
                        }
                        value
                            .checked_add(RatioPs::integer(delay.fixed_ps))
                            .map_err(|e| error(&e.to_string()))?
                            .try_into()
                            .map(Some)
                    };
                    visits.push(out::PathVisitIdentity::Delay(out::DelayVisitIdentity {
                        key: planned.key,
                        segment_id: delay.id.clone(),
                        eligibility_ps: row.eligibility_ps,
                        upstream_header_at: row.upstream_header_at.try_into()?,
                        upstream_tail_at: row.upstream_tail_at.try_into()?,
                        header_at: boundary(row.upstream_header_at)?,
                        tail_at: boundary(row.upstream_tail_at)?,
                        critical_path,
                        state: if row.phase == VisitPhase::Scheduled {
                            out::DelayVisitState::Scheduled
                        } else {
                            out::DelayVisitState::Delay
                        },
                    }));
                }
            }
        }
        Ok(out::FramePendingIdentity {
            input_hash: self.prepared.input_hash().clone(),
            path_set_id: self.prepared.path_set_id().clone(),
            time_ps: state.time_ps,
            next_serial: Count64::new(state.next_serial),
            messages: self.messages(state)?,
            frames,
            queues,
            resources: state.resources.iter().map(resource).collect(),
            visits,
            events: state
                .events
                .iter()
                .map(|event| self.event(*event))
                .collect::<Result<Vec<_>, _>>()?,
        })
    }

    fn event(&self, event: native::Event) -> Result<out::FrameEventIdentity, PathError> {
        use native::EventAction as A;
        use out::FrameEventAction as B;
        let message = u32::from(event.message_index);
        let action = match event.action {
            A::Release(index) | A::ReplyRelease(index) => {
                check(
                    index == event.message_index
                        && usize::from(index) < self.plan.messages.len()
                        && event.owner_index == self.plan.workload_owner_index,
                    "The pending release owner is invalid.",
                )?;
                if matches!(event.action, A::Release(_)) {
                    B::Release {
                        message_index: message,
                    }
                } else {
                    B::ReplyRelease {
                        message_index: message,
                    }
                }
            }
            A::Eligible(index)
            | A::HeaderReady(index)
            | A::TransmitTail(index)
            | A::ReceiveTail(index)
            | A::PortFree(index)
            | A::DelayStart(index)
            | A::DelayComplete(index) => {
                let plan = self.visit(index)?;
                check(
                    plan.key.message_index == message
                        && plan.key.frame_index == u32::from(event.frame_index)
                        && plan.owner() == event.owner_index,
                    "The pending event owner differs from its derived visit.",
                )?;
                let visit = plan.key;
                match event.action {
                    A::Eligible(_) => B::Eligible {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::HeaderReady(_) => B::HeaderReady {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::TransmitTail(_) => B::TransmitTail {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::ReceiveTail(_) => B::ReceiveTail {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::PortFree(_) => B::PortFree {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::DelayStart(_) => B::DelayStart {
                        segment_id: plan.delay()?.clone(),
                        visit,
                    },
                    A::DelayComplete(_) => B::DelayComplete {
                        segment_id: plan.delay()?.clone(),
                        visit,
                    },
                    _ => unreachable!(),
                }
            }
        };
        Ok(out::FrameEventIdentity {
            time_ps: event.time_ps,
            serial: Count64::new(event.serial),
            action,
        })
    }

    fn trace_row(&self, row: native::Trace) -> Result<out::PathTraceEvent, PathError> {
        use native::TraceAction as A;
        use out::PathTraceAction as B;
        check(
            usize::from(row.message_index) < self.plan.messages.len(),
            "The trace message is not declared.",
        )?;
        let message_index = u32::from(row.message_index);
        let action = match row.action {
            A::Release | A::ReplyRelease | A::Completed | A::Failed => {
                check(
                    row.visit.is_none() && row.queue.is_none(),
                    "A message trace cannot contain a visit or queue.",
                )?;
                match row.action {
                    A::Release => B::Release { message_index },
                    A::ReplyRelease => B::ReplyRelease { message_index },
                    A::Completed => B::Completed { message_index },
                    _ => B::Failed { message_index },
                }
            }
            action => {
                let plan = self.visit(
                    row.visit
                        .ok_or_else(|| error("The trace visit is missing."))?,
                )?;
                check(
                    plan.key.message_index == message_index,
                    "The trace visit belongs to another message.",
                )?;
                let visit = plan.key;
                match action {
                    A::Enqueue => B::Enqueue {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::TransmitStart => B::TransmitStart {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::HeaderReady => B::HeaderReady {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::TransmitTail => B::TransmitTail {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::ReceiveTail => B::ReceiveTail {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::PortFree => B::PortFree {
                        resource_id: plan.resource()?.clone(),
                        visit,
                    },
                    A::Dropped(cause) => B::Dropped {
                        resource_id: plan.resource()?.clone(),
                        visit,
                        cause: drop_cause(cause),
                    },
                    A::DelayStart => B::DelayStart {
                        segment_id: plan.delay()?.clone(),
                        visit,
                    },
                    A::DelayComplete => B::DelayComplete {
                        segment_id: plan.delay()?.clone(),
                        visit,
                    },
                    _ => unreachable!(),
                }
            }
        };
        let queue = row
            .queue
            .map(|(bytes, frames)| {
                check(
                    bytes <= 16_777_216 && frames <= 8192,
                    "The queue trace exceeds its bounds.",
                )?;
                Ok::<_, PathError>(out::PathQueueObservation {
                    reservation_bytes: bytes as u32,
                    frames: u32::from(frames),
                })
            })
            .transpose()?;
        Ok(out::PathTraceEvent {
            index: row.index,
            cursor: row.cursor,
            time_ps: row.time_ps,
            action,
            queue,
        })
    }

    #[cfg(test)]
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    pub fn trace(
        &self,
        state: &FrameSnapshot,
        trace: native::TraceRows<'_>,
        range: Range<usize>,
    ) -> Result<out::PathTimeline, PathError> {
        self.check(state)?;
        self.trace_checked(state.cursor, state.time_ps, trace, range)
    }
    fn check_trace_range(
        &self,
        cursor: u32,
        time_ps: cogore_content::Ps,
        trace: native::TraceRows<'_>,
        range: Range<usize>,
    ) -> Result<usize, PathError> {
        check(
            trace.len() <= 131_072,
            "The trace exceeds its record limit.",
        )?;
        check(
            trace
                .iter()
                .zip(trace.iter().skip(1))
                .all(|(first, second)| {
                    first.cursor <= second.cursor && first.time_ps <= second.time_ps
                }),
            "The trace is out of order.",
        )?;
        let observed = trace.partition_point(|row| row.cursor <= cursor);
        check(
            range.start <= range.end && range.end <= observed,
            "The trace range is outside this cursor.",
        )?;
        for (index, row) in trace.range(0..observed).enumerate() {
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
        trace: native::TraceRows<'_>,
        object: &mut identity::stream::Object<'_>,
    ) -> Result<(), PathError> {
        let count = trace.partition_point(|row| row.cursor <= cursor);
        let observed = self.check_trace_range(cursor, time_ps, trace, 0..count)?;
        object.field("observedRecords", &(observed as u32))?;
        object.array(
            "records",
            trace.range(0..count).map(|row| self.trace_row(*row)),
        )
    }
    fn trace_checked(
        &self,
        cursor: u32,
        time_ps: cogore_content::Ps,
        trace: native::TraceRows<'_>,
        range: Range<usize>,
    ) -> Result<out::PathTimeline, PathError> {
        let observed = self.check_trace_range(cursor, time_ps, trace, range.clone())?;
        Ok(out::PathTimeline {
            observed_records: observed as u32,
            records: trace
                .range(range)
                .map(|row| self.trace_row(*row))
                .collect::<Result<Vec<_>, _>>()?,
        })
    }

    #[cfg(test)]
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    pub fn result(
        &self,
        state: &FrameSnapshot,
        trace: native::TraceRows<'_>,
        detail: Detail,
    ) -> Result<Option<out::SinglePathResult>, PathError> {
        self.check(state)?;
        self.result_checked(&OutputState::snapshot(state), trace, detail)
    }
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Some private source targets use only the other output form."
        )
    )]
    pub fn result_live(
        &self,
        session: &FrameSession,
        detail: Detail,
    ) -> Result<Option<out::SinglePathResult>, PathError> {
        let state = session.output_view()?;
        self.check_output(&state)?;
        self.result_checked(&OutputState::live(&state), session.trace_rows(), detail)
    }
    fn result_checked(
        &self,
        state: &OutputState<'_>,
        trace: native::TraceRows<'_>,
        detail: Detail,
    ) -> Result<Option<out::SinglePathResult>, PathError> {
        let stop_reason = match state.status {
            native::RunStatus::Ready | native::RunStatus::Running => return Ok(None),
            native::RunStatus::AllTerminal => out::PathStopReason::AllTerminal,
            native::RunStatus::Horizon => out::PathStopReason::Horizon,
        };
        let pending = out::PathPendingIdentity::FrameEvents(self.pending_checked(state)?);
        let pending_state_hash = identity::pending_hash(&pending)?;
        let out::PathPendingIdentity::FrameEvents(pending) = pending else {
            unreachable!()
        };
        let identity = out::PathResultIdentity {
            schema: 1,
            input_hash: self.prepared.input_hash().clone(),
            path_set_id: self.prepared.path_set_id().clone(),
            model: out::PathModel::FrameEvents,
            complete: state.complete,
            pass: state.pass,
            stop_reason,
            observed_until_ps: state.time_ps,
            totals: logical(state.totals),
            messages: pending.messages,
            resources: out::ResourceIdentity::FrameEvents {
                rows: pending.resources,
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
            Detail::Full => {
                let count = trace.partition_point(|row| row.cursor <= state.cursor);
                let timeline = self.trace_checked(state.cursor, state.time_ps, trace, 0..count)?;
                out::SinglePathResult::Full {
                    kind: out::SingleKind::Single,
                    identity,
                    result_hash,
                    timeline,
                }
            }
        }))
    }
}
