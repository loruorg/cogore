import { expect, it } from "vitest";
import { barrier } from "./model";

it("uses the maximum for the barrier and weights lost GPU time", () => {
  const small = barrier(4, 100);
  expect(small.tail).toBeCloseTo(0.029701);
  expect(small.mean).toBeCloseTo(101.78206);
  expect(small.wait).toBeCloseTo(1 - 100.45 / 101.78206);
  expect(barrier(512, 100).tail).toBeGreaterThan(0.99);
  expect(barrier(16, 180).mean).toBe(180);
});
