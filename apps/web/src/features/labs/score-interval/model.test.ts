import { expect, it } from "vitest";
import { paired } from "./model";

it("keeps both margins when joint outcomes change", () => {
  const p = paired(400, 40);
  expect(p).toMatchObject({ aOnly: 80, bOnly: 100, both: 160, neither: 60, gap: 0.05 });
  expect(p.se ** 2).toBeCloseTo((180 - 400 * 0.05 ** 2) / (400 * 399));
  expect(p.lo).toBeLessThan(0);
  expect(paired(400, 55).lo).toBeGreaterThan(0);
});
it("narrows with independent tasks", () => {
  expect(paired(1600, 40).se / paired(400, 40).se).toBeCloseTo(0.5, 2);
});
