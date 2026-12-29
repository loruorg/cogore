import type { DayField, DayRecord } from "./day.ts";

/** Three small goals for each day. They are the same for everybody and need no server. */
export interface Quest {
  id: QuestId;
  /** The number to reach, and the number now (never above the goal). */
  goal: number;
  now: number;
  done: boolean;
}
const pool = [
  // An easy one, one that needs some focus, and one that opens another part of the site.
  [
    ["right-10", "right", 10],
    ["xp-50", "xp", 50],
    ["session-1", "sessions", 1],
    ["review-10", "reviews", 10],
  ],
  [
    ["combo-5", "combo", 5],
    ["combo-8", "combo", 8],
    ["perfect-1", "perfect", 1],
    ["session-2", "sessions", 2],
    ["right-20", "right", 20],
  ],
  [
    ["lesson-1", "lessons", 1],
    ["step-1", "steps", 1],
    ["lab-2", "labs", 2],
    ["review-20", "reviews", 20],
  ],
] as const satisfies readonly (readonly (readonly [string, DayField, number])[])[];
export type QuestId = (typeof pool)[number][number][0];

function hash(text: string): number {
  let value = 2166136261;
  for (const letter of text) value = Math.imul(value ^ letter.charCodeAt(0), 16777619);
  value ^= value >>> 15;
  return value >>> 0;
}
export function questsOf(day: string, record: DayRecord): Quest[] {
  const taken = new Set<DayField>();
  return pool.map((group, index) => {
    // Two quests of a day never count the same thing.
    const free = (group as readonly (readonly [QuestId, DayField, number])[]).filter(
      ([, field]) => !taken.has(field),
    );
    const [id, field, goal] = free[hash(`${day}/${index}`) % free.length] ?? group[0];
    taken.add(field);
    const now = Math.min(goal, record[field]);
    return { id, goal, now, done: now >= goal };
  });
}
export const questsDone = (quests: readonly Quest[]) => quests.every((quest) => quest.done);
