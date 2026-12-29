import { expect, it } from "vitest";
import { tile } from "./model";

it("full frame resize hides the smallest person", () => {
  const t = tile(0, 0, false);
  expect(t.minPixels).toBeCloseTo((640 * 60) / 2160);
  expect(t.found).toBe(0);
});
it("overlap restores cut objects, then duplicates them", () => {
  expect(tile(2, 0, false).found).toBe(3);
  const t = tile(2, 144, false);
  expect(t.minPixels).toBeCloseTo(6400 / 144);
  expect(t.found).toBe(6);
  expect(t.duplicates).toBe(3);
  expect(tile(2, 144, true)).toMatchObject({ duplicates: 0, found: 6, passes: 6 });
});
it("too much overlap shrinks the image", () => {
  expect(tile(2, 192, true).found).toBe(5);
  expect(tile(3, 192, true).passes).toBe(8);
});
