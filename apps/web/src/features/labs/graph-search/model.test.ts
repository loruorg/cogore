import { expect, it } from "vitest";
import { initial, recall, search } from "./model";

it("gets stuck when it forgets the second path", () => {
  const s = search(initial, 14, 1);
  expect(s.exact).toBe(9);
  expect(s.best).toBe(4);
  expect(s.expanded).toEqual([0, 1, 2, 3, 4]);
  expect(search(initial, 9, 4).hit).toBe(true);
});
it("matches a full scan with enough expansions", () => {
  expect(recall(14, 14)).toBe(1);
  expect(recall(4, 1)).toBeLessThan(0.9);
  expect(search(initial, 0, 4).seen.size).toBe(1);
});
