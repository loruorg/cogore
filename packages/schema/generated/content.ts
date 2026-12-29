// Generated from cogore-content. Run pnpm schema:generate.

export type PropertyValue = boolean | number | string | Array<string>;

export type BoardSnapshot = { schema: number, catalogVersion: string, priceTable: string, parts: Array<Part>, connections: Array<Connection>, zones: Array<Zone>, };

export type Part = { id: string, type: string, x: number, y: number, parent: string | null, props: { [key in string]: PropertyValue }, locked: boolean, };

export type ZoneType = "zone.die" | "zone.core" | "zone.numa" | "zone.datacenter" | "zone.row" | "zone.rack" | "zone.power" | "zone.region" | "zone.az" | "zone.vpc" | "zone.host";

export type Zone = { id: string, type: ZoneType, x: number, y: number, w: number, h: number, parent: string | null, props: { [key in string]: PropertyValue }, locked: boolean, };

export type MapProjection = "equirectangular";

export type BoardMap = { projection: MapProjection, };

export type Endpoint = { node: string, port: string, };

export type AutoOrNumber = Auto | number;

export type Auto = "auto";

export type BackoffKind = "none" | "fixed" | "linear" | "exponential";

export type Backoff = { kind: BackoffKind, baseMs: number, maxMs: number, };

export type ConnectionPool = { maxConnections: number, idleTimeoutMs: number, keepAlive: boolean, };

export type Direction = "one" | "both";

export type Grant = "read" | "write" | "admin";

export type Connection = { id: string, from: Endpoint, to: Endpoint, protocol: Protocol, medium?: Medium, lengthM?: number, bandwidth: AutoOrNumber, latency: AutoOrNumber, tls: boolean, loss: number, timeoutMs: number, retries: number, backoff: Backoff, jitter: number, pool: ConnectionPool, dir: Direction, cut: boolean,
/**
 * Mutual TLS: both ends prove their service identity with a certificate.
 * False keeps every existing result.
 */
mtls?: boolean,
/**
 * Database rights of the calls on this link. Absent: full rights, as before.
 */
grant?: Grant, };

export type SimBoardFile = { schema: number, catalogVersion: string, snapshot: BoardSnapshot, };

export type Protocol = "http1" | "http2" | "http3" | "grpc" | "graphql" | "websocket" | "sse" | "longpoll" | "tcp" | "udp" | "webrtc" | "amqp" | "kafka" | "mqtt" | "sql" | "resp" | "s3" | "dns" | "gossip" | "jsonrpc";

export type BehaviourKind = "client" | "zone" | "service" | "lb" | "cache" | "sql_db" | "kv_db" | "log" | "queue" | "object_store" | "cdn" | "dns" | "search" | "olap" | "stream_proc" | "batch" | "gpu_infer" | "cpu_infer" | "vector_db" | "feature_store" | "llm_api" | "agent" | "sandbox" | "chain_node" | "wallet" | "matching" | "security" | "observability" | "edge_fn" | "path";

export type PortDirection = "in" | "out" | "both";

export type Side = "top" | "right" | "bottom" | "left";

export type PortSpec = { id: string, dir: PortDirection, protocols: Array<Protocol>, maxLinks: number, defaultSide: Side, };

export type PropertySpec = { "type": "number", default: number, min: number, max: number, integer: boolean, editable: boolean, unit: string | null, } | { "type": "boolean", default: boolean, editable: boolean, } | { "type": "string", default: string, values: Array<string>, editable: boolean, } | { "type": "list", default: Array<string>, editable: boolean, };

export type Capacity = { vcpu: number, ramGb: number, diskGb: number, nicMbps: number, diskIops: number, diskMbS: number, opsPerSecond: number, };

export type Latency = { median: number, p99: number, };

export type Memory = { baseMb: number, perRequestKb: number, perConnectionKb: number, };

export type FailureModel = { mtbfHours: number, recoveryS: number, };

export type PartSpec = { id: string, family: string, behaviour: BehaviourKind, tier: number, glyph: string, ports: Array<PortSpec>, props: { [key in string]: PropertySpec }, capacity: Capacity, latency: Latency, memory: Memory, priceItem: string, failure: FailureModel, unlockWorld: string, };

export type PartCatalog = { version: string, parts: { [key in string]: PartSpec }, };

export type Transport = "tcp_tls" | "tcp" | "udp" | "quic" | "udp_srtp" | "http" | "http2" | "https";

export type PushModel = "none" | "both" | "one_way" | "pull" | "subscription" | "pseudo";

export type ProtocolSpec = { id: Protocol, transport: Transport, handshakeRtt: number, resumedRtt: number, headerBytes: number, payloadFactor: number, cpuFactor: number, multiplexed: boolean, connectionsPerOrigin: number | null, headOfLine: boolean, push: PushModel, ackRoundTrips: number, ramPerConnectionKb: number, };

export type ProtocolTable = { version: string, protocols: Array<ProtocolSpec>, };

export type Region = { id: RegionId, continent: string, latitude: number, longitude: number, };

export type RegionId = "eu-central" | "eu-west" | "us-east" | "us-west" | "ap-northeast" | "ap-southeast" | "sa-east" | "au-east";

export type Medium = "dac" | "smf" | "mmf" | "hcf" | "air" | "vacuum";

export type GeoMode = "distance" | "buckets";

export type PhysicsCatalog = { schema: number, version: string, lightSpeedMps: number, sphereRadiusM: number, defaultRegionRouteFactorPpm: number, media: Array<MediumConstant>, ethernet: EthernetConstants, placementLengthsUm: PlacementLengths, profiles: Array<HardwareProfile>, };

export type MediumConstant = { medium: Medium, groupIndexPpm: number, };

export type EthernetConstants = { preambleSfdBytes: number, interFrameGapBytes: number, macHeaderBytes: number, fcsBytes: number, minimumFrameBytes: number, defaultMtuPayloadBytes: number, };

export type PlacementLengths = { rack: number, row: number, hall: number, campus: number, };

export type HardwareProfile = { "kind": "ethernetPort", id: string, rateBps: number, fixedPs: Ps, forward: EthernetForward, } | { "kind": "rawPort", id: string, rateBps: number, fixedPs: Ps, } | { "kind": "nicReceive", id: string, fixedPs: Ps, } | { "kind": "stack", id: string, mode: StackMode, sendPs: Ps, receivePs: Ps, } | { "kind": "pcie", id: string, generation: PcieGeneration, laneRateBps: number, codingDataBits: number, codingWireBits: number, fixedPs: Ps, } | { "kind": "deviceDelay", id: string, fixedPs: Ps, } | { "kind": "gpu", id: string, hbmCapacityBytes: number, hbmBytesPerSecond: number, peerBytesPerSecond: number, peerTotalBytesPerSecond: number, transferFixedPs: Ps, precisions: Array<PrecisionRate>, };

export type EthernetForward = { "kind": "source", } | { "kind": "storeAndForward", } | { "kind": "cutThrough", headerReadBytes: number, };

export type StackMode = "kernel" | "bypass" | "rdma";

export type PcieGeneration = "gen3" | "gen4" | "gen5" | "gen6";

export type Precision = "fp32" | "fp16" | "bf16" | "int8" | "int4";

export type PrecisionRate = { precision: Precision, operationsPerSecond: number, };

export type LatencyRange = { min: number, max: number, };

export type NetworkDefaults = { version: string, sameHostMs: number, sameAzMs: number, crossAzMs: number, sameContinentMs: LatencyRange, crossContinentMs: LatencyRange, clientRttMs: { [key in string]: LatencyRange }, defaultNicMbps: number, maxSegmentBytes: number, regions: Array<Region>, };

export type PriceItem = { unit: PriceUnit, usd: number, };

export type PriceUnit = "month" | "gb" | "gb_month" | "million_requests" | "million_input_tokens" | "million_output_tokens" | "thousand_requests";

export type PriceTable = { version: string, currency: string, items: { [key in string]: PriceItem }, };

export type LevelType = "build" | "fix" | "tune" | "estimate" | "order" | "choose" | "survive";

export type PlayerAnswer = { "type": "estimate", value: number, unit: string, } | { "type": "order", steps: Array<string>, } | { "type": "choose", option: string, };

export type BoardCheckpoint = { tick: number, board: BoardSnapshot, };

export type World = "signal" | "wire" | "cache" | "store" | "scale" | "queue" | "quorum" | "guard" | "lock" | "watch" | "pixel" | "model" | "agent" | "chain" | "flow" | "metal" | "fabric" | "light";

export type Span = "chip" | "node" | "rack" | "datacenter" | "region" | "planet";

export type Unit = "ps" | "ns" | "us" | "ms" | "s" | "B" | "kB" | "MB" | "GB" | "TB" | "bps" | "kbps" | "Mbps" | "Gbps" | "Tbps" | "B/s" | "kB/s" | "MB/s" | "GB/s" | "TB/s" | "m" | "km";

export type UnitFamily = "duration" | "dataAmount" | "bitRate" | "byteRate" | "distance";

export type Ps = string;

export type ConceptId = "latency" | "capacity" | "concurrency" | "queueing" | "bandwidth" | "cost" | "caching" | "freshness" | "data-placement" | "load-balancing" | "failure-domains" | "async-work" | "backpressure" | "delivery" | "idempotency" | "retries" | "deadlines" | "availability" | "replication" | "consistency" | "coordination" | "transactions" | "partitioning" | "data-models" | "indexing" | "storage" | "recovery" | "observability" | "deployment" | "authentication" | "authorization" | "cryptography" | "trust-boundaries" | "data-pipelines" | "model-quality" | "inference" | "distributed-compute" | "memory-hierarchy" | "propagation" | "transport";

export type ChapterId = "one-machine" | "caching" | "many-machines" | "queues" | "failure" | "copies" | "partitions" | "planet";

export type CoreLevelId = "signal-01" | "signal-03" | "metal-01" | "signal-02" | "signal-05" | "signal-11" | "signal-20" | "cache-02" | "cache-03" | "cache-04" | "cache-07" | "cache-20" | "signal-08" | "scale-01" | "signal-15" | "boss-shortener" | "queue-01" | "signal-09" | "queue-11" | "queue-04" | "queue-20" | "guard-01" | "queue-19" | "guard-17" | "metal-11" | "guard-20" | "store-07" | "store-08" | "quorum-01" | "quorum-04" | "quorum-08" | "quorum-28" | "scale-08" | "scale-10" | "scale-15" | "fabric-03" | "boss-likes" | "light-01" | "light-02" | "light-07" | "boss-continents";

export type CoreBossId = "boss-shortener" | "boss-likes" | "boss-continents";

export type CoreBossSpec = { id: CoreBossId, stages: [ChallengeStage, ChallengeStage, ChallengeStage], burnIn: BurnIn,
/**
 * Each tested concept links back to an earlier teaching level.
 */
reviewLevels: { [key in ConceptId]?: CoreLevelId }, };

export type CoreBossText = { title: string, brief: string, stages: { [key in string]: LevelText }, };

export type DepthWorldId = "signal" | "metal" | "cache" | "scale" | "wire" | "queue" | "flow" | "lock" | "chain" | "guard" | "watch" | "store" | "quorum" | "fabric" | "model" | "agent" | "light" | "pixel";

export type TaxonomyConcept = { id: ConceptId, titleKey: string, summaryKey: string, };

export type ConceptTaxonomy = { version: number, concepts: Array<TaxonomyConcept>, };

export type CoreUnlockPolicy = "contiguousPassPrefix";

export type DepthUnlockPolicy = "chapterEntry";

export type CoreCompletionPolicy = "allCorePassed";

export type CoreUnlock = { core: CoreUnlockPolicy, depth: DepthUnlockPolicy, completion: CoreCompletionPolicy, };

export type CoreChapter = { id: ChapterId, titleKey: string, levels: Array<CoreLevelId>, boss: CoreLevelId, opensWorlds: Array<DepthWorldId>, };

export type CorePath = { version: number, taxonomyVersion: number, unlock: CoreUnlock, chapters: Array<CoreChapter>, };

export type CoreProgress = { passedPrefix: number, next: CoreLevelId | null, unlockedCore: Array<CoreLevelId>, chapters: Array<ChapterId>, worlds: Array<DepthWorldId>, complete: boolean, };

export type LevelSpec = { id: string, slug: string, world: World, span?: Span, geo?: GeoMode, order: number, type: LevelType, difficulty: number, concepts: Array<string>, priceTable: string, simVersion: string, seed: string, time: TimeSpec, traffic: Traffic, limits: Limits, targets: Array<Target>, events: Array<Event>, given: BoardSnapshot,
/**
 * An authored list of editable settings. None keeps existing Tune behavior.
 */
tuneControls?: TuneControls | null,
/**
 * Fixed apply delay for each indexed replica in a given database group.
 */
replicationTiming?: { [key in string]: ReplicaTiming },
/**
 * Fixed obligations for traffic classes that must use separate worker pools.
 */
isolationRules?: Array<IsolationRule>,
/**
 * Round trip times between region pairs. A link with automatic latency
 * between two listed regions uses this time in place of the continent
 * range. Empty keeps every existing result.
 */
regionRtt?: Array<RegionRtt>, stars: Stars, reference: BoardReference, naive: BoardReference, alternatives: Array<BoardReference>, lab: LabSpec | null, estimate: EstimatePuzzle | null, orderPuzzle: OrderPuzzle | null, choose: ChoosePuzzle | null, survive: SurviveSpec | null, };

export type TuneControls = { parts: { [key in string]: Array<string> }, connections: { [key in string]: Array<TuneConnectionField> }, };

export type ReplicaTiming = { applyDelaySeconds: Array<number>, };

export type IsolationRule = { classes: [string, string], resource: IsolationResource, };

export type IsolationResource = "serviceWorkerPool";

export type TuneConnectionField = "tls" | "timeoutMs" | "retries" | "backoff.kind" | "backoff.baseMs" | "backoff.maxMs" | "jitter" | "pool.maxConnections" | "pool.idleTimeoutMs" | "pool.keepAlive" | "cut";

export type TimeSpec = { ticks: number, tickSeconds: number, };

export type Traffic = { classes: Array<TrafficClass>, primaryClass: string, };

export type TrafficClass = { id: string,
/**
 * Fixed data identity shared by writer and reader classes; absent means id.
 */
dataset: string | null, from: string, rate: Rate, reqBytes: number, respBytes: number, readRatio: number,
/**
 * The complete response contains data that is private to the caller.
 */
personalized: boolean,
/**
 * Fixed storage operation and data population for this request class.
 */
query: QuerySpec | null,
/**
 * Fixed retention and maximum aggregation interval for stored points.
 */
retention: RetentionSpec | null,
/**
 * Fixed task count and execution facts; independent of traffic scaling.
 */
jobs: JobSpec | null,
/**
 * Fixed forward and compensation targets for an ordered business task.
 */
saga: SagaSpec | null,
/**
 * Fixed sink parts that must each complete this class's event effect.
 */
destinations: Array<string>, keys: KeyDistribution | null, priority: number, inputTokens: number, outputTokens: number,
/**
 * Fixed ground truth for quality metrics. Absent keeps every existing result.
 */
labels?: LabelSpec,
/**
 * HTTP path of the requests, such as "/images/a.jpg". An L7 balancer that
 * ends TLS can route by its prefix. Absent keeps every existing result.
 */
path?: string,
/**
 * Fixed SLO, alert rules, real incidents and probe facts for this class.
 * Absent keeps every existing result.
 */
monitoring?: MonitoringSpec,
/**
 * The part that each request asks for, such as a URL host. A request
 * takes only links that can reach this part and ends there. This is not
 * `destinations` (named delivery sinks). Absent keeps every existing result.
 */
destination?: string,
/**
 * LLM serving facts: first token time, held workers, prompt cache and
 * router fallbacks. Absent keeps every existing result.
 */
llm?: LlmSpec,
/**
 * Voice turn facts: streaming stages, time to first audio and barge-in.
 * Absent keeps every existing result.
 */
voice?: VoiceSpec,
/**
 * Chain facts: reads, fee market, reorgs, custody and price feeds.
 * Absent keeps every existing result.
 */
chain?: ChainSpec,
/**
 * End-to-end key facts: one-time prekeys and key holders.
 * Absent keeps every existing result.
 */
e2e?: E2eSpec,
/**
 * Client device facts: per-user link speed, device time, image resize,
 * feed scroll and update conflation. Absent keeps every existing result.
 */
client?: ClientSpec,
/**
 * Stream event facts: late events, a schema change and bad batches.
 * Absent keeps every existing result.
 */
stream?: StreamSpec,
/**
 * Each write is a durable commit: a SQL database flushes its log (one
 * fsync) before it answers. The groupCommitMs prop lets one flush carry
 * the commits of a time window. False keeps every existing result.
 */
durableCommits?: boolean,
/**
 * The requests come from bots. A bot check (sec.bot) blocks its
 * blockRate share of bot requests and its falsePositiveRate share of
 * other requests. False in every class keeps every existing result.
 */
automated?: boolean,
/**
 * User sessions: a balancer with stickySessions sends the requests of a
 * session to its home node. Absent keeps every existing result.
 */
sessions?: SessionSpec,
/**
 * Table scan facts of a query class: the table size, the share that one
 * query needs and the files that writers make. Absent keeps every
 * existing result.
 */
table?: TableSpec,
/**
 * Top-K report facts of an event class: the K most frequent keys over a
 * window. Absent keeps every existing result.
 */
topK?: TopKSpec,
/**
 * Each request mints one id at the first service on its path (the
 * service prop idScheme). Absent keeps every existing result.
 */
ids?: IdSpec,
/**
 * Each request claims a unique handle. Absent keeps every existing result.
 */
claims?: ClaimSpec, };

export type LabelSpec = {
/**
 * Share of requests that are true positives, such as fraud. Zero makes an answer class.
 */
positiveRate: number,
/**
 * Model skill from 0 (random) to 0.999 for a model trained on current data.
 */
skill: number,
/**
 * Skill by the modelKind prop, or by part type for a model with no modelKind.
 */
skillByKind?: { [key in string]: number },
/**
 * Skill lost when no point-in-time feature store is on the request path.
 */
leakage: number, costs?: LabelCosts, drift?: LabelDrift, feedback?: LabelFeedback, retrieval?: LabelRetrieval, semanticCache?: LabelSemanticCache,
/**
 * Answer share that an LLM gets right, by model. Absent keeps every existing result.
 */
llm?: LabelLlm,
/**
 * Labels that arrive late, such as chargebacks. Absent keeps every existing result.
 */
labelDelay?: LabelDelay, };

export type LabelCosts = {
/**
 * Each positive that no model flags.
 */
missUsd: number,
/**
 * Each flagged request, such as one manual review.
 */
flagUsd: number,
/**
 * Each flagged negative, such as a blocked good customer.
 */
falseFlagUsd: number,
/**
 * Each wrong answer.
 */
wrongUsd: number,
/**
 * Each started retrain.
 */
retrainUsd: number, };

export type LabelDrift = { shifts: Array<LabelShift>,
/**
 * Skill drop that makes a drift monitor send an alert.
 */
alertDrop: number,
/**
 * Seconds from the retrain start to the new model in service.
 */
retrainSeconds: number,
/**
 * Fixed retrain schedule in seconds. Zero means no schedule.
 */
retrainEverySeconds: number, };

export type LabelShift = {
/**
 * Simulated second of the shift.
 */
at: number,
/**
 * Skill lost at once, such as a new attack pattern.
 */
drop: number,
/**
 * Skill lost for each simulated day after the shift.
 */
lossPerDay: number, };

export type LabelFeedback = {
/**
 * Skill lost for each simulated day with no exploration.
 */
lossPerDay: number,
/**
 * Exploration share that stops the loss.
 */
explorationNeeded: number,
/**
 * Skill of an exploration slot, such as a random item.
 */
randomSkill: number, };

export type LabelRetrieval = {
/**
 * A path with no vector index finds nothing.
 */
required: boolean,
/**
 * Share of queries that need exact terms, such as codes or names.
 */
keywordShare: number,
/**
 * Share of found items that reach the answer with no rerank.
 */
contextShare: number, };

export type LabelSemanticCache = {
/**
 * Similarity of two phrasings of one question.
 */
paraphraseSimilarity: number,
/**
 * Share of wrong hits when similarityThreshold equals paraphraseSimilarity.
 */
confusableShare: number, };

export type LabelLlm = {
/**
 * Right-answer share by the modelTier of an llm.api part ("small", "large")
 * or by the part type of a GPU model server ("llm.server").
 */
skill?: { [key in string]: number },
/**
 * Context tokens that a good answer needs. A GPU server with a smaller
 * contextTokens prop cuts the context and the answer share in proportion.
 */
contextTokens: number, };

export type LabelDelay = {
/**
 * Share of positives with a label at an age in days, in order of days.
 * Straight lines join the points. The share is 1 after the last point.
 */
curve: Array<LabelPoint>,
/**
 * Days of data in one training set.
 */
trainingDays: number,
/**
 * Skill lost when no positive has a label: the skill is
 * `skill x (1 - missingLabelLoss x (1 - mean label share))`.
 */
missingLabelLoss: number, };

export type LabelPoint = { days: number, share: number, };

export type SessionSpec = {
/**
 * Share of requests that belong to a session that already has a home node.
 */
share: number,
/**
 * Mean session length in seconds. New sessions replace old ones at this pace.
 */
seconds: number, };

export type LlmSpec = {
/**
 * Share of input tokens that is a shared prompt prefix. A prompt cache
 * (promptCacheRatio, prefixCacheRatio) can serve only this share.
 */
prefixShare: number, };

export type VoiceSpec = {
/**
 * Share of a streaming stage's own time before its first output chunk.
 */
chunkShare: number,
/**
 * Present: some users speak while the agent answers.
 */
bargeIn?: BargeIn, };

export type BargeIn = {
/**
 * Share of turns that the user interrupts.
 */
share: number,
/**
 * Share of the answer that has played when the user speaks.
 */
at: number, };

export type ChainSpec = {
/**
 * CPU ms of one read call (balance or state read) on a chain node.
 */
readCpuMs: number,
/**
 * Latency ms of one read call on a chain node.
 */
readMs: number,
/**
 * Present: other users compete for block space with fee bids.
 */
market?: FeeMarket,
/**
 * Extra fee share for each extra on-chain signature of a multisig wallet.
 */
signatureShare: number,
/**
 * Reorgs: at each time the chain drops its newest blocks.
 */
reorgs?: Array<ReorgSpec>,
/**
 * Present: withdrawals move customer funds out of wallet parts.
 */
custody?: CustodySpec,
/**
 * Present: reads return a price from feed parts.
 */
priceFeed?: PriceFeedSpec, };

export type FeeMarket = {
/**
 * Steps of other demand. Each point holds until the next one.
 */
points: Array<FeePoint>,
/**
 * Spread of other bids (lognormal sigma around the median fee).
 */
feeSigma: number,
/**
 * USD for one fee unit (the feeBid prop is in fee units).
 */
feeUsd: number, };

export type FeePoint = { at: number,
/**
 * Other transactions per second that want block space.
 */
demandTxS: number,
/**
 * Median fee bid of the other transactions, in fee units.
 */
medianFee: number, };

export type ReorgSpec = { at: number,
/**
 * Number of newest blocks that the reorg removes.
 */
depth: number, };

export type CustodySpec = {
/**
 * All customer funds in custody.
 */
fundsUsd: number,
/**
 * Amount of one withdrawal of this class.
 */
amountUsd: number,
/**
 * Seconds from a hot wallet refill request to the funds from cold storage.
 */
refillSeconds: number,
/**
 * Yearly compromise chance of one key by wallet part type. Absent types use the defaults.
 */
compromise?: { [key in string]: number }, };

export type PriceFeedSpec = {
/**
 * Share that the true price moves up each second.
 */
driftPerS: number,
/**
 * An aggregator drops a feed value older than this.
 */
maxAgeS: number,
/**
 * Feed faults: a wrong value (bias) or a stopped feed.
 */
faults?: Array<FeedFault>, };

export type FeedFault = { at: number,
/**
 * The feed part.
 */
part: string,
/**
 * Absent: until the end of the run.
 */
duration?: number,
/**
 * Share that the feed value is off, such as 0.05.
 */
bias: number,
/**
 * True: the feed stops updating and keeps its last value.
 */
stop: boolean, };

export type E2eSpec = {
/**
 * Present: each request starts a session that takes one one-time prekey
 * of the recipient device (the class keys are the devices).
 */
prekeys?: PrekeySpec,
/**
 * True: the class carries data that only the user may read. keyHolders
 * counts the server key parts on its path.
 */
private?: boolean,
/**
 * True: the requests carry no valid signed link. A store.object with
 * signedUrls rejects them.
 */
unsigned?: boolean, };

export type PrekeySpec = {
/**
 * One-time prekeys that one device uploads each hour.
 */
refillPerHour: number, };

export type ClientSpec = {
/**
 * Download speed of one user. The response transfer time adds to latency.
 */
downlinkMbps?: number,
/**
 * Upload speed of one user. The request transfer time adds to latency.
 */
uplinkMbps?: number,
/**
 * Device CPU ms for each MB of response (parse and run).
 */
deviceMsPerMb: number,
/**
 * Response bytes after an image resize at a CDN with imageResize, as a share.
 */
resizeFactor: number,
/**
 * Present: users scroll a feed page by page while new items arrive.
 */
scroll?: ScrollSpec,
/**
 * Present: each request is an update of one key that a gateway pushes to subscribers.
 */
conflation?: ConflationSpec, };

export type ScrollSpec = {
/**
 * Seconds a user reads one page before the next page request.
 */
pageSeconds: number,
/**
 * New items per second that go to the top of the feed.
 */
insertsPerS: number, };

export type ConflationSpec = {
/**
 * Keys that the updates spread over (the class keys when absent).
 */
keys?: number,
/**
 * A conflating gateway sends at most one update for each key and subscriber in this time.
 */
intervalS: number, };

export type StreamSpec = {
/**
 * Shares of events that arrive late by a delay.
 */
late?: Array<LateShare>,
/**
 * From this time, events carry a new field that an incompatible stream processor rejects.
 */
schemaChangeAt?: number,
/**
 * Time ranges with bad records.
 */
badBatches?: Array<BadBatch>, };

export type LateShare = {
/**
 * Event time delay in seconds.
 */
delayS: number, share: number, };

export type BadBatch = { at: number, duration: number,
/**
 * Share of the records in the range that are bad.
 */
share: number, };

export type TableSpec = {
/**
 * Table size in GB.
 */
gb: number,
/**
 * Share of the table that one query needs when partitions and file
 * statistics are known.
 */
readShare: number,
/**
 * Size of the files that the writers make, in MB.
 */
fileMb: number,
/**
 * Time to open one file, in ms.
 */
openMs: number, };

export type TopKSpec = {
/**
 * Report size: the K most frequent keys.
 */
k: number,
/**
 * Report window in seconds.
 */
windowS: number, };

export type IdSpec = {
/**
 * Clock offset of the nodes that serve this class, in ms.
 */
skewMs: number,
/**
 * Ids in one leased block.
 */
blockSize: number, };

export type ClaimSpec = {
/**
 * Handles that users try to claim.
 */
handles: number, };

export type RegionRtt = { a: RegionId, b: RegionId, ms: number, };

export type MonitoringSpec = {
/**
 * Share of good requests that the SLO promises. Burn rate 1 spends the
 * error budget (1 - slo) exactly over the SLO period.
 */
slo: number, rules?: Array<AlertRule>,
/**
 * Time ranges of real incidents. A page in a range is true; any other page is false.
 */
incidents?: Array<Incident>,
/**
 * Present: each obs.synthetic part probes this class on each of its links.
 */
probe?: ProbeSpec, };

export type AlertMetric = "errorRate" | "p99";

export type AlertRule = { id: string, metric: AlertMetric,
/**
 * Error rate (0 to 1) or p99 ms for a rule with no burnRate.
 */
threshold?: number,
/**
 * Multiple of the error budget rate, such as 14.4.
 */
burnRate?: number,
/**
 * Long window in seconds.
 */
windowS: number,
/**
 * Short window in seconds. A burn-rate rule with no short window uses the long window only.
 */
shortWindowS?: number,
/**
 * The condition must stay true this long before the rule fires.
 */
forS: number,
/**
 * Present: the rule runs only when the burnRateAlert prop of the alerts part has this value.
 */
burnRateAlert?: boolean,
/**
 * Present: only the obs.alerts part with this ID runs the rule.
 */
part?: string, };

export type Incident = { at: number, duration: number, };

export type ProbeSpec = {
/**
 * Failed probes in a row that make one probe alert.
 */
failures: number,
/**
 * A probe slower than this fails.
 */
timeoutMs: number, };

export type RolloutSpec = {
/**
 * Shares of the change after each step. The last step must be 1.
 */
steps?: Array<number>,
/**
 * Seconds between two steps.
 */
bakeS: number,
/**
 * Gate: the highest error rate of the changed traffic.
 */
maxErrorRate: number,
/**
 * Gate: the highest latency of the changed traffic over the old latency.
 */
maxLatencyFactor?: number,
/**
 * Seconds a gate must stay failed before the controller rolls back.
 */
gateS: number, };

export type JobSpec = { initialCount: number, durationSeconds: number, poisonRatio: number, delaySeconds: number, };

export type SagaSpec = { steps: Array<SagaStep>, };

export type SagaStep = { forward: string, compensate: string | null, };

export type QuerySpec = { kind: QueryKind, rows: number, resultRows: number, terms: number, };

export type QueryKind = "point" | "json_path" | "full_text" | "nearby" | "history";

export type RetentionSpec = { totalSeconds: number, rawSeconds: number, aggregateSeconds: number, };

export type KeyDistribution = { count: number, zipf: number,
/**
 * Raw cache keys that identify one value after safe key normalization.
 */
variantsPerKey: number,
/**
 * Fraction of requested keys that do not exist in the source.
 */
missingRatio: number, };

export type Curve = "flat" | "spike" | "ramp" | "step" | "sine" | "points";

export type Rate = { base: number, curve: Curve, spikeAt: number | null, factor: number | null, duration: number | null, points: Array<RatePoint>, };

export type RatePoint = { at: number, rate: number, };

export type Limits = { budgetUsdPerMonth: number | null, hosts: HostLimits | null, allowedParts: Array<string>, bannedParts: Array<string>, maxParts: number | null, regions: Array<RegionId>, managedServices: boolean | null, maxEdits: number | null,
/**
 * Link settings that the player cannot make faster. Absent keeps existing results.
 */
linkLock?: LinkLock,
/**
 * Extra price items that this level bills: "memory.cache" (cache sizeGb),
 * "storage.cdn" (CDN sizeGb), "probes.synthetic" (probe runs). Absent keeps the old bill.
 */
billedItems?: Array<string>,
/**
 * True: each part, zone and link that a level event names by ID must be
 * on the board, so a rename cannot dodge the event. Absent keeps old results.
 */
requireEventTargets?: boolean, };

export type LinkLock = {
/**
 * Locked settings on given links: no lower latency, no higher bandwidth, the same medium.
 */
props: Array<LinkLockProp>,
/**
 * Added links keep automatic latency and bandwidth and no medium for the locked settings.
 */
addedLinks: boolean, };

export type LinkLockProp = "latency" | "bandwidth" | "medium";

export type HostLimits = { fixed: Array<FixedHost>, allowNew: boolean, };

export type FixedHost = { id: string, vcpu: number, ramGb: number, diskGb: number, nicMbps: number, cpuClass: CpuClass, };

export type CpuClass = "shared" | "dedicated" | "gpu";

export type Metric = "p50" | "p99" | "errorRate" | "throughput" | "availability" | "durability" | "freshness" | "cost" | "parts" | "edits" | "lostWrites" | "staleReads" | "readYourWritesViolations" | "duplicates" | "doubleSpends" | "doubleBookings" | "outOfOrder" | "lateEventsDropped" | "splitBrainWrites" | "dirtyReads" | "nonRepeatableReads" | "lostUpdates" | "writeSkew" | "phantoms" | "cpuUtilization" | "ramGb" | "diskGb" | "bandwidthMbps" | "hitRatio" | "originEgressGb" | "replicaLag" | "queueLag" | "completionTime" | "rpo" | "rto" | "ttft" | "recall" | "precision" | "accuracy" | "quality" | "falsePositiveRate" | "blockRate" | "securityScore" | "theftRisk" | "rebufferRate" | "dataMismatches" | "remappedKeys" | "detectionTime" | "replayTime" | "sloTime" | "budgetLoss" | "gasCost" | "pages" | "falsePages" | "changeExposure" | "rollbackTime" | "deadLetters" | "forbiddenReach" | "timeToFirstAudio" | "talkOver" | "priceError" | "priceAge" | "prekeyExhaustion" | "keyHolders" | "supersededUpdates" | "corruptedReads" | "topKError" | "duplicateIds" | "idDisorder" | "claimDuplicates" | "unauthenticatedCalls" | "compromisedRows";

export type Target = { metric: Metric, class: string | null, min: number | null, max: number | null, };

export type ParBound = number | Par;

export type Par = "par";

export type StarObjective = { metric: Metric, class: string | null, min: ParBound | null, max: ParBound | null, };

export type Stars = { third: StarObjective, };

export type BoardReference = { board: string, };

export type Event = { "kind": "delete", at: number, part: string, class: string, fraction: number, } | { "kind": "data_loss", at: number, part: string, } | { "kind": "fail", at: number, part: string | null, zone: string | null, duration: number | null, } | { "kind": "recover", at: number, part: string | null, zone: string | null, } | { "kind": "slow", at: number, part: string, factor: number, duration: number, } | { "kind": "partition", at: number, a: string, b: string, duration: number, } | { "kind": "cut", at: number, connection: string, duration: number | null, } | { "kind": "heal", at: number, connection: string, } | { "kind": "link_latency", at: number, connection: string, ms: number, duration: number | null, } | { "kind": "loss", at: number, connection: string, p: number, duration: number, } | { "kind": "spike", at: number, class: string, factor: number, duration: number, } | { "kind": "hot_key", at: number, class: string, share: number, duration: number, } | { "kind": "gc_pause", at: number, part: string, ms: number, } | { "kind": "noisy_neighbor", at: number, host: string, factor: number, duration: number, } | { "kind": "clock_skew", at: number, part: string, ms: number, } | { "kind": "deploy", at: number, part: string, mode: DeployKind, error_rate: number,
/**
 * Service time of the new build over the old build. Absent means 1.
 */
latency_factor?: number,
/**
 * Steps, bake time and gates. Absent uses the defaults of the mode.
 */
rollout?: RolloutSpec, } | { "kind": "region_outage", at: number, region: RegionId, duration: number | null, } | { "kind": "price_change", at: number, item: string, factor: number, } | { "kind": "config_change", at: number, part: string, props: { [key in string]: PropertyValue },
/**
 * Steps, bake time and gates. Absent pushes to every target at once.
 */
rollout?: RolloutSpec, } | { "kind": "corrupt", at: number, part: string, share: number, } | { "kind": "compromise", at: number, part: string, rate?: number, };

export type DeployKind = "rolling" | "canary" | "blue_green" | "all_at_once" | "rollback";

export type EstimatePuzzle = { answer: number, unit: string, bands: [number, number, number], worked: Array<WorkedStep>, };

export type WorkedStep = { textKey: string, operands: Array<number>, operation: Operation, result: number, unit: string, };

export type Operation = "add" | "subtract" | "multiply" | "divide" | "power" | "log" | "ceiling" | "binomial" | "identity";

export type OrderPuzzle = { steps: Array<string>, solution: Array<string>, alternativeSolutions: Array<Array<string>>, consequences: Array<WorkedStep>, };

export type ChoosePuzzle = { options: Array<string>, correct: string, simulate: { [key in string]: ChoiceOutcome }, };

export type ChoiceOutcome = { board: BoardReference, reasonKey: string, };

export type SurviveSpec = { waves: Array<Wave>, requiredSloFraction: number, };

export type Wave = { at: number, duration: number, rateFactor: number, budgetGrant: number, buildSeconds: number, events: Array<Event>, };

export type LabSpec = { "kind": "path", source: PathSpec, } | { "kind": "workQueue", source: WorkQueueSpec & { schema: 1 }, } | { "kind": "workQueue", source: WorkQueueSpecV2 & { schema: 2 }, } | { "kind": "tx", isolation: Isolation, rows: { [key in string]: number }, transactions: Array<Transaction>, schedule: Array<ScheduledOperation>, invariants?: Array<TransactionInvariant>, } | { "kind": "raft", nodes: Array<RaftNode>, heartbeatMs: number, electionMinMs: number, electionMaxMs: number, fencing: boolean, entries: Array<string>, } | { "kind": "clock", mode: ClockMode, nodes: Array<ClockNode>, writes: Array<ClockWrite>, };

export type Isolation = "read_uncommitted" | "read_committed" | "snapshot" | "serializable";

export type TransactionInvariant = { "kind": "sum_at_least", rows: Array<string>, minimum: number, } | { "kind": "row_count_at_most", prefix: string, maximum: number, };

export type Transaction = { id: string, operations: Array<TransactionOperation>, };

export type TransactionOperation = { "kind": "read", row: string, } | { "kind": "write", row: string, value: number, } | { "kind": "add", row: string, value: number, } | { "kind": "scan", prefix: string, } | { "kind": "lock", row: string, } | { "kind": "compare_and_set", row: string, expected: number, value: number, } | { "kind": "commit" } | { "kind": "abort" };

export type ScheduledOperation = { transaction: string, operation: number, };

export type RaftNode = { id: string, alive: boolean, };

export type ClockMode = "last_write_wins" | "version_vector" | "hybrid_logical";

export type ClockNode = { id: string, skewMs: number, };

export type ClockWrite = { at: number, node: string, key: string, value: string, };

export type ChallengeSpec = { id: string, product: string, focus: string, prerequisites: Array<string>, stages: Array<ChallengeStage>, burnIn: BurnIn, };

export type ChallengeStage = { id: string, level: LevelSpec, carryBoard: boolean, };

export type BurnIn = { seed: string, events: Array<Event>, };

export type LevelText = { title: string, brief: string, pager: string | null, hints: [string, string, string], explanation: string, concept_card: string, options: { [key in string]: string } | null, steps: { [key in string]: string } | null, worked: { [key in string]: string }, };

export type ChallengeText = { title: string, brief: string, focus: string, stages: { [key in string]: LevelText }, burnIn: string, attribution: string, };

export type ConceptSpec = { id: string, world: World,
/**
 * The core taxonomy ID of a sub-concept page. A core page (one of the 40
 * taxonomy IDs) has none.
 */
parent?: string, related: Array<string>, levels: Array<string>, comparisons: Array<string>, numbers: Array<ConceptNumber>, miniBoard: MiniBoard,
/**
 * Pack only: the build runs the mini board without (`a`, naive board) and
 * with (`b`, reference board) the mechanism. A source file has none.
 */
measured?: BoardPair, };

export type ConceptNumber = {
/**
 * A key into the `labels` of the concept text.
 */
label: string, value: number, unit: string,
/**
 * Where the value comes from, such as `part:cache.redis#/latency/median`,
 * `price:2026-10#/items/host.vps.2-4/usd`, `network#/sameAzMs` or
 * `physics#/lightSpeedMps`. The content check reads it and compares the value.
 */
source?: string, };

export type MiniBoard = { spec: LevelSpec, interactive: InteractiveControl, };

export type InteractiveControl = { "kind": "slider", target: string, min: number, max: number, step: number, } | { "kind": "toggle", target: string, } | { "kind": "swap", target: string, options: Array<string>, };

export type ConceptText = { title: string, definition: string, body: string, numbersCaption: string,
/**
 * The search description: 120 to 155 characters.
 */
description: string,
/**
 * Names of the key numbers by label key, and the two mini board states
 * `without` and `with`.
 */
labels?: { [key in string]: string }, };

export type ComparisonSpec = { id: string, a: string, b: string, concepts: Array<string>,
/**
 * Levels that use the difference. The first one is the Play link.
 */
levels: Array<string>, cases: Array<ComparisonCase>,
/**
 * The scenario of every case: time, seed, prices, limits and events. A case
 * replaces its traffic and targets. The content check requires it.
 */
base?: LevelSpec, };

export type ComparisonCase = { id: string, traffic: Traffic, boardA: BoardReference, boardB: BoardReference, targets: Array<Target>,
/**
 * Pack only: the simulator runs of both boards. A source file has none.
 */
measured?: BoardPair, };

export type ComparisonText = { title: string, summary: string,
/**
 * The names of the two choices (`a`, `b`).
 */
labels: { [key in string]: string }, cases: { [key in string]: string },
/**
 * The search description: 120 to 155 characters.
 */
description: string, };

export type CodeDifficulty = "easy" | "medium" | "hard";

export type CodeRubricId = "requirements" | "modeling" | "extensibility" | "correctness" | "concurrency" | "testing" | "communication";

export type CodeProblem = {
/**
 * The slug: the file name and the URL segment.
 */
id: string, title: string, difficulty: CodeDifficulty,
/**
 * The expected time for the first stage, in minutes.
 */
minutes: number,
/**
 * Taxonomy IDs or concept page IDs that teach the same idea.
 */
concepts: Array<string>,
/**
 * Authored board levels that teach the same idea.
 */
relatedLevels: Array<string>, brief: string, story: string, requirements: Array<string>, outOfScope: Array<string>, stages: Array<CodeStage>, writeup: CodeWriteup, rubric: Array<CodeRubricItem>,
/**
 * Seeds for the debrief questions. The grader turns 3 of them into questions about
 * the player's own code.
 */
debrief: Array<string>,
/**
 * Three hints: area, then idea, then move.
 */
hints: [string, string, string],
/**
 * The offline checklist when graded practice is not available.
 */
selfReview: Array<string>, };

export type CodeStage = { id: string, title: string, ask: string, checks: Array<string>, };

export type CodeWriteup = { entities: Array<CodeEntity>,
/**
 * Markdown, at most [`APPROACH_MAX_WORDS`] words.
 */
approach: string, patterns: Array<string>, pitfalls: Array<string>, tradeoffs: Array<string>, };

export type CodeEntity = { name: string, role: string, };

export type CodeRubricItem = { id: CodeRubricId, criterion: string,
/**
 * The share of the grade. The weights of a problem add up to 1.
 */
weight: number, signals: CodeRubricSignals, };

export type CodeRubricSignals = { weak: string, solid: string, strong: string, };

export type BoardRun = { board: BoardSnapshot, pass: boolean, p50Ms: number, p99Ms: number, costUsdMonth: number, parts: number,
/**
 * Error rate of the primary traffic class, 0 to 1.
 */
errorRate: number, availability: number, targets: Array<RunTarget>,
/**
 * The level rules that the board breaks, by limit kind (`hostCapacity`, `budget`).
 */
failedLimits: Array<string>, };

export type RunTarget = { metric: Metric, class: string | null, measured: number, min: number | null, max: number | null, pass: boolean, };

export type BoardPair = { a: BoardRun, b: BoardRun, };

export type Locale = "en" | "fr" | "de" | "es" | "pt" | "it" | "ru" | "tr" | "zh" | "ja" | "ko";

export type PackManifest = { schema: number, contentVersion: string, simVersion: string, core: PackAsset, locales: { [key in Locale]?: PackAsset }, path?: PackAsset, };

export type PackAsset = { path: string, sha256: string, bytes: number, };

export type PathCapability = "path-v1";

export type PathModuleAssets = { coreJs: PackAsset, coreWasm: PackAsset, labsJs: PackAsset, labsWasm: PackAsset, grade?: PathGradeModuleAssets, };

export type PathGradeModuleAssets = { js: PackAsset, wasm: PackAsset, };

export type PathPackResources = { schema: 1, capability: PathCapability, contentVersion: string, simVersion: string, core: PackAsset, catalogVersion: PhysicsVersion, physics: PackAsset, partsExtension: PackAsset, partMap: PackAsset, boardPolicies: PackAsset, modules: PathModuleAssets, };

export type CorePack = { schema: number, contentVersion: string, simVersion: string, catalog: PartCatalog, workQueueV2Catalog?: PartCatalog, protocols: ProtocolTable, network: NetworkDefaults, prices: { [key in string]: PriceTable }, levels: { [key in string]: BuiltLevel }, challenges: { [key in string]: BuiltChallenge },
/**
 * Three-stage core bosses in the challenge stage shape. Older packs have none.
 */
bosses?: { [key in string]: BuiltBoss }, concepts: { [key in string]: ConceptSpec }, comparisons: { [key in string]: ComparisonSpec }, dailyReserve: { [key in string]: BuiltLevel }, duelPool: Array<string>, };

export type BuiltLevel = { spec: LevelSpec, par: ParValues, boards: { [key in string]: BoardSnapshot }, };

export type ParValues = { costUsdMonth: number, p99Ms: number, parts: number, };

export type BuiltChallenge = { spec: ChallengeSpec, stages: { [key in string]: BuiltLevel }, };

export type BuiltBoss = { spec: CoreBossSpec, stages: { [key in string]: BuiltLevel }, };

export type LocalePack = { schema: number, contentVersion: string, locale: Locale, levels: { [key in string]: LevelText }, challenges: { [key in string]: ChallengeText },
/**
 * Core boss texts. A locale without its own boss text uses English.
 */
bosses?: { [key in string]: CoreBossText }, concepts: { [key in string]: ConceptText }, comparisons: { [key in string]: ComparisonText }, dailyReserve: { [key in string]: LevelText }, };

export type PathId = string;

export type ProfileId = string;

export type PhysicsVersion = string;

export type PhysicsHash = string;

export type Count64 = string;

export type PathKind = "path";

export type StackDirection = "send" | "receive";

export type ComparisonMetric = "oneWay" | "rtt" | "completion";

export type PhysicsBinding = { version: PhysicsVersion, sha256: PhysicsHash, };

export type PathSpec = { kind: PathKind, schema: number, physics: PhysicsBinding, horizonPs: Ps, nodes: Array<PathNode>, distances: Array<PathDistance>, geometries: Array<PathGeometry>, resources: Array<PathResource>, segments: Array<PathSegment>, routes: Array<PathRoute>, pathSets: Array<PathSet>, workload: PathWorkload, controls: Array<PathControl>, comparison?: PathComparison,
/**
 * Rounds under events, failover and training laws. Absent: one static run.
 */
scenario?: PathScenario, };

export type Position = { latMicrodegrees: number, lonMicrodegrees: number, altitudeMm: number, };

export type PathNode = { id: PathId, boardPartId?: PathId, position?: Position, device: NodeDevice, };

export type NodeDevice = { "kind": "endpoint", } | { "kind": "switch", } | { "kind": "nic", } | { "kind": "stack", } | { "kind": "bus", } | { "kind": "city", } | { "kind": "landing", } | { "kind": "ground", } | { "kind": "satellite", } | { "kind": "tower", } | { "kind": "gpu", profileId: ProfileId, };

export type QueueLimit = { capacityBytes: number, maxFrames: number, };

export type PathResource = { "kind": "ethernetEgress", id: PathId, ownerNode: PathId, port: PathId, profileId: ProfileId, mtuPayloadBytes: number, queue: QueueLimit, } | { "kind": "rawEgress", id: PathId, ownerNode: PathId, port: PathId, profileId: ProfileId, queue: QueueLimit, } | { "kind": "pcieEgress", id: PathId, ownerNode: PathId, port: PathId, profileId: ProfileId, lanes: 1 | 2 | 4 | 8 | 16, queue: QueueLimit, };

export type PathSegment = { "kind": "wire", id: PathId, from: PathId, to: PathId, resourceId: PathId, geometryId: PathId, medium: Medium, boardConnectionId?: PathId, } | { "kind": "bus", id: PathId, from: PathId, to: PathId, resourceId: PathId, boardConnectionId?: PathId, } | { "kind": "delay", id: PathId, from: PathId, to: PathId, delay: DelayAction, };

export type DelayAction = { "kind": "stack", profileId: ProfileId, direction: StackDirection, } | { "kind": "nicReceive", profileId: ProfileId, } | { "kind": "device", profileId: ProfileId, };

export type PathRoute = { id: PathId, segments: Array<PathId>, };

export type PathSet = { id: PathId, bindings: Array<RouteBinding>, };

export type RouteBinding = { slot: PathId, routeId: PathId, };

export type PathDistance = { "kind": "literal", id: PathId, distanceUm: number, } | { "kind": "greatCircle", id: PathId, fromNode: PathId, toNode: PathId, };

export type PathGeometry = { "kind": "length", id: PathId, lengthUm: number, } | { "kind": "surface", id: PathId, distanceId: PathId, routeFactorPpm: number, } | { "kind": "slant", id: PathId, groundNode: PathId, altitudeMm: number, elevationMicrodegrees: number, } | { "kind": "chord", id: PathId, fromNode: PathId, toNode: PathId, } | { "kind": "satelliteChain", id: PathId, distanceId: PathId, altitudeMm: number, links: number, zigzagPpm: number, forwardPsPerSatellite: Ps, } | { "kind": "towerChain", id: PathId, nodes: Array<PathId>, forwardPsPerTower: Ps, };

export type MessageSize = { "kind": "payload", bytes: number, } | { "kind": "ethernetFrame", bytes: number, } | { "kind": "raw", bytes: number, };

export type PathWorkload = { "kind": "oneWay", routeSlot: PathId, message: MessageSize, releasePs: Ps, } | { "kind": "rtt", requestSlot: PathId, responseSlot: PathId, request: MessageSize, response: MessageSize, replyDelayPs: Ps, releasePs: Ps, } | { "kind": "burst", sources: Array<BurstSource>, } | { "kind": "allReduce", collective: AllReduceSpec, releasePs: Ps, } | { "kind": "allGather", collective: RingCollective, releasePs: Ps, } | { "kind": "reduceScatter", collective: RingCollective, releasePs: Ps, } | { "kind": "pipeline", stages: Array<PipelineStage>, microbatches: number, firstReleasePs: Ps, };

export type BurstSource = { id: PathId, routeSlot: PathId, count: number, message: MessageSize, firstReleasePs: Ps, intervalPs: Ps, };

export type CollectiveEdge = { fromNode: PathId, toNode: PathId, routeSlot: PathId, };

export type RingKind = "ring";

export type TreeKind = "tree";

export type HierarchicalKind = "hierarchical";

export type RingLinks = { kind: RingKind, order: Array<PathId>, edges: Array<CollectiveEdge>, alphaPs: Ps, };

export type TreeLinks = { kind: TreeKind, order: Array<PathId>, reduceEdges: Array<CollectiveEdge>, broadcastEdges: Array<CollectiveEdge>, alphaPs: Ps, };

export type LocalGroup = { id: PathId, links: TreeLinks, };

export type HierarchicalLinks = { kind: HierarchicalKind, groups: Array<LocalGroup>, inter: RingLinks, };

export type CollectiveLinks = RingLinks | TreeLinks | HierarchicalLinks;

export type AllReduceSpec = { participants: Array<PathId>, tensorBytes: number, links: CollectiveLinks, };

export type RingCollective = { participants: Array<PathId>, tensorBytes: number, links: RingLinks, };

export type PipelineStage = { id: PathId, compute: StageCompute, collective?: AllReduceSpec, output?: StageOutput, };

export type StageOutput = { routeSlot: PathId, bytes: number, };

export type StageCompute = { "kind": "fixed", durationPs: Ps, } | { "kind": "gpuDecode", participants: Array<PathId>, precision: Precision, weightBytesPerParticipant: number, operationsPerParticipant: Count64, };

export type PathControl = { "kind": "distance", id: PathId, distanceId: PathId, minUm: number, maxUm: number, stepUm: number, } | { "kind": "routeFactor", id: PathId, geometryIds: Array<PathId>, minPpm: number, maxPpm: number, stepPpm: number, } | { "kind": "profile", id: PathId, target: ProfileTarget, allowedProfileIds: Array<ProfileId>, } | { "kind": "route", id: PathId, pathSetId: PathId, slot: PathId, allowedRouteIds: Array<PathId>, } | { "kind": "microbatches", id: PathId, max: number, };

export type ProfileTarget = { "kind": "resource", resourceId: PathId, } | { "kind": "gpu", nodeId: PathId, } | { "kind": "delay", segmentIds: Array<PathId>, };

export type PathSelection = { controls: Array<ControlValue>, };

export type ControlValue = { "kind": "distance", controlId: PathId, valueUm: number, } | { "kind": "routeFactor", controlId: PathId, valuePpm: number, } | { "kind": "profile", controlId: PathId, profileId: ProfileId, } | { "kind": "route", controlId: PathId, routeId: PathId, } | { "kind": "microbatches", controlId: PathId, value: number, };

export type PathComparison = { leftPathSetId: PathId, rightPathSetId: PathId, metric: ComparisonMetric, crossover?: DistanceSweep, };

export type SweepKind = "distanceSweep";

export type DistanceSweep = { kind: SweepKind, distanceId: PathId, minUm: number, maxUm: number, stepUm: number, };

export type PathScenario = { rounds: ScenarioRounds,
/**
 * A frame message that arrives later than this counts as not available.
 */
deadlinePs?: Ps,
/**
 * Time from a fault start (or end) until traffic moves to the next route.
 */
detectPs?: Ps,
/**
 * Backup routes for a slot, in order. The path-set binding stays first.
 */
failover?: Array<FailoverSlot>, training?: TrainingSpec,
/**
 * Round D1: cache-line ownership law (writes from cores to shared lines).
 * Kept as JSON until a grade reads it (`cache_line_law`), so the run
 * module has no decoder for it.
 */
cacheLines?: CacheLineSpec,
/**
 * Round D1: a majority commit over the messages of a burst (`quorum_law`).
 */
quorum?: QuorumSpec, };

export type ScenarioRounds = { "kind": "periodic", periodPs: Ps, } | { "kind": "backToBack", };

export type FailoverSlot = { slot: PathId, routeIds: Array<PathId>, };

export type CheckpointMode = "sync" | "async";

export type TrainingCollective = { participants: Array<PathId>, links: CollectiveLinks,
/**
 * Round D1: more rings of the same kind that run at the same time on the
 * same fabric (for example one data-parallel ring for each rail). Kept as
 * JSON; `group_rings` reads and checks it for a grade.
 */
groups?: Array<CollectiveGroup>, };

export type TrainingLayout = { id: PathId, tensor: number, pipeline: number, data: number,
/**
 * 0: no sharding. 1: optimizer state, 2: and gradients, 3: and weights over data ranks.
 */
zero: number,
/**
 * GPU nodes of one model replica group shown on the board. They set the GPU
 * profile, the stragglers and the failures that stop the job.
 */
gpus: Array<PathId>,
/**
 * GPU nodes that replace a failed GPU without a wait for its repair.
 */
spares?: Array<PathId>,
/**
 * The gradient all-reduce over data ranks, run on the fabric.
 */
dataCollective?: TrainingCollective,
/**
 * The activation all-reduce inside a tensor group, run on the fabric.
 */
tensorCollective?: TrainingCollective, };

export type CheckpointSpec = {
/**
 * Saved bytes per parameter (weights plus optimizer state).
 */
bytesPerParameter: number, intervalSteps: number, mode: CheckpointMode,
/**
 * Total write rate to checkpoint storage.
 */
writeBytesPerSecond: number,
/**
 * Per-GPU copy rate to host memory (the stall of an async checkpoint).
 */
snapshotBytesPerSecond: number, };

export type TrainingSpec = { parameters: Count64, precision: Precision, weightBytesPerParameter: number, gradientBytesPerParameter: number, optimizerBytesPerParameter: number,
/**
 * Activation bytes per token for all layers of one replica.
 */
activationBytesPerToken: Count64,
/**
 * Tensor-parallel all-reduce bytes per token for all layers of one replica.
 */
tensorBytesPerToken: Count64, tokensPerStep: Count64, microbatchTokens: Count64, flopsPerParameterToken: number,
/**
 * Share of peak GPU rate that the model uses, in parts per million.
 */
efficiencyPpm: number,
/**
 * Share of the data all-reduce hidden behind compute, in parts per million.
 */
overlapPpm: number, steps: number,
/**
 * Time to restart the job from its last checkpoint after a failure.
 */
restartPs: Ps, layouts: Array<TrainingLayout>, checkpoint?: CheckpointSpec,
/**
 * Round D1: the pipeline schedule (default one forward, one backward).
 */
schedule?: PipelineSchedule,
/**
 * Round D1: micro-batches per step for each pipeline, set by a
 * microbatches control. Each micro-batch keeps `microbatchTokens`, so a
 * step trains more tokens; the job keeps its total tokens (steps x
 * tokensPerStep) and needs fewer steps.
 */
microbatches?: number, };

export type CollectiveGroup = { participants: Array<PathId>, links: RingLinks, };

export type PipelineSchedule = "oneFOneB" | "fillDrain";

export type CacheLineSpec = { lineBytes: number, hitSlot: PathId, moveSlot: PathId, writers: Array<CacheWriter>, layouts: Array<CacheLayout>, };

export type CacheWriter = { id: PathId, node: PathId, writes: number, };

export type CacheLayout = { id: PathId, placements: Array<CachePlacement>, };

export type CachePlacement = { writer: PathId, offsetBytes: number,
/**
 * The core that runs the writer in this layout (default: the writer node).
 */
node?: PathId, };

export type QuorumSpec = {
/**
 * Sources that go from the leader to one follower and back.
 */
acks: Array<PathId>, needed: number, clients: Array<QuorumClient>, };

export type QuorumClient = { request: PathId, reply: PathId, };

export type WorkQueueId = string;

export type WorkQueueKind = "workQueue";

export type ReservationMode = "compareAndSet" | "readThenWrite";

export type CompletionMode = "receipt" | "jobId";

export type WorkQueueSettings = { capacityJobs: number, visibilityTimeoutMs: number, maxAttempts: number, retryDelayMs: number, activeWorkers: number, deadLetters: boolean, reservationMode: ReservationMode, completionMode: CompletionMode, };

export type WorkQueueSelection = { settings: WorkQueueSettings, };

export type WorkQueueRange = { min: number, max: number, };

export type WorkQueuePolicy = { capacityJobs: WorkQueueRange, visibilityTimeoutMs: WorkQueueRange, maxAttempts: WorkQueueRange, retryDelayMs: WorkQueueRange, activeWorkers: WorkQueueRange, deadLetters: Array<boolean>, reservationModes: Array<ReservationMode>, completionModes: Array<CompletionMode>, };

export type WorkQueueBindings = { producerId: WorkQueueId, queueId: WorkQueueId, workerIds: Array<WorkQueueId>, };

export type WorkQueueAction = { "kind": "enqueue", jobId: WorkQueueId, } | { "kind": "reserve", workerId: WorkQueueId, reservationId: WorkQueueId, commitDelayMs: number, } | { "kind": "complete", workerId: WorkQueueId, reservationId: WorkQueueId, } | { "kind": "fail", workerId: WorkQueueId, reservationId: WorkQueueId, } | { "kind": "pauseWorker", workerId: WorkQueueId, durationMs: number, };

export type WorkQueueOperation = { id: WorkQueueId, atMs: number, action: WorkQueueAction, };

export type WorkQueueExpected = { completed: Array<WorkQueueId>, deadLetters: Array<WorkQueueId>, };

export type WorkQueueSpec = { kind: WorkQueueKind, schema: number, horizonMs: number, bindings: WorkQueueBindings, jobs: Array<WorkQueueId>, operations: Array<WorkQueueOperation>, expected: WorkQueueExpected, defaults: WorkQueueSettings, policy: WorkQueuePolicy, };

export type LabPartScope = "workQueueV1" | "workQueueV2" | "path";

export type WorkQueueActorRoleV2 = "producer" | "worker" | "inbox" | "dispatcher" | "store" | "timer";

export type WorkQueuePortV2 = "submit" | "reserve" | "complete" | "fail" | "fetch" | "ack" | "retry" | "release" | "records" | "expired" | "exhausted" | "transaction" | "write" | "append" | "released" | "schedule" | "ready";

export type WorkQueueMessageKindV2 = "submit" | "directReserve" | "reserve" | "fetch" | "transaction" | "directAck" | "directWrite" | "complete" | "fail" | "retry" | "expired" | "ready" | "append" | "release";

export type WorkQueueInboxSettingsV2 = { capacityJobs: number, maxAttempts: number, };

export type WorkQueueDispatcherSettingsV2 = { visibilityTimeoutMs: number, };

export type WorkQueueTimerSettingsV2 = { retryDelayMs: number, };

export type WorkQueueNodeSettingsV2 = { "role": "producer" } | { "role": "worker" } | { "role": "inbox" } & WorkQueueInboxSettingsV2 | { "role": "dispatcher" } & WorkQueueDispatcherSettingsV2 | { "role": "store" } | { "role": "timer" } & WorkQueueTimerSettingsV2;

export type WorkQueueNodeSelectionV2 = { id: WorkQueueId, settings: WorkQueueNodeSettingsV2, };

export type WorkQueueRouteV2 = { id: WorkQueueId, fromActorId: WorkQueueId, fromPort: WorkQueuePortV2, toActorId: WorkQueueId, toPort: WorkQueuePortV2, message: WorkQueueMessageKindV2, };

export type WorkQueueSelectionV2 = { nodes: Array<WorkQueueNodeSelectionV2>, routes: Array<WorkQueueRouteV2>, };

export type WorkQueueReceiptV2 = { jobId: WorkQueueId, workerId: WorkQueueId, issuerId: WorkQueueId, authorityId: WorkQueueId, attempt: number, generation: number, deadlineMs: number, };

export type WorkQueueDefaultsV2 = { inbox: WorkQueueInboxSettingsV2, dispatcher: WorkQueueDispatcherSettingsV2, timer: WorkQueueTimerSettingsV2, };

export type WorkQueueTopologyPolicyV2 = { allowedRoles: Array<WorkQueueActorRoleV2>, maxParts: number, maxLinks: number, capacityJobs: WorkQueueRange, maxAttempts: WorkQueueRange, visibilityTimeoutMs: WorkQueueRange, retryDelayMs: WorkQueueRange, };

export type WorkQueueSpecV2 = { kind: WorkQueueKind, schema: number, horizonMs: number, bindings: WorkQueueBindings, jobs: Array<WorkQueueId>, operations: Array<WorkQueueOperation>, expected: WorkQueueExpected, defaults: WorkQueueDefaultsV2, policy: WorkQueueTopologyPolicyV2, };

export type Properties = { [key: string]: PropertyValue };
export const LAB_ONLY_PARTS = [
  [
    "queue.work",
    "workQueueV1"
  ],
  [
    "queue.producer",
    "workQueueV2"
  ],
  [
    "queue.worker",
    "workQueueV2"
  ],
  [
    "queue.inbox",
    "workQueueV2"
  ],
  [
    "queue.dispatcher",
    "workQueueV2"
  ],
  [
    "queue.records",
    "workQueueV2"
  ],
  [
    "queue.timer",
    "workQueueV2"
  ],
  [
    "geo.city",
    "path"
  ],
  [
    "geo.ground",
    "path"
  ],
  [
    "geo.landing",
    "path"
  ],
  [
    "geo.sat",
    "path"
  ],
  [
    "geo.tower",
    "path"
  ],
  [
    "hw.core",
    "path"
  ],
  [
    "hw.dram",
    "path"
  ],
  [
    "hw.gpu.h100",
    "path"
  ],
  [
    "hw.l1",
    "path"
  ],
  [
    "hw.l2",
    "path"
  ],
  [
    "hw.l3",
    "path"
  ],
  [
    "hw.nic",
    "path"
  ],
  [
    "hw.numa",
    "path"
  ],
  [
    "hw.nvme",
    "path"
  ],
  [
    "hw.pcie",
    "path"
  ],
  [
    "net.ib.ndr",
    "path"
  ],
  [
    "net.nvswitch",
    "path"
  ],
  [
    "net.switch.leaf",
    "path"
  ],
  [
    "net.switch.spine",
    "path"
  ],
  [
    "net.switch.tor",
    "path"
  ]
] as const;
export const WORK_QUEUE_ROUTES_V2 = [
  [
    "queue.producer",
    "submit",
    "queue.inbox",
    "submit"
  ],
  [
    "queue.worker",
    "reserve",
    "queue.inbox",
    "reserve"
  ],
  [
    "queue.worker",
    "reserve",
    "queue.dispatcher",
    "reserve"
  ],
  [
    "queue.worker",
    "complete",
    "queue.inbox",
    "ack"
  ],
  [
    "queue.worker",
    "complete",
    "queue.dispatcher",
    "complete"
  ],
  [
    "queue.worker",
    "complete",
    "queue.records",
    "write"
  ],
  [
    "queue.worker",
    "fail",
    "queue.dispatcher",
    "fail"
  ],
  [
    "queue.dispatcher",
    "fetch",
    "queue.inbox",
    "fetch"
  ],
  [
    "queue.dispatcher",
    "retry",
    "queue.timer",
    "schedule"
  ],
  [
    "queue.dispatcher",
    "records",
    "queue.records",
    "transaction"
  ],
  [
    "queue.dispatcher",
    "expired",
    "queue.timer",
    "schedule"
  ],
  [
    "queue.dispatcher",
    "exhausted",
    "queue.records",
    "append"
  ],
  [
    "queue.records",
    "released",
    "queue.inbox",
    "release"
  ],
  [
    "queue.timer",
    "ready",
    "queue.inbox",
    "retry"
  ]
] as const;
