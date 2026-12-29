import { expect, it } from "vitest";
import { fit, ratingGap } from "./model";

it("converts ten-to-one odds into a 400 point gap", () => {
  expect(ratingGap(10 / 11)).toBeCloseTo(400);
  expect(fit(10, 1).a).toBeCloseTo(1700);
  expect(fit(1, 10).b).toBeCloseTo(1700);
});
it("distinguishes a tie and a small sample from a clear lead", () => {
  expect(fit(5, 5).lower).toBeCloseTo(0.23659);
  expect(fit(6, 4).lo).toBeLessThan(0);
  expect(fit(60, 40).lo).toBeGreaterThan(0);
  expect(fit(16, 14).gap).toBeLessThan(fit(6, 4).gap);
});
