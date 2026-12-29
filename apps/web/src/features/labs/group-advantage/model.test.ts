import { expect, it } from "vitest";
import { initial, normalize } from "./model";

it("uses population deviation and centers the group", () => {
  expect(normalize(initial).advantage).toEqual([1, -1, 1, -1, -1, 1, -1, 1]);
  const a = normalize(initial.map((_, i) => i === 3)).advantage;
  expect(a[3]).toBeCloseTo(Math.sqrt(7));
  expect(a.reduce((s, v) => s + v, 0)).toBeCloseTo(0);
});
it("gives no direction for constant rewards", () => {
  for (const x of [true, false]) expect(normalize([x, x]).advantage).toEqual([0, 0]);
});
