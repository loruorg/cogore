import { expect, it } from "vitest";
import { iou, suppress } from "./model";

it("uses the intersection divided by the union", () => {
  const b = { x: 0, y: 0, w: 30, h: 20 };
  expect(iou(b, { ...b, x: 10 })).toBe(0.5);
  expect(iou(b, { ...b, x: 30 })).toBe(0);
  expect(iou(b, { ...b, w: 15 })).toBe(0.5);
});
it("too strict loses a worker, too loose keeps the duplicate", () => {
  expect(suppress(20, 0.3, true).lost).toBe(true);
  expect(suppress(20, 0.4, true).kept).toHaveLength(3);
  expect(suppress(20, 0.9, true).duplicate).toBe(true);
});
it("the forklift can only suppress a worker across classes", () => {
  expect(suppress(78, 0.2, true).lost).toBe(false);
  expect(suppress(78, 0.2, false).lost).toBe(true);
});
it("a score floor rejects a distant worker even with no overlap", () => {
  const a = suppress(60, 0.5, true, 0.9);
  expect(a.lost).toBe(true);
  expect(a.kept).toHaveLength(2);
});
