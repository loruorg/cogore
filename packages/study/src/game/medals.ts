import type { DayRecord } from "./day.ts";
import type { Streak } from "./streak.ts";

/** Everything that a medal can look at. */
export interface GameStats {
  /** The sum of all days. `combo` is the best one. */
  total: DayRecord;
  streak: Streak;
  /** Finished paths and modules. Skipped steps count: the learner proved them. */
  paths: number;
  modules: number;
  levels: number;
}
const medals = {
  "first-light": [1, (s) => s.total.lessons],
  "lessons-25": [25, (s) => s.total.lessons],
  "lessons-100": [100, (s) => s.total.lessons],
  "streak-3": [3, (s) => s.streak.longest],
  "streak-7": [7, (s) => s.streak.longest],
  "streak-30": [30, (s) => s.streak.longest],
  "streak-100": [100, (s) => s.streak.longest],
  "right-100": [100, (s) => s.total.right],
  "right-1000": [1000, (s) => s.total.right],
  "combo-10": [10, (s) => s.total.combo],
  "combo-25": [25, (s) => s.total.combo],
  "perfect-1": [1, (s) => s.total.perfect],
  "perfect-20": [20, (s) => s.total.perfect],
  "reviews-500": [500, (s) => s.total.reviews],
  "labs-20": [20, (s) => s.total.labs],
  "levels-10": [10, (s) => s.levels],
  "module-1": [1, (s) => s.modules],
  "path-1": [1, (s) => s.paths],
} satisfies Record<string, readonly [number, (stats: GameStats) => number]>;
export type MedalId = keyof typeof medals;
export interface Medal {
  id: MedalId;
  goal: number;
  now: number;
  earned: boolean;
}
export const medalIds = Object.keys(medals) as MedalId[];
export function medalsOf(stats: GameStats): Medal[] {
  return medalIds.map((id) => {
    const [goal, read] = medals[id];
    const now = Math.min(goal, read(stats));
    return { id, goal, now, earned: now >= goal };
  });
}
