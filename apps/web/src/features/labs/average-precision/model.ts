import { type Box, iou } from "../suppress-boxes/model";

const square = (x: number, y: number) => ({ x, y, w: 36, h: 36 });
export const truth = [square(56, 90), square(293, 59), square(157, 138), square(243, 119)];
// Four detections and two false alarms in descending score order.
export const proposals = [
  { ...square(57, 90), score: 0.96 },
  { ...square(301, 59), score: 0.88 },
  { ...square(113, 52), score: 0.8 },
  { ...square(160, 138), score: 0.72 },
  { ...square(238, 119), score: 0.6 },
  { ...square(320, 142), score: 0.4 },
];
export function match(box: Box, free: Set<Box>, limit: number) {
  let best: Box | undefined;
  let overlap = limit;
  for (const candidate of free) {
    const score = iou(box, candidate);
    if (score >= overlap) {
      best = candidate;
      overlap = score;
    }
  }
  return best !== undefined && free.delete(best);
}
export function rank(limit: number) {
  const free = new Set(truth);
  const points = proposals.map((b, i) => {
    const hit = match(b, free, limit);
    const found = truth.length - free.size;
    return { ...b, hit, found, precision: found / (i + 1), recall: found / truth.length };
  });
  // Integrate the upper precision envelope over each positive recall increment.
  let peak = 0,
    ap = 0;
  for (const p of [...points].reverse()) {
    peak = Math.max(peak, p.precision);
    if (p.hit) ap += peak / truth.length;
  }
  return { points, ap };
}
export function evaluate(score: number, limit: number) {
  const { points, ap } = rank(limit);
  const active = points.filter((p) => p.score >= score);
  const last = active.at(-1);
  const found = last?.found ?? 0;
  return {
    points,
    ap,
    found,
    falseAlarms: active.length - found,
    precision: last?.precision ?? 0,
    recall: last?.recall ?? 0,
  };
}
