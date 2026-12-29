import { join } from "node:path";
import * as v from "valibot";
import { expect, it } from "vitest";
import { parseFile, studyFolder } from "../load.ts";
import { lessonIds, pathErrors } from "./catalog.ts";
import { pathProgress, stepParts } from "./progress.ts";
import { resolvePaths, stepOf } from "./resolve.ts";
import { CourseSchema, PathSchema } from "./schema.ts";

const folder = studyFolder();
const role = parseFile(PathSchema, join(folder, "paths/senior-engineer.yaml"));
const courses = role.sequence.flatMap((stage) =>
  "course" in stage
    ? [parseFile(CourseSchema, join(folder, "courses", `${stage.course}.yaml`))]
    : [],
);
const cases = new Set([
  "three-teams-one-cluster",
  "inherit-late-project",
  "replace-the-shared-scheduler",
]);

it("requires an entry level, a destination, two courses and a final project", () => {
  for (const change of [
    { from: "" },
    { to: "" },
    { sequence: [{ course: "a" }, { case: "b" }] },
    { proof: { lesson: "x" } },
  ])
    expect(v.safeParse(PathSchema, { ...role, ...change }).success).toBe(false);
  expect(pathErrors(role, courses, cases, new Set())).toEqual([]);
  expect(
    pathErrors(
      { ...role, sequence: [...role.sequence, { course: "direction" }, { course: "other" }] },
      courses,
      new Set(),
      new Set(),
    ),
  ).toEqual(
    expect.arrayContaining([
      "Repeated stage direction.",
      "Unknown course other.",
      "Unknown case inherit-late-project.",
    ]),
  );
});

it("keeps old progress, counts shared lessons once and requires the mixed tests and final case", () => {
  const { paths, courses: resolved } = resolvePaths(
    { paths: [role], courses },
    (kind, id) => ({ title: id, minutes: 2, href: `/${kind}/${id}` }),
    ({ id }) => ({ title: id, minutes: 6, href: `/courses/${id}/proof` }),
  );
  const path = paths[0];
  if (!path) throw new Error("No path");
  const steps = path.modules.flatMap((stage) => stage.steps);
  expect(steps.filter((step) => step.kind === "lesson").map(({ id }) => id)).toEqual(
    lessonIds(role, courses),
  );
  expect(steps.filter(({ id }) => id === "staff-scope")).toHaveLength(1);
  expect(steps.at(-1)).toMatchObject({ kind: "case", id: "replace-the-shared-scheduler" });
  const shape = {
    id: path.id,
    modules: path.modules.map(({ id, steps }) => ({ id, steps: steps.map(stepOf) })),
  };
  const passed = new Set(["lesson:staff-scope", "case:three-teams-one-cluster"]);
  const before = pathProgress(shape, (step) =>
    passed.has(stepParts(step).join(":")) ? "done" : "open",
  );
  expect(before.done).toBe(2);
  for (const course of resolved) {
    const proof = course.modules.at(-1)?.steps.at(-1);
    expect(proof).toMatchObject({ kind: "proof", id: course.id });
    for (const step of course.modules.flatMap((module) => module.steps))
      passed.add(`${step.kind}:${step.id}`);
  }
  passed.add("case:inherit-late-project");
  const after = pathProgress(shape, (step) =>
    passed.has(stepParts(step).join(":")) ? "done" : "open",
  );
  expect(after.next?.step).toEqual(role.proof);
});
