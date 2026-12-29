import {
  type Act,
  addDays,
  type DailyGoal,
  type DayRecord,
  dailyGoals,
  dayOf,
  defaultGoal,
  earn,
  emptyDay,
  type Level,
  levelOf,
  type Quest,
  questsDone,
  questsOf,
  type Streak,
  type StudyCalendar,
  streakOf,
  studyCalendar,
} from "@cogore/study/game";
import { type Change, saveRows, studyOwner, subscribeStudy } from "./study";
import { studyDb } from "./study-db";

/**
 * XP, streak, daily goal and quests of this device or account. study.ts and study-review.ts
 * call `reward` for each act, so a page only shows the result.
 *
 * Read: `await loadGame()`, then `gameSnapshot()`, and `subscribeGame(listener)`.
 */
export interface GameSnapshot {
  ready: boolean;
  /** The local day of the snapshot. */
  day: string;
  today: DayRecord;
  total: DayRecord;
  /** XP of each day with a record. */
  days: ReadonlyMap<string, number>;
  calendar: StudyCalendar;
  goal: DailyGoal;
  goalDone: boolean;
  level: Level;
  streak: Streak;
  quests: readonly Quest[];
}
/** What an act changed. A page can celebrate each part once. */
export interface Reward {
  xp: number;
  before: GameSnapshot;
  after: GameSnapshot;
  /** The act finished the daily goal, started the day of the streak, or reached a level. */
  goal: boolean;
  streak: boolean;
  level: boolean;
  /** The act finished the third quest and opened the chest. */
  chest: boolean;
}

const make = (
  records: ReadonlyMap<string, readonly Partial<DayRecord>[]>,
  goal: DailyGoal,
  day: string,
  ready: boolean,
): GameSnapshot => {
  const byDay = new Map([...records].map(([name, list]) => [name, addDays(list)]));
  const today = byDay.get(day) ?? emptyDay;
  const total = addDays(byDay.values());
  const active = [...byDay].filter(([, record]) => record.xp > 0);
  return {
    ready,
    day,
    today,
    total,
    days: new Map(active.map(([name, record]) => [name, record.xp])),
    calendar: studyCalendar(byDay, day),
    goal,
    goalDone: today.xp >= goal,
    level: levelOf(total.xp),
    streak: streakOf(
      active.map(([name]) => name),
      day,
    ),
    quests: questsOf(day, today),
  };
};
let loadedFor: string | undefined;
let snapshot = make(new Map(), defaultGoal, dayOf(Date.now()), false);
const listeners = new Set<() => void>();
export const gameSnapshot = () => snapshot;
export function subscribeGame(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

const goalKey = "daily-goal";
/** A short random name for this browser. It is not tied to a person or a device model. */
function device(): string {
  const key = "cogore:study-device";
  try {
    const stored = localStorage.getItem(key);
    if (stored) return stored;
    const made = crypto.randomUUID().slice(0, 8);
    localStorage.setItem(key, made);
    return made;
  } catch {
    return "tab";
  }
}

async function read(): Promise<GameSnapshot> {
  const owner = studyOwner();
  const db = await studyDb();
  const [rows, goal] = await Promise.all([
    db.list(owner, "day"),
    db.get(owner, "setting", goalKey),
  ]);
  if (owner !== studyOwner()) return read();
  loadedFor = owner;
  const records = new Map<string, Partial<DayRecord>[]>();
  for (const row of rows) {
    const day = row.key.slice(0, 10);
    records.set(day, [...(records.get(day) ?? []), row.value as Partial<DayRecord>]);
  }
  const chosen = (goal?.deleted ? undefined : goal?.value) as { xp?: number } | undefined;
  snapshot = make(
    records,
    dailyGoals.find((value) => value === chosen?.xp) ?? defaultGoal,
    dayOf(Date.now()),
    true,
  );
  for (const listener of [...listeners]) listener();
  return snapshot;
}
export const refreshGame = read;
export const loadGame = () =>
  snapshot.ready && loadedFor === studyOwner() && snapshot.day === dayOf(Date.now())
    ? Promise.resolve(snapshot)
    : read();
if (typeof document !== "undefined") {
  subscribeStudy(() => void read().catch(() => {}));
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) void loadGame().catch(() => {});
  });
}

export const setDailyGoal = (xp: DailyGoal) =>
  saveRows([{ kind: "setting", key: goalKey, value: { xp } }]);

/** One act at a time: each one reads the record that the act before it wrote. */
let queue: Promise<unknown> = Promise.resolve();
/** Adds the XP of an act to today, with the rows of the act itself, and says what changed. */
export function reward(act: Act, changes: readonly Change[] = []): Promise<Reward> {
  const next = queue.catch(() => {}).then(() => apply(act, changes));
  queue = next;
  return next;
}
async function apply(act: Act, changes: readonly Change[]): Promise<Reward> {
  // Another tab or a sync can have changed the day since the last read.
  const before = await read();
  const key = `${before.day}/${device()}`;
  const stored = await (await studyDb()).get(studyOwner(), "day", key);
  const mine = stored && !stored.deleted ? (stored.value as Partial<DayRecord>) : {};
  let value = addDays([mine, earn(act)]);
  // The third quest opens the chest at once, once a day on all devices.
  const quests = questsOf(before.day, addDays([before.today, earn(act)]));
  const chest = !before.today.chest && questsDone(quests);
  if (chest) value = addDays([value, earn({ act: "chest" })]);
  await saveRows([...changes, { kind: "day", key, value }]);
  const after = await read();
  const result: Reward = {
    xp: after.today.xp - before.today.xp,
    before,
    after,
    goal: after.goalDone && !before.goalDone,
    streak: after.streak.today && !before.streak.today,
    level: after.level.level > before.level.level,
    chest,
  };
  if (typeof document !== "undefined")
    document.dispatchEvent(new CustomEvent<Reward>("cogore:reward", { detail: result }));
  return result;
}
