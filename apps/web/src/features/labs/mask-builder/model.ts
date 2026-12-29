export const tokens = ["A1", "A2", "B1", "B2", "Pad"];
export const size = tokens.length;
export const cells = Array.from({ length: size ** 2 }, (_, i) => ({
  q: Math.floor(i / size),
  k: i % size,
}));
export function reason(q: number, k: number) {
  if (q === 4 || k === 4) return "Padding";
  if (q < 2 !== k < 2) return "Other document";
  return k > q ? "Future token" : "History";
}
export const target = cells.map(({ q, k }) => reason(q, k) === "History");
export const causal = cells.map(({ q, k }) => k <= q && q !== 4);
export function inspect(mask: boolean[], query: number) {
  const count = (test: (index: number) => boolean) =>
    cells.filter((cell, i) => cell.q === query && test(i)).length;
  const seen = count((i) => !!mask[i]);
  const leaks = count((i) => !!mask[i] && !target[i]);
  const errors = target.filter((v, i) => v !== mask[i]).length;
  return { seen, leaks, errors, share: seen ? leaks / seen : 0 };
}
