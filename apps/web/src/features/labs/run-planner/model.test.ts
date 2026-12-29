import { expect, it } from "vitest";
import { plan, start } from "./model";

it("prices 6ND FLOPs at USD 2 per GPU hour", () => {
  const p = plan(start);
  expect((p.useful * 60 * 1024 * 450e12) / 5.88e23).toBeCloseTo(1);
  expect(p.cost).toBeCloseTo(2 * 24 * p.days * 1024);
  expect(p.pass).toBe(false);
  expect(plan({ ...start, racks: 6 }).pass).toBe(true);
});
it("shortens the interval on larger jobs", () => {
  const result = plan(start);
  expect(result.mtbf).toBe(2053.125);
  expect(result.interval).toBe(89);
  const larger = plan({ ...start, racks: 8 });
  expect(larger.mtbf).toBe(result.mtbf / 2);
  expect(larger.interval).toBeLessThan(result.interval);
  expect(larger.cost).toBeGreaterThan(result.cost);
});
