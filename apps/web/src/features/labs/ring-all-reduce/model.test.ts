import { expect, it } from "vitest";
import { chunk, costs } from "./model";

it("adds four contributions and copies the sum to all ranks", () => {
  expect(Array.from({ length: 7 }, (_, i) => chunk(i).total)).toEqual([1, 3, 6, 10, 10, 10, 10]);
  expect(chunk(3).full).toEqual([3]);
  expect(chunk(6).full).toEqual([3, 0, 1, 2]);
});
it("crosses at 120 kB and sends 1.5 buffers", () => {
  const { ring, tree, sent } = costs(120000);
  expect(ring).toBeCloseTo(21.6e-6, 12);
  expect(tree).toBeCloseTo(ring, 12);
  expect(sent).toBe(180000);
  expect(costs(1024).tree).toBeLessThan(costs(1024).ring);
  expect(costs(1e7).tree).toBeGreaterThan(costs(1e7).ring);
});
