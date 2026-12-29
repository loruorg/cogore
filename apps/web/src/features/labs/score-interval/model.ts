// Each task supplies one independent paired difference in {-1, 0, 1}.
// Use the sample variance of the differences for a large-sample interval.
export function paired(n: number, both: number) {
  const aOnly = ((60 - both) * n) / 100,
    bOnly = ((65 - both) * n) / 100;
  const gap = (bOnly - aOnly) / n;
  const se = Math.sqrt(((aOnly + bOnly) / n - gap ** 2) / (n - 1));
  return {
    aOnly,
    bOnly,
    both: (both * n) / 100,
    neither: ((both - 25) * n) / 100,
    gap,
    se,
    lo: gap - 1.96 * se,
    hi: gap + 1.96 * se,
  };
}
