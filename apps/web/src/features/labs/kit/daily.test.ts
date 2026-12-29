import { afterEach, expect, it, vi } from "vitest";
import { gameSnapshot } from "../../../state/game";
import { memoryDb, useDb } from "../../../state/study-db";
import { completion, finishLab } from "./daily";

afterEach(() => {
  vi.unstubAllGlobals();
});

it("replaces the date only on the next day or after a reset", () => {
  const first = completion("loss", "2027-01-31");
  expect(first?.key).toBe("lab:loss");
  const row = { value: first?.value, deleted: false };
  expect(completion("loss", "2027-01-31", row)).toBeUndefined();
  expect(completion("loss", "2027-02-01", row)?.value.day).toBe("2027-02-01");
  expect(completion("loss", "2027-01-31", { ...row, deleted: true })).toEqual(first);
});

it("pays once per lab when the same lab opens in a lesson and on its own", async () => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
  useDb(memoryDb());
  await Promise.all([finishLab("loss"), finishLab("loss")]);
  await finishLab("attention");
  expect(gameSnapshot().today).toMatchObject({ labs: 2, xp: 10 });
});
