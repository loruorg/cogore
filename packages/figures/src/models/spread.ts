import { num, percent } from "./format";

/**
 * How work spreads over places that each have a limit: shards, cache owners, backends, cells
 * (layout "bins"), or the rows of one database (layout "rows"). Each set has modes; a mode
 * gives the load of each place. A place over its limit heats and its queue grows.
 */
export interface SpreadMode {
  /** Load of each place, in the set's unit per second. */
  loads: readonly number[];
  /** Share of the requests that a local copy answers before the router sends them on. */
  local?: number;
  /** Places that are down: their requests fail. */
  down?: readonly number[];
}

export interface SpreadSet {
  layout: "bins" | "rows";
  /** What a place is drawn as. */
  place: "db" | "cache" | "server" | "cell";
  /** What each place can serve, per second. */
  capacity: number;
  /** Places that serve a different amount (a slower backend). */
  capacities?: readonly number[];
  modes: readonly SpreadMode[];
  values(mode: number, locale: string, word: (name: string) => string): Record<string, string>;
}

/** Row cells on the database top (layout "rows"). */
export const ROWS = 64;

const even = (total: number, count: number) => Array.from({ length: count }, () => total / count);
const oneRow = (total: number) => [total, ...Array.from({ length: ROWS - 1 }, () => 0)];
const word = (mode: number, w: (name: string) => string) => w(`m${mode}`);
const top = (set: SpreadSet | undefined, mode: number) =>
  Math.max(0, ...(set?.modes[mode]?.loads ?? [0]));

export const SPREAD_SETS: Readonly<Record<string, SpreadSet>> = {
  "shard-key-choice": {
    layout: "bins",
    place: "db",
    capacity: 10_000,
    modes: [
      { loads: [12_000, 3_000, 3_000] },
      { loads: [18_000, 0, 0] },
      { loads: even(18_000, 3) },
    ],
    values: (mode, locale, w) => ({
      mode: word(mode, w),
      top: num(top(SPREAD_SETS["shard-key-choice"], mode), locale),
    }),
  },
  "hot-key-copies": {
    layout: "bins",
    place: "cache",
    capacity: 100_000,
    // 200,000 reads/s; one key gets 90 percent. Its owner serves them all, or local copies do.
    modes: [
      { loads: [185_000, 5_000, 5_000, 5_000] },
      { loads: [5_000, 5_000, 5_000, 5_000], local: 0.9 },
    ],
    values: (mode, locale, w) => ({
      mode: word(mode, w),
      top: num(top(SPREAD_SETS["hot-key-copies"], mode), locale),
    }),
  },
  "least-connections": {
    layout: "bins",
    place: "server",
    // Two backends of 2 vCPU: 1 ms of CPU per request on one (2,000/s), 50 ms on the other (40/s).
    capacity: 2000,
    capacities: [2000, 40],
    modes: [{ loads: [150, 150] }, { loads: [294, 6] }],
    values: (mode, locale, w) => {
      const slow = SPREAD_SETS["least-connections"]?.modes[mode]?.loads[1] ?? 0;
      return {
        mode: word(mode, w),
        slow: num(slow, locale),
        cpu: percent((slow * 0.05) / 2, locale),
      };
    },
  },
  "cell-architecture": {
    layout: "bins",
    place: "cell",
    capacity: 10_000,
    modes: [
      { loads: [8_000, 0, 0, 0], down: [0] },
      { loads: even(8_000, 4), down: [0] },
    ],
    values: (mode, locale, w) => ({
      mode: word(mode, w),
      ok: percent(mode === 0 ? 0 : 0.75, locale),
    }),
  },
  "sharded-counter": {
    layout: "rows",
    place: "db",
    capacity: 2500,
    modes: [{ loads: oneRow(3000) }, { loads: even(3000, ROWS) }],
    values: (mode, locale, w) => {
      const busiest = top(SPREAD_SETS["sharded-counter"], mode);
      return {
        mode: word(mode, w),
        top: num(Math.round(busiest), locale),
        wait: num(Math.max(0, busiest - 2500), locale),
      };
    },
  },
  "coin-or-account-model": {
    layout: "rows",
    place: "db",
    capacity: 2500,
    modes: [{ loads: oneRow(4000) }, { loads: even(4000, ROWS) }],
    values: (mode, locale, w) => ({
      mode: word(mode, w),
      wait: num(Math.max(0, top(SPREAD_SETS["coin-or-account-model"], mode) - 2500), locale),
    }),
  },
};

export const SPREAD_DEFAULT = "shard-key-choice";

/** Use of place i: its load over its capacity (1 is full). */
export function use(set: SpreadSet, load: number, i = 0): number {
  return load / (set.capacities?.[i] ?? set.capacity);
}

/** Queue segments lit on a place: none under its limit, more the further over it goes. */
export function queueLit(useShare: number, segments = 8): number {
  if (useShare <= 1) return 0;
  return Math.min(segments, Math.ceil((useShare - 1) * segments * 1.5));
}

/** World layout. Places stand in a column on the right; rows sit on one large package. */
export const SPREAD_LAYOUT = {
  board: { w: 236, d: 132 },
  entry: { x: 6, y: 58, w: 26, d: 16 },
  router: { x: 56, y: 50, w: 30, d: 32 },
  lane: 66,
  /** Places: x, width, depth; rows of the column are spread over the board depth. */
  place: { x: 160, w: 44, d: 22 },
  db: { x: 132, y: 22, w: 88, d: 88 },
} as const;

/** The y center of place i of n in the column. */
export function placeY(i: number, n: number): number {
  const { board } = SPREAD_LAYOUT;
  const pitch = Math.min(30, (board.d - 24) / n);
  const first = board.d / 2 - (pitch * (n - 1)) / 2;
  return first + i * pitch;
}

/** The plan route from the router to place i: out of its +x side, 45 degrees, on to the place. */
export function placeRoute(i: number, n: number): [number, number][] {
  const { router, place } = SPREAD_LAYOUT;
  const y = placeY(i, n);
  const x0 = router.x + router.w + 3.2;
  const x1 = place.x - 3.2;
  const leg = Math.abs(y - SPREAD_LAYOUT.lane);
  const bend = x0 + (x1 - x0 - leg) / 2;
  if (leg < 0.01)
    return [
      [x0, y],
      [x1, y],
    ];
  return [
    [x0, SPREAD_LAYOUT.lane],
    [bend, SPREAD_LAYOUT.lane],
    [bend + leg, y],
    [x1, y],
  ];
}
