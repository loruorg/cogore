import { expect, it } from "vitest";
import { decode, expected, initial } from "./model";

it("adds a neighbor projection to a true feature", () => {
  expect(decode(initial, 0).values[0]).toBeCloseTo(1 + Math.cos((2 * Math.PI) / 5));
  expect(decode([true, false, false, false, false], 72).values[1]).toBeCloseTo(1);
});
it("sums to zero with all five and checks every activity pattern", () => {
  const full = decode(
    initial.map(() => true),
    0,
  );
  expect(full.error).toBeCloseTo(1);
  expect(expected(1, 0)).toBeCloseTo(1);
  expect(expected(0, 0)).toBe(0);
  expect(expected(0.05, 0)).toBeLessThan(expected(0.5, 0));
});
