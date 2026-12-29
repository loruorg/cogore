import { expect, it } from "vitest";
import { pass } from "./model";

it("adds both paths before the input update", () => {
  expect(pass(1, -2)).toMatchObject({ top: -6, bottom: 6, dx: 0, loss: 4.5, dw: -3 });
  expect(pass(1, 1).loss).toBe(0);
});
it("matches central differences", () => {
  const h = 1e-5;
  for (const x of [-2, -0.5, 1, 1.5]) {
    const w = -1;
    const d = (pass(x + h, w).loss - pass(x - h, w).loss) / (2 * h);
    expect(pass(x, w).dx).toBeCloseTo(d, 6);
    expect(pass(x, w).dw).toBeCloseTo((pass(x, w + h).loss - pass(x, w - h).loss) / (2 * h), 6);
  }
});
