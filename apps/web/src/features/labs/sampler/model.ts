export const tokens = ["null", "true", "false", "0", "1", "[]"];
export const initial = {
  scores: [3, 2.5, 1.6, 1.3, 1, 0.8],
  temperature: 1,
  top: 90,
  min: 5,
  grammar: false,
};

/** Mask first. Apply min-p to relative weights, then top-p to the remaining mass. */
export function sample({ scores, temperature, top, min, grammar }: typeof initial) {
  const valid = scores.map((_, i) => !grammar || i === 1 || i === 2);
  const logits = scores.map((x, i) => (valid[i] ? x / temperature : Number.NEGATIVE_INFINITY));
  const peak = Math.max(...logits);
  const weights = logits.map((x) => Math.exp(x - peak));
  const sum = weights.reduce((a, b) => a + b, 0);
  const order = weights
    .map((w, i) => ({ w, i }))
    .filter(({ w }) => w > 0 && w >= min / 100)
    .sort((a, b) => b.w - a.w);
  const total = order.reduce((acc, { w }) => acc + w, 0);
  const keep = new Set<number>();
  let mass = 0;
  for (const { w, i } of order) {
    keep.add(i);
    mass += w;
    if (mass >= (top / 100) * total) break;
  }
  const rows = weights.map((w, i) => ({
    token: tokens[i],
    before: w / sum,
    share: keep.has(i) ? w / mass : 0,
    masked: !valid[i],
  }));
  const good = keep.size === 2 && keep.has(1) && keep.has(2);
  return { rows, good, count: keep.size, kept: mass / sum };
}
