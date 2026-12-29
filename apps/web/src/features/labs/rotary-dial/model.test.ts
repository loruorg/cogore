import { expect, it } from "vitest";
import { nearest, rotation, start } from "./model";

it("ignores an equal offset on both positions", () => {
  const p = rotation(start);
  expect(p.score).toBeCloseTo(Math.cos(1.2));
  expect(rotation({ q: 224, k: 212, stretch: 1 }).score).toBeCloseTo(p.score);
  expect(rotation({ q: 96, k: 48, stretch: 4 }).score).toBeCloseTo(p.score);
});
it("unwraps a drag past a full turn", () => {
  expect(nearest(0.1, 62, 1)).toBe(64);
  expect(nearest(-0.4, 0, 1)).toBe(0);
  expect(nearest(1, 42, 4)).toBe(40);
});
