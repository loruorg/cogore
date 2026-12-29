import { expect, it } from "vitest";
import { causal, inspect, reason, target } from "./model";

it("catches leaks even in a causal triangle", () => {
  expect(inspect(causal, 2)).toEqual({ seen: 3, leaks: 2, errors: 4, share: 2 / 3 });
  expect(inspect(target, 4).share).toBe(0);
  expect(inspect(target, 3).seen).toBe(2);
  expect(reason(0, 1)).toBe("Future token");
  expect(reason(0, 4)).toBe("Padding");
});
it("rejects a fully blocked valid row", () => {
  expect(
    inspect(
      target.map(() => false),
      0,
    ).errors,
  ).toBe(6);
});
