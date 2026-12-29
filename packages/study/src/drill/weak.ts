/** One earlier answer to a drill. */
export interface Tried {
  drill: string;
  correct: boolean;
  /** ISO time. */
  at: string;
}

/**
 * Drill IDs, the weakest first. Each new answer moves the strength halfway to right or
 * wrong, so old misses fade. A drill that was never tried sits in the middle.
 */
export function weakSpots(ids: readonly string[], tried: readonly Tried[]): string[] {
  const strength = new Map<string, number>();
  for (const { drill, correct } of [...tried].sort((a, b) => (a.at < b.at ? -1 : 1)))
    strength.set(drill, ((strength.get(drill) ?? 0.5) + (correct ? 1 : 0)) / 2);
  return [...ids].sort((a, b) => (strength.get(a) ?? 0.5) - (strength.get(b) ?? 0.5));
}
