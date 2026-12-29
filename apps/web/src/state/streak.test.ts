import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
  accountStreak,
  localPassDays,
  readSeenStreak,
  rememberStreak,
  streakFromDays,
} from "./streak";

const range = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, i) => from + i);

describe("local Daily streak", () => {
  it("counts days in a row and is empty with no pass", () => {
    expect(streakFromDays([], 10).current).toBe(0);
    expect(streakFromDays([9, 10], 10)).toMatchObject({ current: 2, best: 2, kept: false });
    // Yesterday's pass still holds the streak today.
    expect(streakFromDays([8, 9], 10)).toMatchObject({ current: 2, kept: false });
  });

  it("earns a freeze on day 7 and uses it for one missed day", () => {
    const week = range(1, 7);
    expect(streakFromDays(week, 7)).toMatchObject({ current: 7, freezes: 1 });
    // Day 8 is missed: on day 9 the freeze covers it.
    expect(streakFromDays(week, 9)).toMatchObject({ current: 7, freezes: 0, kept: true });
    // The pass on day 9 uses the freeze and says so on that day.
    expect(streakFromDays([...week, 9], 9)).toMatchObject({ current: 8, freezes: 0, kept: true });
    expect(streakFromDays([...week, 9, 10], 10)).toMatchObject({ current: 9, kept: false });
  });

  it("keeps at most two freezes", () => {
    expect(streakFromDays(range(1, 21), 21).freezes).toBe(2);
  });

  it("names the length of a streak that ended, and the best", () => {
    const view = streakFromDays([...range(1, 5), ...range(20, 22)], 30);
    expect(view).toMatchObject({ current: 0, best: 5, ended: 3, kept: false });
    expect(streakFromDays([...range(1, 5), 20], 20)).toMatchObject({ current: 1, best: 5 });
  });

  it("counts only a pass made on the day of its Daily", () => {
    // Daily #2 is 2026-01-02 UTC.
    const days = localPassDays([
      { levelRef: "daily:2", firstPassAt: "2026-01-02T23:59:00Z" },
      { levelRef: "daily:3", firstPassAt: "2026-01-05T10:00:00Z" },
      { levelRef: "daily:4", firstPassAt: null },
      { levelRef: "signal-01", firstPassAt: "2026-01-04T10:00:00Z" },
    ]);
    expect(days).toEqual([2]);
  });
});

describe("account streak line", () => {
  const store = new Map<string, string>();
  beforeEach(() => {
    store.clear();
    Object.defineProperty(globalThis, "localStorage", {
      configurable: true,
      value: {
        getItem: (key: string) => store.get(key) ?? null,
        setItem: (key: string, value: string) => store.set(key, value),
        removeItem: (key: string) => store.delete(key),
      },
    });
  });
  afterEach(() => {
    Reflect.deleteProperty(globalThis, "localStorage");
  });
  // Daily #100 is 2026-04-10 UTC.
  const today = 100;

  it("shows the streak and the freezes left after a covered gap", () => {
    const view = accountStreak(
      { current: 12, longest: 20, freezes: 1, lastPassDate: "2026-04-08" },
      today,
      null,
      "u1",
    );
    expect(view).toMatchObject({ current: 12, freezes: 0, kept: true });
  });

  it("says how long an ended streak was when this device saw it", () => {
    rememberStreak({ current: 23, longest: 41, freezes: 0, lastPassDate: "2026-04-01" }, "u1");
    const ended = { current: 0, longest: 41, freezes: 0, lastPassDate: "2026-04-01" };
    expect(accountStreak(ended, today, readSeenStreak(), "u1")).toMatchObject({
      current: 0,
      best: 41,
      ended: 23,
    });
    // Another account on the same device does not see that number.
    expect(accountStreak(ended, today, readSeenStreak(), "u2").ended).toBe(0);
  });

  it("uses the API values for an ended streak and a used freeze", () => {
    // The API value wins over what this device saw.
    rememberStreak({ current: 9, longest: 41, freezes: 0, lastPassDate: "2026-04-01" }, "u1");
    const ended = {
      current: 0,
      longest: 41,
      freezes: 0,
      lastPassDate: "2026-04-01",
      endedAt: 23,
      freezeUsed: false,
    };
    expect(accountStreak(ended, today, readSeenStreak(), "u1")).toMatchObject({
      current: 0,
      best: 41,
      ended: 23,
      kept: false,
    });
    // On another device, with nothing seen, the line still names the ended streak.
    expect(accountStreak(ended, today, null, "u2").ended).toBe(23);
    // Null or a left-out `endedAt` means no streak ended: the line shows only the best streak.
    expect(accountStreak({ ...ended, endedAt: null }, today, readSeenStreak(), "u1").ended).toBe(0);
    const { endedAt: _, ...noEnd } = ended;
    expect(accountStreak(noEnd, today, readSeenStreak(), "u1").ended).toBe(0);
    const kept = {
      current: 8,
      longest: 8,
      freezes: 0,
      lastPassDate: "2026-04-10",
      endedAt: null,
      freezeUsed: true,
    };
    expect(accountStreak(kept, today, null, "u1")).toMatchObject({ current: 8, kept: true });
    // The API says no freeze was used, so a gap that this device saw does not count.
    rememberStreak({ current: 7, longest: 7, freezes: 1, lastPassDate: "2026-04-08" }, "u1");
    expect(accountStreak({ ...kept, freezeUsed: false }, today, readSeenStreak(), "u1").kept).toBe(
      false,
    );
    // A covered gap today still lowers the freezes left.
    const gap = { ...kept, freezes: 2, lastPassDate: "2026-04-08", freezeUsed: true };
    expect(accountStreak(gap, today, null, "u1")).toMatchObject({ freezes: 1, kept: true });
  });

  it("tells that today's pass used a freeze, also after a reload", () => {
    rememberStreak({ current: 7, longest: 7, freezes: 1, lastPassDate: "2026-04-08" }, "u1");
    const after = { current: 8, longest: 8, freezes: 0, lastPassDate: "2026-04-10" };
    expect(accountStreak(after, today, readSeenStreak(), "u1").kept).toBe(true);
    rememberStreak(after, "u1");
    expect(accountStreak(after, today, readSeenStreak(), "u1").kept).toBe(true);
    // The next day it is a plain streak line again.
    const next = { current: 9, longest: 9, freezes: 0, lastPassDate: "2026-04-11" };
    rememberStreak(next, "u1");
    expect(accountStreak(next, today + 1, readSeenStreak(), "u1").kept).toBe(false);
  });
});
