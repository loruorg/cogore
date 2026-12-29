import { expect, it } from "vitest";

import { initial, quantize } from "./model";

it("rounds to the closest signed 4-bit level", () => {
  const q = quantize({ ...initial, peak: 7 });
  expect(q.channels[0]?.weights.map((w) => w.code)).toEqual([-1, -1, 0, 0, 0, 1]);
  expect(q.channels[2]?.scale).toBe(1);
});
it("saturates at the clip value and counts the error", () => {
  const q = quantize({ ...initial, clip: 50 });
  expect(q.channels[2]?.weights.at(-1)).toMatchObject({ x: 8, y: 4, error: 16, code: 7 });
  expect(q.clipped).toBe(1);
  expect(q.mse).toBeGreaterThanOrEqual(16 / 18);
});
it("isolates the outlier", () => {
  const q = quantize({ ...initial, perChannel: true });
  expect(q.channels[0]?.scale).toBeCloseTo(0.98 / 7);
  expect(q.mse).toBeLessThan(0.05);
  expect(q.mse).toBeLessThan(quantize(initial).mse);
});
