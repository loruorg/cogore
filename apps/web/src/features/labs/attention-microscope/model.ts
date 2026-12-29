export const keys = [
  { name: "A", x: -2, y: 1, value: 10 },
  { name: "B", x: 1, y: 2, value: 40 },
  { name: "C", x: 2, y: -1, value: -20 },
] as const;
export const start = { x: 1.4, y: 1.0, divisor: Math.SQRT2 };
export function attend({ x, y, divisor }: typeof start) {
  const scores = keys.map((k) => (k.x * x + k.y * y) / divisor);
  const max = Math.max(...scores);
  const exp = scores.map((v) => Math.exp(v - max));
  const sum = exp.reduce((a, b) => a + b, 0);
  const rows = keys.map((k, i) => ({ ...k, score: scores[i] ?? 0, weight: (exp[i] ?? 0) / sum }));
  return { rows, output: rows.reduce((s, k) => s + k.weight * k.value, 0) };
}
