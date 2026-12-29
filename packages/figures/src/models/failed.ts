/**
 * The failed part of a test report: which shape to draw and how full it was, from the first
 * post-mortem step of the run. Pure data, so the build and the live code agree.
 */
export type FailedShape = "server" | "store" | "link";
export type FailedState = "overload" | "full" | "down" | "cut";

export interface FailedData {
  shape: FailedShape;
  state: FailedState;
  /** Measured value over the limit: 1.4 is 140 percent of capacity. */
  load: number;
  /** The time of the failure, already formatted ("0:47"). */
  at: string;
}

/** Part families that store data: they fail as a store (a stack of platters). */
const STORES = ["db.", "cache.", "store.", "log.", "queue.", "search."];
/** Metrics of a store that fills up. */
const FILLS = new Set([
  "disk",
  "memory",
  "iops",
  "diskBandwidth",
  "compaction",
  "restore",
  "readWork",
]);

/**
 * The figure for one post-mortem step. A step on a connection is a link; a failure event
 * cracks the part; a store that runs out of room fills; everything else overloads.
 */
export function failedData(
  step: {
    partId: string | null;
    connectionId: string | null;
    metric: string;
    value: number;
    threshold: number;
  },
  partType: string | null,
  at: string,
): FailedData {
  const ratio =
    step.threshold > 0 && Number.isFinite(step.value / step.threshold)
      ? step.value / step.threshold
      : step.metric === "cpu"
        ? step.value
        : 1;
  const load = Math.max(0, Math.min(9.99, ratio));
  const store = Boolean(partType && STORES.some((prefix) => partType.startsWith(prefix)));
  if (step.metric === "cut") return { shape: "link", state: "cut", load: 0, at };
  if (step.metric === "bandwidth" || (step.connectionId && !step.partId))
    return { shape: "link", state: "overload", load: Math.max(1, load), at };
  if (step.metric === "failure")
    return { shape: store ? "store" : "server", state: "down", load: 0, at };
  if (FILLS.has(step.metric)) return { shape: "store", state: "full", load: Math.max(1, load), at };
  return { shape: store ? "store" : "server", state: "overload", load: Math.max(1, load), at };
}

/** A post-mortem step as the report passes it: the cause, the part type, the time. */
export interface FailedInput {
  step: Parameters<typeof failedData>[0];
  partType: string | null;
  at: string;
}

/** The figure data from a report input, from ready data (tests, the harness) or the default. */
export function resolveFailed(input: unknown): FailedData {
  if (input && typeof input === "object") {
    if ("shape" in input) return input as FailedData;
    if ("step" in input) {
      const raw = input as FailedInput;
      return failedData(raw.step, raw.partType, raw.at);
    }
  }
  return FAILED_DEFAULT;
}

/** Queue segments lit for a load (8 at capacity and above). */
export function failedSegments(data: FailedData): number {
  if (data.state === "down" || data.state === "cut") return 0;
  return Math.max(0, Math.min(8, Math.round(8 * data.load)));
}

/** The readout word for a state: `{load}` and `{at}` fill it. */
export function failedWord(data: FailedData): string {
  if (data.state === "down") return "down";
  if (data.state === "cut") return "cut";
  if (data.state === "full") return "full";
  return data.shape === "link" ? "link" : "overload";
}

/** The figure a report shows when it has no data: an overloaded server. */
export const FAILED_DEFAULT: FailedData = {
  shape: "server",
  state: "overload",
  load: 1.4,
  at: "0:47",
};

/** World layout. */
export const FAILED = {
  board: { w: 150, d: 76 },
  entryY: 38,
  server: { x: 66, y: 18, w: 46, d: 40 },
  store: { cx: 92, cy: 38, r: 22, disc: 5.2, gap: 1.6 },
  left: { x: 12, y: 24, w: 26, d: 28 },
  right: { x: 112, y: 24, w: 26, d: 28 },
  pipe: { x0: 40, x1: 110, y: 38, d: 9, z: 4, h: 6 },
} as const;
