// This table is internal to the build and the built-in catalog decoder.
// It is not a wire format for user data or content packs.
use cogore_content::{BehaviourKind, PortDirection, Protocol, PushModel, Side, Transport};

pub const PROTOCOLS: &[Protocol] = &[
    Protocol::Http1,
    Protocol::Http2,
    Protocol::Http3,
    Protocol::Grpc,
    Protocol::Graphql,
    Protocol::Websocket,
    Protocol::Sse,
    Protocol::Longpoll,
    Protocol::Tcp,
    Protocol::Udp,
    Protocol::Webrtc,
    Protocol::Amqp,
    Protocol::Kafka,
    Protocol::Mqtt,
    Protocol::Sql,
    Protocol::Resp,
    Protocol::S3,
    Protocol::Dns,
    Protocol::Gossip,
    Protocol::Jsonrpc,
];
pub const BEHAVIOURS: &[BehaviourKind] = &[
    BehaviourKind::Client,
    BehaviourKind::Zone,
    BehaviourKind::Service,
    BehaviourKind::Lb,
    BehaviourKind::Cache,
    BehaviourKind::SqlDb,
    BehaviourKind::KvDb,
    BehaviourKind::Log,
    BehaviourKind::Queue,
    BehaviourKind::ObjectStore,
    BehaviourKind::Cdn,
    BehaviourKind::Dns,
    BehaviourKind::Search,
    BehaviourKind::Olap,
    BehaviourKind::StreamProc,
    BehaviourKind::Batch,
    BehaviourKind::GpuInfer,
    BehaviourKind::CpuInfer,
    BehaviourKind::VectorDb,
    BehaviourKind::FeatureStore,
    BehaviourKind::LlmApi,
    BehaviourKind::Agent,
    BehaviourKind::Sandbox,
    BehaviourKind::ChainNode,
    BehaviourKind::Wallet,
    BehaviourKind::Matching,
    BehaviourKind::Security,
    BehaviourKind::Observability,
    BehaviourKind::EdgeFn,
];
pub const DIRECTIONS: &[PortDirection] =
    &[PortDirection::In, PortDirection::Out, PortDirection::Both];
pub const SIDES: &[Side] = &[Side::Top, Side::Right, Side::Bottom, Side::Left];
pub const TRANSPORTS: &[Transport] = &[
    Transport::TcpTls,
    Transport::Tcp,
    Transport::Udp,
    Transport::Quic,
    Transport::UdpSrtp,
    Transport::Http,
    Transport::Http2,
    Transport::Https,
];
pub const PUSH: &[PushModel] = &[
    PushModel::None,
    PushModel::Both,
    PushModel::OneWay,
    PushModel::Pull,
    PushModel::Subscription,
    PushModel::Pseudo,
];
