import { expect, it } from "vitest";
import { memory } from "./model";

it("splits Adam, then gradients, then parameters", () => {
  expect([0, 1, 2, 3].map((s) => memory(s, 8).total)).toEqual([112, 38.5, 26.25, 14]);
  expect(memory(2, 4)).toEqual({ weights: 14, gradients: 3.5, adam: 21, total: 38.5 });
  expect(memory(3, 1).total).toBe(112);
});
