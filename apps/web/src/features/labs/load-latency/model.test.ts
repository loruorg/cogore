import { expect, it } from "vitest";

import { initial, queue } from "./model";

it("counts completed requests under the deadline", () => {
  const q = queue(40);
  expect(q.mean).toBe(4);
  expect(q.p50).toBeCloseTo(69.3147);
  expect(q.p99).toBeCloseTo(460.517);
  expect(q.goodput).toBeCloseTo(40 * (1 - Math.exp(-2)));
  expect(queue(49).goodput).toBeLessThan(q.goodput);
});
it("has no steady state at capacity or above", () => {
  expect(queue(50).stable).toBe(false);
  expect(queue(60).p99).toBe(Number.POSITIVE_INFINITY);
  expect(queue(60).goodput).toBe(0);
});

it("starts above capacity and can recover the target goodput", () => {
  expect(queue(initial).stable).toBe(false);
  expect(queue(40).goodput).toBeGreaterThan(30);
});
