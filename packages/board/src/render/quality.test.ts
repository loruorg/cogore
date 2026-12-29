import { expect, it } from "vitest";
import { OVERLOAD_MS, QualityGovernor, RECOVER_MS } from "./quality";

/** Feed frames at a fixed interval and draw cost. Returns the time after the last frame. */
function run(quality: QualityGovernor, from: number, to: number, interval: number, cost: number) {
  let time = from;
  for (; time < to; time += interval) quality.frame(time, cost);
  return time;
}

it("never lowers quality on a healthy 60 Hz or 120 Hz display, whatever the frame interval", () => {
  for (const interval of [1000 / 60, 1000 / 120]) {
    const quality = new QualityGovernor();
    run(quality, 0, 20_000, interval, interval * 0.5);
    expect(quality.level).toBe(0);
    expect(quality.refresh).toBeCloseTo(interval, 3);
  }
});

it("steps down only after two seconds of real missed frames, then one step at a time", () => {
  const quality = new QualityGovernor();
  const interval = 1000 / 60;
  let time = run(quality, 0, 1000, interval, 4);
  // A short burst of slow frames clears after one good second.
  time = run(quality, time, time + 1500, interval, 30);
  time = run(quality, time, time + 1100, interval, 4);
  expect(quality.level).toBe(0);
  const states = [];
  for (let step = 0; step < 5; step++) {
    const start = time;
    while (quality.level === step) {
      quality.frame(time, 30);
      time += interval;
    }
    expect(time - start).toBeGreaterThanOrEqual(OVERLOAD_MS - interval);
    states.push([quality.density, quality.shimmer, quality.dpr, quality.streamThreshold]);
  }
  expect(states).toEqual([
    [0.5, true, 2, 1],
    [0.5, false, 2, 1],
    [0.5, false, 1.5, 1],
    [0.5, false, 1, 1],
    [0.5, false, 1, 0.5],
  ]);
  run(quality, time, time + 10_000, interval, 30);
  expect(quality.level).toBe(5);
});

it("recovers one level after each cheap five-second window and ignores idle gaps", () => {
  const quality = new QualityGovernor();
  quality.level = 5;
  const interval = 1000 / 60;
  let time = run(quality, 0, RECOVER_MS - 100, interval, 1);
  expect(quality.level).toBe(5);
  time = run(quality, time, time + 200, interval, 1);
  expect(quality.level).toBe(4);
  quality.idle();
  // A pause between frames is not a slow frame.
  expect(quality.frame(100_000, 1)).toBe(false);
  expect(quality.frame(105_000, 40)).toBe(false);
  expect(quality.level).toBe(4);
  // Mid-cost frames neither lower nor raise the level.
  run(quality, 200_000, 220_000, interval, interval * 0.6);
  expect(quality.level).toBe(4);
});
