import { describe, expect, it } from "vitest";
import {
  addDays,
  dayOf,
  emptyDay,
  levelOf,
  levelStart,
  medalIds,
  medalsOf,
  questsOf,
  shiftDay,
  streakOf,
  weekOf,
} from "./index.ts";

const run = (start: string, count: number) =>
  Array.from({ length: count }, (_, index) => shiftDay(start, index));

describe("days", () => {
  it("adds the records of two devices, and keeps the best row", () => {
    const day = addDays([
      { xp: 30, right: 3, combo: 3 },
      { xp: 20, right: 2, combo: 7, chest: 1 },
    ]);
    expect(day).toEqual({ ...emptyDay, xp: 50, right: 5, combo: 7, chest: 1 });
    expect(addDays([{ xp: Number.NaN, right: -4 }])).toEqual(emptyDay);
  });
  it("names the local day and moves over a clock change and a year", () => {
    expect(dayOf(new Date(2026, 11, 9, 23, 59))).toBe("2026-12-09");
    expect(shiftDay("2026-12-31", 1)).toBe("2027-01-01");
    expect(shiftDay("2026-03-29", 1)).toBe("2026-03-30");
    expect(weekOf("2027-01-03")).toBe("2026-12-28");
    expect(weekOf("2026-12-28")).toBe("2026-12-28");
  });
});

describe("streak", () => {
  it("waits for today and does not end before the day ends", () => {
    const days = run("2026-12-01", 3);
    expect(streakOf(days, "2026-12-04")).toMatchObject({ days: 3, today: false, freezes: 1 });
    expect(streakOf(days, "2026-12-03")).toMatchObject({ days: 3, today: true });
    expect(streakOf([], "2026-12-04")).toMatchObject({ days: 0, longest: 0, freezes: 1 });
  });
  it("a freeze saves a missed day, and two missed days end a new streak", () => {
    const days = [...run("2026-12-01", 3), "2026-12-05"];
    expect(streakOf(days, "2026-12-05")).toMatchObject({
      days: 4,
      freezes: 0,
      frozen: ["2026-12-04"],
    });
    const late = [...run("2026-12-01", 3), "2026-12-06"];
    expect(streakOf(late, "2026-12-06")).toMatchObject({ days: 1, longest: 3, freezes: 1 });
  });
  it("gives a freeze for 7 active days and holds at most 2", () => {
    expect(streakOf(run("2026-12-01", 6), "2026-12-06")).toMatchObject({
      freezes: 1,
      nextFreeze: 1,
    });
    expect(streakOf(run("2026-12-01", 7), "2026-12-07")).toMatchObject({
      freezes: 2,
      nextFreeze: 0,
    });
    expect(streakOf(run("2026-11-01", 40), "2026-12-10").freezes).toBe(2);
  });
  it("ignores a day in the future of a wrong clock", () => {
    expect(streakOf(["2026-12-01", "2031-01-01"], "2026-12-01").days).toBe(1);
  });
});

describe("levels, quests and medals", () => {
  it("each level starts where the one before ends", () => {
    expect([1, 2, 3, 4].map(levelStart)).toEqual([0, 100, 300, 600]);
    expect(levelOf(0)).toEqual({ level: 1, xp: 0, size: 100 });
    for (let level = 1; level < 200; level++) {
      expect(levelOf(levelStart(level)).level).toBe(level);
      expect(levelOf(levelStart(level + 1) - 1).level).toBe(level);
    }
  });
  it("gives three different quests a day, and each quest comes up in a year", () => {
    const seen = new Set<string>();
    for (const day of run("2027-01-01", 365)) {
      const quests = questsOf(day, emptyDay);
      expect(new Set(quests.map((quest) => quest.id)).size).toBe(3);
      for (const quest of quests) seen.add(quest.id);
    }
    expect(seen.size).toBe(13);
    const full = questsOf("2027-01-01", {
      ...emptyDay,
      xp: 999,
      right: 99,
      sessions: 9,
      reviews: 99,
      combo: 30,
      perfect: 3,
      lessons: 3,
      steps: 3,
      labs: 4,
    });
    expect(full.every((quest) => quest.done && quest.now === quest.goal)).toBe(true);
  });
  it("a medal shows the way to it", () => {
    const medals = medalsOf({
      total: { ...emptyDay, right: 40 },
      streak: streakOf(run("2026-12-01", 7), "2026-12-07"),
      paths: 0,
      modules: 0,
      levels: 0,
    });
    expect(medals).toHaveLength(medalIds.length);
    expect(medals.find((medal) => medal.id === "right-100")).toMatchObject({ now: 40 });
    expect(medals.filter((medal) => medal.earned).map((medal) => medal.id)).toEqual([
      "streak-3",
      "streak-7",
    ]);
  });
});
