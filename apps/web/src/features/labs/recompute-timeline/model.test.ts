import { expect, it } from "vitest";
import { best, trace } from "./model";

it("includes the temporary peak while rebuilding the last block", () => {
  expect(trace(0)).toMatchObject({ time: 48, peak: 26, extra: 0 });
  expect(trace(63)).toMatchObject({ time: 64, peak: 10, extra: 16 });
  expect(trace(32).peak).toBe(26);
});
it("finds a cheaper policy than rebuilding every block", () => {
  expect(best).toBe(6);
  expect(trace(21)).toMatchObject({ peak: 15, time: 54, extra: 6 });
  expect(
    trace(21)
      .phases.filter((p) => p.kind === "redo")
      .map((p) => p.index),
  ).toEqual([4, 2, 0]);
});
