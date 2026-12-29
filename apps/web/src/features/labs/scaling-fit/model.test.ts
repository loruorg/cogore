import { expect, it } from "vitest";
import { fit, runs, target, truth } from "./model";

it("recovers the power law without noise", () => {
  const result = fit(runs.map(({ compute }) => ({ compute, loss: truth(compute) })));
  expect(result.exponent).toBeCloseTo(0.105, 10);
  expect(result.predict(target).loss).toBeCloseTo(2.469343, 6);
});
it("narrows the band and fixes the early underestimate", () => {
  const first = fit(runs.slice(0, 3)).predict(target);
  const last = fit(runs).predict(target);
  expect(first.loss).toBeLessThan(truth(target) - 0.2);
  expect(last.loss).toBeCloseTo(truth(target), 1);
  expect(last.high - last.low).toBeLessThan(first.high - first.low);
});
