//! Private command transaction. Pack authority and total memory checks are separate.
use super::{
    compile_design::WorkPlan,
    identity,
    input::PreparedPathRun,
    output as out,
    project_alpha::{AlphaProjection, Detail as AlphaDetail},
    project_frames::{Detail as FrameDetail, FrameProjection},
    runtime_alpha::{AlphaSession, RunStatus as AlphaStatus},
    runtime_frames::{FrameSession, RunStatus as FrameStatus},
};
use cogore_content::{Ps, path::PathError};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, ops::Range};

fn error(message: &str) -> PathError {
    PathError::at("command", message)
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum ControlCommand {
    Step { session: String, max_events: u16 },
    Scrub { session: String, cursor: u32 },
    Close { session: String },
}

#[derive(Clone, Copy)]
pub(super) enum Detail {
    Full,
    Summary,
}

// Keep the bounded command candidate inline. Boxing adds an allocation at the
// transaction boundary and does not reduce retained history or total memory.
#[allow(clippy::large_enum_variant)]
enum Runtime {
    Frames(FrameSession),
    Alpha(AlphaSession),
}
enum RetainedTrace<'a> {
    Frames(u32, Ps, FrameTrace<'a>),
    Alpha(u32, Ps, Cow<'a, [super::runtime_alpha::Trace]>),
}
enum FrameTrace<'a> {
    Owned(super::runtime_frames::TraceStore),
    Borrowed(super::runtime_frames::TraceRows<'a>),
}
impl FrameTrace<'_> {
    fn rows(&self) -> super::runtime_frames::TraceRows<'_> {
        match self {
            Self::Owned(rows) => rows.rows(),
            Self::Borrowed(rows) => *rows,
        }
    }
}
impl RetainedTrace<'_> {
    fn fields(
        &self,
        input: &PreparedPathRun,
        object: &mut identity::stream::Object<'_>,
    ) -> Result<(), PathError> {
        match self {
            Self::Frames(cursor, time_ps, trace) => {
                FrameProjection::new(input)?.trace_fields(*cursor, *time_ps, trace.rows(), object)
            }
            Self::Alpha(cursor, time_ps, trace) => {
                AlphaProjection::new(input)?.trace_fields(*cursor, *time_ps, trace, object)
            }
        }
    }
}
fn scrub_bytes(
    id: &str,
    cursor: u32,
    limit: usize,
    destination: RunOutput<'_>,
    fields: impl Fn(&mut identity::stream::Object<'_>) -> Result<(), PathError>,
) -> Result<Vec<u8>, PathError> {
    destination.encode(limit, |output| {
        let mut object = identity::stream::Object::new(output)?;
        object.field("cursor", &cursor)?;
        object.field("session", id)?;
        object.nested("state", |state| fields(state))?;
        object.finish()
    })
}
impl Runtime {
    fn new(input: &PreparedPathRun) -> Result<Self, PathError> {
        match input.design().work_plan() {
            WorkPlan::Frames(_) => {
                FrameSession::new(input.design().clone(), input.set_index()).map(Self::Frames)
            }
            WorkPlan::Bulk(_) => {
                AlphaSession::new(input.design().clone(), input.set_index()).map(Self::Alpha)
            }
        }
    }
    fn fork(&self) -> Result<Self, PathError> {
        match self {
            Self::Frames(state) => state.fork_command().map(Self::Frames),
            Self::Alpha(state) => state.fork_command().map(Self::Alpha),
        }
    }
    fn step(&mut self, count: u16) -> Result<Range<usize>, PathError> {
        match self {
            Self::Frames(state) => {
                let step = state.step(count)?;
                Ok(step.first_trace..step.first_trace + step.trace_count)
            }
            Self::Alpha(state) => {
                let step = state.step(count)?;
                Ok(step.first_trace..step.first_trace + step.trace_count)
            }
        }
    }
    fn finish(&mut self) -> Result<(), PathError> {
        loop {
            let done = match self {
                Self::Frames(state) => {
                    let step = state.step(256)?;
                    matches!(step.status, FrameStatus::AllTerminal | FrameStatus::Horizon)
                }
                Self::Alpha(state) => {
                    let step = state.step(256)?;
                    matches!(step.status, AlphaStatus::AllTerminal | AlphaStatus::Horizon)
                }
            };
            if done {
                return Ok(());
            }
        }
    }
    fn observation(&self, input: &PreparedPathRun) -> Result<out::PathObservation, PathError> {
        match self {
            Self::Frames(state) => FrameProjection::new(input)?.observation_live(state),
            Self::Alpha(state) => AlphaProjection::new(input)?.observation(&state.view()?),
        }
    }
    fn step_output(
        &self,
        input: &PreparedPathRun,
        range: Range<usize>,
    ) -> Result<(out::PathTimeline, out::PathObservation), PathError> {
        match self {
            Self::Frames(state) => FrameProjection::new(input)?.step_output_live(state, range),
            Self::Alpha(state) => {
                let projection = AlphaProjection::new(input)?;
                let snapshot = state.view()?;
                let trace = projection.trace(&snapshot, state.trace(), range)?;
                let observation = projection.observation(&snapshot)?;
                Ok((trace, observation))
            }
        }
    }
    fn pending(
        &self,
        input: &PreparedPathRun,
        cursor: u32,
    ) -> Result<out::PathPendingIdentity, PathError> {
        match self {
            Self::Frames(state) => state
                .at_cursor(cursor, |at| FrameProjection::new(input)?.pending_live(at))
                .map(out::PathPendingIdentity::FrameEvents),
            Self::Alpha(state) => state
                .at_cursor(cursor, |at| {
                    AlphaProjection::new(input)?.pending(&at.view()?)
                })
                .map(out::PathPendingIdentity::AlphaBeta),
        }
    }
    fn scrub_bytes(
        &self,
        input: &PreparedPathRun,
        id: &str,
        cursor: u32,
        limit: usize,
        destination: RunOutput<'_>,
    ) -> Result<Vec<u8>, PathError> {
        match self {
            Self::Frames(_) => {
                let state = self.pending(input, cursor)?;
                scrub_bytes(id, cursor, limit, destination, |object| {
                    identity::stream::pending_fields(&state, object)
                })
            }
            Self::Alpha(state) => state.at_cursor(cursor, |at| {
                let view = at.view()?;
                let projection = AlphaProjection::new(input)?;
                scrub_bytes(id, cursor, limit, destination, |object| {
                    projection.pending_fields(&view, object)
                })
            }),
        }
    }
    fn run_output(
        self,
        input: &PreparedPathRun,
        detail: Detail,
        limit: usize,
        output: RunOutput<'_>,
    ) -> Result<Vec<u8>, PathError> {
        let summary = self.result(input, Detail::Summary)?;
        // The summary is independent of runtime storage. Full output keeps only
        // native trace rows; the large mutable arrays are dropped here.
        let trace = if matches!(detail, Detail::Full) {
            Some(match self {
                Self::Frames(state) => {
                    let (cursor, time, trace) = state.into_trace();
                    RetainedTrace::Frames(cursor, time, FrameTrace::Owned(trace))
                }
                Self::Alpha(state) => {
                    let (cursor, time, trace) = state.into_trace();
                    RetainedTrace::Alpha(cursor, time, Cow::Owned(trace))
                }
            })
        } else {
            drop(self);
            None
        };
        run_reply_output(input, summary, trace, limit, output)
    }
    fn terminal_position(&self) -> Option<(u32, Ps)> {
        match self {
            Self::Frames(state) => state.terminal_position(),
            Self::Alpha(state) => state.terminal_position(),
        }
    }
    fn retained_run_output(
        &self,
        input: &PreparedPathRun,
        detail: Detail,
        limit: usize,
        output: RunOutput<'_>,
    ) -> Result<Vec<u8>, PathError> {
        let (cursor, time) = self
            .terminal_position()
            .ok_or_else(|| error("The run has not reached a terminal state."))?;
        let summary = self.result(input, Detail::Summary)?;
        let trace = if matches!(detail, Detail::Full) {
            Some(match self {
                Self::Frames(state) => {
                    RetainedTrace::Frames(cursor, time, FrameTrace::Borrowed(state.trace_rows()))
                }
                Self::Alpha(state) => {
                    RetainedTrace::Alpha(cursor, time, Cow::Borrowed(state.trace()))
                }
            })
        } else {
            None
        };
        run_reply_output(input, summary, trace, limit, output)
    }
    fn result(
        &self,
        input: &PreparedPathRun,
        detail: Detail,
    ) -> Result<out::SinglePathResult, PathError> {
        let result = match self {
            Self::Frames(state) => FrameProjection::new(input)?.result_live(
                state,
                match detail {
                    Detail::Full => FrameDetail::Full,
                    Detail::Summary => FrameDetail::Summary,
                },
            )?,
            Self::Alpha(state) => AlphaProjection::new(input)?.result(
                &state.view()?,
                state.trace(),
                match detail {
                    Detail::Full => AlphaDetail::Full,
                    Detail::Summary => AlphaDetail::Summary,
                },
            )?,
        };
        result.ok_or_else(|| error("The run has not reached a terminal state."))
    }
}

fn check_single_run(input: &PreparedPathRun) -> Result<(), PathError> {
    // An OpenSet input is not authority to skip the rest of a comparison.
    let source = input.design().source();
    if source.comparison.is_some() || source.path_sets.len() != 1 {
        return Err(error(
            "A full comparison requires the separate comparison factory.",
        ));
    }
    Ok(())
}

enum RunOutput<'a> {
    Bytes,
    Sink(&'a mut dyn std::io::Write),
}
impl RunOutput<'_> {
    fn encode(
        self,
        limit: usize,
        emit: impl Fn(&mut dyn std::io::Write) -> Result<(), PathError>,
    ) -> Result<Vec<u8>, PathError> {
        match self {
            Self::Bytes => identity::stream::bytes(limit, emit),
            Self::Sink(output) => {
                identity::stream::write(limit, output, emit)?;
                Ok(Vec::new())
            }
        }
    }
}

fn run_reply_output(
    input: &PreparedPathRun,
    summary: out::SinglePathResult,
    trace: Option<RetainedTrace<'_>>,
    limit: usize,
    destination: RunOutput<'_>,
) -> Result<Vec<u8>, PathError> {
    let out::SinglePathResult::Summary {
        kind,
        identity: result_identity,
        result_hash,
    } = summary
    else {
        return Err(error("A summary result was required before output."));
    };
    destination.encode(limit, |output| {
        let mut object = identity::stream::Object::new(output)?;
        object.field("kind", "path")?;
        object.field("physics", &input.design().source().physics)?;
        object.nested("result", |result| {
            result.field("detail", if trace.is_some() { "full" } else { "summary" })?;
            result.field("identity", &result_identity)?;
            result.field("kind", &kind)?;
            result.field("resultHash", &result_hash)?;
            if let Some(trace) = &trace {
                result.nested("timeline", |object| trace.fields(input, object))?;
            }
            Ok(())
        })?;
        object.field("schema", &1u8)?;
        object.finish()
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenReply<'a> {
    session: &'a str,
    cursor: u32,
    time_ps: Ps,
    state: out::PathObservation,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StepTrace {
    first_index: u32,
    observed_records: u32,
    records: Vec<out::PathTraceEvent>,
}
#[derive(Serialize)]
struct StepReply<'a> {
    session: &'a str,
    state: out::PathObservation,
    trace: StepTrace,
}
#[cfg(test)]
#[derive(Serialize)]
struct ScrubReply<'a> {
    session: &'a str,
    cursor: u32,
    state: out::PathPendingIdentity,
}
#[derive(Serialize)]
struct CloseReply<'a> {
    session: &'a str,
    closed: bool,
}
#[cfg(test)]
#[derive(Serialize)]
struct RunReply<'a> {
    kind: &'static str,
    schema: u8,
    physics: &'a cogore_content::path::PhysicsBinding,
    result: out::SinglePathResult,
}
struct Session {
    id: String,
    input: PreparedPathRun,
    runtime: Runtime,
}

/// An external loader owns generation and must check its immutable resource record.
/// This host never accepts caller state, a compiled design, or replacement input fields.
pub(super) struct PathHost {
    generation: u64,
    next_session: u64,
    sessions: Vec<Session>,
}
impl PathHost {
    pub fn new(generation: u64) -> Self {
        Self {
            generation,
            next_session: 0,
            sessions: Vec::new(),
        }
    }
    /// Raw control input has no load, source, saved state, or restore branch.
    pub fn command(&mut self, raw: &[u8]) -> Result<Vec<u8>, PathError> {
        let command = cogore_content::path::decode_path_integer_json(raw)?;
        match command {
            ControlCommand::Step {
                session,
                max_events,
            } => self.step(&session, max_events),
            ControlCommand::Scrub { session, cursor } => self.scrub(&session, cursor),
            ControlCommand::Close { session } => self.close(&session),
        }
    }
    /// Only a decoded read-only scrub may use the external output sink.
    /// A different valid command returns false without changing any session.
    pub fn try_write_scrub(
        &self,
        raw: &[u8],
        output: &mut dyn std::io::Write,
    ) -> Result<bool, PathError> {
        let command: ControlCommand = cogore_content::path::decode_path_integer_json(raw)?;
        let ControlCommand::Scrub { session, cursor } = command else {
            return Ok(false);
        };
        if cursor > 524_288 {
            return Err(error("The cursor exceeds its event limit."));
        }
        let accepted = &self.sessions[self.index(&session)?];
        accepted.runtime.scrub_bytes(
            &accepted.input,
            &session,
            cursor,
            identity::MAX_OUTPUT_BYTES,
            RunOutput::Sink(output),
        )?;
        Ok(true)
    }
    pub fn open(&mut self, input: PreparedPathRun) -> Result<Vec<u8>, PathError> {
        self.open_at_limit(input, identity::MAX_OUTPUT_BYTES)
    }
    pub(super) fn open_at_limit(
        &mut self,
        input: PreparedPathRun,
        limit: usize,
    ) -> Result<Vec<u8>, PathError> {
        let next_session = self
            .next_session
            .checked_add(1)
            .ok_or_else(|| error("The session number is exhausted."))?;
        let id = format!("p{}_{}", self.generation, next_session);
        let runtime = Runtime::new(&input)?;
        let state = runtime.observation(&input)?;
        let bytes = identity::canonical_bytes(
            &OpenReply {
                session: &id,
                cursor: 0,
                time_ps: Ps::new(0),
                state,
            },
            limit,
        )?;
        self.sessions
            .try_reserve(1)
            .map_err(|_| error("Session storage is unavailable."))?;
        self.sessions.push(Session { id, input, runtime });
        self.next_session = next_session;
        Ok(bytes)
    }
    fn index(&self, id: &str) -> Result<usize, PathError> {
        if id.is_empty()
            || id.len() > 128
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        {
            return Err(error("The session ID is invalid."));
        }
        self.sessions
            .iter()
            .position(|session| session.id == id)
            .ok_or_else(|| error("The session is closed or belongs to another generation."))
    }
    pub fn step(&mut self, id: &str, count: u16) -> Result<Vec<u8>, PathError> {
        self.step_at_limit(id, count, identity::MAX_OUTPUT_BYTES)
    }
    pub(super) fn step_at_limit(
        &mut self,
        id: &str,
        count: u16,
        limit: usize,
    ) -> Result<Vec<u8>, PathError> {
        if !(1..=256).contains(&count) {
            return Err(error("A step needs 1 to 256 events."));
        }
        let index = self.index(id)?;
        let accepted = &self.sessions[index];
        let candidate = accepted.runtime.fork()?;
        self.commit_step(index, id, count, limit, candidate)
    }
    fn commit_step(
        &mut self,
        index: usize,
        id: &str,
        count: u16,
        limit: usize,
        mut candidate: Runtime,
    ) -> Result<Vec<u8>, PathError> {
        let accepted = &self.sessions[index];
        let range = candidate.step(count)?;
        let first_index = range.start as u32;
        let (timeline, state) = candidate.step_output(&accepted.input, range)?;
        if timeline.records.len() > 1024 {
            return Err(error("The step trace exceeds its record limit."));
        }
        let bytes = identity::canonical_bytes(
            &StepReply {
                session: id,
                state,
                trace: StepTrace {
                    first_index,
                    observed_records: timeline.observed_records,
                    records: timeline.records,
                },
            },
            limit,
        )?;
        self.sessions[index].runtime = candidate;
        Ok(bytes)
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub(super) fn step_failure_after_for_test(
        &mut self,
        id: &str,
        count: u16,
        after: u32,
    ) -> Result<Vec<u8>, PathError> {
        let index = self.index(id)?;
        let mut candidate = self.sessions[index].runtime.fork()?;
        match &mut candidate {
            Runtime::Frames(state) => state.fail_after_for_test(after),
            Runtime::Alpha(state) => state.fail_after_for_test(after),
        }
        self.commit_step(index, id, count, identity::MAX_OUTPUT_BYTES, candidate)
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub(super) fn step_storage_failure_after_for_test(
        &mut self,
        id: &str,
        count: u16,
        after: usize,
    ) -> Result<Vec<u8>, PathError> {
        super::fork::with_allocation_failure(after, || self.step(id, count))
    }
    pub fn scrub(&self, id: &str, cursor: u32) -> Result<Vec<u8>, PathError> {
        self.scrub_at_limit(id, cursor, identity::MAX_OUTPUT_BYTES)
    }
    pub(super) fn scrub_at_limit(
        &self,
        id: &str,
        cursor: u32,
        limit: usize,
    ) -> Result<Vec<u8>, PathError> {
        if cursor > 524_288 {
            return Err(error("The cursor exceeds its event limit."));
        }
        let accepted = &self.sessions[self.index(id)?];
        accepted
            .runtime
            .scrub_bytes(&accepted.input, id, cursor, limit, RunOutput::Bytes)
    }
    pub fn close(&mut self, id: &str) -> Result<Vec<u8>, PathError> {
        self.close_at_limit(id, identity::MAX_OUTPUT_BYTES)
    }
    pub(super) fn close_at_limit(&mut self, id: &str, limit: usize) -> Result<Vec<u8>, PathError> {
        let index = self.index(id)?;
        let bytes = identity::canonical_bytes(
            &CloseReply {
                session: id,
                closed: true,
            },
            limit,
        )?;
        self.sessions.swap_remove(index);
        Ok(bytes)
    }
    pub fn run_reusing(
        &self,
        input: &PreparedPathRun,
        detail: Detail,
    ) -> Result<Vec<u8>, PathError> {
        self.run_reusing_at_limit(input, detail, identity::MAX_OUTPUT_BYTES)
    }
    pub(super) fn run_reusing_at_limit(
        &self,
        input: &PreparedPathRun,
        detail: Detail,
        limit: usize,
    ) -> Result<Vec<u8>, PathError> {
        self.run_reusing_output(input, detail, limit, RunOutput::Bytes)
    }
    pub(super) fn write_run(
        &self,
        input: &PreparedPathRun,
        detail: Detail,
        output: &mut dyn std::io::Write,
    ) -> Result<(), PathError> {
        self.run_reusing_output(
            input,
            detail,
            identity::MAX_OUTPUT_BYTES,
            RunOutput::Sink(output),
        )?;
        Ok(())
    }
    fn run_reusing_output(
        &self,
        input: &PreparedPathRun,
        detail: Detail,
        limit: usize,
        output: RunOutput<'_>,
    ) -> Result<Vec<u8>, PathError> {
        check_single_run(input)?;
        if let Some(accepted) = self.sessions.iter().find(|session| {
            session.input.same_execution(input) && session.runtime.terminal_position().is_some()
        }) {
            return accepted
                .runtime
                .retained_run_output(input, detail, limit, output);
        }
        if matches!(output, RunOutput::Bytes) {
            if limit == identity::MAX_OUTPUT_BYTES {
                Self::run(input, detail)
            } else {
                Self::run_at_limit(input, detail, limit)
            }
        } else {
            let mut runtime = Runtime::new(input)?;
            runtime.finish()?;
            runtime.run_output(input, detail, limit, output)
        }
    }
    pub fn run(input: &PreparedPathRun, detail: Detail) -> Result<Vec<u8>, PathError> {
        Self::run_at_limit(input, detail, identity::MAX_OUTPUT_BYTES)
    }
    pub(super) fn run_at_limit(
        input: &PreparedPathRun,
        detail: Detail,
        limit: usize,
    ) -> Result<Vec<u8>, PathError> {
        check_single_run(input)?;
        let mut runtime = Runtime::new(input)?;
        runtime.finish()?;
        runtime.run_output(input, detail, limit, RunOutput::Bytes)
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "Used by external old-writer byte comparison tests."
    )]
    pub(super) fn run_reference_for_test(
        input: &PreparedPathRun,
        detail: Detail,
    ) -> Result<Vec<u8>, PathError> {
        let mut runtime = Runtime::new(input)?;
        runtime.finish()?;
        let result = runtime.result(input, detail)?;
        identity::canonical_bytes(
            &RunReply {
                kind: "path",
                schema: 1,
                physics: &input.design().source().physics,
                result,
            },
            identity::MAX_OUTPUT_BYTES,
        )
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "Used by external old-writer byte comparison tests."
    )]
    pub(super) fn scrub_reference_for_test(
        &self,
        id: &str,
        cursor: u32,
    ) -> Result<Vec<u8>, PathError> {
        let accepted = &self.sessions[self.index(id)?];
        let state = accepted.runtime.pending(&accepted.input, cursor)?;
        identity::canonical_bytes(
            &ScrubReply {
                session: id,
                cursor,
                state,
            },
            identity::MAX_OUTPUT_BYTES,
        )
    }
}
