//! Schema dispatch only. V1 source, engine, hashes and serialized view stay fixed.
use super::{
    work_queue::{WorkQueueSession, WorkQueueView},
    work_queue_v2::{WorkQueueSessionV2, WorkQueueViewV2},
};
use crate::{LabResult, SimError, SimInput, resources::Resources};
use cogore_content::LabSpec;
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(untagged)]
pub enum WorkQueueAnyView {
    V1(WorkQueueView),
    V2(WorkQueueViewV2),
}
impl WorkQueueAnyView {
    pub fn encode_json(&self) -> Result<String, SimError> {
        match self {
            Self::V1(view) => view.encode_json(),
            Self::V2(view) => view.encode_json(),
        }
    }
}
pub enum CheckedQueueSession {
    V1(Box<WorkQueueSession>),
    V2(Box<WorkQueueSessionV2>),
}
impl CheckedQueueSession {
    pub fn open(input: &SimInput, data: &Resources) -> Result<Self, SimError> {
        match input.level.lab.as_ref() {
            Some(LabSpec::WorkQueue { .. }) => WorkQueueSession::open(input, data)
                .map(Box::new)
                .map(Self::V1),
            Some(LabSpec::WorkQueueV2 { .. }) => WorkQueueSessionV2::open(input, data)
                .map(Box::new)
                .map(Self::V2),
            _ => Err(SimError::Invalid(
                "This level has no work queue source.".into(),
            )),
        }
    }
    pub fn step(&mut self, count: u16) -> Result<u16, SimError> {
        match self {
            Self::V1(s) => s.step(count),
            Self::V2(s) => s.step(count),
        }
    }
    pub fn finish(&mut self) -> Result<(), SimError> {
        match self {
            Self::V1(s) => s.finish(),
            Self::V2(s) => s.finish(),
        }
    }
    pub fn view(&self) -> Result<WorkQueueAnyView, SimError> {
        match self {
            Self::V1(s) => {
                let view = s.view();
                view.encode_json()?;
                Ok(WorkQueueAnyView::V1(view))
            }
            Self::V2(s) => s.view().map(WorkQueueAnyView::V2),
        }
    }
    pub fn scrub(&self, cursor: u32) -> Result<WorkQueueAnyView, SimError> {
        match self {
            Self::V1(s) => {
                let view = s.scrub(cursor)?;
                view.encode_json()?;
                Ok(WorkQueueAnyView::V1(view))
            }
            Self::V2(s) => s.scrub(cursor).map(WorkQueueAnyView::V2),
        }
    }
    pub fn cursor(&self) -> u32 {
        match self {
            Self::V1(s) => s.cursor(),
            Self::V2(s) => s.cursor(),
        }
    }
    pub fn time_ms(&self) -> u64 {
        match self {
            Self::V1(s) => s.time_ms(),
            Self::V2(s) => s.time_ms(),
        }
    }
    pub fn input_hash(&self) -> &str {
        match self {
            Self::V1(s) => s.input_hash(),
            Self::V2(s) => s.input_hash(),
        }
    }
    pub(crate) fn report_result(&self) -> Result<LabResult, SimError> {
        match self {
            Self::V1(s) => Ok(s.report_result()),
            Self::V2(s) => s.report_result(),
        }
    }
    pub(crate) fn report_domain(&self) -> &'static [u8] {
        match self {
            Self::V1(_) => b"cogore/work-queue/report/v1\0",
            Self::V2(_) => b"cogore/work-queue/report/v2\0",
        }
    }
}
