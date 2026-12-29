import { num } from "./format";

/**
 * Failure detection on a time line. A client sends requests through a router (or a cache) to
 * a primary target. At the fault the primary stops. Until the router learns it (failed
 * health checks, an answer that clients keep for its time to live), requests in that window
 * fail. Then they go to a backup, or a cache answers with a stale copy. The ruler along the
 * front edge has one cell per time step: each cell shows what the requests in it got.
 */

/** What the requests in one ruler cell got: served, all failed, some failed, served stale. */
export type CellTone = "" | "hot" | "part" | "stale";

export interface DetectMode {
  /** Seconds between two health checks (0: no checks on the ruler). */
  check: number;
  /** Seconds from the fault to the switch (or to the end of the outage, for a cache). */
  window: number;
  /** What the window shows: all requests fail, a share fails, or the cache answers stale. */
  tone: Exclude<CellTone, "">;
  /** Share of the requests in the window that fail. */
  share: number;
  /** A cache is on the path (cache sets only). */
  cache: boolean;
  /** Cache entries out of ENTRIES during the window: expired with no answer, or stale. */
  entries?: { hot?: number; stale?: number };
}

export interface DetectSet {
  /** The package of the primary and of the backup. */
  target: "outside" | "server" | "store";
  /** "switch": a router moves requests to a backup. "cache": a cache answers, no backup. */
  plan: "switch" | "cache";
  cells: number;
  /** Seconds per cell, and the clock at the first cell. */
  step: number;
  t0: number;
  /** The cell where the primary stops, and the cell where it is back (`cells`: never). */
  fault: number;
  back: number;
  /** The cell the still frame shows: the parts during the fault. */
  still: number;
  /** A limit in seconds after the fault, drawn as a tick on the ruler. */
  limit?: number;
  modes: readonly [DetectMode, DetectMode];
  /** Readout values of a mode. `word(name)` is a set word, such as the mode name. */
  values(mode: number, locale: string, word: (name: string) => string): Record<string, string>;
}

/** Failed health checks in a row before the router drops a target. */
export const FAILED_CHECKS = 3;
/** Cache entries on the cache top. */
export const ENTRIES = 10;

const modeWord = (mode: number, word: (name: string) => string) => word(`m${mode}`);

/** A share as a percent: whole numbers, one decimal for a half or above 99. */
export function availability(share: number, locale: string): string {
  const value = Math.round(share * 1000) / 10;
  const half = Math.abs(value * 2 - Math.round(value * 2)) < 1e-9;
  const digits = Number.isInteger(value) || (!half && value < 99) ? 0 : 1;
  return `${num(digits ? value : Math.round(value), locale, digits)}%`;
}

/** Availability over the ruler: the share of requests that did not fail. */
export function runAvailability(set: DetectSet, mode: number): number {
  const m = set.modes[mode] ?? set.modes[1];
  if (m.tone === "stale") return 1;
  const run = set.cells * set.step;
  return 1 - (m.share * m.window) / run;
}

const health = (check: number): DetectMode => ({
  check,
  window: check * FAILED_CHECKS,
  tone: "hot",
  share: 1,
  cache: false,
});
const standby = (ttl: number): DetectMode => ({
  check: 10,
  window: FAILED_CHECKS * 10 + ttl,
  tone: "hot",
  share: 1,
  cache: false,
});

export const DETECT_SETS: Readonly<Record<string, DetectSet>> = {
  "health-check-failover": {
    target: "outside",
    plan: "switch",
    // 0:25 to 1:05, one cell a second. The provider stops at 0:30 for 60 s.
    cells: 40,
    step: 1,
    t0: 25,
    fault: 5,
    back: 40,
    still: 39,
    modes: [health(5), health(1)],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      checks: num(FAILED_CHECKS, locale),
      window: num(DETECT_SETS["health-check-failover"]?.modes[mode]?.window ?? 0, locale),
    }),
  },
  "warm-standby-region": {
    target: "server",
    plan: "switch",
    // 4:20 to 11:00, one cell each 10 s. The region is lost at 5:00 for good.
    cells: 40,
    step: 10,
    t0: 260,
    fault: 4,
    back: 40,
    still: 39,
    limit: 300,
    modes: [standby(300), standby(60)],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      move: num(DETECT_SETS["warm-standby-region"]?.modes[mode]?.window ?? 0, locale),
      limit: num(300, locale),
    }),
  },
  "anycast-failover": {
    target: "server",
    plan: "switch",
    // The whole run: 0:00 to 1:20, one cell each 2 s. Edge A stops at 0:10.
    cells: 40,
    step: 2,
    t0: 0,
    fault: 5,
    back: 40,
    still: 39,
    modes: [
      // About half of the clients keep the old answer for its 60 s lifetime.
      { check: 0, window: 60, tone: "part", share: 0.5, cache: false },
      // Routers drop the withdrawn route in seconds.
      { check: 0, window: 0, tone: "part", share: 0.5, cache: false },
    ],
    values: (mode, locale, word) => {
      const set = DETECT_SETS["anycast-failover"] as DetectSet;
      return {
        mode: modeWord(mode, word),
        at: clock(set.t0 + set.fault * set.step, locale),
        avail: availability(runAvailability(set, mode), locale),
      };
    },
  },
  "serve-stale": {
    target: "store",
    plan: "cache",
    // 0:15 to 0:55, one cell a second. The source is down from 0:30 to 0:40.
    cells: 40,
    step: 1,
    t0: 15,
    fault: 15,
    back: 25,
    still: 24,
    modes: [
      // Entries live 10 s; in the mini board about 4 reads in 10 fail in the outage.
      { check: 0, window: 10, tone: "part", share: 0.4, cache: true, entries: { hot: 4 } },
      { check: 0, window: 10, tone: "stale", share: 0, cache: true, entries: { stale: 4 } },
    ],
    values: (mode, locale, word) => ({
      mode: modeWord(mode, word),
      fail: num(Math.round((DETECT_SETS["serve-stale"]?.modes[mode]?.share ?? 0) * 10), locale),
      // The oldest answer: the entry lifetime, plus the stale window when there is one.
      age: num(10 + (mode === 1 ? 15 : 0), locale),
      limit: num(30, locale),
    }),
  },
  "graceful-degradation": {
    target: "server",
    plan: "cache",
    // 0:00 to 3:00, one cell each 5 s. The service is down from 0:30 to 2:30.
    cells: 36,
    step: 5,
    t0: 0,
    fault: 6,
    back: 30,
    still: 29,
    modes: [
      { check: 0, window: 120, tone: "hot", share: 1, cache: false },
      { check: 0, window: 120, tone: "stale", share: 0, cache: true, entries: { stale: 10 } },
    ],
    values: (mode, locale, word) => {
      const set = DETECT_SETS["graceful-degradation"] as DetectSet;
      return {
        mode: modeWord(mode, word),
        // With the fallback, the mini board run keeps 99.9% (its refreshes still fail).
        avail: availability(mode === 1 ? 0.999 : runAvailability(set, 0), locale),
        // The oldest list: refreshed up to 30 s before the crash, served for its 2 minutes.
        age: num(mode === 1 ? (30 + 120) / 60 : 0, locale, mode === 1 ? 1 : 0),
        limit: num(3, locale),
      };
    },
  },
};

export const DETECT_DEFAULT = "health-check-failover";

/** "0:10", "5:00". */
export function clock(seconds: number, locale: string): string {
  const m = Math.floor(seconds / 60);
  return `${num(m, locale)}:${String(Math.round(seconds - m * 60)).padStart(2, "0")}`;
}

/** The cell after the window: where the router switches (or the cache stops). */
export function windowEnd(set: DetectSet, mode: number): number {
  const m = set.modes[mode] ?? set.modes[1];
  return Math.min(set.back, set.fault + Math.round(m.window / set.step));
}

/** The tone of ruler cell i in a mode. */
export function cellTone(set: DetectSet, mode: number, i: number): CellTone {
  const m = set.modes[mode] ?? set.modes[1];
  return i >= set.fault && i < windowEnd(set, mode) ? m.tone : "";
}

/**
 * The check pad over cell i: none (a bare pad), a check, or one of the failed checks that
 * drop the target.
 */
export function checkAt(set: DetectSet, mode: number, i: number): "" | "check" | "failed" {
  const m = set.modes[mode] ?? set.modes[1];
  if (!m.check || (set.t0 + i * set.step) % m.check !== 0) return "";
  const last = set.fault + (FAILED_CHECKS * m.check) / set.step;
  return i > set.fault && i <= last ? "failed" : "check";
}

/** Some mode of the set draws check pads. */
export function hasChecks(set: DetectSet): boolean {
  return set.modes.some((m) => m.check > 0);
}

export interface Posture {
  /** The primary has stopped. */
  down: boolean;
  /** Where the router sends requests. */
  route: "primary" | "backup" | "split";
  /** The tone of each cache entry: fresh, stale, or expired with no answer. */
  entries: ("on" | "stale" | "hot")[];
}

/** The parts at cell i: the primary, the route, and the cache entries. */
export function postureAt(set: DetectSet, mode: number, i: number): Posture {
  const m = set.modes[mode] ?? set.modes[1];
  const down = i >= set.fault && i < set.back;
  const inWindow = i >= set.fault && i < windowEnd(set, mode);
  let route: Posture["route"] = "primary";
  if (set.plan === "switch" && down)
    route = !inWindow ? "backup" : m.tone === "part" ? "split" : "primary";
  const hot = inWindow ? (m.entries?.hot ?? 0) : 0;
  const stale = inWindow ? (m.entries?.stale ?? 0) : 0;
  const entries = Array.from({ length: ENTRIES }, (_, k) => {
    const rank = (k * 3) % ENTRIES;
    if (rank < hot) return "hot" as const;
    if (rank < hot + stale) return "stale" as const;
    return "on" as const;
  });
  return { down, route, entries };
}

/** World layout: entry, router (or cache), primary and backup, the ruler at the front. */
export const DETECT_LAYOUT = {
  board: { w: 236, d: 122 },
  entry: { x: 6, y: 40, w: 26, d: 16 },
  router: { x: 56, y: 34, w: 32, d: 28 },
  primary: { x: 150, y: 8, w: 46, d: 32 },
  backup: { x: 150, y: 58, w: 46, d: 32 },
  /** The primary of a cache set sits on the main row. */
  source: { x: 150, y: 32, w: 46, d: 32 },
  req: 45,
  resp: 51,
  /** Router legs toward the primary and the backup (request, answer). */
  up: [37, 43] as const,
  down: [53, 59] as const,
  bend: 104,
  ruler: { x: 16, w: 204, y: 100, d: 8, pads: 93 },
} as const;

type Pt = [number, number];

/** Mark lanes in plan points. A switch set has lanes up to the primary and down to the backup. */
export function detectLanes(set: DetectSet) {
  const L = DETECT_LAYOUT;
  const x0 = L.entry.x + L.entry.w + 3.2;
  const xr = L.router.x - 3.2;
  const xo = L.router.x + L.router.w + 3.2;
  const xt = L.primary.x - 3.2;
  const route = (a: number, b: number): Pt[] => {
    const dy = b - a;
    if (Math.abs(dy) < 0.01)
      return [
        [xo, a],
        [xt, b],
      ];
    return [
      [xo, a],
      [L.bend, a],
      [L.bend + Math.abs(dy), b],
      [xt, b],
    ];
  };
  const back = (points: Pt[]): Pt[] => [...points].reverse();
  const legs =
    set.plan === "switch"
      ? {
          up: route(L.up[0], L.primary.y + L.primary.d / 2 - 3),
          upBack: back(route(L.up[1], L.primary.y + L.primary.d / 2 + 3)),
          down: route(L.down[0], L.backup.y + L.backup.d / 2 - 3),
          downBack: back(route(L.down[1], L.backup.y + L.backup.d / 2 + 3)),
        }
      : {
          up: route(L.req, L.req),
          upBack: back(route(L.resp, L.resp)),
          down: [] as Pt[],
          downBack: [] as Pt[],
        };
  return {
    in: [
      [x0, L.req],
      [xr, L.req],
    ] as Pt[],
    out: [
      [xr, L.resp],
      [x0, L.resp],
    ] as Pt[],
    ...legs,
  };
}

/** Plan box of ruler cell i. */
export function rulerCell(set: DetectSet, i: number) {
  const { ruler } = DETECT_LAYOUT;
  const pitch = ruler.w / set.cells;
  return { x: ruler.x + i * pitch + 0.4, y: ruler.y, w: pitch - 0.8, d: ruler.d };
}

/** Readout values of a set in a mode. */
export function detectValues(
  id: string,
  mode: number,
  locale: string,
  word: (name: string) => string,
): Record<string, string> {
  const set = DETECT_SETS[id] ?? (DETECT_SETS[DETECT_DEFAULT] as DetectSet);
  return set.values(mode, locale, word);
}
