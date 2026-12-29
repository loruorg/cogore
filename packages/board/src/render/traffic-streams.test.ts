import { expect, it } from "vitest";
import { streamLoad, Traffic } from "./traffic";
import { BUSY_LOAD } from "./traffic-streams";

function fixture(rate = 25, load = 0.3) {
  const traffic = new Traffic();
  traffic.running = true;
  traffic.traces.build([
    [
      { x: 0, y: 0 },
      { x: 200, y: 0 },
    ],
  ]);
  traffic.streamData[0] = rate;
  traffic.streamData[1] = load;
  traffic.streamData[3] = 640;
  return traffic;
}
it("shows a stream for a busy link at every zoom and keeps sparse marks over it", () => {
  const traffic = fixture(10, streamLoad(2000)),
    streams = traffic.streams;
  expect(streamLoad(2000)).toBeGreaterThan(BUSY_LOAD);
  expect(streamLoad(0)).toBe(0);
  expect(streamLoad(10)).toBeLessThan(streamLoad(100));
  expect(streamLoad(1e9)).toBe(1);
  streams.update(traffic, 4);
  expect(streams.data[3]).toBe(2);
  expect(streams.data[1]).toBe(1);
  traffic.now = 120;
  streams.update(traffic, 4);
  // Fully blended: only the sparse marks remain selected for drawing.
  expect(streams.pulseEnabled[0]).toBe(0);
  traffic.streamData[1] = streamLoad(20);
  streams.update(traffic, 4);
  expect(streams.data[1]).toBe(0);
});
it("fades every mark of a removed link and never draws its stream", () => {
  const traffic = fixture(),
    streams = traffic.streams;
  traffic.streamData[1] = -1;
  streams.update(traffic, 1);
  expect(streams.data[3]).toBe(-1);
  expect(streams.data[1]).toBe(1);
  expect(streams.pulseEnabled[0]).toBe(1);
  expect(streams.count).toBe(0);
});
it("uses 24 and 8 spawn thresholds and halves them only at the last quality step", () => {
  const traffic = fixture(24),
    streams = traffic.streams;
  streams.update(traffic, 1);
  expect(streams.data[1]).toBe(0);
  traffic.streamData[0] = 25;
  streams.update(traffic, 1);
  expect(streams.data[1]).toBe(1);
  traffic.streamData[0] = 8;
  streams.update(traffic, 0.4);
  expect(streams.data[1]).toBe(0);
  traffic.streamData[0] = 9;
  streams.update(traffic, 0.4);
  expect(streams.data[1]).toBe(1);
  traffic.streamData[0] = 13;
  streams.update(traffic, 1);
  expect(streams.data[1]).toBe(0);
  streams.update(traffic, 1, 0.5);
  expect(streams.data[1]).toBe(1);
});
it("cross-fades for 120 ms, reverses from the current blend, and retains pulses until fully replaced", () => {
  const traffic = fixture(),
    streams = traffic.streams;
  streams.update(traffic, 1);
  expect(streams.blend(0, 0)).toBe(0);
  expect(streams.blend(0, 60)).toBe(0.5);
  expect(streams.blend(0, 120)).toBe(1);
  traffic.now = 60;
  traffic.streamData[0] = 0;
  streams.update(traffic, 1);
  expect(streams.blend(0, 60)).toBe(0.5);
  expect(streams.blend(0, 120)).toBe(0.25);
  expect(streams.blend(0, 180)).toBe(0);
  traffic.now = 200;
  traffic.streamData[0] = 25;
  streams.update(traffic, 1);
  traffic.now = 319;
  streams.update(traffic, 1);
  expect(streams.pulseEnabled[0]).toBe(1);
  traffic.now = 320;
  streams.update(traffic, 1);
  expect(streams.pulseEnabled[0]).toBe(0);
});
it("keeps ten-percent zoom hysteresis and uses static map traffic on small parts", () => {
  const traffic = fixture(1),
    streams = traffic.streams;
  traffic.traces.sizes[0] = 100;
  streams.update(traffic, 0.19);
  expect(streams.data[3]).toBe(0);
  streams.update(traffic, 0.21);
  expect(streams.data[3]).toBe(0);
  streams.update(traffic, 0.23);
  expect(streams.data[3]).toBe(1);
  streams.update(traffic, 0.19);
  expect(streams.data[3]).toBe(1);
  streams.update(traffic, 0.17);
  expect(streams.data[3]).toBe(0);
  streams.update(traffic, 1);
  expect(streams.data[3]).toBe(2);
});
it("changes a paused zoom at once and removes old stream state on reset", () => {
  const traffic = fixture(),
    streams = traffic.streams;
  traffic.running = false;
  streams.update(traffic, 1);
  expect(streams.blend(0, traffic.now)).toBe(1);
  traffic.streamData[0] = 0;
  streams.update(traffic, 1);
  expect(streams.blend(0, traffic.now)).toBe(0);
  traffic.clear();
  expect(streams.count).toBe(0);
  expect(streams.pulseEnabled[0]).toBe(1);
  expect(traffic.streamData[0]).toBe(0);
});
