import { expect, it } from "vitest";
import { lessonDepths } from "./depth.ts";
import type { LessonState } from "./progress.ts";

const lessons = new Map<string, LessonState>([
  ["read", { status: "done", at: "" }],
  ["pass", { status: "skipped", at: "", reason: { kind: "answers", right: 2, asked: 2 } }],
  ["related", { status: "skipped", at: "", reason: { kind: "needed-by", lessons: ["x", "y"] } }],
  ["self", { status: "skipped", at: "", reason: { kind: "self" } }],
  ["failed", { status: "reopened", at: "" }],
]);
const schedule = { phase: "review", reps: 1, first: "today" } as const;

it("keeps an exercise attempt separate from reading and placement", () => {
  const depths = lessonDepths(
    lessons,
    [
      { lesson: "test", source: "placement" },
      { lesson: "try", source: "lesson" },
      { lesson: "try", source: "lesson" },
    ],
    new Map(),
  );
  expect(depths.get("read")).toMatchObject({ read: true, practiced: false, kept: false });
  expect(depths.get("try")).toMatchObject({ read: false, practiced: true });
  expect(depths.has("test")).toBe(false);
  expect(depths.get("pass")).toMatchObject({ read: false, proved: true });
  expect(depths.get("related")?.proved).toBe(true);
  expect(depths.get("self")?.proved).toBe(false);
});

it("counts active rated cards, including missed questions, until review reopens a lesson", () => {
  const depths = lessonDepths(
    lessons,
    [],
    new Map([
      ["lesson:read/c", { schedule }],
      ["question:pass/q", { schedule }],
      ["lesson:failed/c", { schedule }],
      ["lesson:related/c", { schedule: { ...schedule, first: "", reps: 1 } }],
      ["lesson:self/c", { schedule, paused: true }],
      ["lesson:try/c", { schedule: { phase: "relearning", reps: 3, first: "today" } }],
      ["own:note/c", { schedule }],
    ]),
  );
  expect([...depths].filter(([, value]) => value.kept).map(([id]) => id)).toEqual(["read", "pass"]);
});
