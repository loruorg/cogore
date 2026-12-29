import { beforeEach, expect, it, vi } from "vitest";
import {
  finishLesson,
  finishStep,
  lessonState,
  lessonStatus,
  openLesson,
  progressOf,
  readAnswers,
  recordAnswer,
  refreshStudy,
  saveRows,
  skipLesson,
  studySnapshot,
  subscribeStudy,
} from "./study";
import { memoryDb, studyDb, useDb } from "./study-db";

const local = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (key: string) => local.get(key) ?? null });
beforeEach(async () => {
  local.clear();
  useDb(memoryDb());
  await refreshStudy();
});

it("moves a lesson through its states", async () => {
  expect(lessonStatus("a")).toBe("open");
  await skipLesson("a", { kind: "answers", right: 2, asked: 2 });
  expect(lessonState("a")).toMatchObject({ status: "skipped", reason: { right: 2 } });
  await finishLesson("a");
  await skipLesson("a");
  expect(lessonStatus("a")).toBe("done");
  await openLesson("a");
  expect(studySnapshot().lessons.size).toBe(0);
});
it("logs each answer and puts a missed lesson question into review", async () => {
  const answer = { lesson: "a", question: "q", correct: false } as const;
  await recordAnswer({ ...answer, source: "placement" });
  await recordAnswer({ ...answer, source: "lesson" });
  await recordAnswer({ ...answer, correct: true, source: "lesson" });
  expect((await readAnswers()).map((item) => item.source)).toEqual([
    "placement",
    "lesson",
    "lesson",
  ]);
  const cards = await (await studyDb()).list("", "card");
  expect(cards.map((row) => row.key)).toEqual(["question:a/q"]);
});
it("tells subscribers after the write", async () => {
  const seen: string[] = [];
  const stop = subscribeStudy(() => seen.push(lessonStatus("a")));
  await finishLesson("a");
  stop();
  await openLesson("a");
  expect(seen).toEqual(["done"]);
});
it("gives each write a later time, also when the clock goes back", async () => {
  const db = await studyDb();
  await saveRows([{ kind: "setting", key: "x", value: { n: 1 } }], 2000);
  await saveRows([{ kind: "setting", key: "x", value: { n: 2 } }], 1000);
  expect(await db.get("", "setting", "x")).toMatchObject({
    value: { n: 2 },
    updatedAt: new Date(2001).toISOString(),
    pending: 1,
  });
});
it("keeps guest and account data apart", async () => {
  await finishLesson("a");
  local.set("cogore:signed-in", "user-1");
  await refreshStudy();
  expect(lessonStatus("a")).toBe("open");
  local.clear();
  await refreshStudy();
  expect(lessonStatus("a")).toBe("done");
});
it("counts lessons and other steps in a path", async () => {
  await finishLesson("a");
  await finishStep("workshop", "w");
  const path = {
    id: "p",
    modules: [{ id: "m", steps: [{ lesson: "a" }, { workshop: "w" }, { lesson: "b" }] }],
  };
  expect(progressOf(path)).toMatchObject({ done: 2, next: { step: { lesson: "b" } } });
});
