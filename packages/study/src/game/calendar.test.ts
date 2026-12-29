import { describe, expect, it } from "vitest";
import { addDays, earn, emptyDay, shiftDay, studyCalendar } from "./index.ts";

const monday = "2026-12-28";
const date = (offset: number) => shiftDay(monday, offset);
const study = { ...emptyDay, ...earn({ act: "lesson" }) };
const calendar = (today: number, ...offsets: number[]) =>
  studyCalendar(new Map(offsets.map((offset) => [date(offset), study])), date(today));

describe("study days", () => {
  it("has no activity on a visit or after a clock jump from the future", () => {
    const empty = calendar(0, 2);
    expect(empty.days.size).toBe(0);
    expect(empty.firstDay).toBe(false);
    expect(empty.week).toMatchObject({ days: 0, reached: false, last: undefined });
    expect(empty.month.total).toEqual(emptyDay);
    expect(calendar(0, 0, 2).firstDay).toBe(true);
  });

  it("counts a wrong answer as work, combines devices and ignores a blank day", () => {
    const result = studyCalendar(
      new Map([
        [date(0), addDays([study, study])],
        [date(1), addDays([earn({ act: "answer", right: false })])],
        [date(2), emptyDay],
      ]),
      date(2),
    );
    expect(result.week.days).toBe(2);
    expect(result.days).toEqual(new Set([date(0), date(1)]));
    expect(result.month.total).toMatchObject({ lessons: 2, xp: 40, answers: 1 });
  });

  it("welcomes a learner after two days off until the next attempt", () => {
    expect(calendar(2, 0).returning).toBe(false);
    expect(calendar(3, 0).returning).toBe(true);
    expect(calendar(3, 0, 3).returning).toBe(false);
    expect(calendar(90, 0).returning).toBe(true);
    expect(calendar(90, 0, 90).firstDay).toBe(false);
  });

  it("counts any four days across New Year and keeps the whole previous week on Monday", () => {
    expect(calendar(6, 0, 2, 4).week.reached).toBe(false);
    expect(calendar(6, 0, 2, 4, 6).week).toMatchObject({ days: 4, reached: true, last: undefined });
    expect(calendar(7, 7, 6, 4, 0, 2).week).toMatchObject({ days: 1, reached: false, last: 4 });
    expect(calendar(14, 0).week.last).toBe(0);
    expect(calendar(6, 0, 1, 2, 3, 4, 5, 6).week.days).toBe(7);
  });

  it("does not ask for four days when the week has too few days left", () => {
    expect(calendar(3).week.possible).toBe(true);
    expect(calendar(3, 3).week.possible).toBe(true);
    expect(calendar(4, 4).week.possible).toBe(false);
    expect(calendar(6, 0, 1, 2).week.possible).toBe(true);
    expect(calendar(6, 0, 1, 6).week.possible).toBe(false);
  });

  it("includes today and the previous 29 local dates only", () => {
    const result = calendar(30, 0, 1, 15, 30, 31);
    expect(result.month.start).toBe(date(1));
    expect(result.days.size).toBe(3);
    expect(result.month.total.lessons).toBe(3);
  });

  it("counts a course proof as one step", () => {
    expect(earn({ act: "step", kind: "proof" })).toEqual({ steps: 1, xp: 50 });
  });
});
