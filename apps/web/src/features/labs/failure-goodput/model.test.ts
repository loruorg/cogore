import { expect, it } from "vitest";
import { example, goodput, optimum, uptime } from "./model";

it("aggregates hazard rates and includes failed saves", () => {
  expect(uptime(4096)).toBe(256.640625);
  expect(goodput(22, 4096)).toBeCloseTo(0.90373614);
  expect([1024, 4096, 16384].map(optimum)).toEqual([45, 22, 11]);
});
it("rolls back to the last complete save in the sample", () => {
  expect(example(22).lost).toBe(2 + 21);
  expect(example(70).lost).toBe(19);
  expect(example(71).lost).toBe(71 + 18);
});
