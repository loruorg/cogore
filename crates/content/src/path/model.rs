//! Closed Path input records. The lazy compiler validates references and policy.
use super::wire::{self, Count64, PathId, PhysicsHash, PhysicsVersion, ProfileId};
use crate::{Medium, Precision, Ps};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum PathKind {
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum StackDirection {
    Send,
    Receive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum ComparisonMetric {
    OneWay,
    Rtt,
    Completion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhysicsBinding {
    pub version: PhysicsVersion,
    pub sha256: PhysicsHash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathSpec {
    pub kind: PathKind,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1>")]
    #[schemars(range(min = 1, max = 1), extend("x-rejectNegativeZero" = true))]
    pub schema: u64,
    pub physics: PhysicsBinding,
    #[serde(deserialize_with = "wire::authored_time::<_, 1>")]
    #[schemars(schema_with = "wire::horizon_schema")]
    pub horizon_ps: Ps,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 256>")]
    #[schemars(length(min = 1, max = 256), extend("x-uniqueBy" = "id"))]
    pub nodes: Vec<PathNode>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 256>")]
    #[schemars(length(min = 0, max = 256), extend("x-uniqueBy" = "id"))]
    pub distances: Vec<PathDistance>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 256>")]
    #[schemars(length(min = 0, max = 256), extend("x-uniqueBy" = "id"))]
    pub geometries: Vec<PathGeometry>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 1024>")]
    #[schemars(length(min = 0, max = 1024), extend("x-uniqueBy" = "id"))]
    pub resources: Vec<PathResource>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 1024>")]
    #[schemars(length(min = 1, max = 1024), extend("x-uniqueBy" = "id"))]
    pub segments: Vec<PathSegment>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 512>")]
    #[schemars(length(min = 1, max = 512), extend("x-uniqueBy" = "id"))]
    pub routes: Vec<PathRoute>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 2>")]
    #[schemars(length(min = 1, max = 2), extend("x-uniqueBy" = "id"))]
    pub path_sets: Vec<PathSet>,
    pub workload: PathWorkload,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 16>")]
    #[schemars(length(min = 0, max = 16), extend("x-uniqueBy" = "id"))]
    pub controls: Vec<PathControl>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "PathComparison")]
    #[ts(optional)]
    pub comparison: Option<PathComparison>,
    /// Rounds under events, failover and training laws. Absent: one static run.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "super::scenario::through_value"
    )]
    #[schemars(with = "super::PathScenario")]
    #[ts(optional)]
    pub scenario: Option<super::PathScenario>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Position {
    #[serde(deserialize_with = "wire::signed::<_, { -90000000 }, 90000000>")]
    #[schemars(range(min = -90000000, max = 90000000))]
    pub lat_microdegrees: i32,
    #[serde(deserialize_with = "wire::signed::<_, { -180000000 }, 180000000>")]
    #[schemars(range(min = -180000000, max = 180000000))]
    pub lon_microdegrees: i32,
    #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000>")]
    #[schemars(range(min = 0, max = 1000000000000_u64), extend("x-rejectNegativeZero" = true))]
    pub altitude_mm: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathNode {
    pub id: PathId,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "PathId")]
    #[ts(optional)]
    pub board_part_id: Option<PathId>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "Position")]
    #[ts(optional)]
    pub position: Option<Position>,
    pub device: NodeDevice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum NodeDevice {
    Endpoint {},
    Switch {},
    Nic {},
    Stack {},
    Bus {},
    City {},
    Landing {},
    Ground {},
    Satellite {},
    Tower {},
    Gpu { profile_id: ProfileId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueLimit {
    #[serde(deserialize_with = "wire::uint::<_, 0, 16777216>")]
    #[schemars(range(min = 0, max = 16777216), extend("x-rejectNegativeZero" = true))]
    pub capacity_bytes: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 8192>")]
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub max_frames: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathResource {
    EthernetEgress {
        id: PathId,
        owner_node: PathId,
        port: PathId,
        profile_id: ProfileId,
        #[serde(deserialize_with = "wire::uint::<_, 46, 9000>")]
        #[schemars(range(min = 46, max = 9000), extend("x-rejectNegativeZero" = true))]
        mtu_payload_bytes: u64,
        queue: QueueLimit,
    },
    RawEgress {
        id: PathId,
        owner_node: PathId,
        port: PathId,
        profile_id: ProfileId,
        queue: QueueLimit,
    },
    PcieEgress {
        id: PathId,
        owner_node: PathId,
        port: PathId,
        profile_id: ProfileId,
        #[serde(deserialize_with = "wire::lanes")]
        #[schemars(extend("enum" = [1, 2, 4, 8, 16]))]
        #[ts(type = "1 | 2 | 4 | 8 | 16")]
        lanes: u64,
        queue: QueueLimit,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathSegment {
    Wire {
        id: PathId,
        from: PathId,
        to: PathId,
        resource_id: PathId,
        geometry_id: PathId,
        medium: Medium,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "crate::link_physics::present"
        )]
        #[schemars(with = "PathId")]
        #[ts(optional)]
        board_connection_id: Option<PathId>,
    },
    Bus {
        id: PathId,
        from: PathId,
        to: PathId,
        resource_id: PathId,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "crate::link_physics::present"
        )]
        #[schemars(with = "PathId")]
        #[ts(optional)]
        board_connection_id: Option<PathId>,
    },
    Delay {
        id: PathId,
        from: PathId,
        to: PathId,
        delay: DelayAction,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DelayAction {
    Stack {
        profile_id: ProfileId,
        direction: StackDirection,
    },
    NicReceive {
        profile_id: ProfileId,
    },
    Device {
        profile_id: ProfileId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathRoute {
    pub id: PathId,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 128>")]
    #[schemars(length(min = 1, max = 128), extend("uniqueItems" = true))]
    pub segments: Vec<PathId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathSet {
    pub id: PathId,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 512>")]
    #[schemars(length(min = 0, max = 512), extend("x-uniqueBy" = "slot"))]
    pub bindings: Vec<RouteBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteBinding {
    pub slot: PathId,
    pub route_id: PathId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathDistance {
    Literal {
        id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
        #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
        distance_um: u64,
    },
    GreatCircle {
        id: PathId,
        from_node: PathId,
        to_node: PathId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathGeometry {
    Length {
        id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
        #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
        length_um: u64,
    },
    Surface {
        id: PathId,
        distance_id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 1000000, 4000000>")]
        #[schemars(range(min = 1000000, max = 4000000), extend("x-rejectNegativeZero" = true))]
        route_factor_ppm: u64,
    },
    Slant {
        id: PathId,
        ground_node: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 1, 1000000000000>")]
        #[schemars(range(min = 1, max = 1000000000000_u64), extend("x-rejectNegativeZero" = true))]
        altitude_mm: u64,
        #[serde(deserialize_with = "wire::uint::<_, 1, 90000000>")]
        #[schemars(range(min = 1, max = 90000000), extend("x-rejectNegativeZero" = true))]
        elevation_microdegrees: u64,
    },
    Chord {
        id: PathId,
        from_node: PathId,
        to_node: PathId,
    },
    SatelliteChain {
        id: PathId,
        distance_id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 1, 1000000000000>")]
        #[schemars(range(min = 1, max = 1000000000000_u64), extend("x-rejectNegativeZero" = true))]
        altitude_mm: u64,
        #[serde(deserialize_with = "wire::uint::<_, 1, 64>")]
        #[schemars(range(min = 1, max = 64), extend("x-rejectNegativeZero" = true))]
        links: u64,
        #[serde(deserialize_with = "wire::uint::<_, 1000000, 4000000>")]
        #[schemars(range(min = 1000000, max = 4000000), extend("x-rejectNegativeZero" = true))]
        zigzag_ppm: u64,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        forward_ps_per_satellite: Ps,
    },
    TowerChain {
        id: PathId,
        #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 128>")]
        #[schemars(length(min = 2, max = 128), extend("uniqueItems" = true))]
        nodes: Vec<PathId>,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        forward_ps_per_tower: Ps,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MessageSize {
    Payload {
        #[serde(deserialize_with = "wire::uint::<_, 0, 1048576>")]
        #[schemars(range(min = 0, max = 1048576), extend("x-rejectNegativeZero" = true))]
        bytes: u64,
    },
    EthernetFrame {
        #[serde(deserialize_with = "wire::uint::<_, 64, 9018>")]
        #[schemars(range(min = 64, max = 9018), extend("x-rejectNegativeZero" = true))]
        bytes: u64,
    },
    Raw {
        #[serde(deserialize_with = "wire::uint::<_, 1, 1048576>")]
        #[schemars(range(min = 1, max = 1048576), extend("x-rejectNegativeZero" = true))]
        bytes: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathWorkload {
    OneWay {
        route_slot: PathId,
        message: MessageSize,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        release_ps: Ps,
    },
    Rtt {
        request_slot: PathId,
        response_slot: PathId,
        request: MessageSize,
        response: MessageSize,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        reply_delay_ps: Ps,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        release_ps: Ps,
    },
    Burst {
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 128>")]
        #[schemars(length(min = 1, max = 128), extend("x-uniqueBy" = "id"))]
        sources: Vec<BurstSource>,
    },
    AllReduce {
        collective: AllReduceSpec,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        release_ps: Ps,
    },
    AllGather {
        collective: RingCollective,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        release_ps: Ps,
    },
    ReduceScatter {
        collective: RingCollective,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        release_ps: Ps,
    },
    Pipeline {
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 64>")]
        #[schemars(length(min = 1, max = 64), extend("x-uniqueBy" = "id"))]
        stages: Vec<PipelineStage>,
        #[serde(deserialize_with = "wire::uint::<_, 1, 1024>")]
        #[schemars(range(min = 1, max = 1024), extend("x-rejectNegativeZero" = true))]
        microbatches: u64,
        #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
        #[schemars(schema_with = "wire::authored_time_schema")]
        first_release_ps: Ps,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BurstSource {
    pub id: PathId,
    pub route_slot: PathId,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1024>")]
    #[schemars(range(min = 1, max = 1024), extend("x-rejectNegativeZero" = true))]
    pub count: u64,
    pub message: MessageSize,
    #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
    #[schemars(schema_with = "wire::authored_time_schema")]
    pub first_release_ps: Ps,
    #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
    #[schemars(schema_with = "wire::authored_time_schema")]
    pub interval_ps: Ps,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CollectiveEdge {
    pub from_node: PathId,
    pub to_node: PathId,
    pub route_slot: PathId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum RingKind {
    Ring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum TreeKind {
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum HierarchicalKind {
    Hierarchical,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RingLinks {
    pub kind: RingKind,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64), extend("uniqueItems" = true))]
    pub order: Vec<PathId>,
    #[serde(deserialize_with = "wire::list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64))]
    pub edges: Vec<CollectiveEdge>,
    #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
    #[schemars(schema_with = "wire::authored_time_schema")]
    pub alpha_ps: Ps,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TreeLinks {
    pub kind: TreeKind,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 64>")]
    #[schemars(length(min = 1, max = 64), extend("uniqueItems" = true))]
    pub order: Vec<PathId>,
    #[serde(deserialize_with = "wire::list::<_, _, 0, 63>")]
    #[schemars(length(min = 0, max = 63))]
    pub reduce_edges: Vec<CollectiveEdge>,
    #[serde(deserialize_with = "wire::list::<_, _, 0, 63>")]
    #[schemars(length(min = 0, max = 63))]
    pub broadcast_edges: Vec<CollectiveEdge>,
    #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
    #[schemars(schema_with = "wire::authored_time_schema")]
    pub alpha_ps: Ps,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalGroup {
    pub id: PathId,
    pub links: TreeLinks,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HierarchicalLinks {
    pub kind: HierarchicalKind,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64), extend("x-uniqueBy" = "id"))]
    pub groups: Vec<LocalGroup>,
    pub inter: RingLinks,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(untagged)]
pub enum CollectiveLinks {
    Ring(RingLinks),
    Tree(TreeLinks),
    Hierarchical(HierarchicalLinks),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllReduceSpec {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64), extend("uniqueItems" = true))]
    pub participants: Vec<PathId>,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1099511627776>")]
    #[schemars(range(min = 1, max = 1099511627776_u64), extend("x-rejectNegativeZero" = true))]
    pub tensor_bytes: u64,
    pub links: CollectiveLinks,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RingCollective {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64), extend("uniqueItems" = true))]
    pub participants: Vec<PathId>,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1099511627776>")]
    #[schemars(range(min = 1, max = 1099511627776_u64), extend("x-rejectNegativeZero" = true))]
    pub tensor_bytes: u64,
    pub links: RingLinks,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PipelineStage {
    pub id: PathId,
    pub compute: StageCompute,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "AllReduceSpec")]
    #[ts(optional)]
    pub collective: Option<AllReduceSpec>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "StageOutput")]
    #[ts(optional)]
    pub output: Option<StageOutput>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StageOutput {
    pub route_slot: PathId,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1099511627776>")]
    #[schemars(range(min = 1, max = 1099511627776_u64), extend("x-rejectNegativeZero" = true))]
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum StageCompute {
    Fixed {
        #[serde(deserialize_with = "wire::authored_time::<_, 1>")]
        #[schemars(schema_with = "wire::horizon_schema")]
        duration_ps: Ps,
    },
    GpuDecode {
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 64>")]
        #[schemars(length(min = 1, max = 64), extend("uniqueItems" = true))]
        participants: Vec<PathId>,
        precision: Precision,
        #[serde(deserialize_with = "wire::uint::<_, 0, 1099511627776>")]
        #[schemars(range(min = 0, max = 1099511627776_u64), extend("x-rejectNegativeZero" = true))]
        weight_bytes_per_participant: u64,
        operations_per_participant: Count64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathControl {
    Distance {
        id: PathId,
        distance_id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
        #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
        min_um: u64,
        #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
        #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
        max_um: u64,
        #[serde(deserialize_with = "wire::uint::<_, 1, 1000000000000000>")]
        #[schemars(range(min = 1, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
        step_um: u64,
    },
    RouteFactor {
        id: PathId,
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 256>")]
        #[schemars(length(min = 1, max = 256), extend("uniqueItems" = true))]
        geometry_ids: Vec<PathId>,
        #[serde(deserialize_with = "wire::uint::<_, 1000000, 4000000>")]
        #[schemars(range(min = 1000000, max = 4000000), extend("x-rejectNegativeZero" = true))]
        min_ppm: u64,
        #[serde(deserialize_with = "wire::uint::<_, 1000000, 4000000>")]
        #[schemars(range(min = 1000000, max = 4000000), extend("x-rejectNegativeZero" = true))]
        max_ppm: u64,
        #[serde(deserialize_with = "wire::uint::<_, 1, 3000000>")]
        #[schemars(range(min = 1, max = 3000000), extend("x-rejectNegativeZero" = true))]
        step_ppm: u64,
    },
    Profile {
        id: PathId,
        target: ProfileTarget,
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 64>")]
        #[schemars(length(min = 1, max = 64), extend("uniqueItems" = true))]
        allowed_profile_ids: Vec<ProfileId>,
    },
    Route {
        id: PathId,
        path_set_id: PathId,
        slot: PathId,
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 64>")]
        #[schemars(length(min = 1, max = 64), extend("uniqueItems" = true))]
        allowed_route_ids: Vec<PathId>,
    },
    /// Round D1: micro-batches per training step (and of a pipeline
    /// workload), from 1 to `max` in steps of 1.
    Microbatches {
        id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 1, 1024>")]
        #[schemars(range(min = 1, max = 1024), extend("x-rejectNegativeZero" = true))]
        max: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ProfileTarget {
    Resource {
        resource_id: PathId,
    },
    Gpu {
        node_id: PathId,
    },
    Delay {
        #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 256>")]
        #[schemars(length(min = 1, max = 256), extend("uniqueItems" = true))]
        segment_ids: Vec<PathId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathSelection {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 16>")]
    #[schemars(length(min = 0, max = 16), extend("x-uniqueBy" = "controlId"))]
    pub controls: Vec<ControlValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ControlValue {
    Distance {
        control_id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
        #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
        value_um: u64,
    },
    RouteFactor {
        control_id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 1000000, 4000000>")]
        #[schemars(range(min = 1000000, max = 4000000), extend("x-rejectNegativeZero" = true))]
        value_ppm: u64,
    },
    Profile {
        control_id: PathId,
        profile_id: ProfileId,
    },
    Route {
        control_id: PathId,
        route_id: PathId,
    },
    Microbatches {
        control_id: PathId,
        #[serde(deserialize_with = "wire::uint::<_, 1, 1024>")]
        #[schemars(range(min = 1, max = 1024), extend("x-rejectNegativeZero" = true))]
        value: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathComparison {
    pub left_path_set_id: PathId,
    pub right_path_set_id: PathId,
    pub metric: ComparisonMetric,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "DistanceSweep")]
    #[ts(optional)]
    pub crossover: Option<DistanceSweep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum SweepKind {
    DistanceSweep,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DistanceSweep {
    pub kind: SweepKind,
    pub distance_id: PathId,
    #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
    #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
    pub min_um: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 1000000000000000>")]
    #[schemars(range(min = 0, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
    pub max_um: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1000000000000000>")]
    #[schemars(range(min = 1, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
    pub step_um: u64,
}

macro_rules! record_key {
    ($($kind:ty => $field:ident),* $(,)?) => {$(
        impl wire::UniqueKey for $kind {
            fn unique_key(&self) -> &str { self.$field.as_str() }
        }
    )*};
}
record_key!(
    PathNode => id, PathRoute => id, PathSet => id, BurstSource => id,
    LocalGroup => id, PipelineStage => id, RouteBinding => slot,
);
macro_rules! variant_key {
    ($kind:ty, $field:ident, $($variant:ident),+ $(,)?) => {
        impl wire::UniqueKey for $kind {
            fn unique_key(&self) -> &str {
                match self { $(Self::$variant { $field, .. } => $field.as_str()),+ }
            }
        }
    };
}
variant_key!(PathResource, id, EthernetEgress, RawEgress, PcieEgress);
variant_key!(PathSegment, id, Wire, Bus, Delay);
variant_key!(PathDistance, id, Literal, GreatCircle);
variant_key!(
    PathGeometry,
    id,
    Length,
    Surface,
    Slant,
    Chord,
    SatelliteChain,
    TowerChain
);
variant_key!(
    PathControl,
    id,
    Distance,
    RouteFactor,
    Profile,
    Route,
    Microbatches
);
variant_key!(
    ControlValue,
    control_id,
    Distance,
    RouteFactor,
    Profile,
    Route,
    Microbatches
);
