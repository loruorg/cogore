import { expect, it } from "vitest";
import { assign, measure, swap } from "./model";

it("round robin balances counts and leaves a long KV read", () => {
  const { lanes, peak } = measure(assign(false));
  expect(lanes.map((l) => l.count)).toEqual([3, 3, 3]);
  expect(lanes.map((l) => l.kv)).toEqual([26, 15, 4]);
  expect(peak).toBeCloseTo(7.533828125, 8);
});
it("different counts and lengths can also meet the time limit", () => {
  const a = measure([9, 7, 0, 0, 8, 6, 1, 0, 7, 5, 1, 1]);
  expect(a.peak).toBeLessThan(6.2);
  expect(a.idle).toBeGreaterThan(0);
});
it("equal KV still leaves a gap until the request counts match", () => {
  const slots = assign(true);
  const layout = measure(slots);
  expect(layout.lanes.map((l) => l.kv)).toEqual([15, 15, 15]);
  expect(layout.peak).toBeGreaterThan(6.2);
  swap(slots, 1, 6);
  swap(slots, 2, 10);
  swap(slots, 5, 9);
  swap(slots, 6, 11);
  expect(measure(slots).peak).toBeCloseTo(6.19105, 4);
  expect(slots.reduce((a, b) => a + b, 0)).toBe(45);
});
