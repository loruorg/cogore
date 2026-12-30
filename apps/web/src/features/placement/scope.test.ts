import { resolvePaths } from "@cogore/study";
import { readStudy } from "@cogore/study/node";
import { startPlacement } from "@cogore/study/placement";
import { expect, it } from "vitest";
import {
  distances,
  entryModules,
  questionRange,
  related,
  scopeOf,
  type TestPath,
  trailMessage,
} from "./scope";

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

it("checks each outside prerequisite once without changing the path or its test", () => {
  const catalog = new Map([
    ["a", { title: "A", minutes: 5, requires: ["x", "y"] }],
    ["b", { title: "B", minutes: 5, requires: ["x", "a", "z"] }],
    ["x", { title: "X", minutes: 7, requires: [] }],
    ["y", { title: "Y", minutes: 12, requires: [] }],
    ["z", { title: "Z", minutes: 9, requires: [] }],
  ]);
  const entry = entryModules(path, catalog);
  const query = new URLSearchParams("entry=1");
  expect(entry.map((m) => m.lessons.map((l) => l.id))).toEqual([["x", "y"], ["z"]]);
  expect(entry[0]?.lessons[0]).toMatchObject({ href: "/lessons/x", title: "X", minutes: 7 });
  expect(scopeOf({ ...path, entry }, query)).toEqual({
    key: "path/p/entry",
    kind: "entry",
    title: "Path",
    modules: entry,
  });
  expect(scopeOf({ ...path, entry }, new URLSearchParams())).toEqual(scope(""));
  expect(scopeOf({ ...path, entry, course: true }, query).kind).toBe("path");
  expect(scope("entry=1").kind).toBe("path");
});

it("opens the two entry tests with three questions from their current prerequisites", () => {
  const study = readStudy();
  const catalog = new Map(study.lessons.map((lesson) => [lesson.id, lesson]));
  const item = { title: "Step", minutes: 1, href: "/" };
  const { paths } = resolvePaths(
    study,
    () => item,
    () => item,
  );
  for (const id of ["research-engineer", "training-infrastructure"]) {
    const path = paths.find((path) => path.id === id);
    if (!path) throw new Error(`Missing path ${id}`);
    const target = { ...path, entry: entryModules(path, catalog) };
    const scope = scopeOf(target, new URLSearchParams("entry=1"));
    expect(scope.key).toBe(`path/${id}/entry`);
    expect(scopeOf(target, new URLSearchParams()).opening).toBeUndefined();
    const ids = new Set(scope.modules.flatMap((m) => m.lessons.map((l) => l.id)));
    const opening = scope.opening ?? [];
    expect(opening).toHaveLength(3);
    const test = startPlacement({
      lessons: study.lessons.filter((lesson) => ids.has(lesson.id)),
      graph: study.lessons,
      seed: 1,
      opening,
    });
    for (const check of opening) {
      expect(test.next).toEqual(check);
      test.answer({ ...check, outcome: "wrong" });
    }
  }
}, 60_000);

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
