import { expect, it } from "vitest";
import { attend, start } from "./model";

it("returns the value mean at the origin", () => {
  expect(attend({ x: 0, y: 0, divisor: 1 }).output).toBeCloseTo(10);
});
it("softens the same query when the divisor grows", () => {
  const data = attend(start);
  expect(data.rows[1]?.score).toBeCloseTo(3.4 / Math.SQRT2);
  expect(data.rows[1]?.weight).toBeGreaterThan(0.6);
  expect(data.rows[1]?.weight).toBeLessThan(0.8);
  expect(attend({ ...start, divisor: 1 }).rows[1]?.weight).toBeGreaterThan(0.8);
  expect(attend({ x: 2, y: -1, divisor: 0.001 }).output).toBe(-20);
});
