import { expect, it } from "vitest";
import { contour, loss, minimum, optimum, point, training } from "./model";

it("trades tokens for weights at constant FLOPs", () => {
  const p = point(2.5e9);
  expect(p.d).toBe(4e11);
  expect(p.inference).toBe(5e9);
  expect(6 * p.n * p.d).toBe(training);
  expect(p.pass).toBe(true);
  expect(point(1e9).pass).toBe(false);
});
it("finds the minimum and inverts each contour", () => {
  expect(optimum / 1e9).toBeCloseTo(4.09732, 5);
  expect(minimum).toBeCloseTo(2.175219, 6);
  for (const factor of [0.99, 1.01]) expect(point(optimum * factor).loss).toBeGreaterThan(minimum);
  expect(loss(3e9, contour(3e9, 2.2))).toBeCloseTo(2.2);
});
