import { num, percent } from "./format";

/**
 * Shared slots. Callers (replica packages with pads for what they ask) reach a target with a
 * bank of slots, through a pooler or straight on. A pad is gold when its share is served,
 * hot when it is refused or waits. A slot is gold for checkout work or a warm sandbox, copper
 * for batch work or a run, hot while a sandbox boots.
 */
export type SlotTone = "" | "on" | "hot" | "run";

export interface PoolMode {
  /** The part on the middle footprint is on the board: the pooler, or the batch pool. */
  middle: boolean;
  /** Pads of each caller. */
  callers: SlotTone[][];
  /** The slot bank of the target. */
  slots: SlotTone[];
  /** The slot bank of the batch pool. */
  extra: SlotTone[];
}

export interface PoolSet {
  shape: "replicas" | "split" | "sandbox";
  modes: readonly [PoolMode, PoolMode];
  values(mode: number, locale: string, word: (name: string) => string): Record<string, string>;
}

const modeWord = (mode: number, word: (name: string) => string) => word(`m${mode}`);
const fillOf = <T>(count: number, value: (i: number) => T): T[] =>
  Array.from({ length: count }, (_, i) => value(i));

/** Connection pooling: 12 replicas with 20 connections each, a limit of 200, a pooler of 80. */
export const CONNS = { replicas: 12, each: 20, limit: 200, pooler: 80, perPad: 5 } as const;

/** Connections the database holds, and the ones it refuses. */
export function connections(pooler: boolean) {
  const asked = pooler ? CONNS.pooler : CONNS.replicas * CONNS.each;
  const open = Math.min(asked, CONNS.limit);
  return { asked, open, refused: asked - open };
}

const replicaModes = (pooler: boolean): PoolMode => {
  const { open, refused } = connections(pooler);
  const pads = CONNS.each / CONNS.perPad;
  const refusedPads = refused / CONNS.perPad;
  const total = CONNS.replicas * pads;
  return {
    middle: pooler,
    callers: fillOf(CONNS.replicas, (r) =>
      fillOf(pads, (p) => (r * pads + p >= total - refusedPads ? "hot" : "on")),
    ),
    slots: fillOf(CONNS.limit / CONNS.perPad, (i) => (i < open / CONNS.perPad ? "on" : "")),
    extra: [],
  };
};

/** Bulkheads: checkout 600 requests/s; batch rises from 600 to 2,400 requests/s. */
export const BULK = { checkout: 600, batch: 2400, perPad: 300, slots: 20, own: 10 } as const;

/** The share of the shared workers that batch holds. */
export function batchShare(shared: boolean): number {
  return shared ? BULK.batch / (BULK.batch + BULK.checkout) : 0;
}

const bulkMode = (shared: boolean): PoolMode => {
  const batchSlots = Math.round(BULK.slots * batchShare(shared));
  const checkoutSlots = Math.round((BULK.slots * BULK.checkout) / (BULK.batch + BULK.checkout));
  return {
    middle: !shared,
    callers: [
      fillOf(BULK.checkout / BULK.perPad, () => (shared ? "hot" : "on")),
      fillOf(BULK.batch / BULK.perPad, () => "run"),
    ],
    slots: fillOf(BULK.slots, (i) =>
      i < checkoutSlots ? "on" : i < checkoutSlots + batchSlots ? "run" : "",
    ),
    extra: fillOf(BULK.own, () => (shared ? "" : "run")),
  };
};

/** Sandboxes: a cold sandbox needs about 300 ms to boot; a warm pool keeps 2 booted. */
export const SANDBOX = { slots: 6, boot: 300, warm: 2 } as const;

const sandboxMode = (warm: number): PoolMode => ({
  middle: false,
  // The first run of a burst waits for a boot, or starts at once.
  callers: [[warm ? "on" : "hot"]],
  slots: fillOf(SANDBOX.slots, (i) => (warm ? (i < warm ? "on" : "") : i === 0 ? "hot" : "")),
  extra: [],
});

export const POOL_SETS: Readonly<Record<string, PoolSet>> = {
  "connection-pooling": {
    shape: "replicas",
    modes: [replicaModes(false), replicaModes(true)],
    values: (mode, locale, word) => {
      const c = connections(mode === 1);
      return {
        mode: modeWord(mode, word),
        asked: num(c.asked, locale),
        open: num(c.open, locale),
        limit: num(CONNS.limit, locale),
        refused: num(c.refused, locale),
      };
    },
  },
  bulkheads: {
    shape: "split",
    modes: [bulkMode(true), bulkMode(false)],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      batch: num(BULK.batch, locale),
      taken: percent(batchShare(mode === 0), locale),
    }),
  },
  "sandboxed-code-execution": {
    shape: "sandbox",
    modes: [sandboxMode(0), sandboxMode(SANDBOX.warm)],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      boot: num(mode === 0 ? SANDBOX.boot : 0, locale),
      warm: num(mode === 0 ? 0 : SANDBOX.warm, locale),
    }),
  },
};

export const POOL_DEFAULT = "connection-pooling";

type Pt = [number, number];

const octi = (a: Pt, b: Pt, bend: number): Pt[] => {
  const dy = b[1] - a[1];
  if (Math.abs(dy) < 0.01) return [a, b];
  const knee = Math.min(bend, b[0] - Math.abs(dy));
  return [a, [knee, a[1]], [knee + Math.abs(dy), b[1]], b];
};

/** World layouts, one per shape. */
export const POOL_LAYOUT = {
  replicas: {
    board: { w: 236, d: 120 },
    replica: { w: 18, d: 12, cols: 4, x0: 18, dx: 24, y0: 12, dy: 30 },
    pooler: { x: 128, y: 48, w: 24, d: 28 },
    target: { x: 176, y: 24, w: 50, d: 76, cols: 5, rows: 8 },
    legs: [54, 62, 70],
    bend: 110,
  },
  split: {
    board: { w: 236, d: 110 },
    checkout: { x: 10, y: 18, w: 26, d: 20 },
    batch: { x: 10, y: 64, w: 26, d: 26 },
    target: { x: 170, y: 14, w: 52, d: 40, cols: 5, rows: 4 },
    own: { x: 170, y: 66, w: 52, d: 22, cols: 5, rows: 2 },
    junction: 110,
  },
  sandbox: {
    board: { w: 236, d: 100 },
    caller: { x: 10, y: 36, w: 26, d: 22 },
    target: { x: 150, y: 14, w: 70, d: 66, cols: 3, rows: 2 },
    req: 44,
    resp: 50,
  },
} as const;

/** The box of replica r (four columns, three rows). */
export function replicaBox(r: number) {
  const { replica } = POOL_LAYOUT.replicas;
  const c = r % replica.cols;
  const row = Math.floor(r / replica.cols);
  return {
    x: replica.x0 + c * replica.dx,
    y: replica.y0 + row * replica.dy,
    w: replica.w,
    d: replica.d,
  };
}

/**
 * Routes of a set in plan points. Replicas: a stub from each replica to its row bus, the bus
 * to the pooler legs, and on to the database. Split: checkout to the shared pool; batch to
 * a junction, then to the shared pool or to its own pool. Sandbox: the run lane and back.
 */
export function poolRoutes(set: PoolSet) {
  if (set.shape === "replicas") {
    const L = POOL_LAYOUT.replicas;
    const rows = Math.ceil(CONNS.replicas / L.replica.cols);
    const buses = Array.from({ length: rows }, (_, row) => {
      const y = L.replica.y0 + row * L.replica.dy + L.replica.d + 8;
      const first = L.replica.x0 + L.replica.w / 2;
      return octi([first, y], [L.pooler.x - 3.2, L.legs[row] ?? 60], L.bend);
    });
    const stubs = Array.from({ length: CONNS.replicas }, (_, r) => {
      const box = replicaBox(r);
      const cx = box.x + box.w / 2;
      return [
        [cx, box.y + box.d + 3.2],
        [cx, box.y + box.d + 8],
      ] as Pt[];
    });
    const links = L.legs.map(
      (y) =>
        [
          [L.pooler.x + L.pooler.w + 3.2, y],
          [L.target.x - 3.2, y],
        ] as Pt[],
    );
    /** A connection from replica r: its stub, its bus to the pooler, and on to the target. */
    const path = (r: number, through: boolean): Pt[] => {
      const row = Math.floor(r / L.replica.cols);
      const stub = stubs[r] as Pt[];
      const bus = (buses[row] as Pt[]).filter((p) => p[0] > (stub[0] as Pt)[0] + 0.01);
      const end = bus[bus.length - 1] as Pt;
      return [...stub, ...bus, ...(through ? [[L.target.x - 3.2, end[1]] as Pt] : [])];
    };
    return { kind: "replicas" as const, buses, stubs, links, path };
  }
  if (set.shape === "split") {
    const L = POOL_LAYOUT.split;
    const cy = L.checkout.y + L.checkout.d / 2;
    const by = L.batch.y + L.batch.d / 2;
    const ty = L.target.y + L.target.d / 2;
    const x0 = L.checkout.x + L.checkout.w + 3.2;
    const xt = L.target.x - 3.2;
    return {
      kind: "split" as const,
      checkout: [
        [x0, cy],
        [xt, cy],
      ] as Pt[],
      common: [
        [x0, by],
        [L.junction, by],
      ] as Pt[],
      shared: octi([L.junction, by], [xt, ty + 6], L.junction + 6),
      own: [
        [L.junction, by],
        [L.own.x - 3.2, by],
      ] as Pt[],
    };
  }
  const L = POOL_LAYOUT.sandbox;
  const x0 = L.caller.x + L.caller.w + 3.2;
  const xt = L.target.x - 3.2;
  return {
    kind: "sandbox" as const,
    run: [
      [x0, L.req],
      [xt, L.req],
    ] as Pt[],
    answer: [
      [xt, L.resp],
      [x0, L.resp],
    ] as Pt[],
  };
}

/** Readout values of a set in a mode. */
export function poolValues(
  id: string,
  mode: number,
  locale: string,
  word: (name: string) => string,
): Record<string, string> {
  const set = POOL_SETS[id] ?? (POOL_SETS[POOL_DEFAULT] as PoolSet);
  return set.values(mode, locale, word);
}
