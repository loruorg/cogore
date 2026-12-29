/**
 * A duel: two players build the same level, and the server runs both boards on one seed.
 * A board that fails scores 0; a board that passes scores by the composite score: each term
 * is min(1.5, par / value) / 1.5, weighted 0.4 cost, 0.4 p99, 0.2 parts. The higher score
 * wins; equal scores are a draw. The par values here are an example level.
 */
export interface DuelRun {
  pass: boolean;
  cost: number;
  p99: number;
  parts: number;
}

export const DUEL = {
  par: { cost: 30, p99: 40, parts: 3 },
  a: { pass: true, cost: 30, p99: 40, parts: 3 } as DuelRun,
  /** Board B: no cache (it fails), a spare replica, a smaller database. */
  b: [
    { pass: false, cost: 18, p99: 900, parts: 2 },
    { pass: true, cost: 42, p99: 32, parts: 4 },
    { pass: true, cost: 24, p99: 44, parts: 3 },
  ] as DuelRun[],
  start: 2,
} as const;

export function term(value: number, par: number): number {
  return Math.min(1.5, par / value) / 1.5;
}

export function composite(run: DuelRun, par = DUEL.par): number {
  if (!run.pass) return 0;
  return Math.round(
    1000 *
      (0.4 * term(run.cost, par.cost) +
        0.4 * term(run.p99, par.p99) +
        0.2 * term(run.parts, par.parts)),
  );
}

export function duel(mode: number) {
  const b = DUEL.b[mode] ?? (DUEL.b[DUEL.start] as DuelRun);
  const a = composite(DUEL.a);
  const bs = composite(b);
  return { a, b: bs, winner: a === bs ? "draw" : a > bs ? "a" : "b", run: b } as const;
}

/** World layout: one connector, a fork, two rows of parts, a score strip at each row's end. */
export const DUEL_LAYOUT = {
  board: { w: 240, d: 150 },
  entry: { x: 6, y: 67, w: 24, d: 16 },
  fork: 36,
  rows: [38, 112] as const,
  api: { x: 78, w: 24, d: 20 },
  cache: { x: 118, w: 22, d: 20 },
  db: { x: 158, w: 30, d: 24 },
  small: { x: 162, w: 22, d: 18 },
  spare: { x: 160, dy: 20, w: 26, d: 13 },
  strip: { x: 206, w: 12, cells: 10, pitch: 3.4 },
} as const;

/** Lane points of row r: from the fork to the database input. */
export function duelLane(r: number): [number, number][] {
  const { entry, fork, rows, db } = DUEL_LAYOUT;
  const y = rows[r] ?? rows[0];
  const mid = entry.y + entry.d / 2;
  const leg = Math.abs(y - mid);
  return [
    [entry.x + entry.w + 3.2, mid],
    [fork, mid],
    [fork + leg, y],
    [db.x - 3.2, y],
  ];
}
