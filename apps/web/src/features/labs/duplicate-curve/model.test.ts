import { expect, it } from "vitest";
import { bands, midpoint, probability, scores, similarity } from "./model";

it("uses unique words and the union", () => {
  expect(similarity("a A b", "b c")).toBeCloseTo(1 / 3);
  expect(scores).toEqual([9 / 11, 4 / 16]);
});
it("hits the analytic midpoint and separates the two pairs", () => {
  for (const b of bands) expect(probability(midpoint(b), b)).toBeCloseTo(0.5);
  expect(probability(0.5, 8)).toBeCloseTo(1 - (15 / 16) ** 8);
  expect(probability(9 / 11, 8)).toBeGreaterThan(0.9);
  expect(probability(0.25, 8)).toBeLessThan(0.1);
});
