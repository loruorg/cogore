// All box coordinates refer to the centre, in image pixels.
export type Box = { x: number; y: number; w: number; h: number };
export function iou(a: Box, b: Box) {
  const w = Math.max(0, Math.min(a.w, b.w, (a.w + b.w) / 2 - Math.abs(a.x - b.x)));
  const h = Math.max(0, Math.min(a.h, b.h, (a.h + b.h) / 2 - Math.abs(a.y - b.y)));
  const area = w * h;
  return area / (a.w * a.h + b.w * b.h - area);
}
export function suppress(gap: number, limit: number, perClass: boolean, minScore = 0.7) {
  const a = { x: 120, y: 99, w: 46, h: 50, kind: "worker", score: 0.96 };
  const b = { ...a, x: 120 + gap, score: 0.88 };
  const lift = { x: 224, y: 99, w: 94, h: 60, kind: "lift", score: 0.92 };
  const twin = { ...a, x: 124, score: 0.76 };
  const candidates = [a, b, lift, twin].sort((a, b) => b.score - a.score);
  const kept: typeof candidates = [];
  for (const d of candidates) {
    if (
      d.score >= minScore &&
      !kept.some((k) => (!perClass || d.kind === k.kind) && iou(k, d) > limit)
    )
      kept.push(d);
  }
  return {
    kept,
    candidates,
    minScore,
    overlap: iou(a, b),
    duplicate: kept.includes(twin),
    lost: !kept.includes(b),
  };
}
