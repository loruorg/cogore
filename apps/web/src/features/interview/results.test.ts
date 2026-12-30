import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { studySnapshot } from "../../state/study";
import { memoryDb, useDb } from "../../state/study-db";
import { lastRounds, saveRound } from "./results";
import { sumValue } from "./ScratchPad";

beforeEach(() => {
  vi.stubGlobal("localStorage", { getItem: () => null });
  useDb(memoryDb());
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("keeps the newest round of a case and finishes its path step", async () => {
  vi.useFakeTimers({ now: Date.UTC(2026, 0, 1) });
  await saveRound({ case: "a", score: 0.2, marks: { x: "weak" }, ms: 1000 });
  vi.setSystemTime(Date.UTC(2026, 0, 2));
  await saveRound({ case: "a", score: 0.8, marks: { x: "staff" }, ms: 2000 });
  const result = (await lastRounds()).get("a");
  expect(result?.score).toBe(0.8);
  expect(result?.followUpAt).toBe(Date.UTC(2026, 0, 8));
  expect(studySnapshot().steps.has("case:a")).toBe(true);
});

it("computes an estimate or says that it is not complete", () => {
  expect(sumValue("6 * 70e9 * 15e12")).toBeCloseTo(6.3e24, -20);
  expect(sumValue("2048 × 0.9")).toBeCloseTo(1843.2);
  for (const sum of ["", "6 *", "1 / 0", "abc"]) expect(sumValue(sum)).toBeUndefined();
});
