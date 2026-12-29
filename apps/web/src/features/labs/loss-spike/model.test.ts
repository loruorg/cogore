import { expect, it } from "vitest";
import { trace } from "./model";

it("squares the error and takes the gradient step", () => {
  const data = trace("Bad batch", "Do nothing");
  expect(data[5]?.norm).toBe(80.125);
  expect(data[6]?.x).toBe(-9.984375);
  expect(data[12]?.norm).toBeGreaterThan(0.05);
});
it("distinguishes a skip from a repair", () => {
  expect(trace("Overflow", "Skip batch")[12]?.overflow).toBe(true);
  expect(trace("Rate jump", "Skip batch")[12]?.norm).toBeGreaterThan(1);
  expect(trace("Rate jump", "Restore rate")[12]?.norm).toBe(4 / 4096);
  expect(trace("Bad batch", "Skip batch")[12]?.norm).toBe(4 / 2048);
  expect(trace("Overflow", "Reduce scale")[12]?.overflow).toBe(false);
});
