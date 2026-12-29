import { describe, expect, it } from "vitest";
import { translator } from "../../lib/i18n-core";
import type { StudySnapshot } from "../../state/study";
import type { HomePath } from "../landing/study-home";
import { nextAction, readyCards } from "./next";

const t = translator();
const steps: HomePath["modules"][number] = [
  ["lesson:a", 15, "Logs", "/lessons/a"],
  ["lesson:b", 12, "Vectors", "/lessons/b"],
];
const study: StudySnapshot = { ready: true, lessons: new Map(), steps: new Set() };
const reopened: StudySnapshot = {
  ...study,
  lessons: new Map([["b", { status: "reopened", at: "2027-01-01" }]]),
};

describe("next study activity", () => {
  it("uses the review scheduler before showing a review link", () => {
    const hour = 3_600_000;
    const session = { queue: [], learning: [{ key: "a", due: hour }] };
    expect(readyCards(session, [], 0)).toBeNull();
    expect(readyCards(session, [], hour)).toMatchObject({ count: 1 });
    expect(readyCards({ ...session, queue: ["b"] }, [], 0)).toMatchObject({ count: 1 });
  });
  it("offers a scheduled card before a reopened lesson, then fresh cards", () => {
    const due = { count: 1, scheduled: true };
    expect(nextAction(steps, steps[0], reopened, due, t)).toMatchObject({
      href: "/review",
      label: "Review 1 card",
    });
    const fresh = { count: 2, scheduled: false };
    expect(nextAction(steps, steps[0], reopened, fresh, t).href).toBe("/lessons/b");
    expect(nextAction(steps, steps[0], study, fresh, t).label).toBe("Review 2 cards");
  });
  it("continues the path or offers a new one when nothing is due", () => {
    expect(nextAction(steps, steps[0], study, null, t).href).toBe("/lessons/a");
    expect(nextAction(steps, undefined, study, null, t).href).toBe("/paths");
  });
});
