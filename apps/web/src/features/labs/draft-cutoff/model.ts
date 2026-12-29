// Probabilities are conditional on all earlier tokens passing verification.
export const chances = [0.94, 0.86, 0.8, 0.66, 0.47, 0.25];
// Example verification timings in ms for zero through six drafts. A round
// also spends 1.3 ms per draft, then emits the correction or bonus token.
export const timings = [
  [2, 2.7, 3.5, 4.5, 5.6, 7, 8.5],
  [12, 12.4, 13, 13.6, 14.5, 16.5, 20],
] as const;
export function curve(busy: boolean) {
  let reach = 1,
    accepted = 0;
  const times = timings[busy ? 1 : 0];
  return times.map((verify, n) => {
    if (n > 0) {
      reach *= chances[n - 1] ?? 0;
      accepted += reach;
    }
    const cost = verify + 1.3 * n;
    const rate = (1000 * (1 + accepted)) / cost;
    return { reach, accepted, cost, rate, speed: (rate * times[0]) / 1000 };
  });
}
