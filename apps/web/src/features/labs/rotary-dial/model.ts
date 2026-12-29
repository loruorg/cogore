export const start = { q: 24, k: 12, stretch: 1 };
// Pair index 1 of a head of width 8, base 10,000. Both vectors start at (1,0).
export const frequency = 10000 ** (-2 / 8);
export function rotation({ q, k, stretch }: typeof start) {
  const pair = (p: number) => {
    const angle = (frequency * p) / stretch;
    return { x: Math.cos(angle), y: Math.sin(angle), angle };
  };
  const a = pair(q),
    b = pair(k);
  return { a, b, score: a.x * b.x + a.y * b.y, distance: q - k };
}
export function nearest(angle: number, current: number, stretch: number) {
  const turn = Math.PI * 2;
  const unwrapped = angle + turn * Math.round(((current * frequency) / stretch - angle) / turn);
  return Math.max(0, Math.min(256, Math.round((unwrapped * stretch) / frequency)));
}
