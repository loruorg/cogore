import { expect, it } from "vitest";
import { best, trial, widths } from "./model";

it("makes the best base rate drift on a hidden matrix", () => {
  expect(widths.map((w) => best(w, false))).toEqual([1, 0.5, 0.25, 0.125, 0.0625]);
  expect(trial(4096, 0.001, false).change).toBeCloseTo(4.096);
});
it("keeps a tuned base rate while changing the applied rate", () => {
  for (const w of widths) {
    expect(best(w, true)).toBe(1);
    expect(trial(w, 0.001, true).error).toBeCloseTo(0);
  }
  expect(trial(4096, 0.001, true).local).toBe(0.0000625);
});

it("adds one contribution per group of 256 unit inputs", () => {
  for (const width of widths) {
    const fixed = trial(width, 0.001, false);
    const scaled = trial(width, 0.001, true);
    expect(fixed.change).toBeCloseTo((width / 256) * 0.256);
    expect(scaled.local * 256).toBeCloseTo(0.256 / (width / 256));
    expect(scaled.change).toBeCloseTo(0.256);
  }
});
