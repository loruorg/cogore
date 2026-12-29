import { num, percent } from "./format";

/**
 * Cache sub-concepts on one path: a client, a cache with key cells, and the source (a
 * database, an origin or a GPU). Each set has two modes: the naive design, then the fix.
 * A mode sets the share of requests that stop at the cache, what the key cells hold, whether
 * the cache is on the path at all, and the load on the source.
 */
export interface HitMode {
  /** Share of requests that the cache answers. */
  hit: number;
  /** The cache is on the path; when false it lifts away and requests go straight on. */
  cache: boolean;
  /** Key cells out of CELLS: useful entries, duplicate or wasted entries, not-found entries. */
  cells: { on: number; dup?: number; neg?: number };
  /** Load on the source as a share of what it can serve (its heat, capped at 1). */
  load: number;
  /** A hot key expires now and then: all readers miss at once, or one read goes and the rest wait. */
  expiry?: "storm" | "one";
}

export interface HitSet {
  source: "db" | "origin" | "gpu";
  /** A small edge function in front of the cache (it adds the private part after the cache). */
  fn?: boolean;
  modes: readonly [HitMode, HitMode];
  /** Readout values of a mode. `word(name)` is a set word, such as the mode name. */
  values(mode: number, locale: string, word: (name: string) => string): Record<string, string>;
}

/** Key cells on the cache top. */
export const CELLS = 24;

const per100 = (hit: number, locale: string) => num(Math.round((1 - hit) * 100), locale);
const modeWord = (mode: number, word: (name: string) => string) => word(`m${mode}`);

export const HITPATH_SETS: Readonly<Record<string, HitSet>> = {
  "cache-key-normalization": {
    source: "db",
    modes: [
      { hit: 0.03, cache: true, cells: { on: 2, dup: 22 }, load: 0.97 },
      { hit: 0.9, cache: true, cells: { on: 22 }, load: 0.1 },
    ],
    values: (mode, locale, word) => {
      const hit = HITPATH_SETS["cache-key-normalization"]?.modes[mode]?.hit ?? 0;
      return { mode: modeWord(mode, word), hit: percent(hit, locale), miss: per100(hit, locale) };
    },
  },
  "negative-caching": {
    source: "db",
    modes: [
      { hit: 0.01, cache: true, cells: { on: 3 }, load: 1 },
      { hit: 0.99, cache: true, cells: { on: 3, neg: 21 }, load: 0.02 },
    ],
    values: (mode, locale, word) => {
      const hit = HITPATH_SETS["negative-caching"]?.modes[mode]?.hit ?? 0;
      return { mode: modeWord(mode, word), miss: per100(hit, locale) };
    },
  },
  "scan-resistant-eviction": {
    source: "db",
    modes: [
      { hit: 0.43, cache: true, cells: { on: 10, dup: 14 }, load: 0.57 },
      { hit: 0.9, cache: true, cells: { on: 22, dup: 2 }, load: 0.1 },
    ],
    values: (mode, locale, word) => {
      const hit = HITPATH_SETS["scan-resistant-eviction"]?.modes[mode]?.hit ?? 0;
      return {
        mode: modeWord(mode, word),
        hit: percent(hit, locale),
        db: num(Math.round((1 - hit) * 5000), locale),
      };
    },
  },
  "semantic-cache": {
    source: "gpu",
    modes: [
      { hit: 0.42, cache: true, cells: { on: 3, dup: 21 }, load: 0.97 },
      { hit: 0.66, cache: true, cells: { on: 24 }, load: 0.57 },
    ],
    values: (mode, locale, word) => {
      const hit = HITPATH_SETS["semantic-cache"]?.modes[mode]?.hit ?? 0;
      return {
        mode: modeWord(mode, word),
        hit: percent(hit, locale),
        gpu: num(Math.round(40 * (1 - hit)), locale),
      };
    },
  },
  "when-a-cache-does-not-help": {
    source: "db",
    modes: [
      { hit: 0.01, cache: true, cells: { on: 2 }, load: 0.5 },
      { hit: 0, cache: false, cells: { on: 0 }, load: 0.5 },
    ],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      hop: `${num(mode === 0 ? 40 : 0, locale)} ms`,
    }),
  },
  "shared-and-private-split": {
    source: "origin",
    fn: true,
    modes: [
      { hit: 0, cache: false, cells: { on: 0 }, load: 0.9 },
      { hit: 0.9, cache: true, cells: { on: 22 }, load: 0.1 },
    ],
    values: (mode, locale, word) => {
      const hit = HITPATH_SETS["shared-and-private-split"]?.modes[mode]?.hit ?? 0;
      return { mode: modeWord(mode, word), hit: percent(hit, locale), miss: per100(hit, locale) };
    },
  },
  "edge-offload": {
    source: "origin",
    modes: [
      { hit: 0, cache: false, cells: { on: 0 }, load: 0.9 },
      { hit: 0.9, cache: true, cells: { on: 22 }, load: 0.1 },
    ],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      // 1,000 reads/s of 100 KB for 60 s, less the hits.
      gb: num(6 * (1 - (HITPATH_SETS["edge-offload"]?.modes[mode]?.hit ?? 0)), locale, 1),
    }),
  },
  "prefix-cache": {
    source: "gpu",
    modes: [
      { hit: 0, cache: true, cells: { on: 0 }, load: 1 },
      { hit: 0.9, cache: true, cells: { on: 24 }, load: 0.25 },
    ],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      tokens: num(mode === 0 ? 6000 : 600, locale),
      work: percent(mode === 0 ? 1 : 0.25, locale),
    }),
  },
  "request-coalescing": {
    source: "db",
    modes: [
      { hit: 0.97, cache: true, cells: { on: 24 }, load: 0.05, expiry: "storm" },
      { hit: 0.97, cache: true, cells: { on: 24 }, load: 0.05, expiry: "one" },
    ],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      reads: num(mode === 0 ? 5000 : 1, locale),
    }),
  },
};

export const HITPATH_DEFAULT = "cache-key-normalization";

/** World layout: entry, an optional edge function, the cache, the source. */
export const HITPATH_LAYOUT = {
  board: { w: 236, d: 108 },
  entry: { x: 6, y: 42, w: 26, d: 16 },
  fn: { x: 46, y: 39, w: 18, d: 22 },
  cache: { x: 96, y: 21, w: 46, d: 66, cols: 4, rows: 6 },
  source: { x: 172, y: 29, w: 50, d: 50 },
  req: 47,
  resp: 53,
} as const;

/** Lanes in plan points: requests to the cache input and on to the source; answers back. */
export function hitLanes() {
  const { entry, cache, source, req, resp } = HITPATH_LAYOUT;
  const x0 = entry.x + entry.w + 3.2;
  const xc = cache.x - 3.2;
  const xs = source.x - 3.2;
  return {
    toCache: [
      [x0, req],
      [xc, req],
    ] as [number, number][],
    toSource: [
      [xc, req],
      [xs, req],
    ] as [number, number][],
    fromSource: [
      [xs, resp],
      [xc, resp],
    ] as [number, number][],
    fromCache: [
      [xc, resp],
      [x0, resp],
    ] as [number, number][],
  };
}

/** The tone of key cell i in a mode: cells are spread in a fixed scatter, so tones mix. */
export function cellTone(mode: HitMode, i: number): "on" | "dup" | "neg" | "" {
  const rank = (i * 7) % CELLS;
  const { on, dup = 0, neg = 0 } = mode.cells;
  if (rank < on) return "on";
  if (rank < on + dup) return "dup";
  if (rank < on + dup + neg) return "neg";
  return "";
}

/** Readout values of a set in a mode. */
export function hitValues(
  id: string,
  mode: number,
  locale: string,
  word: (name: string) => string,
): Record<string, string> {
  const set = HITPATH_SETS[id] ?? (HITPATH_SETS[HITPATH_DEFAULT] as HitSet);
  return set.values(mode, locale, word);
}
