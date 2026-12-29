import { latency, num } from "./format";

/**
 * Calls that wait for each other add their times; calls sent together cost the slowest one.
 * A mode is a list of steps; the legs of one step run at the same time, and the steps run one
 * after another. Node -1 is the client, 0 the API (or server), 1 to 6 the services.
 */
export interface Leg {
  from: number;
  to: number;
  /** One-way time, ms. */
  ms: number;
  /** A connection setup leg, not the request. */
  setup?: boolean;
}

export type Step = Leg[];

export interface HopsMode {
  steps: Step[];
  /** Services on the board in this mode (the others lift away). */
  services: number;
}

export interface HopsSet {
  /** Services drawn at most. */
  services: number;
  /** Services call each other in a chain (else the API calls each one). */
  chain: boolean;
  /** Animation seconds for each ms of real time. */
  scale: number;
  modes: readonly HopsMode[];
  values(mode: number, locale: string, word: (name: string) => string): Record<string, string>;
}

/** A round trip between two nodes: one step out, one step back. */
export function trip(from: number, to: number, rtt: number, setup = false): Step[] {
  const half = rtt / 2;
  return [[{ from, to, ms: half, setup }], [{ from: to, to: from, ms: half, setup }]];
}

/** Calls from one node to several at once: all go out, then all come back. */
export function together(from: number, to: readonly number[], rtt: number): Step[] {
  return [
    to.map((node) => ({ from, to: node, ms: rtt / 2 })),
    to.map((node) => ({ from: node, to: from, ms: rtt / 2 })),
  ];
}

/** A call that runs down a chain of nodes and back up. */
export function chain(nodes: readonly number[], rtt: number): Step[] {
  const out: Step[] = [];
  const back: Step[] = [];
  for (let i = 1; i < nodes.length; i++) {
    out.push([{ from: nodes[i - 1] as number, to: nodes[i] as number, ms: rtt / 2 }]);
    back.unshift([{ from: nodes[i] as number, to: nodes[i - 1] as number, ms: rtt / 2 }]);
  }
  return [...out, ...back];
}

/** The client's round trip around the steps in between. */
function around(rtt: number, inner: Step[]): Step[] {
  const [out, back] = trip(-1, 0, rtt);
  return [...(out ? [out] : []), ...inner, ...(back ? [back] : [])];
}

/** Total time of a mode: the slowest leg of each step, step after step. */
export function total(mode: HopsMode): number {
  return mode.steps.reduce((sum, step) => sum + Math.max(0, ...step.map((leg) => leg.ms)), 0);
}

/** Round trips in a mode (two legs make one). */
export function trips(mode: HopsMode): number {
  return mode.steps.length / 2;
}

const range = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, i) => from + i);
const ms = (value: number, locale: string) => latency(value, locale);
const named = (mode: number, word: (name: string) => string) => word(`m${mode}`);
const at = (id: string, mode: number) => {
  const set = HOPS_SETS[id];
  return set?.modes[mode] ?? { steps: [], services: 0 };
};

export const HOPS_SETS: Readonly<Record<string, HopsSet>> = {
  "parallel-fan-out": {
    services: 6,
    chain: false,
    scale: 0.016,
    modes: [
      {
        services: 6,
        steps: around(
          65,
          range(1, 6).flatMap((s) => trip(0, s, 20)),
        ),
      },
      { services: 6, steps: around(65, together(0, range(1, 6), 20)) },
    ],
    values: (mode, locale, word) => ({
      mode: named(mode, word),
      calls: ms(total(at("parallel-fan-out", mode)) - 65, locale),
      total: ms(total(at("parallel-fan-out", mode)), locale),
    }),
  },
  "n-plus-one-queries": {
    services: 1,
    chain: false,
    scale: 0.4,
    modes: [
      { services: 1, steps: Array.from({ length: 51 }, () => trip(0, 1, 0.5)).flat() },
      { services: 1, steps: [...trip(0, 1, 0.5), ...trip(0, 1, 0.5)] },
    ],
    values: (mode, locale, word) => {
      const m = at("n-plus-one-queries", mode);
      return { mode: named(mode, word), calls: num(trips(m), locale), time: ms(total(m), locale) };
    },
  },
  "service-boundary-cost": {
    services: 5,
    chain: true,
    scale: 0.04,
    modes: [
      { services: 0, steps: trip(-1, 0, 10) },
      { services: 5, steps: around(10, chain(range(0, 5), 12)) },
      { services: 1, steps: around(10, chain([0, 1], 12)) },
    ],
    values: (mode, locale, word) => {
      const m = at("service-boundary-cost", mode);
      return { mode: named(mode, word), n: num(m.services, locale), total: ms(total(m), locale) };
    },
  },
  "connection-reuse": {
    services: 0,
    chain: false,
    scale: 0.011,
    modes: [
      {
        services: 0,
        steps: [...trip(-1, 0, 90, true), ...trip(-1, 0, 90, true), ...trip(-1, 0, 90)],
      },
      { services: 0, steps: trip(-1, 0, 90) },
    ],
    values: (mode, locale, word) => {
      const m = at("connection-reuse", mode);
      return { mode: named(mode, word), trips: num(trips(m), locale), total: ms(total(m), locale) };
    },
  },
  "zero-rtt-early-data": {
    services: 0,
    chain: false,
    scale: 0.016,
    modes: [
      { services: 0, steps: [...trip(-1, 0, 90, true), ...trip(-1, 0, 90)] },
      { services: 0, steps: trip(-1, 0, 90) },
    ],
    values: (mode, locale, word) => {
      const m = at("zero-rtt-early-data", mode);
      return { mode: named(mode, word), trips: num(trips(m), locale), total: ms(total(m), locale) };
    },
  },
};

export const HOPS_DEFAULT = "parallel-fan-out";

/** The longest mode of a set, ms: the ruler spans it. */
export function longest(set: HopsSet): number {
  return Math.max(...set.modes.map(total));
}

/** Ruler cells along the front. */
export const RULER = 24;

/** Ruler cells lit for a time: the share of the set's longest mode. */
export function rulerLit(set: HopsSet, ms: number): number {
  return Math.min(RULER, Math.round((ms / longest(set)) * RULER));
}

/** World layout: the client at the left end of a long link, the API, a column of services. */
export const HOPS_LAYOUT = {
  board: { w: 236, d: 140 },
  entry: { x: 6, y: 50, w: 26, d: 16 },
  api: { x: 76, y: 42, w: 30, d: 32 },
  lane: 58,
  service: { x: 168, w: 36, d: 15 },
  ruler: { x: 34, y: 120, w: 176, d: 8 },
} as const;

/** The API box: with no services it is the far server at the end of a long link. */
export function apiBox(set: HopsSet) {
  const { api } = HOPS_LAYOUT;
  return set.services ? api : { ...api, x: 160 };
}

/** The y center of service s (1 to n) of n in the column. */
export function serviceY(s: number, n: number): number {
  const pitch = 19;
  const first = HOPS_LAYOUT.lane - (pitch * (Math.max(1, n) - 1)) / 2;
  return Math.max(12, first) + (s - 1) * pitch;
}

/** Plan points of a leg between two nodes (one way, from `from` to `to`). */
export function legRoute(set: HopsSet, from: number, to: number): [number, number][] {
  const { entry, service, lane } = HOPS_LAYOUT;
  const api = apiBox(set);
  const n = set.services;
  const ax0 = api.x - 3.2;
  const ax1 = api.x + api.w + 3.2;
  const sx0 = service.x - 3.2;
  const sx1 = service.x + service.w + 3.2;
  const pair = (a: number, b: number): [number, number][] => {
    if (a === -1 && b === 0)
      return [
        [entry.x + entry.w + 3.2, lane],
        [ax0, lane],
      ];
    if (a === 0 && b > 0) {
      const y = serviceY(b, n);
      const leg = Math.abs(y - lane);
      const bend = ax1 + (sx0 - ax1 - leg) / 2;
      if (leg < 0.01)
        return [
          [ax1, lane],
          [sx0, y],
        ];
      return [
        [ax1, lane],
        [bend, lane],
        [bend + leg, y],
        [sx0, y],
      ];
    }
    // Service to the next service in a chain: down the right side of the column.
    return [
      [sx1, serviceY(a, n) + 4],
      [sx1 + 3, serviceY(a, n) + 7],
      [sx1 + 3, serviceY(b, n) - 7],
      [sx1, serviceY(b, n) - 4],
    ];
  };
  if (from < to) return pair(from, to);
  return pair(to, from).reverse();
}
