import { expect, it } from "vitest";
import { layout } from "./model";

it("can keep each tensor group inside an eight-GPU node", () => {
  const local = layout(8, 2),
    remote = layout(16, 1);
  expect(local.gb).toBe(78);
  expect(local.dp).toBe(4);
  expect(local.mb).toBe(16);
  expect(remote.gb).toBe(local.gb);
  expect(local.sync).toBeCloseTo(0.2625);
  expect(local.seconds).toBeCloseTo(2.96941475);
  expect(remote.seconds).toBeGreaterThan(8);
});
it("leaves no gradient sync for a single replica", () => {
  expect(layout(16, 4).sync).toBe(0);
  expect(() => layout(16, 8)).toThrow();
});
