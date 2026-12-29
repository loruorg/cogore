import { expect, it } from "vitest";
import { evaluate, match, rank, truth } from "./model";

it("matches a label only once", () => {
  const a = truth[0];
  if (!a) throw Error();
  const free = new Set([a]);
  expect(match(a, free, 0.5)).toBe(true);
  expect(match(a, free, 0.5)).toBe(false);
});
it("integrates the best precision to the right of each recall step", () => {
  expect(rank(0.5).points.map((p) => p.hit)).toEqual([true, true, false, true, true, false]);
  expect(rank(0.5).ap).toBeCloseTo((1 + 1 + 0.8 + 0.8) / 4);
  expect(rank(0.75).ap).toBeCloseTo((1 + 0.6 + 0.6) / 4);
});
it("a score cut changes the operating point and preserves AP", () => {
  const a = evaluate(0.6, 0.5);
  expect(a.precision).toBe(0.8);
  expect(a.recall).toBe(1);
  expect(a.falseAlarms).toBe(1);
  expect(evaluate(0.9, 0.5).ap).toBe(a.ap);
});
