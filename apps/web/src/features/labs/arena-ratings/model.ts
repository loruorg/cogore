// Two-player Bradley-Terry fit. Center the two ratings on 1500.
// Map the Wilson interval on the chance of choosing A to the point gap.
export const ratingGap = (p: number) => 400 * Math.log10(p / (1 - p));
export function fit(a: number, b: number) {
  const n = a + b,
    p = a / n,
    z = 1.96;
  const mid = (p + (z * z) / (2 * n)) / (1 + (z * z) / n);
  const half = (z * Math.sqrt((p * (1 - p)) / n + (z * z) / (4 * n * n))) / (1 + (z * z) / n);
  const gap = ratingGap(p);
  return {
    n,
    p,
    gap,
    a: 1500 + gap / 2,
    b: 1500 - gap / 2,
    lo: ratingGap(mid - half),
    hi: ratingGap(mid + half),
    lower: mid - half,
    upper: mid + half,
  };
}
