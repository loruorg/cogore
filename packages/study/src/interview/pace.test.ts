import { expect, it } from "vitest";
import {
  goToPhase,
  pauseClock,
  pressure,
  resumeClock,
  startClock,
  think,
  timeUsed,
} from "./index.ts";
import { pronounce, voices } from "./speech.ts";

it("gives one minute to think without counting time in the background twice", () => {
  const clock = think(startClock(3, 100), 4100);
  expect(timeUsed(clock, 30000)).toBe(4000);
  expect(timeUsed(clock, 64100)).toBe(4000);
  expect(timeUsed(clock, 68100)).toBe(8000);
  const next = goToPhase(clock, 1, 70100);
  expect(timeUsed(next, 71100)).toBe(11000);
});
it("can stop a break early or pause it on leaving", () => {
  const clock = think(startClock(3, 0), 3000);
  const paused = pauseClock(clock, 32000);
  expect(timeUsed(paused, 99000)).toBe(3000);
  expect(timeUsed(resumeClock(paused, 99000), 100000)).toBe(4000);
});
it("checks an assumption only when no question was asked", () => {
  expect(pressure(0, 5, 0.49, 0, false, 0, 4)).toBeUndefined();
  expect(pressure(0, 5, 0.5, 0, false, 0, 4)).toBe("check");
  expect(pressure(0, 5, 0.7, 1, false, 0, 4)).toBeUndefined();
  expect(pressure(0, 5, 0.8, 0, true, 0, 4)).toBeUndefined();
});
it("does not repeat a change the learner already requested", () => {
  expect(pressure(1, 5, 1, 1, false, 0, 2)).toBeUndefined();
  expect(pressure(2, 5, 0.5, 1, false, 0, 2)).toBe("turn");
  expect(pressure(2, 5, 0.9, 1, false, 1, 2)).toBeUndefined();
  expect(pressure(3, 5, 0.5, 1, false, 1, 2)).toBe("turn");
  expect(pressure(4, 5, 2, 1, false, 2, 2)).toBeUndefined();
});
it("keeps the units and decimal places in the spoken script", () => {
  expect(pronounce("1,024 GPUs, 2 TB and 320 GiB/s")).toBe(
    "one thousand twenty-four GPUs, two terabytes and three hundred twenty gibibytes per second",
  );
  expect(pronounce("100 Gbit/s, 12.5 GB/s")).toBe(
    "one hundred gigabits per second, twelve point five gigabytes per second",
  );
  expect(pronounce("USD 2.50 per TB")).toBe("two point five zero dollars per terabyte");
  expect(pronounce("Cogore: $10^{24}$ FLOPs")).toBe(
    "KOG-or: ten to the power of twenty-four floating point operations",
  );
  expect(pronounce("1e-6")).toBe("ten to the power of minus six");
  expect(new Set(Object.values(voices)).size).toBe(6);
});
