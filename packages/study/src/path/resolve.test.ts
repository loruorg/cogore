import { expect, it } from "vitest";
import { resolveCourses, stepOf } from "./resolve.ts";
import type { Course } from "./schema.ts";

const path = (id: string, modules: [string, Course["modules"][number]["steps"]][]): Course => ({
  id,
  title: id,
  order: 1,
  summary: "",
  goal: "",
  audience: "",
  modules: modules.map(([name, steps]) => ({ id: name, title: name, goal: "", steps })),
});

it("leaves out steps, modules and courses without content and names them", () => {
  const { courses, dropped } = resolveCourses(
    [
      path("a", [
        ["one", [{ lesson: "here" }, { lesson: "gone" }, { level: "board" }]],
        ["two", [{ lesson: "gone" }]],
      ]),
      path("b", [["one", [{ case: "gone" }]]]),
    ],
    (kind, id) => (id === "gone" ? undefined : { title: id, minutes: 5, href: `/${kind}/${id}` }),
  );
  expect(courses.map((item) => item.id)).toEqual(["a"]);
  expect(courses[0]?.modules.map((item) => item.steps.map((step) => step.id))).toEqual([
    ["here", "board"],
  ]);
  expect(dropped).toEqual(["a/one: lesson gone", "a/two: lesson gone", "b/one: case gone"]);
});
const find = (missing: readonly string[]) => (kind: string, id: string) =>
  missing.includes(id) ? undefined : { title: id, minutes: 5, href: `/${kind}/${id}` };
const ids = (missing: readonly string[], steps: Course["modules"][number]["steps"]) =>
  resolveCourses([path("p", [["m", steps]])], find(missing)).courses[0]?.modules[0]?.steps.map(
    (step) => step.id,
  );

it("drops the practice of a lesson that does not exist, and brings it back with the lesson", () => {
  const steps: Course["modules"][number]["steps"] = [
    { lesson: "a" },
    { workshop: "a-work" },
    { drill: "a-drill" },
    { lesson: "b" },
    { drill: "b-drill" },
    { level: "board" },
    { case: "round" },
  ];
  expect(ids(["a"], steps)).toEqual(["b", "b-drill", "board", "round"]);
  expect(ids(["b"], steps)).toEqual(["a", "a-work", "a-drill", "board", "round"]);
  expect(ids([], steps)).toHaveLength(7);
});
it("keeps a case after a lesson that does not exist, and still drops the practice after it", () => {
  const steps: Course["modules"][number]["steps"] = [
    { lesson: "a" },
    { case: "round" },
    { drill: "a-drill" },
    { lesson: "b" },
  ];
  expect(ids(["a"], steps)).toEqual(["round", "b"]);
  expect(ids(["a", "b"], steps)).toEqual(["round"]);
});
it("drops a module without a lesson, a board level or a case", () => {
  const steps: Course["modules"][number]["steps"] = [{ drill: "first" }, { lesson: "a" }];
  expect(ids(["a"], steps)).toBeUndefined();
  expect(ids([], steps)).toEqual(["first", "a"]);
  expect(ids(["a"], [...steps, { level: "board" }])).toEqual(["first", "board"]);
  expect(ids([], [{ case: "round" }, { drill: "first" }])).toEqual(["round", "first"]);
  const { dropped } = resolveCourses([path("p", [["m", steps]])], find(["a"]));
  expect(dropped).toEqual(["p/m: lesson a", "p/m: drill first"]);
});
it("gives a step back in the form of the path files", () => {
  expect(stepOf({ kind: "level", id: "fabric-04" })).toEqual({ level: "fabric-04" });
});
