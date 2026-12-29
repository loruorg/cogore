import { expect, it } from "vitest";
import { close, estimate, noise, sample, steps } from "./model";

it("leaves clean points alone and preserves rotational symmetry at the origin", () => {
  expect(noise(0)).toBe(4);
  expect(noise(steps)).toBe(0);
  expect(estimate({ x: 1, y: 2 }, 0, 2)).toEqual({ x: 1, y: 2 });
  expect(estimate({ x: 0, y: 0 }, 1, 1).x).toBeCloseTo(0);
});
it("selects one class from the same starting sample", () => {
  const hit = (w: number) => sample(24, w, 42).filter(close).length / 192;
  expect(hit(0)).toBeLessThan(0.75);
  expect(hit(1)).toBeGreaterThan(0.9);
  expect(sample(0, 1, 1)).toEqual(sample(0, 0, 1));
});
