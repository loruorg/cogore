import { addDays, type DayRecord, shiftDay, weekOf } from "./day.ts";

export const weeklyGoal = 4;

/** A first attempt counts toward the week even if it earned no XP. */
const studied = (record: DayRecord) => record.xp > 0 || record.answers > 0;

/** The records already include all devices. A freeze never counts as study. */
export function studyCalendar(records: ReadonlyMap<string, DayRecord>, today: string) {
  const monday = weekOf(today);
  const previous = shiftDay(monday, -7);
  const start = shiftDay(today, -29);
  const recent: DayRecord[] = [];
  const days = new Set<string>();
  let thisWeek = 0;
  let lastWeek = 0;
  let first: string | undefined;
  let last: string | undefined;
  for (const [date, record] of records) {
    if (date > today || !studied(record)) continue;
    if (!first || first > date) first = date;
    if (date < today && (!last || date > last)) last = date;
    if (date < start) continue;
    days.add(date);
    recent.push(record);
    if (date >= monday) thisWeek++;
    else if (date >= previous) lastWeek++;
  }
  const weekday = new Date(`${today}T00:00:00Z`).getUTCDay() || 7;
  const remaining = 7 - weekday + Number(!days.has(today));
  return {
    days,
    firstDay: first === today,
    returning: !!last && last < shiftDay(today, -2) && !days.has(today),
    week: {
      days: thisWeek,
      reached: thisWeek >= weeklyGoal,
      possible: thisWeek + remaining >= weeklyGoal,
      last: first && first < monday ? lastWeek : undefined,
    },
    month: { start, total: addDays(recent) },
  };
}

export type StudyCalendar = ReturnType<typeof studyCalendar>;
