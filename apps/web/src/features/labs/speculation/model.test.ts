import { expect, it } from "vitest";

import { best, initial, verify } from "./model";

it("counts only the accepted prefix and one target token", () => {
  const v = verify({ ...initial, length: 3, rate: 50 });
  expect(v.survival).toEqual([0.5, 0.25, 0.125]);
  expect(v.waste).toBe(2.125);
  expect(v.speed).toBeCloseTo((1.875 * 20) / 27.5);
});
it("handles perfect and zero acceptance", () => {
  expect(verify({ ...initial, rate: 100 }).tokens).toBe(initial.length + 1);
  expect(verify({ ...initial, rate: 0 }).speed).toBeLessThan(1);
  expect(best({ ...initial, rate: 0 })).toBe(1);
  expect(best({ ...initial, rate: 100 })).toBe(10);
});
