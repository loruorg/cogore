import { random } from "../kit/motion";

type Point = { x: number; y: number };
export const steps = 24;
const spread = 0.045;
// Equal prior over a unit ring and a short horizontal stroke. Each
// component is a Gaussian of variance spread² in each dimension.
export const centers = Array.from({ length: 48 }, (_, i) => {
  const angle = (i * Math.PI) / 12;
  return i < 24 ? { x: Math.cos(angle), y: Math.sin(angle) } : { x: (i - 35.5) / 16, y: 0 };
});
export function estimate(p: Point, sigma: number, guidance: number) {
  if (!sigma) return p;
  const variance = sigma ** 2 + spread ** 2;
  const logits = centers.map((c) => -((p.x - c.x) ** 2 + (p.y - c.y) ** 2) / (2 * variance));
  function mean(count: number) {
    let x = 0,
      y = 0,
      total = 0;
    const peak = Math.max(...logits.slice(0, count));
    for (let i = 0; i < count; i++) {
      const c = centers[i];
      if (!c) continue;
      const w = Math.exp((logits[i] ?? 0) - peak);
      total += w;
      x += c.x * w;
      y += c.y * w;
    }
    return { x: x / total, y: y / total };
  }
  const full = mean(48),
    ring = mean(24);
  const clean = (key: keyof Point) =>
    (sigma ** 2 * (full[key] + guidance * (ring[key] - full[key])) + spread ** 2 * p[key]) /
    variance;
  return { x: clean("x"), y: clean("y") };
}
export const noise = (n: number) => 0.04 * (101 ** (1 - n / steps) - 1);
export function cloud(seed: number) {
  const draw = random(seed);
  return Array.from({ length: 192 }, () => {
    const a = 2 * Math.PI * draw(),
      r = noise(0) * Math.sqrt(-2 * Math.log(1 - draw()));
    return { x: r * Math.cos(a), y: r * Math.sin(a) };
  });
}
export function advance(points: Point[], n: number, guidance: number) {
  const sigma = noise(n),
    ratio = noise(n + 1) / sigma;
  return points.map((p) => {
    const clean = estimate(p, sigma, guidance);
    return { x: clean.x + (p.x - clean.x) * ratio, y: clean.y + (p.y - clean.y) * ratio };
  });
}
export function sample(n: number, guidance: number, seed: number) {
  let points = cloud(seed);
  for (let i = 0; i < n; i++) points = advance(points, i, guidance);
  return points;
}
export function close(p: Point) {
  return Math.abs(Math.hypot(p.x, p.y) - 1) <= 0.12;
}
