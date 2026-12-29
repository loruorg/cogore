/**
 * What the learner did on one calendar day, on one device. Each device writes only its own
 * record, so two devices never overwrite each other, and a day is the sum of its records.
 */
export interface DayRecord {
  xp: number;
  /** Questions with an answer, in lessons, sessions, skip tests and drills. */
  answers: number;
  right: number;
  /** Lessons that the learner finished for the first time. */
  lessons: number;
  /** Workshops, cases, drills of a path, code problems and board levels, the first time. */
  steps: number;
  /** Review cards with a rating. */
  reviews: number;
  /** Practice sessions with every exercise done, and those with no mistake. */
  sessions: number;
  perfect: number;
  /** Labs that the learner changed. */
  labs: number;
  /** The longest row of right answers. */
  combo: number;
  /** 1 when the chest of the daily quests is open. */
  chest: number;
}
export type DayField = keyof DayRecord;

export const emptyDay: DayRecord = {
  xp: 0,
  answers: 0,
  right: 0,
  lessons: 0,
  steps: 0,
  reviews: 0,
  sessions: 0,
  perfect: 0,
  labs: 0,
  combo: 0,
  chest: 0,
};
/** These hold the best value of a day. The others count. */
const best: ReadonlySet<DayField> = new Set(["combo", "chest"]);

export function addDays(records: Iterable<Partial<DayRecord>>): DayRecord {
  const sum = { ...emptyDay };
  for (const record of records)
    for (const field of Object.keys(emptyDay) as DayField[]) {
      const value = Math.max(0, Number(record[field] ?? 0) || 0);
      sum[field] = best.has(field) ? Math.max(sum[field], value) : sum[field] + value;
    }
  return sum;
}

/** The calendar day at the place of the learner, as `2026-12-29`. */
export function dayOf(time: Date | number): string {
  const date = new Date(time);
  const two = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}
/** The day `count` days after `day`. It works in UTC, so a clock change moves nothing. */
export function shiftDay(day: string, count: number): string {
  return new Date(Date.parse(`${day}T00:00:00Z`) + count * 86_400_000).toISOString().slice(0, 10);
}
/** Monday of the week of `day`. */
export function weekOf(day: string): string {
  const weekday = (new Date(`${day}T00:00:00Z`).getUTCDay() + 6) % 7;
  return shiftDay(day, -weekday);
}
