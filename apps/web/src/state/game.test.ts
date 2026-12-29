import { beforeEach, expect, it, vi } from "vitest";
import { gameSnapshot, loadGame, refreshGame, reward, setDailyGoal } from "./game";
import { finishLesson, finishStep, recordAnswer, refreshStudy, skipLessons } from "./study";
import { memoryDb, type StudyDb, useDb } from "./study-db";

let db: StudyDb;
beforeEach(async () => {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2027, 0, 4, 12) });
  db = memoryDb();
  useDb(db);
  await refreshStudy();
  await refreshGame();
});
const answer = (correct: boolean, combo?: number) =>
  recordAnswer({ lesson: "adamw", question: "q", correct, source: "lesson" }, combo);

it("counts each act once, and a second finish gives nothing", async () => {
  await answer(true);
  await answer(false);
  await finishLesson("adamw");
  await finishLesson("adamw");
  await finishStep("drill", "perplexity");
  await finishStep("drill", "perplexity");
  const game = gameSnapshot();
  expect(game.today).toMatchObject({ xp: 50, answers: 2, right: 1, lessons: 1, steps: 1 });
  expect(game).toMatchObject({ goalDone: true, streak: { days: 1, today: true } });
});
it("loses no XP when acts come at the same time", async () => {
  await Promise.all(Array.from({ length: 12 }, (_, index) => answer(true, index + 1)));
  expect(gameSnapshot().today).toMatchObject({ right: 12, combo: 12 });
  expect(gameSnapshot().today.xp).toBeGreaterThanOrEqual(120);
  expect(await db.list("", "answer")).toHaveLength(12);
});
it("says once that the goal, the streak and a level are reached", async () => {
  await setDailyGoal(20);
  const first = await answer(true);
  const second = await answer(true);
  const third = await answer(true);
  expect([first.streak, second.streak]).toEqual([true, false]);
  expect([first.goal, second.goal, third.goal]).toEqual([false, true, false]);
  const jump = await reward({ act: "proved", lessons: 9 });
  expect(jump.level).toBe(true);
  expect(jump.after.level.level).toBe(2);
});
it("a proved skip gives XP, a skip by choice does not", async () => {
  await skipLessons([{ id: "a", reason: { kind: "self" } }]);
  expect(gameSnapshot().today.xp).toBe(0);
  await skipLessons([
    { id: "b", reason: { kind: "answers", right: 2, asked: 2 } },
    { id: "c", reason: { kind: "needed-by", lessons: ["b"] } },
  ]);
  expect(gameSnapshot().today.xp).toBe(10);
});
it("a new day starts at zero and keeps the streak", async () => {
  await answer(true);
  vi.setSystemTime(new Date(2027, 0, 5, 9));
  await loadGame();
  expect(gameSnapshot()).toMatchObject({ day: "2027-01-05", today: { xp: 0 } });
  expect((await answer(true)).after.streak.days).toBe(2);
});
