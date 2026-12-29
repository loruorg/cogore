import { expect, it } from "vitest";

import { chunk } from "./model";

it("reserves decode space in every step", () => {
  const q = chunk(1024);
  expect(q.budget).toBe(1056);
  expect(q.steps).toHaveLength(4);
  expect(q.gap).toBeCloseTo(37.792);
  expect(q.ttft).toBeCloseTo(151.168);
});
it("ends at the last short step", () => {
  const q = chunk(448);
  expect(q.steps.at(-1)?.size).toBe(64);
  expect(q.ttft).toBeCloseTo(181.312);
  expect(q.pass).toBe(true);
  expect(chunk(512).pass).toBe(false);
  expect(chunk(256).pass).toBe(false);
});
