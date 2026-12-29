import { expect, it } from "vitest";
import { StreamVisibility } from "./stream-visibility";
import { Traffic } from "./traffic";

const paths = [
  [
    { x: 0, y: 0 },
    { x: 100, y: 0 },
    { x: 100, y: 30 },
  ],
  [
    { x: 1000, y: 0 },
    { x: 1100, y: 0 },
  ],
];
function setup() {
  const traffic = new Traffic();
  traffic.traces.build(paths);
  for (let link = 0; link < paths.length; link++) {
    traffic.streamData[link * 4 + 1] = 0.75;
    traffic.streams.data[link * 4] = 1;
    traffic.streams.data[link * 4 + 1] = 1;
  }
  return traffic;
}
const addresses = (visible: StreamVisibility) =>
  Array.from(visible.data.slice(0, visible.count * 2));

it("submits only visible segments and reuses addresses for motion inside the same view", () => {
  const traffic = setup(),
    visible = new StreamVisibility();
  const camera = { x: 0, y: 0, zoom: 1 };
  visible.update(traffic, camera, 200, 100);
  expect(addresses(visible)).toEqual([0, 1, 0, 2]);
  const data = visible.data,
    revision = visible.revision;
  camera.x = 1;
  visible.update(traffic, camera, 200, 100);
  expect(visible.revision).toBe(revision);
  traffic.traces.update([
    [
      { x: 2, y: 2 },
      { x: 100, y: 2 },
      { x: 100, y: 40 },
    ],
    paths[1] ?? [],
  ]);
  visible.update(traffic, camera, 200, 100);
  expect(visible.revision).toBe(revision);
  camera.x = -900;
  visible.update(traffic, camera, 200, 100);
  expect(addresses(visible)).toEqual([1, 1]);
  camera.x = 0;
  visible.update(traffic, camera, 200, 100);
  expect(addresses(visible)).toEqual([0, 1, 0, 2]);
  expect(visible.data).toBe(data);
});

it("keeps the coverage margin at every zoom and handles path growth, cuts, and resets", () => {
  const traffic = setup(),
    visible = new StreamVisibility();
  // Particles, their lane and their trails reach 12 CSS px past the trace.
  for (const zoom of [0.1, 1, 4]) {
    visible.update(traffic, { x: -100 * zoom - 11, y: 0, zoom }, 2, 1000);
    expect(addresses(visible)).toEqual([0, 1, 0, 2]);
    visible.update(traffic, { x: -100 * zoom - 13, y: 0, zoom }, 2, 1000);
    expect(addresses(visible)).toEqual([]);
  }
  const grown = Array.from({ length: 700 }, (_, x) => ({ x, y: 0 }));
  traffic.traces.update([grown, paths[1] ?? []]);
  visible.update(traffic, { x: 0, y: 0, zoom: 1 }, 200, 100);
  expect(visible.count).toBe(699);
  expect(addresses(visible).slice(-2)).toEqual([0, 699]);
  traffic.traces.update([grown, paths[1] ?? []], [false, true]);
  visible.update(traffic, { x: 0, y: 0, zoom: 1 }, 200, 100);
  expect(visible.count).toBe(0);
  traffic.clear();
  traffic.traces.build([]);
  visible.update(traffic, { x: 0, y: 0, zoom: 1 }, 200, 100);
  expect(visible.count).toBe(0);
});

it("retains a fading stream until its last visible frame and rejects zero density", () => {
  const traffic = setup(),
    visible = new StreamVisibility();
  const camera = { x: 0, y: 0, zoom: 1 };
  traffic.streams.data[1] = 0;
  for (const now of [0, 60, 119]) {
    traffic.now = now;
    visible.update(traffic, camera, 200, 100);
    expect(visible.count).toBe(2);
  }
  traffic.now = 120;
  visible.update(traffic, camera, 200, 100);
  expect(visible.count).toBe(0);
  traffic.streams.data[1] = 1;
  visible.update(traffic, camera, 200, 100);
  expect(visible.count).toBe(2);
  traffic.streamData[1] = 0;
  visible.update(traffic, camera, 200, 100);
  expect(visible.count).toBe(0);
});

it("reserves the whole topology before a camera move reveals more segments", () => {
  const traffic = setup(),
    visible = new StreamVisibility();
  traffic.traces.build([
    paths[0] ?? [],
    Array.from({ length: 700 }, (_, x) => ({ x: x + 1000, y: 0 })),
  ]);
  visible.update(traffic, { x: 0, y: 0, zoom: 1 }, 200, 100);
  expect(visible.count).toBe(2);
  const storage = visible.data;
  visible.update(traffic, { x: -1000, y: 0, zoom: 1 }, 200, 100);
  expect(visible.count).toBe(699);
  expect(visible.data).toBe(storage);
  // A different traffic source can have the same topology revision.
  const replacement = setup();
  visible.update(replacement, { x: 0, y: 0, zoom: 1 }, 200, 100);
  expect(addresses(visible)).toEqual([0, 1, 0, 2]);
  expect(visible.data).toBe(storage);
});
