import { expect, it } from "vitest";
import { budget, choices, decide, hours, incidents, order, samples } from "./model";

it("draws all six incidents once and can replay them", () => {
  expect(new Set(order(41)).size).toBe(6);
  expect(order(41)).toEqual(order(41));
  expect(order(42)).not.toEqual(order(41));
});
it("charges for waiting, detection and repair", () => {
  const play = (fix: boolean) =>
    incidents.reduce(
      (m, i) =>
        m +
        decide(
          i,
          choices(i, 7, 2).find((c) => c.fix === fix) ?? { name: "", minutes: 0, fix: false },
        ).minutes,
      0,
    );
  expect(hours(play(true))).toBe(887);
  expect(hours(play(false))).toBeGreaterThan(budget);
  expect(hours(15)).toBe(256);
});
it("computes loss, node faults and the limiting rate", () => {
  const frame = (i: (typeof incidents)[number]) => samples(2, 0, i)[63];
  expect(frame(incidents[1])?.rate).toBe(640000);
  expect(frame(incidents[2])?.rate).toBeCloseTo(2560000 / 3);
  expect(frame(incidents[4])?.rate).toBe(1e6);
  expect(frame(incidents[5])?.node).toBe(18);
  const repeat = frame(incidents[0]);
  expect(repeat?.loss).toBeCloseTo(Math.log(16) - Math.log(1 - (repeat?.norm ?? 1)));
  expect(
    samples(41, 0, incidents[3])
      .slice(48)
      .some((x) => x.overflow),
  ).toBe(true);
});
