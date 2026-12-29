import { expect, it } from "vitest";

import { initial, sample } from "./model";

it("renormalizes after filtering and keeps the token that crosses top-p", () => {
  const q = sample({ ...initial, top: 50, min: 0, scores: [0, 0, 0, 0, 0, 0] });
  expect(q.count).toBe(3);
  expect(q.rows[2]?.share).toBeCloseTo(1 / 3);
  expect(q.kept).toBe(0.5);
});
it("masks before min-p and top-p", () => {
  const q = sample({ ...initial, grammar: true, top: 100, min: 20 });
  expect(q.good).toBe(true);
  expect(q.rows[0]?.before).toBe(0);
  expect(q.rows[1]?.share).toBeCloseTo(1 / (1 + Math.exp(-0.9)));
  expect(sample({ ...initial, grammar: true, min: 45 }).count).toBe(1);
});
it("keeps a finite result at low temperature", () => {
  const q = sample({ ...initial, temperature: 0.1 });
  expect(q.rows[0]?.share).toBe(1);
});
