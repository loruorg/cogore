// Generated from cogore-sim. Run cargo run -p cogore-sim --example export_contracts.
import type { BoardCheckpoint, BoardSnapshot, LabSpec, LevelSpec, Metric, ParValues, PlayerAnswer, WorkQueueId, WorkQueueSettings, WorkQueueActorRoleV2, WorkQueueReceiptV2 } from '../src/index';

export type TestReport = { simVersion: string, pass: boolean, targets: Array<TargetResult>, limits: Array<LimitResult>, costUsdMonth: number, invoice: Array<CostLine>, p50Ms: number, p99Ms: number, parts: number, availability: number, correctness: Correctness, classes: Array<ClassReport>, edits: number | null, stars: number, compositeScore: number, bottleneck: Bottleneck | null, ticksCompleted: number, };

export type TargetResult = { metric: Metric, class: string | null, measured: number, min: number | null, max: number | null, pass: boolean, firstFailedTick: number | null, };

export type LimitResult = { kind: LimitKind, pass: boolean, measured: number | null, maximum: number | null, partIds: Array<string>, textKey: string, };

export type LimitKind = "budget" | "hosts" | "allowedParts" | "bannedParts" | "maxParts" | "regions" | "managedServices" | "maxEdits" | "lockedParts" | "hostCapacity" | "boardIntegrity";

export type CostLine = { item: string, partId: string | null, quantity: number, unit: string, unitCostUsd: number, costUsdMonth: number, };

export type Correctness = { lostWrites: number, staleReads: number, readYourWritesViolations: number, duplicates: number, doubleSpends: number, doubleBookings: number, outOfOrder: number, lateEventsDropped: number, splitBrainWrites: number, };

export type ClassReport = { id: string, requests: number, served: number, errors: number, retries: number, dropped: number, throughput: number, errorRate: number, availability: number, p50Ms: number, p95Ms: number, p99Ms: number, freshnessMs: number, durability: number, };

export type Bottleneck = { targetIndex: number, tick: number, chain: Array<CauseStep>, };

export type CauseStep = { tick: number, partId: string | null, connectionId: string | null, metric: string, value: number, threshold: number, textKey: string, params: { [key in string]: CauseParam }, };

export type CauseParam = string | number | boolean;

export type Verdict = { accepted: boolean, report: TestReport, hash: [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number], differences: Array<ReportDifference>, };

export type ReportDifference = { path: string, claimed: string, actual: string, };

export type SimInput = { level: LevelSpec, board: BoardSnapshot, seed: string, options: SimOptions, answer: PlayerAnswer | null, checkpoints: Array<BoardCheckpoint>,
/**
 * Player settings for a lab. The engine validates them against the level's fixed data.
 */
lab: LabSpec | null,
/**
 * Trusted reference metrics from the content pack, never from a ranked API submission.
 */
par: ParValues | null, };

export type SimOptions = {
/**
 * Free-board validation. Server verification must leave this false.
 */
sandbox: boolean, samplesPerClass: number, visual: boolean, visualBudget: VisualBudget, stopOnFail: boolean, timeline: boolean, edits: number | null, hintTier: number, };

export type VisualBudget = { perConnectionPerSecond: number, globalPerSecond: number, };

export type SimOutput = { report: TestReport, timeline: Timeline, postmortem: Array<CauseStep>, visual: VisualStream | null, hash: [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number], };

export type SimOutputSummary = { report: TestReport, timeline: TimelineMetadata, finalFrame: FrameSnapshot | null, postmortem: Array<CauseStep>, hash: [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number], };

export type TimelineMetadata = { tickSeconds: number, partIds: Array<string>, connectionIds: Array<string>, classIds: Array<string>, completedTicks: number, frameCount: number, };

export type Timeline = { tickSeconds: number, partIds: Array<string>, connectionIds: Array<string>, classIds: Array<string>, frames: Array<FrameSnapshot>, keyframeTicks: Array<number>, };

export type FrameSnapshot = { tick: number, parts: Array<PartGauge>, connections: Array<ConnectionGauge>, classes: Array<ClassGauge>, targets: Array<TargetResult>, correctness: Correctness, costUsdMonth: number, };

export type PartGauge = { cpu: number, ram: number, disk: number, queue: number, err: number, state: PartState, };

export type PartState = "ready" | "busy" | "saturated" | "failed" | "starting" | "breakerOpen" | "halfOpen";

export type ConnectionGauge = { util: number, latencyLog2: number, queue: number, cut: boolean, };

export type ClassGauge = { rate: number, servedRate: number, errorRate: number, p50Ms: number, p99Ms: number, };

export type VisualStream = { pulses: Array<PulseSpawn>, densities: Array<StreamDensity>, };

export type PulseSpawn = { connection: number, tick: number, t0: number, speed: number, class: number, size: number, outcome: PulseOutcome, kind: PulseKind,
/**
 * Trace fraction, value / 255. Flag bit 0 enables the turn.
 */
turn: number, dir: PulseDirection,
/**
 * Bit 0: turn; bit 1: replica copy; bit 2: retry relaunch.
 */
flags: number,
/**
 * Absolute simulation seconds, including real backoff and jitter.
 */
relaunchAt: number | null, replicaLagMs: number | null, };

export type PulseOutcome = "ok" | "retry" | "error" | "dropped";

export type PulseKind = "read" | "write" | "stream" | "event" | "token";

export type PulseDirection = "request" | "response";

export type StreamDensity = { tick: number, connection: number, class: number, density: number, outcome: PulseOutcome, kind: PulseKind, dir: PulseDirection, rate: number, flags: number, };

export type BoardCheck = { valid: boolean, costUsdMonth: number, limits: Array<LimitResult>, issues: Array<BoardIssue>, };

export type BoardIssue = { code: string, severity: IssueSeverity, nodeId: string | null, connectionId: string | null, textKey: string, };

export type IssueSeverity = "warning" | "error";

export type LabKind = "workQueue" | "tx" | "raft" | "clock";

export type LabResult = { kind: LabKind, steps: Array<LabStep>, anomalies: Array<LabAnomaly>, metrics: LabMetrics, complete: boolean, pass: boolean, };

export type LabStep = { step: number, timeMs: number, actor: string, action: string, textKey: string, state: { [key in string]: LabValue }, };

export type LabValue = string | number | boolean | null;

export type LabAnomaly = { kind: LabAnomalyKind, step: number, actors: Array<string>, textKey: string, };

export type LabAnomalyKind = "dirtyRead" | "nonRepeatableRead" | "lostUpdate" | "writeSkew" | "phantom" | "splitVote" | "staleLeaderWrite" | "lostEntry" | "clockConflict" | "lostWrite" | "invariant_violation";

export type LabMetrics = { committedTransactions: number, abortedTransactions: number, splitVotes: number, electionTimeMs: number | null, committedEntries: number, lostEntries: number, staleLeaderWrites: number, conflicts: number, lostWrites: number, };

export type WorkQueueModelVersion = "work-queue/1";

export type WorkQueueRunStatus = "ready" | "running" | "exhausted" | "horizon";

export type WorkQueueReceipt = { jobId: WorkQueueId, workerId: WorkQueueId, attempt: number, };

export type WorkQueueJobState = { "kind": "notEnqueued", } | { "kind": "ready", order: number, } | { "kind": "leased", receipt: WorkQueueReceipt, deadlineMs: number, } | { "kind": "retryWait", readyAtMs: number, } | { "kind": "completed", receipt: WorkQueueReceipt, atMs: number, } | { "kind": "deadLetter", receipt: WorkQueueReceipt, atMs: number, } | { "kind": "lost", receipt: WorkQueueReceipt, atMs: number, };

export type WorkQueueJobResult = { id: WorkQueueId, attempts: number, acceptedOrder: number | null, state: WorkQueueJobState, };

export type WorkQueueRejection = "queueFull" | "inactive" | "paused" | "noReceipt" | "invalidReceipt";

export type WorkQueueCandidate = { jobId: WorkQueueId, attempt: number, };

export type WorkQueueCallState = { "kind": "notStarted", } | { "kind": "pending", candidate: WorkQueueCandidate | null, } | { "kind": "rejected", reason: WorkQueueRejection, } | { "kind": "empty", } | { "kind": "issued", receipt: WorkQueueReceipt, atMs: number, deadlineMs: number, closed: boolean, };

export type WorkQueueCallResult = { id: WorkQueueId, workerId: WorkQueueId, state: WorkQueueCallState, };

export type WorkQueueWorkerResult = { id: WorkQueueId, active: boolean, pausedUntilMs: number, };

export type WorkQueueMetrics = { enqueued: number, reservations: number, completed: number, failures: number, expirations: number, retriesReady: number, deadLetters: number, lost: number, };

export type WorkQueueEventAction = { "kind": "authored", operationId: WorkQueueId, } | { "kind": "commit", reservationId: WorkQueueId, workerId: WorkQueueId, } | { "kind": "expiry", jobId: WorkQueueId, } | { "kind": "retry", jobId: WorkQueueId, };

export type WorkQueueEvent = { atMs: number, phase: number, serial: number, action: WorkQueueEventAction, };

export type WorkQueueOutcome = { "kind": "enqueued", } | { "kind": "duplicate", } | { "kind": "reserveStarted", } | { "kind": "reserved", receipt: WorkQueueReceipt, } | { "kind": "empty", } | { "kind": "completed", } | { "kind": "alreadyCompleted", } | { "kind": "retry", } | { "kind": "deadLetter", } | { "kind": "lost", } | { "kind": "expired", } | { "kind": "retryReady", } | { "kind": "paused", } | { "kind": "rejected", reason: WorkQueueRejection, };

export type WorkQueueViolation = "overlap" | "staleWrite" | "terminalReopened" | "attemptOrder" | "capacity" | "lostJob" | "wrongWorker";

export type WorkQueueTrace = { cursor: number, event: WorkQueueEvent, outcome: WorkQueueOutcome, violations: Array<WorkQueueViolation>, };

export type WorkQueueResult = { modelVersion: WorkQueueModelVersion, status: WorkQueueRunStatus, pass: boolean, timeMs: number, cursor: number, settings: WorkQueueSettings, metrics: WorkQueueMetrics, jobs: Array<WorkQueueJobResult>, calls: Array<WorkQueueCallResult>, workers: Array<WorkQueueWorkerResult>, pendingEvents: Array<WorkQueueEvent>, trace: Array<WorkQueueTrace>, };

export type WorkQueueView = { inputHash: string, result: WorkQueueResult, };

export type WorkQueueModelVersionV2 = "work-queue/2";

export type WorkQueueStopV2 = "running" | "exhausted" | "horizon" | "eventLimit" | "roundLimit" | "outputLimit";

export type WorkQueueWitnessV2 = "overlap" | "terminalReopened" | "staleWrite" | "conflict" | "unrouted" | "capacityLeak";

export type WorkQueueOutcomeV2 = "applied" | "admitted" | "duplicate" | "empty" | "busy" | "queueFull" | "prepared" | "taken" | "alreadyRemoved" | "reserved" | "cancelled" | "completed" | "alreadyCompleted" | "failed" | "expired" | "alreadyClosed" | "invalidReceipt" | "noReservation" | "paused" | "scheduled" | "ready" | "exhausted" | "retained" | "conflict" | "unrouted";

export type WorkQueueRowStateV2 = "ready" | "provisional" | "leased" | "retryWait" | "exhaustedPendingRetention" | "completed" | "deadLetter";

export type WorkQueueCommandV2 = "sourceSubmit" | "sourceReserve" | "sourceCallback" | "sourcePause" | "commit" | "expiryIntent" | "timerDue" | "submit" | "reserve" | "fetch" | "candidate" | "prepare" | "prepared" | "take" | "taken" | "finalize" | "finalized" | "cancel" | "cancelled" | "reserved" | "callbackComplete" | "callbackFail" | "close" | "complete" | "completed" | "closed" | "schedule" | "ready" | "release" | "released" | "append" | "appended" | "retain" | "retained";

export type WorkQueueCloseReasonV2 = "failed" | "expired";

export type WorkQueueClosureViewV2 = { receipt: WorkQueueReceiptV2, reason: WorkQueueCloseReasonV2, };

export type WorkQueueWireRowV2 = { jobId: WorkQueueId, state: WorkQueueRowStateV2, attempts: number, generation: number, receipt: WorkQueueReceiptV2 | null, };

export type WorkQueueWireEventV2 = { timeMs: number, causalRound: number, phase: number, sequence: number, actorId: WorkQueueId, edgeId: WorkQueueId | null, reply: boolean, command: WorkQueueCommandV2, jobId: WorkQueueId | null, reservationId: WorkQueueId | null, before: WorkQueueWireRowV2 | null, after: WorkQueueWireRowV2 | null, outcome: WorkQueueOutcomeV2, witnesses: Array<WorkQueueWitnessV2>, };

export type WorkQueueWireTimerV2 = { closure: WorkQueueClosureViewV2, dueMs: number, emitted: boolean, };

export type WorkQueueWireNodeV2 = { actorId: WorkQueueId, role: WorkQueueActorRoleV2, readyJobs: Array<WorkQueueId>, capacityJobs: Array<WorkQueueId>, rows: Array<WorkQueueWireRowV2>, directReceipts: Array<WorkQueueReceiptV2>, retained: Array<WorkQueueClosureViewV2>, timers: Array<WorkQueueWireTimerV2>, pausedUntilMs: number | null, };

export type WorkQueueWireResultV2 = { modelVersion: WorkQueueModelVersionV2, timeMs: number, cursor: number, stop: WorkQueueStopV2, passed: boolean, processingAttempts: number, completed: Array<WorkQueueId>, deadLetters: Array<WorkQueueId>, witnesses: Array<WorkQueueWitnessV2>, nodes: Array<WorkQueueWireNodeV2>, trace: Array<WorkQueueWireEventV2>, };

export type WorkQueueViewV2 = { inputHash: string, result: WorkQueueWireResultV2, };

export type WorkQueueAnyView = WorkQueueView | WorkQueueViewV2;
