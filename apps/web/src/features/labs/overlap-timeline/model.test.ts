import { expect, it } from "vitest";
import { schedule } from "./model";

it("serial dispatch sees stop before a fourth launch", () => {
  const a = schedule(0, false);
  expect([a.gap, a.stop, a.end, a.leak]).toEqual([4, 36, 36, 0]);
  expect(a.slots).toHaveLength(3);
});
it("a flush hides the late token but still pays for the queued work", () => {
  const a = schedule(4, false);
  expect([a.gap, a.stop, a.end, a.leak]).toEqual([0, 28, 36, 1]);
  expect(a.slots[3]).toEqual({ cpu: 24, gpu: 28, end: 36, placeholder: true });
  expect(schedule(4, true)).toEqual({ ...a, leak: 0 });
});
it("partial overlap saves two idle milliseconds per gap", () => {
  expect(schedule(2, true).stop).toBe(32);
});
