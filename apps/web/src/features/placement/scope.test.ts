import { expect, it } from "vitest";
import { distances, questionRange, related, scopeOf, type TestPath, trailMessage } from "./scope";

const step = (kind: "lesson" | "level", id: string) => ({
  kind,
  id,
  title: id,
  minutes: 10,
  href: `/${id}`,
});
const path: TestPath = {
  id: "p",
  title: "Path",
  modules: [
    { id: "one", title: "One", steps: [step("lesson", "a"), step("level", "x")] },
    { id: "two", title: "Two", steps: [step("lesson", "b"), step("lesson", "c")] },
    { id: "play", title: "Play", steps: [step("level", "y")] },
  ],
};
const scope = (query: string) => scopeOf(path, new URLSearchParams(query));

it("covers the path, a module or a lesson", () => {
  expect(scope("").modules.map((module) => module.id)).toEqual(["one", "two"]);
  expect(scope("module=two")).toMatchObject({ kind: "module", title: "Two", key: "path/p/two" });
  expect(scope("lesson=c")).toMatchObject({ kind: "lesson", key: "lesson/c" });
  expect(scope("lesson=c").modules[0]?.lessons.map((lesson) => lesson.id)).toEqual(["c"]);
  expect(scope("module=gone").kind).toBe("path");
});
it("keeps the lesson key for an old test link after the lesson moves", () => {
  const query = new URLSearchParams("lesson=d");
  const catalog = [{ id: "d", title: "Moved", minutes: 8 }];
  expect(scopeOf(path, query, catalog)).toMatchObject({
    key: "lesson/d",
    kind: "lesson",
    modules: [{ lessons: [{ id: "d", href: "/lessons/d" }] }],
  });
  expect(scopeOf({ ...path, course: true }, new URLSearchParams()).key).toBe("course/p");
});
it("keeps an empty module separate from the path test", () => {
  expect(scope("module=play")).toEqual({
    kind: "module",
    key: "path/p/play",
    title: "Play",
    modules: [],
  });
});
it("uses the singular for one related lesson", () => {
  expect(trailMessage(true, 1)).toBe("placement.trailRightOne");
  expect(trailMessage(false, 1)).toBe("placement.trailWrongOne");
  expect(trailMessage(true, 2)).toBe("placement.trailRight");
  expect(trailMessage(false, 0)).toBe("placement.trailWrongOnly");
});
it("promises a range of questions", () => {
  expect(questionRange(101)).toEqual({ from: 12, to: 30 });
  expect(questionRange(1)).toEqual({ from: 2, to: 3 });
});
it("follows requires in both directions", () => {
  const lessons = [
    { id: "a", requires: [] },
    { id: "b", requires: ["a"] },
    { id: "c", requires: ["b"] },
  ];
  expect([...related("c", lessons, false)]).toEqual(["b", "a"]);
  expect([...related("a", lessons, true)]).toEqual(["b", "c"]);
  expect(distances("a", lessons)).toEqual(
    new Map([
      ["a", 0],
      ["b", 1],
      ["c", 2],
    ]),
  );
});
