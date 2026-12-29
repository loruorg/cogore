import { expect, it } from "vitest";
import { initial, rate, train } from "./model";

it("joins the ramp, plateau and cosine tail", () => {
  expect(rate(initial, 8)).toBeCloseTo(0.07);
  expect(rate(initial, 80)).toBeCloseTo(0.14);
  expect(rate(initial, 90)).toBeCloseTo(0.07);
  expect(rate(initial, 100)).toBe(0);
  expect(rate({ ...initial, cosine: false }, 85)).toBeCloseTo(0.105);
});
it("propagates the second moment and stops unstable runs", () => {
  expect(train({ ...initial, warmup: 10, peak: 0.1 }).losses[1]).toBeCloseTo(4.052);
  expect(train({ ...initial, peak: 0.25 }).stopped).toBe(true);
  expect(train({ ...initial, peak: 0.05, decay: 40 }).loss).toBeCloseTo(0.008153, 6);
});
