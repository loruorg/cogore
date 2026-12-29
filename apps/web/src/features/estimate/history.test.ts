import { questionOfDay, shiftDay, utcDay } from "@cogore/study/estimate";
import { beforeEach, expect, it, vi } from "vitest";
import { translator } from "../../lib/i18n";
import { readAnswers, refreshStudy, saveRows } from "../../state/study";
import { memoryDb, studyDb, useDb } from "../../state/study-db";
import { shareText } from "./hints";
import { readWeek, saveTry } from "./history";

const today = utcDay(Date.now());
const target = questionOfDay(today).answer;
vi.stubGlobal("localStorage", { getItem: () => null });

beforeEach(async () => {
  useDb(memoryDb());
  await refreshStudy();
});

it("stores one small round and logs a finished day once across stale submissions", async () => {
  expect(await saveTry(today, 0, 1e18)).toEqual([1e18]);
  expect(await saveTry(today, 0, 2)).toEqual([1e18]);
  expect(await readAnswers()).toEqual([]);
  expect((await readWeek(today)).get(today)).toEqual([1e18]);
  await saveTry(today, 1, target);
  await saveTry(today, 1, target);
  await saveTry(today, 2, target);
  expect(await readAnswers()).toMatchObject([
    { question: `estimate-${today}`, lesson: "", correct: true, source: "drill" },
  ]);
  expect(await (await studyDb()).list("", "round")).toMatchObject([
    { key: `estimate:${today}`, value: { guesses: [1e18, target] } },
  ]);
  expect(await (await studyDb()).list("", "day")).toHaveLength(1);
});

it("records one failed answer on the fourth miss", async () => {
  for (let i = 0; i < 5; i++) await saveTry(today, i, 1e18);
  expect((await readWeek(today)).get(today)).toHaveLength(4);
  expect(await readAnswers()).toMatchObject([{ correct: false }]);
});

it("keeps practice out of the reward log and ignores unrelated or invalid rows", async () => {
  const then = shiftDay(today, -1);
  await saveRows([
    { kind: "round", key: "interview", value: { case: "one" } },
    { kind: "round", key: `estimate:${today}`, value: { guesses: ["invalid"] } },
  ]);
  await saveTry(then, 0, questionOfDay(then).answer);
  const week = await readWeek(today);
  expect(week.size).toBe(7);
  expect(week.get(then)).toHaveLength(1);
  expect(week.get(today)).toEqual([]);
  expect(await readAnswers()).toHaveLength(0);
  expect(await (await studyDb()).list("", "day")).toHaveLength(0);
});

it("shares direction and distance without numbers from the round", () => {
  const text = shareText("2027-01-04", true, [8, 3200, 32], 32, translator());
  expect(text).toBe(
    "Cogore estimate · 2027-01-04 · Practice\nToo low (within 5×) / Too high (over 10×) / Bullseye\nhttps://cogore.com/estimate?day=2027-01-04",
  );
});
