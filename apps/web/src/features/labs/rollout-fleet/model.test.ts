import { expect, it } from "vitest";
import { pool } from "./model";

it("balances session time against GPU consumption", () => {
  expect(pool(3, 600)).toMatchObject({ sessions: 12, supply: 20, idle: 0.5, minimum: 6 });
  expect(pool(6, 600).idle).toBe(0);
  expect(pool(12, 600)).toMatchObject({ rate: 40, blocked: 24 });
});
it("rounds up whole racks and detects an infeasible target", () => {
  expect(pool(5, 450).minimum).toBe(5);
  expect(pool(12, 1500).idle).toBeCloseTo(0.2);
});
