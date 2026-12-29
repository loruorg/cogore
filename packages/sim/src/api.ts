import type {
  BoardCheck,
  BoardCheckpoint,
  BoardSnapshot,
  ClassGauge,
  Correctness,
  FrameSnapshot,
  LabKind,
  LabResult,
  LabSpec,
  LevelSpec,
  PartCatalog,
  PartState,
  ParValues,
  PlayerAnswer,
  PriceTable,
  PulseSpawn,
  Event as SimEvent,
  SimOptions,
  SimOutputSummary,
  StreamDensity,
  TargetResult,
  TestReport,
  WorkQueueAnyView,
} from "@cogore/schema";
import type { BinaryFrameMessage, FrameLayout } from "./packet";

export type { BinaryFrameMessage, FrameLayout, FrameSection, FrameView } from "./packet";
export {
  PULSE_BYTES,
  PULSE_DIRECTION_CODES,
  PULSE_FLAGS,
  PULSE_KIND_CODES,
  PULSE_OUTCOME_CODES,
  readFrame,
} from "./packet";

export type { BoardCheck, FrameSnapshot, LabKind, LabResult, SimEvent, TestReport };

export interface RunOptions extends Partial<SimOptions> {
  /** Checked Path controls only. Resources stay with the build. */
  pathSelection?: import("@cogore/schema").PathSelection;
  /** A decimal u64 string. Ranked runs use the level seed without a salt. */
  seed?: string;
  answer?: PlayerAnswer | null;
  checkpoints?: BoardCheckpoint[];
  lab?: LabSpec | null;
  /** Reference metrics from the content pack. The ranked server loads its own copy. */
  par?: ParValues | null;
}

export interface LiveOptions extends RunOptions {
  speed?: number;
}

export type { SimOutputSummary } from "@cogore/schema";

/** This epoch belongs to one worker host; it is not part of the deterministic input hash. */
export interface WorkQueueReply {
  epoch: number;
  view: WorkQueueAnyView;
}

/** Use this API through Comlink inside a dedicated worker. */
export interface SimWorker {
  /** The optional catalog is required only for a work-queue/2 source. */
  load(
    level: LevelSpec,
    priceTable: PriceTable,
    catalogVersion: string,
    catalog?: PartCatalog,
  ): Promise<void>;
  setBoard(board: BoardSnapshot): Promise<BoardCheck>;
  run(opts: RunOptions): Promise<SimOutputSummary>;
  start(opts: LiveOptions): void;
  /** Resolves after the final gauge and paused callbacks release their frame. */
  pause(): Promise<void>;
  /** Options apply when the first step starts a run. */
  step(n: number, options?: RunOptions): void;
  setSpeed(x: number): void;
  inject(ev: SimEvent): void;
  /** Read a completed tick after run() or live steps; this does not move live time. */
  scrubTo(tick: number): Promise<FrameSnapshot>;
  lab(kind: LabKind, input: unknown): Promise<LabResult>;
  queueStart(options: RunOptions): Promise<WorkQueueReply>;
  queueStep(epoch: number, count: number): Promise<WorkQueueReply>;
  queueFinish(epoch: number): Promise<WorkQueueReply>;
  queueScrub(epoch: number, cursor: number): Promise<WorkQueueReply>;
}

/** Legacy text bytes. Parts: cpu, ram, disk, queue (u16), err, state.
 * Links: util, latency in tenths of ms (u16), queue (u16), cut.
 * Use onFrame or FrameSnapshot for the C-12 log gauge and ns display. */
export interface GaugeFrameMessage {
  type: "frame";
  tick: number;
  partCount: number;
  connectionCount: number;
  /** Little-endian frame bytes. Transfer this buffer, do not copy it. */
  gauges: ArrayBuffer;
  classes: ClassGauge[];
  targets: TargetResult[];
  correctness: Correctness;
  costUsdMonth: number;
  pulses: PulseSpawn[];
  densities: StreamDensity[];
}

export type SimWorkerMessage =
  | GaugeFrameMessage
  | { type: "complete"; output: SimOutputSummary }
  | { type: "paused"; tick: number }
  | { type: "error"; code: string; textKey: string };

/** Worker transport. The client gives old app controls a local 4 Hz adapter. */
export type SimWorkerWireMessage =
  | BinaryFrameMessage
  | FrameLayout
  | Exclude<SimWorkerMessage, GaugeFrameMessage>;

export const SIM_KEYFRAME_INTERVAL = 50;
export const SIM_MIN_SPEED = 0.25;
export const SIM_MAX_SPEED = 16;
export const PART_GAUGE_BYTES = 7;
export const CONNECTION_GAUGE_BYTES = 6;
export const PART_STATE_CODES: Readonly<Record<PartState, number>> = {
  ready: 0,
  busy: 1,
  saturated: 2,
  failed: 3,
  starting: 4,
  breakerOpen: 5,
  halfOpen: 6,
};
