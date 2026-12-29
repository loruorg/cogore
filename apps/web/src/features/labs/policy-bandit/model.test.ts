import { expect, it } from "vitest";
import { gradient, sample } from "./model";

it("has equal expected updates and different variance", () => {
  for (const baseline of [false, true]) {
    const a = gradient(0.5, false, baseline),
      b = gradient(0.5, true, baseline);
    expect((a.push + b.push) / 2).toBe(0.5);
    expect(a.variance).toBe(baseline ? 0 : 1);
  }
});
it("can increase variance away from the balanced policy", () => {
  expect(gradient(0.9, true, false).variance).toBeCloseTo(0.1296);
  expect(gradient(0.9, true, true).variance).toBeCloseTo(0.2304);
  expect(sample(200, true).p).toBeGreaterThan(0.9);
});
it("records the probability before each draw on both paths", () => {
  for (const baseline of [false, true]) {
    const run = sample(40, baseline, false);
    expect(run.history[0]?.p).toBe(0.5);
    expect(run.history[10]?.p).toBe(sample(10, baseline, false).p);
    expect(run.history[39]?.p).toBe(sample(39, baseline, false).p);
    expect(run.p).toBeLessThan(0.5);
  }
});
