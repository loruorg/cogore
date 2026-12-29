/**
 * Quorums: five replicas. A write waits for W of them, a read asks R of them. In the worst
 * case the write reached replicas 0 to W-1 and the read asks the last R; they share
 * W + R - N replicas, so with W + R > N every read meets the newest write.
 */
export const QUORUM = { n: 5, w: 3, r: 3 } as const;

export function overlap(w: number, r: number, n: number = QUORUM.n): number {
  return Math.max(0, w + r - n);
}

/** Replicas the write reached (worst case: the first W). */
export function written(w: number): number[] {
  return Array.from({ length: Math.max(0, Math.min(QUORUM.n, w)) }, (_, i) => i);
}

/** Replicas the read asks (worst case: the last R). */
export function asked(r: number): number[] {
  const count = Math.max(0, Math.min(QUORUM.n, r));
  return Array.from({ length: count }, (_, i) => QUORUM.n - count + i);
}

/** World layout: five replicas in a row at the back, the coordinator at the front. */
export const QUORUM_LAYOUT = {
  board: { w: 208, d: 136 },
  replica: { w: 28, d: 26, y: 18, x: (i: number) => 18 + i * 36 },
  coord: { x: 86, y: 92, w: 36, d: 26 },
  /** Legs of the coordinator on its back side, one per replica. */
  legs: [92, 98, 104, 110, 116],
  /** Plan y of the cross run of each route: the outer routes turn first. */
  turns: [80, 66, 0, 66, 80],
} as const;

/** A route from coordinator leg i to the front of replica i, octilinear, never crossing. */
export function quorumRoute(i: number): [number, number][] {
  const L = QUORUM_LAYOUT;
  const lx = L.legs[i] ?? 104;
  const rx = L.replica.x(i) + L.replica.w / 2;
  const y0 = L.coord.y - 3.2;
  const y1 = L.replica.y + L.replica.d + 3.2;
  const m = L.turns[i] ?? 0;
  if (!m || Math.abs(rx - lx) < 0.01)
    return [
      [lx, y0],
      [rx, y1],
    ];
  const s = Math.sign(rx - lx);
  const c = 4;
  return [
    [lx, y0],
    [lx, m + c],
    [lx + s * c, m],
    [rx - s * c, m],
    [rx, m - c],
    [rx, y1],
  ];
}
