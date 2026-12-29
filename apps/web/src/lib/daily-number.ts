/**
 * The daily number is the permanent key of a daily board: addresses (`/daily/{n}`), results,
 * shares and progress use it. It counts UTC days from 2026-01-01, which is before the first
 * public board, so it is not a count of boards. Never show it: show `dailyDay`. The API and
 * the worker use the same rule (`crates/worker/src/daily/jobs.rs`,
 * `crates/api/src/handlers/daily_admin.rs`).
 *
 * The number says which board is due. It does not prove that the board is published:
 * only the API knows that.
 */
const epoch = Date.UTC(2026, 0, 1);
const day = 86_400_000;
/** The key of the first public board, 2026-10-16. */
export const FIRST_DAILY = 289;

/** The daily number for the UTC date of `now`, or `undefined` before day one. */
export function dailyNumber(now: Date | number = Date.now()): number | undefined {
  const time = typeof now === "number" ? now : now.getTime();
  if (!Number.isFinite(time)) return undefined;
  const n = Math.floor((time - epoch) / day) + 1;
  return n > 0 ? n : undefined;
}

/** The UTC day of a daily board, for example `2026-12-29`. */
export const dailyDate = (n: number): string =>
  new Date(epoch + (n - 1) * day).toISOString().slice(0, 10);

/** The date of a daily board in words, for example "Dec 29, 2026". */
export function dailyDay(
  n: number,
  locale: string,
  style: Intl.DateTimeFormatOptions = { dateStyle: "medium" },
): string {
  return new Intl.DateTimeFormat(locale, { ...style, timeZone: "UTC" }).format(
    epoch + (n - 1) * day,
  );
}

/** Milliseconds until the next 00:00 UTC, when the next daily board opens. */
export function msUntilNextDaily(now: Date | number = Date.now()): number {
  const time = typeof now === "number" ? now : now.getTime();
  return day - (((time % day) + day) % day);
}

/** Whole hours and minutes left, rounded up to the next minute. */
export function timeLeft(now: Date | number = Date.now()): { hours: number; minutes: number } {
  const minutes = Math.ceil(msUntilNextDaily(now) / 60_000);
  return { hours: Math.floor(minutes / 60), minutes: minutes % 60 };
}
