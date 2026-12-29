import { shiftDay } from "./day.ts";

/**
 * Days in a row with XP. A missed day costs a freeze, not the streak, as long as one is left.
 * The learner starts with one freeze and gets another for each 7 active days, at most 2.
 * All of it follows from the active days, so nothing has to be stored or synced.
 */
export interface Streak {
  days: number;
  longest: number;
  freezes: number;
  /** Today has XP. */
  today: boolean;
  /** The missed days that a freeze saved, in the present streak. */
  frozen: readonly string[];
  /** Active days until the next freeze. 0 when both are in stock. */
  nextFreeze: number;
}
export const maxFreezes = 2;
const daysPerFreeze = 7;

export function streakOf(active: Iterable<string>, today: string): Streak {
  const days = new Set([...active].filter((day) => day <= today));
  const sorted = [...days].sort();
  let day = sorted[0] ?? today;
  let [run, longest, freezes, toward] = [0, 0, 1, 0];
  let frozen: string[] = [];
  for (; day <= today; day = shiftDay(day, 1)) {
    if (days.has(day)) {
      run += 1;
      longest = Math.max(longest, run);
      if (freezes < maxFreezes) {
        toward += 1;
        if (toward === daysPerFreeze) {
          freezes += 1;
          toward = 0;
        }
      }
    } else if (day < today && run > 0) {
      if (freezes > 0) {
        freezes -= 1;
        frozen.push(day);
      } else {
        // The next start is as kind as the first one.
        [run, freezes, toward, frozen] = [0, 1, 0, []];
      }
    }
  }
  return {
    days: run,
    longest,
    freezes,
    today: days.has(today),
    frozen,
    nextFreeze: freezes < maxFreezes ? daysPerFreeze - toward : 0,
  };
}
