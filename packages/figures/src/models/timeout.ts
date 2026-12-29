/**
 * Deadlines: a service with 64 workers calls a remote API. On a normal day a call takes
 * 150 ms (median) and 300 ms at p99. In a fault the API hangs, and each call holds its worker
 * until the timeout ends it: held = calls/s x timeout (Little's law). A long timeout fills the
 * pool, so requests that do not need the API wait too. A timeout under the normal p99 fails
 * healthy calls.
 */
export const TIMEOUT = {
  timeouts: [200, 400, 2000, 10_000] as const,
  /** The default timeout of a call. */
  start: 3,
  pool: 64,
  /** Calls to the remote API each second, and other requests that use a worker for 20 ms. */
  callRate: 100,
  otherRate: 100,
  otherMs: 20,
  medianMs: 150,
  p99Ms: 300,
} as const;

/** Standard normal distribution function (Abramowitz and Stegun 7.1.26). */
export function normal(x: number): number {
  const t = 1 / (1 + 0.327_591_1 * Math.abs(x) * Math.SQRT1_2);
  const poly =
    t *
    (0.254_829_592 +
      t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
  const erf = 1 - poly * Math.exp(-(x * x) / 2);
  return x >= 0 ? (1 + erf) / 2 : (1 - erf) / 2;
}

/** Share of normal calls slower than `ms`: a log-normal fit to the median and the p99. */
export function slowerThan(ms: number): number {
  const sigma = Math.log(TIMEOUT.p99Ms / TIMEOUT.medianMs) / 2.326;
  return 1 - normal(Math.log(ms / TIMEOUT.medianMs) / sigma);
}

export function timeout(index: number) {
  const i = Math.max(0, Math.min(TIMEOUT.timeouts.length - 1, index));
  const ms = TIMEOUT.timeouts[i] ?? 10_000;
  const other = (TIMEOUT.otherRate * TIMEOUT.otherMs) / 1000;
  const need = (TIMEOUT.callRate * ms) / 1000 + other;
  return {
    ms,
    /** Workers held in a fault (calls that wait plus other work), at most the pool. */
    held: Math.min(TIMEOUT.pool, Math.round(need)),
    full: need >= TIMEOUT.pool,
    /** Share of calls that the timeout stops on a normal day. */
    cut: slowerThan(ms),
    /** Workers that other requests use. */
    other: Math.round(other),
    /** Workers busy on a normal day. */
    normal: Math.round((TIMEOUT.callRate * TIMEOUT.medianMs) / 1000 + other),
  };
}

/** World layout: users, the service with 64 worker cells, the remote API. */
export const TIMEOUT_LAYOUT = {
  board: { w: 222, d: 104 },
  service: { x: 52, y: 18, w: 62, d: 62 },
  api: { x: 160, y: 32, w: 34, d: 34 },
  ask: 40,
  answer: 48,
  call: 44,
  back: 52,
  grid: 8,
} as const;

/** Plan rectangle of worker cell i on the service top. */
export function workerCell(i: number) {
  const { service, grid } = TIMEOUT_LAYOUT;
  const pitch = (service.w - 14) / grid;
  return {
    x: service.x + 7 + (i % grid) * pitch,
    y: service.y + 7 + Math.floor(i / grid) * pitch,
    size: pitch - 1.2,
  };
}
