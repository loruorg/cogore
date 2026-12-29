/**
 * Local review: spaced repetition per concept from the passes
 * on this device. It works offline and for guests.
 *
 * Stability S starts at 3 days. A pass of the concept after it was due is a review pass:
 * S = min(180 days, S x 2.5). A concept is due when the time since its last pass is more
 * than S. Mastery = 2^(-elapsed / S). Home shows at most one item, so the most faded
 * concept wins.
 */
const day = 86_400_000;
const firstStability = 3 * day;
const maxStability = 180 * day;

export interface ReviewLevel {
  id: string;
  concepts: readonly string[];
}
export interface ReviewItem {
  concept: string;
  /** The level to play. It teaches the concept and is open to the player. */
  levelId: string;
  mastery: number;
}

/** Stability and last pass of one concept, from its pass times. */
export function conceptMemory(passes: readonly number[]): { last: number; stability: number } {
  const sorted = passes.filter(Number.isFinite).sort((a, b) => a - b);
  let stability = firstStability;
  for (let i = 1; i < sorted.length; i++) {
    const gap = (sorted[i] ?? 0) - (sorted[i - 1] ?? 0);
    if (gap > stability) stability = Math.min(maxStability, stability * 2.5);
  }
  return { last: sorted.at(-1) ?? Number.NaN, stability };
}

export function mastery(elapsed: number, stability: number): number {
  return 2 ** (-Math.max(0, elapsed) / stability);
}

/**
 * The one review item, or null. `levels` is in path order. `passedAt` gives the first pass
 * time of a level, or null. Concepts of the next level are left out: playing it reviews them.
 */
export function dueReview(
  levels: readonly ReviewLevel[],
  passedAt: (id: string) => number | null,
  next: string | null,
  now: number,
): ReviewItem | null {
  const passes = new Map<string, number[]>();
  const firstLevel = new Map<string, string>();
  for (const level of levels) {
    const at = passedAt(level.id);
    if (at === null || !Number.isFinite(at)) continue;
    for (const concept of level.concepts) {
      passes.set(concept, [...(passes.get(concept) ?? []), at]);
      if (!firstLevel.has(concept)) firstLevel.set(concept, level.id);
    }
  }
  const skip = new Set(levels.find((level) => level.id === next)?.concepts ?? []);
  let best: ReviewItem | null = null;
  for (const [concept, times] of passes) {
    if (skip.has(concept)) continue;
    const { last, stability } = conceptMemory(times);
    const elapsed = now - last;
    if (!(elapsed > stability)) continue;
    const value = mastery(elapsed, stability);
    const levelId = firstLevel.get(concept);
    if (!levelId) continue;
    if (
      !best ||
      value < best.mastery ||
      (value === best.mastery && concept.localeCompare(best.concept) < 0)
    )
      best = { concept, levelId, mastery: value };
  }
  return best;
}
