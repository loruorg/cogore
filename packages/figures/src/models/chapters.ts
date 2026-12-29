/**
 * The models behind the chapter figures. Each figure moves its parts and writes its readout
 * from these pure functions, so the picture and the numbers always agree.
 */

/** Probability that a request waits in an M/M/c queue (Erlang C). `a` is the offered load in Erlangs. */
export function erlangC(c: number, a: number): number {
  if (a >= c) return 1;
  let term = 1;
  let sum = 1;
  for (let k = 1; k < c; k++) {
    term *= a / k;
    sum += term;
  }
  const last = (term * a) / c;
  const top = last * (c / (c - a));
  return top / (sum + top);
}

/** One machine: 8 cores, 20 ms of CPU per request. */
export const MACHINE = {
  cores: 8,
  serviceMs: 20,
  min: 40,
  max: 440,
  step: 40,
  start: 280,
} as const;

export function machine(rate: number) {
  const capacity = MACHINE.cores / (MACHINE.serviceMs / 1000);
  const util = rate / capacity;
  if (util >= 1) return { util, meanMs: Number.POSITIVE_INFINITY, waitShare: 1, capacity };
  const a = (rate * MACHINE.serviceMs) / 1000;
  const waitShare = erlangC(MACHINE.cores, a);
  const waitMs = (waitShare / (capacity - rate)) * 1000;
  return { util, meanMs: MACHINE.serviceMs + waitMs, waitShare, capacity };
}

/** Harmonic number H(n), close form for large n. */
export function harmonic(n: number): number {
  if (n < 50) {
    let sum = 0;
    for (let k = 1; k <= n; k++) sum += 1 / k;
    return sum;
  }
  return Math.log(n) + 0.5772156649 + 1 / (2 * n) - 1 / (12 * n * n);
}

/**
 * Caching: 10,000 keys with Zipf popularity (exponent 1). Each cache cell holds 100 keys, the
 * hottest first, so the hit ratio is H(kept) / H(all).
 */
export const CACHE = {
  keys: 10_000,
  perCell: 100,
  cells: 32,
  start: 16,
  hitMs: 1,
  dbMs: 12,
} as const;

export function caching(cells: number) {
  const kept = Math.min(CACHE.keys, cells * CACHE.perCell);
  const hit = kept <= 0 ? 0 : harmonic(kept) / harmonic(CACHE.keys);
  return { kept, hit, meanMs: CACHE.hitMs + (1 - hit) * CACHE.dbMs };
}

/** Database heat for a hit ratio: 1,000 reads/s, misses only, against 600 reads/s. */
export function dbHeat(hit: number): number {
  return Math.min(1, Math.max(0, ((1 - hit) * 1000) / 600 - 0.2) / 0.8);
}

/** Many machines: 900 req/s over N servers of 250 req/s each (4 ms per request). */
export const FLEET = { rate: 900, capacity: 250, min: 1, max: 6, start: 5 } as const;

export function fleet(servers: number) {
  const util = FLEET.rate / (FLEET.capacity * servers);
  const serviceMs = 1000 / FLEET.capacity;
  const p99Ms = util >= 1 ? Number.POSITIVE_INFINITY : (serviceMs * Math.log(100)) / (1 - util);
  return { util, p99Ms };
}

/** Queues: 100 jobs/s in, each worker does 30 jobs/s, the queue holds 60 jobs. */
export const QUEUE = { rate: 100, perWorker: 30, room: 60, min: 1, max: 5, start: 4 } as const;

/** Mean queue length of the steady state (M/M/c), or the room when it never drains. */
export function queueSteady(workers: number): number {
  const capacity = workers * QUEUE.perWorker;
  if (QUEUE.rate >= capacity) return QUEUE.room;
  const a = QUEUE.rate / QUEUE.perWorker;
  const rho = a / workers;
  return Math.min(QUEUE.room, (erlangC(workers, a) * rho) / (1 - rho));
}

/**
 * One step of the queue: it grows by in minus out, never below the steady mean (arrivals are
 * random) and never above the room (then the producer has to wait: backpressure).
 */
export function queueStep(depth: number, workers: number, dt: number): number {
  const net = QUEUE.rate - workers * QUEUE.perWorker;
  const floor = net < 0 ? queueSteady(workers) : 0;
  return Math.min(QUEUE.room, Math.max(floor, depth + net * dt));
}

/** Time a new job waits behind the queue (Little's law on the drain rate), ms. */
export function queueWait(depth: number, workers: number): number {
  return (depth / Math.min(QUEUE.rate, workers * QUEUE.perWorker)) * 1000;
}

/** Failure: replicas fail on their own; each is down 1 percent of the time. */
export const FAILURE = { replicas: 3, down: 0.01 } as const;

export function availability(live: number): number {
  return live <= 0 ? 0 : 1 - FAILURE.down ** live;
}

/** Copies: a primary and two replicas, one near (same zone) and one far (another region). */
export const COPIES = { localMs: 1, nearMs: 4, farMs: 35, start: 2 } as const;

/** Commit time for a write quorum W: the W-th acknowledgment (the primary counts as one). */
export function commitMs(w: number): number {
  const acks = [
    COPIES.localMs,
    COPIES.localMs + 2 * COPIES.nearMs,
    COPIES.localMs + 2 * COPIES.farMs,
  ];
  return acks[Math.min(acks.length, Math.max(1, w)) - 1] as number;
}

/** Partitions: 1,600 req/s over 4 shards of 800 req/s. A hot key sends `skew` of all traffic to one shard. */
export const SHARDS = {
  rate: 1600,
  capacity: 800,
  count: 4,
  hot: 2,
  start: 0.2,
  max: 0.6,
} as const;

export function shardLoads(skew: number): number[] {
  const even = (1 - skew) / SHARDS.count;
  return Array.from(
    { length: SHARDS.count },
    (_, i) => ((even + (i === SHARDS.hot ? skew : 0)) * SHARDS.rate) / SHARDS.capacity,
  );
}

/** Shard heat: cool under 30 percent busy, melting at 100 percent. */
export function shardHeat(load: number): number {
  return Math.min(1, Math.max(0, (load - 0.3) / 0.7));
}
