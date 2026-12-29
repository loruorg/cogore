/**
 * The landing story: users send reads to an API, the API reads Postgres. A cache in front of
 * Postgres answers most reads. Every number the figure shows comes from these functions.
 */
export const STORY = {
  /** Reads per second from users. */
  rate: 2000,
  /** Reads per second Postgres serves: 0.5 vCPU at 2,000 reads per vCPU, as in level 1. */
  capacity: 1000,
  /** Share of reads the cache answers (hot keys), as the level 1 cache shows. */
  hit: 0.92,
  /** API work and network, ms. */
  base: 40,
  /** A cache answer, ms. */
  hitMs: 1,
  /** Requests give up after this, ms. */
  timeout: 10_000,
  /** The level goal for p99, ms. */
  goal: 200,
} as const;

/** Offered load on Postgres: 1 is full, above 1 the queue grows without end. */
export function dbLoad(cacheOn: boolean): number {
  return (STORY.rate * (cacheOn ? 1 - STORY.hit : 1)) / STORY.capacity;
}

/**
 * p99 latency in ms. Postgres is a single queue (M/M/1): its response time is exponential
 * with rate capacity - arrivals. Only misses wait for it, so the 99th percentile of all
 * requests is where the miss share times the tail reaches 1 percent.
 */
export function p99(cacheOn: boolean): number {
  const load = dbLoad(cacheOn);
  if (load >= 1) return STORY.timeout;
  const misses = cacheOn ? 1 - STORY.hit : 1;
  const spare = STORY.capacity * (1 - load);
  const tail = misses * 100 > 1 ? (Math.log(misses * 100) / spare) * 1000 : 0;
  return Math.min(STORY.timeout, STORY.base + tail + (cacheOn ? STORY.hitMs : 0));
}

/** Package heat (0 cool, 1 melting) for an offered load. */
export function heatOf(load: number): number {
  return Math.min(1, Math.max(0, (load - 0.25) / 0.85));
}

/** Queue segments lit (0 to 8): queue wait on a log scale from 50 ms to 10 s. */
export function queueSegments(p99ms: number): number {
  const wait = Math.max(0, p99ms - STORY.base);
  if (wait <= 50) return 0;
  return Math.min(8, Math.ceil((8 * Math.log10(wait / 50)) / Math.log10(STORY.timeout / 50)));
}
