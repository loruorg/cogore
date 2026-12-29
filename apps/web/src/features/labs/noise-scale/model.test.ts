import { expect, it } from "vitest";
import { cost, critical } from "./model";

it("uses twice both lower bounds at the critical batch", () => {
  expect(cost(4)).toEqual({
    batch: critical,
    steps: 2000,
    tokens: 512000000,
    stepFactor: 2,
    tokenFactor: 2,
    pass: true,
  });
});
it("makes excess steps and excess tokens reciprocal", () => {
  for (let i = 0; i <= 8; i++) {
    const result = cost(i);
    expect((result.stepFactor - 1) * (result.tokenFactor - 1)).toBeCloseTo(1);
    expect(result.pass).toBe(i === 4);
  }
  expect(cost(7).steps).toBe(1125);
  expect(cost(7).tokens).toBe(2304000000);
});
