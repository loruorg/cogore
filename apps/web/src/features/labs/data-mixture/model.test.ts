import { expect, it } from "vitest";
import { meetsGoal, mix } from "./model";

it("conserves tokens and counts each pass by source", () => {
  const sources = mix(60, 80);
  expect(sources.reduce((sum, s) => sum + s.tokens, 0)).toBe(100);
  expect(sources[1]?.epochs).toBe(2);
  expect(sources[2]?.epochs).toBeCloseTo(5 / 3);
  expect(meetsGoal(sources)).toBe(true);
});
it("rejects repeated code and a low code share", () => {
  expect(meetsGoal(mix(60, 75))).toBe(false);
  expect(meetsGoal(mix(65, 82))).toBe(false);
});
