import type { DayRecord } from "./day.ts";

/** What one act gives. XP goes to work that teaches: a guess or a page view gives nothing. */
export type Act =
  | { act: "answer"; right: boolean /** Right answers in a row, with this one. */; combo?: number }
  | { act: "review"; remembered: boolean }
  | { act: "lesson" }
  | { act: "proved"; lessons: number }
  | { act: "step"; kind: "workshop" | "case" | "drill" | "code" | "level" | "proof" }
  | { act: "lab" }
  | { act: "session"; perfect: boolean }
  | { act: "chest" };

const stepXp = { workshop: 60, proof: 50, case: 50, code: 50, level: 40, drill: 20 } as const;
export const chestXp = 30;

/** The change that an act makes to the record of today. */
export function earn(act: Act): Partial<DayRecord> {
  switch (act.act) {
    case "answer":
      return act.right ? { xp: 10, answers: 1, right: 1, combo: act.combo ?? 1 } : { answers: 1 };
    case "review":
      return { xp: act.remembered ? 3 : 1, reviews: 1 };
    case "lesson":
      return { xp: 20, lessons: 1 };
    case "proved":
      return { xp: 10 * act.lessons };
    case "step":
      return { xp: stepXp[act.kind], steps: 1 };
    case "lab":
      return { xp: 5, labs: 1 };
    case "session":
      return { xp: act.perfect ? 20 : 10, sessions: 1, perfect: act.perfect ? 1 : 0 };
    case "chest":
      return { xp: chestXp, chest: 1 };
  }
}

/** The daily goals that the learner can choose, in XP. About 3, 8, 15 and 25 minutes. */
export const dailyGoals = [20, 50, 100, 150] as const;
export type DailyGoal = (typeof dailyGoals)[number];
export const defaultGoal: DailyGoal = 50;

/** Level 1 starts at 0 XP, level 2 at 100, level 3 at 300, level 4 at 600. */
export const levelStart = (level: number) => 50 * level * (level - 1);
export interface Level {
  level: number;
  /** XP inside this level, and the XP that the level needs. */
  xp: number;
  size: number;
}
export function levelOf(total: number): Level {
  const xp = Math.max(0, Math.floor(total));
  const level = Math.floor((1 + Math.sqrt(1 + (4 * xp) / 50)) / 2);
  return { level, xp: xp - levelStart(level), size: levelStart(level + 1) - levelStart(level) };
}
