import { describe, expect, it } from "vitest";
import { goalView } from "./WeeklyGoal";

const goal = (days: number | null, activeDays: number, met = false) => ({
  weekStart: "2026-10-12",
  active: [],
  activeDays,
  days,
  met,
});

describe("goalView", () => {
  it("shows 3 or 5 pads with the active days filled", () => {
    expect(goalView(goal(3, 2))).toEqual({ days: 3, count: 2, met: false });
    expect(goalView(goal(5, 0))).toEqual({ days: 5, count: 0, met: false });
  });

  it("caps the filled pads at the goal and marks it met", () => {
    expect(goalView(goal(3, 6, true))).toEqual({ days: 3, count: 3, met: true });
  });

  it("shows no pads when the goal is off or unknown", () => {
    expect(goalView(null)).toBeNull();
    expect(goalView(goal(null, 2))).toBeNull();
    expect(goalView(goal(4, 2))).toBeNull();
  });
});
