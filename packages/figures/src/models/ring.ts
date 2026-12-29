/**
 * Partitioning: 36 keys on a hash ring and up to six nodes. On the ring a key belongs to the
 * first node at or after its place; with a modulo hash it belongs to node (hash mod N). Add a
 * node and count the keys that change owner.
 */
export const RING = { keys: 36, min: 3, max: 6, start: 4 } as const;

/** Places on the ring (0 to 1) of the nodes, in the order they join. */
export const NODE_AT = [0, 0.4, 0.7, 0.25, 0.85, 0.55] as const;

/** Place of key i: a golden-ratio spread, so the keys cover the ring evenly. */
export function keyAt(i: number): number {
  return ((i + 0.5) * 0.6180339887) % 1;
}

/** A key's hash for the modulo rule (a fixed odd multiplier, like a simple hash). */
export function keyHash(i: number): number {
  return (i * 2_654_435_761 + 97) % 4_294_967_291;
}

export type RingMode = "ring" | "modulo";

/** The owner of key i with `nodes` nodes, as the node index. */
export function owner(i: number, nodes: number, mode: RingMode): number {
  if (mode === "modulo") return keyHash(i) % nodes;
  const at = keyAt(i);
  let best = -1;
  let bestGap = Number.POSITIVE_INFINITY;
  for (let n = 0; n < nodes; n++) {
    // Distance forward around the ring from the key to the node.
    const gap = ((NODE_AT[n] ?? 0) - at + 1) % 1;
    if (gap < bestGap) {
      bestGap = gap;
      best = n;
    }
  }
  return best;
}

/** Keys that change owner when the ring grows from `nodes - 1` to `nodes` nodes. */
export function moved(nodes: number, mode: RingMode): number[] {
  const list: number[] = [];
  for (let i = 0; i < RING.keys; i++)
    if (owner(i, nodes - 1, mode) !== owner(i, nodes, mode)) list.push(i);
  return list;
}

/** World layout: an octagonal ring trace on a square board. */
export const RING_LAYOUT = { board: 160, cx: 80, cy: 80, r: 50, node: 22, out: 17 } as const;

const SIDES = 8;

/** The octagon corners, from the right side's lower corner, going round with the plan angle. */
function corners(): [number, number][] {
  const { cx, cy, r } = RING_LAYOUT;
  const points: [number, number][] = [];
  for (let k = 0; k < SIDES; k++) {
    const a = ((k * 45 - 22.5) * Math.PI) / 180;
    points.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r]);
  }
  return points;
}

/** Plan point at place t (0 to 1) around the octagon, and its outward direction. */
export function ringPoint(t: number): { p: [number, number]; n: [number, number] } {
  const points = corners();
  // Start at the middle of the right side, so place 0 sits at the side's center.
  const u = (((t % 1) + 1) % 1) * SIDES + 0.5;
  const k = Math.floor(u) % SIDES;
  const f = u - Math.floor(u);
  const a = points[k] as [number, number];
  const b = points[(k + 1) % SIDES] as [number, number];
  const mid = (k * 45 * Math.PI) / 180;
  return {
    p: [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f],
    n: [Math.round(Math.cos(mid) * 1e6) / 1e6, Math.round(Math.sin(mid) * 1e6) / 1e6],
  };
}

/** Plan points along the ring from place t0 forward to t1, with the corners between. */
export function ringPath(t0: number, t1: number): [number, number][] {
  const span = (((t1 - t0) % 1) + 1) % 1 || 1;
  const points: [number, number][] = [ringPoint(t0).p];
  const start = t0 * SIDES + 0.5;
  const end = start + span * SIDES;
  for (let c = Math.floor(start) + 1; c < end; c++) points.push(ringPoint((c - 0.5) / SIDES).p);
  points.push(ringPoint(t0 + span).p);
  return points;
}

/** The arc the newest of `nodes` nodes owns on the ring: from the node before it to it. */
export function arcOf(nodes: number): [number, number] {
  const newest = NODE_AT[nodes - 1] ?? 0;
  const behind = Math.max(...NODE_AT.slice(0, nodes - 1).map((at) => ((at - newest + 1) % 1) - 1));
  return [newest + behind, newest];
}

/** Plan center of node n: out from its place on the ring. */
export function nodeCenter(n: number): [number, number] {
  const { p, n: out } = ringPoint(NODE_AT[n] ?? 0);
  return [p[0] + out[0] * RING_LAYOUT.out, p[1] + out[1] * RING_LAYOUT.out];
}
