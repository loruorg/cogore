import type { Vec2 } from "../iso";

/**
 * A rank board: players stand in order of score. A player's rank is one more than the count
 * of players with a higher score, so equal scores share a rank.
 */
export const RANKS = {
  others: [940, 900, 860, 860, 820, 780, 740, 740, 700, 660] as const,
  min: 640,
  max: 960,
  step: 20,
  start: 860,
  /** The score at the floor of a bar, and the points in one slab of the reader's bar. */
  floor: 600,
  slab: 20,
  /** Bar height per point over the floor. */
  scale: 0.11,
} as const;

export function rankOf(score: number, others: readonly number[] = RANKS.others): number {
  return 1 + others.filter((other) => other > score).length;
}

/** Players on a score, the reader included. */
export function sameScore(score: number, others: readonly number[] = RANKS.others): number {
  return 1 + others.filter((other) => other === score).length;
}

/**
 * The reader's column, left to right, best first. The reader stands first among equal scores
 * (the order among equals does not change a rank).
 */
export function yourColumn(score: number, others: readonly number[] = RANKS.others): number {
  return others.filter((other) => other > score).length;
}

/** The score of each column with the reader at `score`. */
export function columns(score: number, others: readonly number[] = RANKS.others): number[] {
  const list = [...others];
  list.splice(yourColumn(score, others), 0, score);
  return list;
}

/** World layout: a board with a row of bars, one per player. */
export const RANKS_LAYOUT = {
  board: { w: 224, d: 70 },
  x0: 20,
  pitch: 17.4,
  y: 22,
  bar: 11,
  depth: 14,
} as const;

export const columnX = (k: number) => RANKS_LAYOUT.x0 + k * RANKS_LAYOUT.pitch;

export function barHeight(score: number): number {
  return Math.max(2, (score - RANKS.floor) * RANKS.scale);
}

/** Slabs in the reader's bar for a score. */
export const slabs = (score: number) => Math.round((score - RANKS.floor) / RANKS.slab);

/**
 * The pads under the bars: one pad per run of equal scores, so a shared pad means a shared
 * rank. Each pad is a plan rectangle and its run length.
 */
export function padPlans(score: number): { plan: Vec2[]; shared: boolean }[] {
  const list = columns(score);
  const pads: { plan: Vec2[]; shared: boolean }[] = [];
  let k = 0;
  while (k < list.length) {
    let end = k;
    while (end + 1 < list.length && list[end + 1] === list[k]) end += 1;
    const x0 = columnX(k) - 1.5;
    const x1 = columnX(end) + RANKS_LAYOUT.bar + 1.5;
    const y0 = RANKS_LAYOUT.y - 1.5;
    const y1 = RANKS_LAYOUT.y + RANKS_LAYOUT.depth + 1.5;
    pads.push({
      plan: [
        [x0, y0],
        [x1, y0],
        [x1, y1],
        [x0, y1],
      ],
      shared: end > k,
    });
    k = end + 1;
  }
  return pads;
}
