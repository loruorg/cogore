import { expect, it } from "vitest";
import { curve } from "./model";

it("the first rejection ends the draft", () => {
  const rows = curve(true);
  expect(rows[0]?.speed).toBe(1);
  expect(rows[2]?.accepted).toBeCloseTo(0.94 + 0.94 * 0.86);
  expect(rows[2]?.cost).toBeCloseTo(15.6);
  expect(rows[2]?.rate).toBeCloseTo((1000 * 2.7484) / 15.6);
});
it("a fast base call can make every draft a loss", () => {
  expect(
    curve(false)
      .slice(1)
      .every((r) => r.speed < 1),
  ).toBe(true);
  const speeds = curve(true).map((r) => r.speed);
  expect(speeds.indexOf(Math.max(...speeds))).toBe(4);
});
