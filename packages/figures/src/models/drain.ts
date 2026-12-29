import { num, span } from "./format";

/**
 * A queue with a backlog: a producer, a queue with job cells (the head on the right),
 * workers, a done store, and for some sets a side queue for jobs that always fail. A ruler
 * along the front edge records the run: drain time against a deadline, the wait at each
 * place in the queue, the tries at the head, or the run of one job on each worker.
 */

/** Job cells on the queue top, done cells on the store, cells on the side queue. */
export const QUEUE = 20;
export const DONE = 20;
export const SIDE = 4;

export type JobTone = "" | "on" | "hot" | "bad" | "lease";
export type RulerTone = "" | "on" | "hot";
export type PadTone = "" | "on" | "fail";

/** The parts at one moment. */
export interface DrainFrame {
  /** Queue cells from the head: a job, an old job, a job that always fails, a hidden job. */
  queue: JobTone[];
  done: RulerTone[];
  side: JobTone[];
  /** The job on each worker: none, a job, a job that fails or runs a second time. */
  workers: RulerTone[];
}

export interface DrainMode {
  /** Workers on the board. */
  workers: 1 | 2;
  /** The side queue is on the board. */
  side: boolean;
}

export interface DrainSet {
  /** How jobs move in the live figure. */
  flow: "drain" | "bound" | "poison" | "lease";
  /** Worker places on the board, and the worker package. */
  slots: 1 | 2;
  worker: "server" | "outside";
  ruler: { cells: number; rows: 1 | 2; pads: boolean };
  /** A tick on the ruler, in cells from its start (a deadline or a limit). */
  tick?: number;
  /** The ruler cell the still frame shows (the parts at that moment). */
  still: number;
  modes: readonly [DrainMode, DrainMode];
  /** Ruler tones by row, and pad tones over row 0. */
  rows(mode: number): RulerTone[][];
  pads(mode: number): PadTone[];
  /** The parts at the end of ruler cell `cell`. */
  frame(mode: number, cell: number): DrainFrame;
  values(mode: number, locale: string, word: (name: string) => string): Record<string, string>;
}

const modeWord = (mode: number, word: (name: string) => string) => word(`m${mode}`);
const fillOf = <T>(count: number, value: (i: number) => T): T[] =>
  Array.from({ length: count }, (_, i) => value(i));

/** Backlog drain: 2 million jobs, one consumer drains about 3,077 jobs/s. */
export const BACKLOG = { jobs: 2_000_000, deadline: 600, perConsumer: 3077, step: 25 } as const;

export function drainRate(consumers: number): number {
  return consumers * BACKLOG.perConsumer;
}
export function drainTime(consumers: number): number {
  return BACKLOG.jobs / drainRate(consumers);
}
/** The rate the deadline needs, in whole jobs per second. */
export function neededRate(): number {
  return Math.ceil(BACKLOG.jobs / BACKLOG.deadline);
}

/** Bounded queue: the service finishes 2.3 jobs/s; accepted jobs may wait 60 s. */
export const BOUND = { rate: 2.3, buffers: [10_000, 100], limit: 60, perCell: 10 } as const;

export function longestWait(buffer: number): number {
  return buffer / BOUND.rate;
}

/** Dead-letter queue: 100 jobs, one that always fails. */
export const POISON = { jobs: 100, tries: [100, 3] } as const;

/** Visibility timeout: a 30 s job, a 5 s lease, heartbeats every 3 s. */
export const LEASE = { job: 30, lease: 5, beat: 3 } as const;

const backlogFrame = (mode: number, cell: number): DrainFrame => {
  const consumers = mode + 1;
  const t = (cell + 1) * BACKLOG.step;
  const left = Math.max(0, BACKLOG.jobs - drainRate(consumers) * t);
  const lit = Math.ceil((QUEUE * left) / BACKLOG.jobs - 1e-9);
  const late = t >= BACKLOG.deadline;
  return {
    queue: fillOf(QUEUE, (i) => (i < lit ? (late ? "hot" : "on") : "")),
    done: fillOf(DONE, (i) => (i < DONE - lit ? "on" : "")),
    side: fillOf(SIDE, () => ""),
    workers: fillOf(2, (k) => (k < consumers && left > 0 ? "on" : "")),
  };
};

const boundFrame = (mode: number): DrainFrame => {
  const buffer = BOUND.buffers[mode] ?? BOUND.buffers[1];
  // The share of the buffer that waits less than the limit.
  const fresh = Math.min(1, (BOUND.limit * BOUND.rate) / buffer);
  const on = Math.round(QUEUE * fresh);
  return {
    queue: fillOf(QUEUE, (i) => (i < on ? "on" : "hot")),
    done: fillOf(DONE, () => ""),
    side: fillOf(SIDE, () => ""),
    workers: ["on", ""],
  };
};

const poisonFrame = (mode: number, cell: number): DrainFrame => {
  const limit = POISON.tries[mode] ?? POISON.tries[1];
  const tries = Math.min(limit, cell + 1);
  const moved = cell + 1 > limit;
  // Valid jobs done after the move, out of the ruler cells that are left.
  const cells = DRAIN_SETS["dead-letter-queue"]?.ruler.cells ?? 20;
  const share = moved ? (cell + 1 - limit) / (cells - limit) : 0;
  const waiting = Math.round((QUEUE - 1) * (1 - share));
  return {
    queue: fillOf(QUEUE, (i) => {
      if (!moved) return i === 0 ? "bad" : "on";
      return i < waiting ? "on" : "";
    }),
    done: fillOf(DONE, (i) => (i < Math.round(DONE * share) ? "on" : "")),
    side: fillOf(SIDE, (i) => (moved && i === 0 ? "bad" : "")),
    workers: [!moved && tries <= limit ? "hot" : waiting > 0 ? "on" : "", ""],
  };
};

const leaseFrame = (mode: number, cell: number): DrainFrame => {
  const running = cell < LEASE.job;
  const again = mode === 0 && cell >= LEASE.lease;
  return {
    // The job at the head is hidden while a worker holds it; five more wait behind it.
    queue: fillOf(QUEUE, (i) => (i === 0 ? (running ? "lease" : "") : i < 6 ? "on" : "")),
    done: fillOf(DONE, () => ""),
    side: fillOf(SIDE, () => ""),
    workers: [running ? "on" : "", running && again ? "hot" : ""],
  };
};

export const DRAIN_SETS: Readonly<Record<string, DrainSet>> = {
  "backlog-drain-rate": {
    flow: "drain",
    slots: 2,
    worker: "server",
    // One cell each 25 s: 650 s, the drain time of one consumer.
    ruler: { cells: Math.round(drainTime(1) / BACKLOG.step), rows: 1, pads: false },
    tick: BACKLOG.deadline / BACKLOG.step,
    still: BACKLOG.deadline / BACKLOG.step - 1,
    modes: [
      { workers: 1, side: false },
      { workers: 2, side: false },
    ],
    rows: (mode) => {
      const end = drainTime(mode + 1);
      const cells = Math.round(drainTime(1) / BACKLOG.step);
      return [
        fillOf(cells, (i) => {
          const t = i * BACKLOG.step;
          if (t >= end - 1e-9) return "";
          return t >= BACKLOG.deadline ? "hot" : "on";
        }),
      ];
    },
    pads: () => [],
    frame: backlogFrame,
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      rate: num(drainRate(mode + 1), locale),
      need: num(neededRate(), locale),
      jobs: num(BACKLOG.jobs, locale),
      time: num(Math.round(drainTime(mode + 1)), locale),
      deadline: num(BACKLOG.deadline, locale),
    }),
  },
  "bounded-queue": {
    flow: "bound",
    slots: 1,
    worker: "outside",
    // One cell for each 10 places in the queue, from the head.
    ruler: { cells: 40, rows: 1, pads: false },
    tick: (BOUND.limit * BOUND.rate) / BOUND.perCell,
    still: 39,
    modes: [
      { workers: 1, side: false },
      { workers: 1, side: false },
    ],
    rows: (mode) => {
      const buffer = BOUND.buffers[mode] ?? BOUND.buffers[1];
      return [
        fillOf(40, (i) => {
          if (i * BOUND.perCell >= buffer) return "";
          const wait = longestWait((i + 1) * BOUND.perCell);
          return wait > BOUND.limit ? "hot" : "on";
        }),
      ];
    },
    pads: () => [],
    frame: (mode) => boundFrame(mode),
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      rate: num(BOUND.rate, locale, 1),
      wait: span(longestWait(BOUND.buffers[mode] ?? BOUND.buffers[1]), locale),
    }),
  },
  "dead-letter-queue": {
    flow: "poison",
    slots: 1,
    worker: "server",
    // One cell for each delivery at the head of the queue.
    ruler: { cells: 20, rows: 1, pads: false },
    still: 19,
    modes: [
      { workers: 1, side: false },
      { workers: 1, side: true },
    ],
    rows: (mode) => {
      const limit = POISON.tries[mode] ?? POISON.tries[1];
      return [fillOf(20, (i) => (i < limit ? "hot" : "on"))];
    },
    pads: () => [],
    frame: poisonFrame,
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      tries: num(POISON.tries[mode] ?? POISON.tries[1], locale),
      blocked: num(mode === 0 ? POISON.jobs - 1 : 0, locale),
    }),
  },
  "visibility-timeout": {
    flow: "lease",
    slots: 2,
    worker: "server",
    // One cell a second for the 30 s job: row 0 is worker 1, row 1 is worker 2.
    ruler: { cells: LEASE.job, rows: 2, pads: true },
    still: 20,
    modes: [
      { workers: 2, side: false },
      { workers: 2, side: false },
    ],
    rows: (mode) => [
      fillOf(LEASE.job, () => "on"),
      fillOf(LEASE.job, (i) => (mode === 0 && i >= LEASE.lease ? "hot" : "")),
    ],
    pads: (mode) =>
      fillOf(LEASE.job, (i) => {
        if (mode === 0) return i === 0 ? "on" : i === LEASE.lease ? "fail" : "";
        return i % LEASE.beat === 0 ? "on" : "";
      }),
    frame: leaseFrame,
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      job: num(LEASE.job, locale),
      runs: num(mode === 0 ? 2 : 1, locale),
    }),
  },
};

export const DRAIN_DEFAULT = "backlog-drain-rate";

type Pt = [number, number];

/** World layout. Workers sit on two rows, or one worker on the main row. */
export const DRAIN_LAYOUT = {
  board: { w: 236, d: 128 },
  producer: { x: 8, y: 40, w: 22, d: 20 },
  queue: { x: 44, y: 34, w: 64, d: 32, cols: 10, rows: 2 },
  workers: [
    { x: 144, y: 16, w: 20, d: 22 },
    { x: 144, y: 62, w: 20, d: 22 },
  ],
  single: { x: 144, y: 39, w: 20, d: 22 },
  done: { x: 196, y: 34, w: 34, d: 32 },
  side: { x: 132, y: 81, w: 34, d: 14 },
  /** The queue leg on its front side that leads to the side queue. */
  sideLeg: 96,
  req: 47,
  resp: 53,
  bend: 118,
  ruler: { x: 16, w: 204, y: 101, d: 6, pitch: 8, pads: 97 },
} as const;

const octi = (a: Pt, b: Pt, bend: number): Pt[] => {
  const dy = b[1] - a[1];
  if (Math.abs(dy) < 0.01) return [a, b];
  const knee = Math.min(bend, b[0] - Math.abs(dy));
  return [a, [knee, a[1]], [knee + Math.abs(dy), b[1]], b];
};

/** The worker boxes a set draws. */
export function workerBoxes(set: DrainSet) {
  return set.slots === 1 ? [DRAIN_LAYOUT.single] : [...DRAIN_LAYOUT.workers];
}

/** Lanes in plan points: jobs in, rejects back, to each worker and back, to done, to the side. */
export function drainLanes(set: DrainSet) {
  const L = DRAIN_LAYOUT;
  const xp = L.producer.x + L.producer.w + 3.2;
  const xq = L.queue.x - 3.2;
  const xo = L.queue.x + L.queue.w + 3.2;
  const boxes = workerBoxes(set);
  const rows =
    set.slots === 1
      ? [[L.req, L.resp]]
      : [
          [44, 50],
          [56, 62],
        ];
  const work = boxes.map((box, k) => {
    const cy = box.y + box.d / 2;
    const [a, b] = rows[k] as [number, number];
    const wx = box.x - 3.2;
    const fx = box.x + box.w + 3.2;
    const doneY = set.slots === 1 ? cy : k === 0 ? L.req : L.resp;
    return {
      to: octi([xo, a], [wx, cy - 3], L.bend),
      back: octi([xo, b], [wx, cy + 3], L.bend).reverse(),
      done: octi([fx, cy], [L.done.x - 3.2, doneY], 170),
    };
  });
  const sx = L.sideLeg;
  const sy = L.side.y + L.side.d / 2;
  const top = L.queue.y + L.queue.d + 3.2;
  const knee = sy - 10;
  return {
    in: [
      [xp, L.req],
      [xq, L.req],
    ] as Pt[],
    back: [
      [xq, L.resp],
      [xp, L.resp],
    ] as Pt[],
    work,
    side: [
      [sx, top],
      [sx, knee],
      [sx + 10, sy],
      [L.side.x - 3.2, sy],
    ] as Pt[],
  };
}

/** Plan box of queue cell k (k = 0 is the head, on the right). */
export function queueCell(k: number) {
  const { queue } = DRAIN_LAYOUT;
  const gap = 1.1;
  const x0 = queue.x + 5;
  const y0 = queue.y + 5;
  const cw = (queue.w - 10 - gap * (queue.cols - 1)) / queue.cols;
  const cd = (queue.d - 10 - gap * (queue.rows - 1)) / queue.rows;
  const col = queue.cols - 1 - Math.floor(k / queue.rows);
  const row = k % queue.rows;
  return { x: x0 + col * (cw + gap), y: y0 + row * (cd + gap), w: cw, d: cd };
}

/** Plan box of ruler cell i in a row. */
export function drainRulerCell(set: DrainSet, row: number, i: number) {
  const { ruler } = DRAIN_LAYOUT;
  const pitch = ruler.w / set.ruler.cells;
  return {
    x: ruler.x + i * pitch + 0.4,
    y: ruler.y + row * ruler.pitch,
    w: pitch - 0.8,
    d: ruler.d,
  };
}

/** Readout values of a set in a mode. */
export function drainValues(
  id: string,
  mode: number,
  locale: string,
  word: (name: string) => string,
): Record<string, string> {
  const set = DRAIN_SETS[id] ?? (DRAIN_SETS[DRAIN_DEFAULT] as DrainSet);
  return set.values(mode, locale, word);
}
