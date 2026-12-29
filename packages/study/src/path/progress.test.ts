import { expect, it } from "vitest";
import { type LessonStatus, pathProgress, stepParts } from "./progress.ts";
import type { Step } from "./schema.ts";

const path = {
  id: "p",
  modules: [
    { id: "one", steps: [{ lesson: "a" }, { lesson: "b" }] },
    { id: "two", steps: [{ lesson: "c" }, { level: "cache" }] },
    { id: "three", steps: [{ lesson: "d" }, { drill: "loss" }] },
  ],
};
const status = (states: Record<string, LessonStatus>) => (step: Step) =>
  states[stepParts(step)[1]] ?? "open";

it("counts modules, minutes and the next step", () => {
  const progress = pathProgress(
    path,
    status({ a: "skipped", b: "skipped", c: "done", d: "reopened" }),
    () => 10,
  );
  expect(progress.modules.map((module) => module.status)).toEqual([
    "skipped",
    "started",
    "started",
  ]);
  expect(progress).toMatchObject({ total: 6, done: 1, skipped: 2, reopened: 1, minutesLeft: 30 });
  expect(progress.next).toEqual({ module: "two", step: { level: "cache" } });
});
it("ends with no next step", () => {
  const progress = pathProgress(path, () => "done");
  expect(progress.next).toBeNull();
  expect(progress.modules.every((module) => module.status === "done")).toBe(true);
});
