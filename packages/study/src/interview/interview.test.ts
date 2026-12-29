import { describe, expect, it } from "vitest";
import {
  goToPhase,
  lessonsForRow,
  levelOf,
  pauseClock,
  resumeClock,
  roundScore,
  spentAt,
  spokenIsGood,
  startClock,
} from "./index.ts";

const row = (id: string, weight: number, criterion = id) => ({
  id,
  weight,
  criterion,
  weak: "-",
  senior: "-",
  staff: "-",
});

describe("the round clock", () => {
  it("counts each phase, stops in a pause and can go back", () => {
    let clock = startClock(3, 0);
    clock = goToPhase(clock, 1, 1000);
    clock = pauseClock(clock, 1500);
    expect(spentAt(clock, 9000)).toEqual([1000, 500, 0]);
    clock = resumeClock(clock, 9000);
    clock = goToPhase(clock, 0, 9100);
    expect(spentAt(clock, 9400)).toEqual([1300, 600, 0]);
  });
  it("stays inside the plan and stays paused", () => {
    const clock = goToPhase(pauseClock(startClock(2, 0), 10), 9, 50);
    expect(clock).toEqual({ phase: 1, spent: [10, 0], since: null });
  });
});

describe("the score", () => {
  const rubric = [row("a", 0.5), row("b", 0.3), row("c", 0.2)];
  it("weighs the rows", () => {
    expect(roundScore(rubric, { a: "staff", b: "staff", c: "staff" })).toBeCloseTo(1);
    expect(roundScore(rubric, { a: "senior", b: "senior", c: "senior" })).toBeCloseTo(0.5);
    expect(roundScore(rubric, { a: "staff" })).toBeCloseTo(0.5);
    expect(roundScore(rubric, {})).toBe(0);
  });
  it("names the level", () => {
    expect([0, 0.39, 0.4, 0.74, 0.75].map(levelOf)).toEqual([
      "weak",
      "weak",
      "senior",
      "senior",
      "staff",
    ]);
  });
  it("finds the lesson of a weak row", () => {
    const lessons = [
      { id: "job-scheduling", text: "Gang scheduling, queues, preemption and quotas" },
      { id: "capacity-and-cost", text: "Capacity planning: buy, rent and the price of a FLOP" },
    ];
    expect(lessonsForRow(row("x", 1, "Sets quotas in the scheduler"), lessons)).toEqual([
      "job-scheduling",
    ]);
    expect(lessonsForRow(row("x", 1, "Nothing alike"), lessons)).toEqual(["job-scheduling"]);
  });
  it("needs most strong marks and no weak one", () => {
    expect(spokenIsGood(3, 5, 0)).toBe(true);
    expect(spokenIsGood(2, 5, 0)).toBe(false);
    expect(spokenIsGood(5, 5, 1)).toBe(false);
  });
});
