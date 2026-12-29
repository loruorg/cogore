import type { Vec2 } from "../iso";

/**
 * Authorization with a person in the loop: refunds arrive at 0.5/s and each one waits 120 s
 * for a person to turn the key. On one queue each waiting refund holds a worker:
 * 0.5 x 120 = 60 of 64 workers (Little's law), so safe updates, which need 10 workers, wait.
 * A separate approval queue holds the refunds while they wait, so they hold no worker.
 */
export const APPROVAL = {
  refundsPerSecond: 0.5,
  waitSeconds: 120,
  workers: 64,
  safeNeed: 10,
  /** Worker cells: 8 cells of 8 workers, each drawn as two halves of 4. */
  cells: 8,
  halves: 16,
  /** Start: one queue. */
  start: false,
} as const;

export function approval(separate: boolean) {
  const waiting = APPROVAL.refundsPerSecond * APPROVAL.waitSeconds;
  const held = separate ? 0 : waiting;
  const free = APPROVAL.workers - held;
  const safeRuns = free >= APPROVAL.safeNeed;
  return {
    mode: separate ? "separate" : "one",
    waiting,
    held,
    free,
    safeRuns,
    verdict: safeRuns ? "run" : "wait",
    /** Worker halves (4 workers each) that the refunds hold, and that safe updates use. */
    heldHalves: Math.round(held / 4),
    safeHalves: Math.ceil(APPROVAL.safeNeed / 4),
    /** Approval queue cells (4 refunds each) in use. */
    queuedCells: separate ? Math.round(waiting / 4) : 0,
  } as const;
}

/** Job queue cells lit as a backlog of safe updates: full when they wait. */
export const backlog = (safeRuns: boolean) => (safeRuns ? 0 : 6);

/** World layout: job queue, worker service, key lock, and the approval queue's socket. */
export const APPROVAL_LAYOUT = {
  board: { w: 224, d: 112 },
  queue: { x: 10, y: 28, w: 32, d: 64, cells: 8 },
  workers: { x: 70, y: 20, w: 56, d: 44 },
  lock: { x: 176, y: 32, w: 20, d: 20, r: 7 },
  gate: { x: 92, y: 76, w: 48, d: 16 },
  /** The work lane and the approval lane. */
  work: 42,
  side: 84,
} as const;

/** Plan rectangle of worker half h: cells 4 x 2, each cell two halves along y. */
export function workerHalf(h: number) {
  const { workers } = APPROVAL_LAYOUT;
  const cell = Math.floor(h / 2);
  const half = h % 2;
  const col = cell % 4;
  const row = Math.floor(cell / 4);
  const pw = (workers.w - 10) / 4;
  const pd = (workers.d - 10) / 2;
  const d = (pd - 3.6) / 2;
  return {
    x: workers.x + 5 + col * pw,
    y: workers.y + 5 + row * pd + half * (d + 0.6),
    w: pw - 2,
    d,
  };
}

/** Plan rectangle of approval queue cell k: two rows of eight. */
export function gateCell(k: number) {
  const { gate } = APPROVAL_LAYOUT;
  const pw = (gate.w - 8) / 8;
  return {
    x: gate.x + 4 + (k % 8) * pw,
    y: gate.y + 3 + Math.floor(k / 8) * 5.2,
    w: pw - 1,
    d: 4.2,
  };
}

/** Plan rectangle of job queue cell k, from the front (the head) to the back. */
export function queueCell(k: number) {
  const { queue } = APPROVAL_LAYOUT;
  const pd = (queue.d - 12) / queue.cells;
  return {
    x: queue.x + 6,
    y: queue.y + queue.d - 6 - (k + 1) * pd + 1,
    w: queue.w - 12,
    d: pd - 1,
  };
}

const lane = (x0: number, x1: number, y: number): Vec2[] => [
  [x0, y],
  [x1, y],
];

/** Routes: queue to workers, workers to the lock, queue to the approval queue, it to the lock. */
export function approvalRoutes() {
  const { queue, workers, lock, gate, work, side } = APPROVAL_LAYOUT;
  const qx = queue.x + queue.w + 3.2;
  return {
    toWorkers: lane(qx, workers.x - 3.2, work),
    toLock: lane(workers.x + workers.w + 3.2, lock.x, work),
    toGate: lane(qx, gate.x - 3.2, side),
    gateToLock: [
      [gate.x + gate.w + 3.2, side],
      [lock.x + lock.w / 2, side],
      [lock.x + lock.w / 2, lock.y + lock.d],
    ] as Vec2[],
  };
}
