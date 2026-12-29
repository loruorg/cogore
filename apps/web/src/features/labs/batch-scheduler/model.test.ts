import { expect, it } from "vitest";

import { jobs, schedule } from "./model";

it("admits waiting jobs as soon as a slot is free", () => {
  const fixed = schedule([6, 1, 1, 2, 2, 2], false);
  const flow = schedule([6, 1, 1, 2, 2, 2], true);
  expect(fixed.steps).toBe(8);
  expect(flow.steps).toBe(6);
  expect(flow.runs[3]).toEqual({ id: 3, start: 1, end: 3, slot: 1 });
  expect(flow.idle).toBe(4);
  expect(flow.usage).toBeCloseTo(14 / 18);
});
it("conserves the token count in both plans", () => {
  for (let i = 1; i <= 12; i++)
    expect(schedule(jobs(i), true).busy).toBe(schedule(jobs(i), false).busy);
  expect(schedule(jobs(10), true).usage).toBeGreaterThan(0.85);
});
