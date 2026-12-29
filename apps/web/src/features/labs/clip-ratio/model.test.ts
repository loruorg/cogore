import { expect, it } from "vitest";
import { contribution, objective } from "./model";

it("clips good moves on opposite sides", () => {
  expect(objective(1.6, 0.2).mean).toBeCloseTo(0.4);
  expect(objective(0.5, 0.2).negative.value).toBe(-0.8);
  expect(contribution(1.6, -1, 0.2)).toEqual({ value: -1.6, flat: false });
  expect(contribution(0.5, 2, 0.2)).toEqual({ value: 1, flat: false });
});
it("peaks where the positive term stops rising", () => {
  for (let i = 0; i <= 200; i++)
    expect(objective(i / 100, 0.2).mean).toBeLessThanOrEqual(0.6 + 1e-12);
});
