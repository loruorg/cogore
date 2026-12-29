import { expect, it } from "vitest";
import { race, read } from "./model";

it("four pieces suffice even when two nodes stall", () => {
  expect(read(6, 3).fourth).toBe(10);
  expect(read(5, 3).fourth).toBe(29);
});
it("the 99th percentile includes independent stalls", () => {
  expect(race(4, 0).p99).toBe(33);
  expect(race(5, 0).p99).toBe(9);
  expect(race(6, 1).p99).toBe(10);
  expect(race(6, 3).p99).toBeGreaterThan(12);
  expect(race(4, 0, 0).p99).toBe(9);
});
