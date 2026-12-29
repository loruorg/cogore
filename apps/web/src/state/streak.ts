import { dailyNumber } from "../lib/daily-number";

/**
 * Daily streaks. A streak counts days with a Daily pass. One
 * freeze comes with every 7th day of a streak, at most 2 are kept, and a missed day uses
 * one. This is the same rule as the server (`crates/api/src/handlers/runs.rs`), so a
 * guest's local streak and an account streak read the same way.
 */
export interface StreakView {
  /** Days in the streak now. 0 when there is no streak. */
  current: number;
  best: number;
  /** Freezes left after the days that a freeze covers now. */
  freezes: number;
  /** A freeze kept the streak: a missed day is covered now, or today's pass used one. */
  kept: boolean;
  /** The length of the streak that ended, when it is known. 0 when it is not known. */
  ended: number;
}

const none: StreakView = { current: 0, best: 0, freezes: 0, kept: false, ended: 0 };

/** The streak from the Daily numbers of passed days, as seen on Daily number `today`. */
export function streakFromDays(days: Iterable<number>, today: number): StreakView {
  const sorted = [...new Set(days)]
    .filter((day) => Number.isSafeInteger(day) && day > 0 && day <= today)
    .sort((a, b) => a - b);
  let current = 0,
    best = 0,
    freezes = 0,
    bridged = false,
    last: number | null = null;
  for (const day of sorted) {
    const missed = last === null ? Number.POSITIVE_INFINITY : day - last - 1;
    bridged = false;
    if (missed <= freezes) {
      current += 1;
      freezes -= missed;
      bridged = missed > 0;
    } else current = 1;
    if (current % 7 === 0) freezes = Math.min(2, freezes + 1);
    best = Math.max(best, current);
    last = day;
  }
  if (last === null) return none;
  const missed = today - last - 1;
  if (missed > freezes) return { current: 0, best, freezes, kept: false, ended: current };
  const covered = Math.max(0, missed);
  return {
    current,
    best,
    freezes: freezes - covered,
    kept: covered > 0 || (bridged && last === today),
    ended: 0,
  };
}

/** The Daily numbers of local passes made on the day of that Daily (practice runs on an
 * old Daily do not count). */
export function localPassDays(
  entries: readonly { levelRef: string; firstPassAt?: string | null | undefined }[],
): number[] {
  const days: number[] = [];
  for (const entry of entries) {
    const match = /^daily:([1-9][0-9]{0,9})$/.exec(entry.levelRef);
    if (!match || !entry.firstPassAt) continue;
    const day = Number(match[1]);
    if (dailyNumber(Date.parse(entry.firstPassAt)) === day) days.push(day);
  }
  return days;
}

/** The account streak from `/v1/me/progression`. */
export interface AccountStreak {
  current: number;
  longest: number;
  freezes: number;
  lastPassDate?: string | null;
  /** The length of the streak that ended. Null while a streak runs or when none ended. */
  endedAt?: number | null;
  /** A freeze covered the last gap, now or before the last pass. */
  freezeUsed?: boolean;
}
/** What this device last saw of an account streak. It names the length of a streak that
 * ended, and the streak before today's pass. Only an old API response, with no `endedAt`
 * and no `freezeUsed`, needs it. */
export interface SeenStreak {
  user: string;
  current: number;
  lastPassDate: string;
  prior?: { current: number; lastPassDate: string };
}
const seenKey = "cogore:streak-seen";

const dayOfDate = (date: string | null | undefined) =>
  date && /^\d{4}-\d{2}-\d{2}$/.test(date)
    ? dailyNumber(Date.parse(`${date}T12:00:00Z`))
    : undefined;

export function accountStreak(
  value: AccountStreak,
  today: number,
  seen: SeenStreak | null,
  user: string,
): StreakView {
  const last = dayOfDate(value.lastPassDate);
  const mine = seen && seen.user === user ? seen : null;
  // The API names the ended streak and a used freeze. It can leave out a null `endedAt`,
  // so `freezeUsed` marks a new response. Only an old response leaves both to this device.
  const fromApi = value.freezeUsed !== undefined || value.endedAt !== undefined;
  if (value.current === 0) {
    const ended = fromApi
      ? (value.endedAt ?? 0)
      : mine && mine.lastPassDate === value.lastPassDate && mine.current > 0
        ? mine.current
        : 0;
    return { current: 0, best: value.longest, freezes: value.freezes, kept: false, ended };
  }
  const missed = last === undefined ? 0 : Math.max(0, today - last - 1);
  const freezes = Math.max(0, value.freezes - missed);
  if (fromApi)
    return {
      current: value.current,
      best: value.longest,
      freezes,
      kept: value.freezeUsed ?? false,
      ended: 0,
    };
  // Today's pass used a freeze when it followed a gap that this device saw.
  const before = mine && mine.lastPassDate === value.lastPassDate ? mine.prior : mine;
  const previous = dayOfDate(before?.lastPassDate);
  const bridged =
    last === today &&
    before !== undefined &&
    before !== null &&
    previous !== undefined &&
    today - previous > 1 &&
    value.current === before.current + 1;
  return {
    current: value.current,
    best: value.longest,
    freezes,
    kept: missed > 0 || bridged,
    ended: 0,
  };
}

function isRun(value: unknown): value is { current: number; lastPassDate: string } {
  return (
    !!value &&
    typeof value === "object" &&
    "current" in value &&
    "lastPassDate" in value &&
    typeof value.current === "number" &&
    typeof value.lastPassDate === "string"
  );
}

export function readSeenStreak(): SeenStreak | null {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(seenKey) ?? "null");
    if (isRun(value) && "user" in value && typeof value.user === "string")
      return {
        user: value.user,
        current: value.current,
        lastPassDate: value.lastPassDate,
        ...("prior" in value && isRun(value.prior)
          ? { prior: { current: value.prior.current, lastPassDate: value.prior.lastPassDate } }
          : {}),
      };
  } catch {
    // A broken or blocked store only hides the "ended at" number.
  }
  return null;
}

/** Keep the last running streak, so a later break can say how long it was. */
export function rememberStreak(value: AccountStreak, user: string) {
  if (!value.current || !value.lastPassDate) return;
  const old = readSeenStreak();
  const mine = old && old.user === user ? old : null;
  const prior =
    mine && mine.lastPassDate === value.lastPassDate
      ? mine.prior
      : mine
        ? { current: mine.current, lastPassDate: mine.lastPassDate }
        : undefined;
  const seen: SeenStreak = {
    user,
    current: value.current,
    lastPassDate: value.lastPassDate,
    ...(prior ? { prior } : {}),
  };
  try {
    localStorage.setItem(seenKey, JSON.stringify(seen));
  } catch {
    // Not stored: the line still shows the best streak.
  }
}
