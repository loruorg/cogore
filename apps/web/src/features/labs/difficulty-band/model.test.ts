import { expect, it } from "vitest";
import { batch, mixed } from "./model";

it("rejects both kinds of uniform group", () => {
  expect(mixed(1, 8)).toBe(0);
  expect(mixed(0, 8)).toBe(0);
  expect(mixed(0.5, 4)).toBe(0.875);
  expect(mixed(0.98, 8)).toBeCloseTo(mixed(0.02, 8));
});
it("averages within task rather than pooling answers", () => {
  const b = batch([0, 2], 4, 0);
  expect(b.rate).toBe(0.5);
  expect(b.signal).toBeLessThan(0.08);
  expect(batch([1], 8, 0).signal).toBe(0.9921875);
});
