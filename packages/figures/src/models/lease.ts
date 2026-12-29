import type { Vec2 } from "../iso";

/**
 * Coordination: a lock service gives one runner a lease of 30 s with a fencing token. The
 * holder pauses, its lease ends, and the other runner takes a new lease with a larger token.
 * The old holder wakes and writes late with its old token. With fencing the store rejects
 * that write (its token is smaller than the largest it saw); without fencing it accepts it,
 * and two owners have written.
 */
export const LEASE = {
  leaseS: 30,
  /** The token of the first holder. */
  firstToken: 33,
  /** Fencing on in the still frame. */
  start: true,
  /** Cells of the lease timer, and data cells in the store. */
  timer: 10,
  cells: 8,
  /** Writes the store holds in the still frame. */
  written: 4,
} as const;

/** Turn k: the holder of the old token pauses and writes late after the new token. */
export function lease(fencing: boolean, turn = 0) {
  const old = LEASE.firstToken + turn;
  return {
    fencing,
    leaseS: LEASE.leaseS,
    old,
    token: old + 1,
    /** The store takes the late write only without fencing. */
    accepted: !fencing,
  };
}

/** World layout: the lock service, runner A (back) and B (front), the store. */
export const LEASE_LAYOUT = {
  board: { w: 226, d: 112 },
  lock: { x: 18, y: 38, w: 42, d: 36 },
  runners: [
    { x: 96, y: 10, w: 34, d: 28 },
    { x: 96, y: 74, w: 34, d: 28 },
  ],
  store: { x: 166, y: 34, w: 44, d: 44 },
  /** Plan y of the lease lanes at the lock, per runner (ask, grant). */
  lockLegs: [
    [44, 50],
    [62, 68],
  ] as const,
  /** Plan y of the write lanes at the store, per runner (write, answer). */
  storeLegs: [
    [42, 48],
    [64, 70],
  ] as const,
} as const;

/** The lease lanes of runner r: ask from the runner to the lock, grant back. */
export function leaseRoutes(r: 0 | 1): { ask: Vec2[]; grant: Vec2[] } {
  const { lock, runners, lockLegs } = LEASE_LAYOUT;
  const runner = runners[r];
  const [askY, grantY] = lockLegs[r];
  const legs = runnerLegs(r);
  const x0 = lock.x + lock.w + 3.2;
  const x1 = runner.x - 3.2;
  const route = (from: number, to: number) => step([x0, from], [x1, to]);
  return { ask: route(askY, legs.lock[0]).reverse(), grant: route(grantY, legs.lock[1]) };
}

/** The write lanes of runner r: the write to the store and its answer. */
export function writeRoutes(r: 0 | 1): { write: Vec2[]; answer: Vec2[] } {
  const { runners, store, storeLegs } = LEASE_LAYOUT;
  const runner = runners[r];
  const legs = runnerLegs(r);
  const x0 = runner.x + runner.w + 3.2;
  const x1 = store.x - 3.2;
  const [writeY, answerY] = storeLegs[r];
  return {
    write: step([x0, legs.store[0]], [x1, writeY]),
    answer: step([x0, legs.store[1]], [x1, answerY]).reverse(),
  };
}

/** Plan y of the legs of runner r toward the lock and toward the store. */
export function runnerLegs(r: 0 | 1) {
  const runner = LEASE_LAYOUT.runners[r];
  const a = runner.y + 9;
  const b = runner.y + 19;
  return { lock: [a, b] as const, store: [a, b] as const };
}

/** An octilinear route from a to b with its 45 degree leg in the middle. */
function step(a: Vec2, b: Vec2): Vec2[] {
  const dy = Math.abs(b[1] - a[1]);
  if (dy < 0.01) return [a, b];
  const knee = (a[0] + b[0]) / 2 - dy / 2;
  return [a, [knee, a[1]], [knee + dy, b[1]], b];
}
