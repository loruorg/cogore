import { expect, it } from "vitest";
import { solve, start, walls } from "./model";

it("moves one edge per synchronous sweep", () => {
  expect(solve([], 1).values[3]).toBe(10);
  expect(solve([], 6).value).toBe(0);
  expect(solve([], 7).value).toBeCloseTo(10 * 0.93 ** 6);
  expect(solve([], 8).change).toBe(0);
});
it("cannot send value through a barrier", () => {
  expect(solve(walls, 20).values[start]).toBe(0);
  expect(
    solve(
      walls.filter((i) => i !== 7),
      10,
    ).value,
  ).toBeGreaterThan(6);
});
