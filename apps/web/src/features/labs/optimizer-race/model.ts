export type Point = { x: number; y: number };
export const initial = { x: 1.7, y: 0.72 };
export const methods = ["SGD", "Adam", "Muon"] as const;
export const loss = ({ x, y }: Point) => (x * x + 20 * y * y) / 2;

/** On a diagonal 2 × 2 matrix the Newton-Schulz iteration stays diagonal. */
export function polar({ x, y }: Point) {
  const norm = Math.hypot(x, y);
  if (!norm) return { x: 0, y: 0 };
  let u = x / norm,
    v = y / norm;
  for (let i = 0; i < 5; i++) {
    u *= 1.5 - 0.5 * u * u;
    v *= 1.5 - 0.5 * v * v;
  }
  return { x: u, y: v };
}
export function race(method: (typeof methods)[number], start: Point, rate: number) {
  const path = [start];
  let point = start;
  const m = { x: 0, y: 0 },
    v = { x: 0, y: 0 };
  for (let t = 1; t <= 60; t++) {
    const g = { x: point.x, y: 20 * point.y };
    let direction = { ...g };
    for (const axis of ["x", "y"] as const) {
      m[axis] = 0.9 * m[axis] + 0.1 * g[axis];
      v[axis] = 0.999 * v[axis] + 0.001 * g[axis] ** 2;
      if (method === "Adam")
        direction[axis] = m[axis] / (1 - 0.9 ** t) / (Math.sqrt(v[axis] / (1 - 0.999 ** t)) + 1e-8);
      if (method === "Muon") direction[axis] = 0.9 * m[axis] + 0.1 * g[axis];
    }
    if (method === "Muon") direction = polar(direction);
    point = { x: point.x - rate * direction.x, y: point.y - rate * direction.y };
    path.push(point);
    if (loss(point) > 50) break;
  }
  return { path, final: loss(point), stopped: loss(point) > 50 };
}
