import { buildSession, createScheduler, day } from "@cogore/study/review";
import { beforeEach, expect, it, vi } from "vitest";
import {
  finishLesson,
  lessonState,
  lessonStatus,
  recordAnswer,
  refreshStudy,
  skipLesson,
} from "./study";
import { claimGuestStudy, deleteStudy, exportStudy, hasGuestStudy } from "./study-data";
import { memoryDb, studyDb, useDb } from "./study-db";
import {
  addCard,
  importOwnCards,
  type LessonCards,
  pauseCard,
  readCards,
  readReviewLog,
  readReviewSettings,
  reviewItems,
  saveOwnCard,
  saveRating,
  undoRating,
  writeReviewSettings,
} from "./study-review";

vi.mock("./signin-completion", () => ({}));
const local = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (key: string) => local.get(key) ?? null });
beforeEach(async () => {
  local.clear();
  useDb(memoryDb());
  await refreshStudy();
});
const scheduler = await createScheduler();
const lesson = (id: string): LessonCards => ({
  id,
  cards: ["x", "y"].map((card) => ({ key: `lesson:${id}/${card}`, note: `${id}/${card}` })),
});
const items = async (...ids: string[]) => reviewItems(ids.map(lesson), await readCards());

it("gives new cards for a finished lesson and seeded cards for a skipped one", async () => {
  await finishLesson("a");
  await skipLesson("b");
  const all = await items("a", "b");
  expect(all.filter((item) => item.lesson === "a").map((item) => item.schedule)).toEqual([
    null,
    null,
  ]);
  for (const item of all.filter((entry) => entry.lesson === "b"))
    expect(item.schedule).toMatchObject({ phase: "review" });
  const session = buildSession(all, { now: Date.now(), newPerDay: 20, recall: () => 1 });
  expect(session.queue).toEqual(["lesson:a/x", "lesson:a/y"]);
});
it("opens a skipped lesson after a failed card, and undo takes all of it back", async () => {
  await skipLesson("b");
  const before = lessonState("b");
  const item = (await items("b"))[0];
  if (!item) throw new Error("no card");
  const now = Date.now() + 40 * day;
  const next = scheduler.rate(item.key, item.schedule, 1, now);
  const undo = await saveRating(item, 1, next, now, "math");
  expect(lessonState("b")).toMatchObject({ status: "reopened", card: item.key });
  // Only the failed card stays in review until the lesson is done.
  expect((await items("b")).map((entry) => entry.key)).toEqual([item.key]);
  expect(await readReviewLog()).toMatchObject([{ card: item.key, grade: 1, track: "math" }]);
  await undoRating(undo);
  expect(lessonState("b")).toEqual(before);
  expect(await readReviewLog()).toEqual([]);
  expect(await items("b")).toHaveLength(2);
});
it("a failed card of a finished lesson does not open it", async () => {
  await finishLesson("a");
  const item = (await items("a"))[0];
  if (!item) throw new Error("no card");
  await saveRating(item, 1, scheduler.rate(item.key, null, 1, Date.now()), Date.now());
  expect(lessonStatus("a")).toBe("done");
});
it("adds missed questions, drills and own cards", async () => {
  await finishLesson("a");
  await recordAnswer({ lesson: "a", question: "q", correct: false, source: "lesson" });
  await recordAnswer({ lesson: "later", question: "q", correct: false, source: "lesson" });
  await addCard("drill:run-cost");
  await saveOwnCard({ front: "f", back: "b" });
  const keys = (await items("a")).map((item) => item.key);
  expect(keys).toContain("question:a/q");
  expect(keys).not.toContain("question:later/q");
  expect(keys).toContain("drill:run-cost");
  await pauseCard("drill:run-cost", true);
  expect((await items("a")).find((item) => item.key === "drill:run-cost")?.paused).toBe(true);
});
it("an import changes the back of a card with the same front", async () => {
  await saveOwnCard({ front: "f", back: "old" });
  const cards = [
    { front: "f", back: "new" },
    { front: "g", back: "g" },
  ];
  expect(await importOwnCards(cards)).toEqual({ added: 1, updated: 1 });
  expect([...(await readCards()).values()].map((row) => row.own?.back).sort()).toEqual([
    "g",
    "new",
  ]);
});
it("keeps settings in range", async () => {
  expect(await readReviewSettings()).toEqual({ newPerDay: 20, retention: 0.9 });
  await writeReviewSettings({ newPerDay: 9999, retention: 0.2 });
  expect(await readReviewSettings()).toEqual({ newPerDay: 200, retention: 0.8 });
});
it("exports, moves into an account and deletes", async () => {
  await finishLesson("a");
  expect((await exportStudy()).rows.map((row) => row.kind).sort()).toEqual(["day", "lesson"]);
  local.set("cogore:signed-in", "u");
  await refreshStudy();
  expect(await hasGuestStudy()).toBe(true);
  const sync = vi.spyOn(await import("./study-sync"), "syncStudy");
  sync.mockResolvedValue("failed");
  expect(await claimGuestStudy()).toBe(false);
  expect(await hasGuestStudy()).toBe(true);
  sync.mockResolvedValue("synced");
  const later = Date.now() + 60_000;
  expect(await claimGuestStudy(later)).toBe(true);
  // The rows are as new as the choice, so an earlier "delete all" does not delete them.
  expect(await (await studyDb()).get("u", "lesson", "a")).toMatchObject({
    updatedAt: new Date(later).toISOString(),
    pending: 1,
  });
  expect(lessonStatus("a")).toBe("done");
  expect(await hasGuestStudy()).toBe(false);
  local.clear();
  await finishLesson("b");
  await deleteStudy();
  expect((await exportStudy()).rows).toEqual([]);
});
