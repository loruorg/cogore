use super::{Result, WorkQueueId, decode, error};
use crate::path::wire;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueActorRoleV2 {
    Producer,
    Worker,
    Inbox,
    Dispatcher,
    Store,
    Timer,
}
impl WorkQueueActorRoleV2 {
    pub const fn catalog_id(self) -> &'static str {
        match self {
            Self::Producer => "queue.producer",
            Self::Worker => "queue.worker",
            Self::Inbox => "queue.inbox",
            Self::Dispatcher => "queue.dispatcher",
            Self::Store => "queue.records",
            Self::Timer => "queue.timer",
        }
    }
    pub fn from_catalog_id(value: &str) -> Option<Self> {
        [
            Self::Producer,
            Self::Worker,
            Self::Inbox,
            Self::Dispatcher,
            Self::Store,
            Self::Timer,
        ]
        .into_iter()
        .find(|role| role.catalog_id() == value)
    }
}
impl wire::UniqueKey for WorkQueueActorRoleV2 {
    fn unique_key(&self) -> &str {
        self.catalog_id()
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueuePortV2 {
    Submit,
    Reserve,
    Complete,
    Fail,
    Fetch,
    Ack,
    Retry,
    Release,
    Records,
    Expired,
    Exhausted,
    Transaction,
    Write,
    Append,
    Released,
    Schedule,
    Ready,
}
impl WorkQueuePortV2 {
    pub const ALL: [Self; 17] = [
        Self::Submit,
        Self::Reserve,
        Self::Complete,
        Self::Fail,
        Self::Fetch,
        Self::Ack,
        Self::Retry,
        Self::Release,
        Self::Records,
        Self::Expired,
        Self::Exhausted,
        Self::Transaction,
        Self::Write,
        Self::Append,
        Self::Released,
        Self::Schedule,
        Self::Ready,
    ];
    pub const fn id(self) -> &'static str {
        match self {
            Self::Submit => "submit",
            Self::Reserve => "reserve",
            Self::Complete => "complete",
            Self::Fail => "fail",
            Self::Fetch => "fetch",
            Self::Ack => "ack",
            Self::Retry => "retry",
            Self::Release => "release",
            Self::Records => "records",
            Self::Expired => "expired",
            Self::Exhausted => "exhausted",
            Self::Transaction => "transaction",
            Self::Write => "write",
            Self::Append => "append",
            Self::Released => "released",
            Self::Schedule => "schedule",
            Self::Ready => "ready",
        }
    }
    pub fn from_id(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|port| port.id() == value)
    }
    /// None means the port does not belong to this role. A true value is output.
    pub const fn output_for(self, role: WorkQueueActorRoleV2) -> Option<bool> {
        use WorkQueueActorRoleV2 as R;
        match (role, self) {
            (R::Producer, Self::Submit)
            | (R::Worker, Self::Reserve | Self::Complete | Self::Fail)
            | (
                R::Dispatcher,
                Self::Fetch | Self::Records | Self::Retry | Self::Expired | Self::Exhausted,
            )
            | (R::Store, Self::Released)
            | (R::Timer, Self::Ready) => Some(true),
            (
                R::Inbox,
                Self::Submit
                | Self::Reserve
                | Self::Fetch
                | Self::Ack
                | Self::Retry
                | Self::Release,
            )
            | (R::Dispatcher, Self::Reserve | Self::Complete | Self::Fail)
            | (R::Store, Self::Transaction | Self::Write | Self::Append)
            | (R::Timer, Self::Schedule) => Some(false),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueMessageKindV2 {
    Submit,
    DirectReserve,
    Reserve,
    Fetch,
    Transaction,
    DirectAck,
    DirectWrite,
    Complete,
    Fail,
    Retry,
    Expired,
    Ready,
    Append,
    Release,
}

/// Message kinds are fixed by an edge's actual role/port pair.
pub const fn work_queue_route_kind_v2(
    from_role: WorkQueueActorRoleV2,
    from_port: WorkQueuePortV2,
    to_role: WorkQueueActorRoleV2,
    to_port: WorkQueuePortV2,
) -> Option<WorkQueueMessageKindV2> {
    use WorkQueueActorRoleV2 as R;
    use WorkQueueMessageKindV2 as M;
    use WorkQueuePortV2 as P;
    match (from_role, from_port, to_role, to_port) {
        (R::Producer, P::Submit, R::Inbox, P::Submit) => Some(M::Submit),
        (R::Worker, P::Reserve, R::Inbox, P::Reserve) => Some(M::DirectReserve),
        (R::Worker, P::Reserve, R::Dispatcher, P::Reserve) => Some(M::Reserve),
        (R::Dispatcher, P::Fetch, R::Inbox, P::Fetch) => Some(M::Fetch),
        (R::Dispatcher, P::Records, R::Store, P::Transaction) => Some(M::Transaction),
        (R::Worker, P::Complete, R::Inbox, P::Ack) => Some(M::DirectAck),
        (R::Worker, P::Complete, R::Store, P::Write) => Some(M::DirectWrite),
        (R::Worker, P::Complete, R::Dispatcher, P::Complete) => Some(M::Complete),
        (R::Worker, P::Fail, R::Dispatcher, P::Fail) => Some(M::Fail),
        (R::Dispatcher, P::Retry, R::Timer, P::Schedule) => Some(M::Retry),
        (R::Dispatcher, P::Expired, R::Timer, P::Schedule) => Some(M::Expired),
        (R::Timer, P::Ready, R::Inbox, P::Retry) => Some(M::Ready),
        (R::Dispatcher, P::Exhausted, R::Store, P::Append) => Some(M::Append),
        (R::Store, P::Released, R::Inbox, P::Release) => Some(M::Release),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueInboxSettingsV2 {
    #[serde(deserialize_with = "wire::uint::<_, 1, 256>")]
    #[schemars(range(min = 1, max = 256), extend("x-rejectNegativeZero" = true))]
    pub capacity_jobs: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 16>")]
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub max_attempts: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueDispatcherSettingsV2 {
    #[serde(deserialize_with = "wire::uint::<_, 1, 60000>")]
    #[schemars(range(min = 1, max = 60000), extend("x-rejectNegativeZero" = true))]
    pub visibility_timeout_ms: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueTimerSettingsV2 {
    #[serde(deserialize_with = "wire::uint::<_, 0, 60000>")]
    #[schemars(range(min = 0, max = 60000), extend("x-rejectNegativeZero" = true))]
    pub retry_delay_ms: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "role", rename_all = "camelCase", deny_unknown_fields)]
pub enum WorkQueueNodeSettingsV2 {
    Producer,
    Worker,
    Inbox(WorkQueueInboxSettingsV2),
    Dispatcher(WorkQueueDispatcherSettingsV2),
    Store,
    Timer(WorkQueueTimerSettingsV2),
}
impl WorkQueueNodeSettingsV2 {
    pub const fn role(&self) -> WorkQueueActorRoleV2 {
        use WorkQueueActorRoleV2 as R;
        match self {
            Self::Producer => R::Producer,
            Self::Worker => R::Worker,
            Self::Inbox(_) => R::Inbox,
            Self::Dispatcher(_) => R::Dispatcher,
            Self::Store => R::Store,
            Self::Timer(_) => R::Timer,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueNodeSelectionV2 {
    pub id: WorkQueueId,
    pub settings: WorkQueueNodeSettingsV2,
}
impl wire::UniqueKey for WorkQueueNodeSelectionV2 {
    fn unique_key(&self) -> &str {
        self.id.as_str()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueRouteV2 {
    pub id: WorkQueueId,
    pub from_actor_id: WorkQueueId,
    pub from_port: WorkQueuePortV2,
    pub to_actor_id: WorkQueueId,
    pub to_port: WorkQueuePortV2,
    pub message: WorkQueueMessageKindV2,
}
impl wire::UniqueKey for WorkQueueRouteV2 {
    fn unique_key(&self) -> &str {
        self.id.as_str()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueSelectionV2 {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 24>")]
    #[schemars(length(min = 1, max = 24), extend("x-uniqueBy" = "id"))]
    pub nodes: Vec<WorkQueueNodeSelectionV2>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 64>")]
    #[schemars(length(min = 0, max = 64), extend("x-uniqueBy" = "id"))]
    pub routes: Vec<WorkQueueRouteV2>,
}
impl WorkQueueSelectionV2 {
    /// This checks only the closed representation. A trusted source and catalog
    /// must still compile the original board. This is never input authority.
    pub fn parse_json(raw: &[u8]) -> Result<Self> {
        let selected: Self = decode(raw)?;
        selected.validate_wire()?;
        Ok(selected)
    }
    pub fn validate_wire(&self) -> Result<()> {
        if self.nodes.len() > 24 || self.routes.len() > 64 {
            return Err(error("selection", "The graph exceeds its bounds."));
        }
        let raw = serde_json::to_vec(self).map_err(|e| error("selection", e.to_string()))?;
        let _: Self = decode(&raw)?;
        let mut ids = BTreeSet::new();
        if self
            .nodes
            .iter()
            .map(|n| &n.id)
            .chain(self.routes.iter().map(|r| &r.id))
            .any(|id| !crate::is_valid_board_id(id.as_str()) || !ids.insert(id))
        {
            return Err(error("selection", "Use distinct valid part and link IDs."));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueReceiptV2 {
    pub job_id: WorkQueueId,
    pub worker_id: WorkQueueId,
    pub issuer_id: WorkQueueId,
    pub authority_id: WorkQueueId,
    #[serde(deserialize_with = "wire::uint::<_, 1, 16>")]
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub attempt: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 4096>")]
    #[schemars(range(min = 1, max = 4096), extend("x-rejectNegativeZero" = true))]
    pub generation: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 660000>")]
    #[schemars(range(min = 1, max = 660000), extend("x-rejectNegativeZero" = true))]
    pub deadline_ms: u64,
}
