import { expect, it } from "vitest";
import { initial, methods, polar, race } from "./model";

it("predicts the stiff direction's stability boundary", () => {
  const stable = race("SGD", initial, 0.1);
  expect(stable.path.at(-1)?.y).toBeCloseTo(0.72);
  expect(race("SGD", initial, 0.105).stopped).toBe(true);
  expect(race("SGD", initial, 0.05).path[1]?.y).toBeCloseTo(0);
});
it("uses bias correction and preserves a zero singular value", () => {
  expect(race("Adam", initial, 0.1).path[1]?.x).toBeCloseTo(1.6);
  expect(polar({ x: -1, y: 0 })).toEqual({ x: -1, y: 0 });
  expect(polar({ x: 4, y: 4 }).x).toBeCloseTo(1, 5);
  for (const method of methods) expect(race(method, initial, 0.06).final).toBeLessThan(0.05);
});
