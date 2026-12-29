export interface Point {
  x: number;
  y: number;
}
export const nodes: Point[] = [
  [26, 113],
  [69, 100],
  [118, 103],
  [167, 113],
  [213, 116],
  [108, 53],
  [153, 26],
  [222, 31],
  [266, 67],
  [277, 112],
  [272, 161],
  [213, 184],
  [145, 193],
  [80, 169],
].map(([x = 0, y = 0]) => ({ x, y }));
export const links: [number, number][] = [
  [0, 1],
  [1, 2],
  [2, 3],
  [3, 4],
  [2, 5],
  [5, 6],
  [6, 7],
  [7, 8],
  [8, 9],
  [9, 10],
  [10, 11],
  [11, 12],
  [12, 13],
  [13, 1],
  [1, 5],
];
export const initial = { x: 264, y: 125 };
const neighbors = nodes.map((_, i) =>
  links.filter(([a, b]) => a === i || b === i).map(([a, b]) => (a === i ? b : a)),
);
export function search(query: Point, budget: number, width: number) {
  const distances = nodes.map((p) => Math.hypot(query.x - p.x, query.y - p.y));
  const d = (i: number) => distances[i] ?? Infinity;
  const exact = distances.indexOf(Math.min(...distances));
  const seen = new Set([0]);
  let best = 0;
  const fringe = [0],
    expanded: number[] = [];
  for (let i = 0; i < budget; i++) {
    const next = fringe.shift();
    if (next === undefined) break;
    expanded.push(next);
    for (const v of neighbors[next] ?? []) {
      if (seen.has(v)) continue;
      seen.add(v);
      fringe.push(v);
      if (d(v) < d(best)) best = v;
    }
    fringe.sort((a, b) => d(a) - d(b));
    fringe.splice(width);
  }
  return { exact, best, seen, expanded, fringe, hit: d(exact) === d(best), distance: d(best) };
}
// Recall uses a fixed query set and does not change when the cross moves.
const scores = new Map<string, number>();
export function recall(budget: number, width: number) {
  const key = `${budget}/${width}`;
  const saved = scores.get(key);
  if (saved !== undefined) return saved;
  let hits = 0;
  for (let i = 0; i < 100; i++) {
    if (search({ x: 16 + (i % 10) * 30, y: 15 + Math.floor(i / 10) * 21 }, budget, width).hit)
      hits++;
  }
  scores.set(key, hits / 100);
  return hits / 100;
}
