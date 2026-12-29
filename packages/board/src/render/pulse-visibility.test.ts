import { expect, it } from "vitest";
import { PulseVisibility } from "./pulse-visibility";
import { PULSE_CAPACITY, PULSE_FLOATS, Traffic } from "./traffic";

function add(traffic: Traffic, link: number, id: number) {
  const at = traffic.head * PULSE_FLOATS;
  traffic.data[at] = link;
  traffic.data[at + 1] = id;
  traffic.data[at + 3] = 1;
  traffic.head = (traffic.head + 1) % PULSE_CAPACITY;
  traffic.count = Math.min(PULSE_CAPACITY, traffic.count + 1);
  traffic.writes++;
  traffic.revision++;
}
function setup() {
  const traffic = new Traffic();
  traffic.traces.build([
    [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ],
    [
      { x: 1000, y: 0 },
      { x: 1100, y: 0 },
    ],
  ]);
  return traffic;
}
function ids(visibility: PulseVisibility) {
  return Array.from({ length: visibility.count }, (_, i) => visibility.data[i * PULSE_FLOATS + 1]);
}
it("culls complete offscreen traces and retains geometry across camera moves inside the same bounds", () => {
  const traffic = setup(),
    visible = new PulseVisibility();
  add(traffic, 0, 10);
  add(traffic, 1, 20);
  visible.update(traffic, { x: 0, y: 0, zoom: 1 }, 200, 100);
  expect(ids(visible)).toEqual([10]);
  const revision = visible.revision;
  visible.update(traffic, { x: 1, y: 0, zoom: 1 }, 200, 100);
  expect(visible.revision).toBe(revision);
  visible.update(traffic, { x: -900, y: 0, zoom: 1 }, 200, 100);
  expect(ids(visible)).toEqual([20]);
  // A maximum-size mark can cross the viewport while its trace is outside it.
  visible.update(traffic, { x: -330, y: 0, zoom: 1 }, 200, 100);
  expect(ids(visible)).toEqual([]);
  visible.update(traffic, { x: -230, y: 0, zoom: 1 }, 200, 100);
  expect(ids(visible)).toEqual([10]);
});
it("matches visible source slots after ring wrap, reassignment, and paired density changes", () => {
  const traffic = setup(),
    visible = new PulseVisibility();
  for (let i = 0; i < PULSE_CAPACITY; i++) add(traffic, i % 2, i);
  for (let batch = 0; batch < 8; batch++) {
    for (let i = 0; i < 913; i++) add(traffic, (i + batch) % 2, traffic.writes);
    const density = batch % 3 ? 0.5 : 1,
      link = batch % 2;
    visible.update(traffic, { x: link ? -900 : 0, y: 0, zoom: 1 }, 200, 100, density);
    const expected = [];
    for (let i = 0; i < traffic.count; i++)
      if (traffic.data[i * PULSE_FLOATS] === link && (density === 1 || !(i & 2)))
        expected.push(traffic.data[i * PULSE_FLOATS + 1]);
    expect(ids(visible)).toEqual(expected);
  }
});
it("removes deleted or cut traces and clears old slots on an epoch reset", () => {
  const traffic = setup(),
    visible = new PulseVisibility();
  add(traffic, 0, 10);
  add(traffic, 1, 20);
  const camera = { x: 0, y: 0, zoom: 0.1 };
  visible.update(traffic, camera, 200, 100);
  expect(ids(visible)).toEqual([10, 20]);
  traffic.traces.build(
    [
      [
        { x: 0, y: 0 },
        { x: 100, y: 0 },
      ],
    ],
    [false],
  );
  visible.update(traffic, camera, 200, 100);
  expect(ids(visible)).toEqual([]);
  traffic.clear();
  traffic.traces.build([
    [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ],
  ]);
  add(traffic, 0, 30);
  visible.update(traffic, camera, 200, 100);
  expect(ids(visible)).toEqual([30]);
});
