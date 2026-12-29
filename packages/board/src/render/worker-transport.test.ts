import { Buffer } from "node:buffer";
import { expect, it } from "vitest";
import { PulseVisibility } from "./pulse-visibility";
import type { Primitive } from "./scene";
import { retainSceneGroups, sceneGeneration, sceneGroups } from "./scene-cache";
import { PULSE_CAPACITY, PULSE_FLOATS, Traffic } from "./traffic";
import { SceneReceiver, SceneSender, TrafficReceiver, TrafficSender } from "./worker-transport";

const path = (x: number): Primitive => ({
  kind: "path",
  color: "#ffffff",
  width: 2,
  points: [
    { x, y: 0 },
    { x: x + 10, y: 10 },
  ],
});
const bytes = (value: ArrayBufferView) =>
  Buffer.from(value.buffer, value.byteOffset, value.byteLength);
const same = (a: ArrayBufferView, b: ArrayBufferView) =>
  expect(Buffer.compare(bytes(a), bytes(b))).toBe(0);

it("retains unchanged scene groups through edits, skipped generations, placement tails and shrink", () => {
  const sender = new SceneSender(),
    receiver = new SceneReceiver();
  const a = [path(1)],
    b = [path(2), path(3)];
  const frame = [...a, ...b, path(4)];
  retainSceneGroups(frame, [a, b]);
  const send = () => {
    const packet = sender.encode(frame);
    if (packet) receiver.apply(structuredClone(packet));
    expect(receiver.primitives).toEqual(frame);
    return packet;
  };
  expect(send()?.changes).toHaveLength(3);
  const kept = sceneGroups(receiver.primitives)?.[1];
  const generation = sceneGeneration(receiver.primitives);
  expect(send()).toBeUndefined();
  expect(sceneGeneration(receiver.primitives)).toBe(generation);
  const next = [path(8)];
  frame.splice(0, 1, ...next);
  retainSceneGroups(frame, [next, b]);
  retainSceneGroups(frame, [next, b]);
  expect(send()?.changes).toHaveLength(1);
  expect(sceneGroups(receiver.primitives)?.[1]).toBe(kept);
  frame.splice(0, frame.length, ...b);
  retainSceneGroups(frame, [b]);
  expect(send()?.length).toBe(1);
  frame.length = 0;
  retainSceneGroups(frame, []);
  expect(send()?.length).toBe(0);
  expect(sceneGroups(receiver.primitives)).toEqual([]);
});

function put(traffic: Traffic, count: number, start: number) {
  for (let i = 0; i < count; i++) {
    const at = traffic.head * PULSE_FLOATS;
    for (let field = 0; field < PULSE_FLOATS; field++)
      traffic.data[at + field] = start + i + field / 16;
    traffic.data[at] = i % 2;
    traffic.head = (traffic.head + 1) % PULSE_CAPACITY;
    traffic.count = Math.min(PULSE_CAPACITY, traffic.count + 1);
    traffic.writes++;
  }
  traffic.revision++;
}
function fixture() {
  const sender = new TrafficSender(),
    receiver = new TrafficReceiver();
  let buffer = new ArrayBuffer(0);
  const traffic = new Traffic();
  traffic.traces.build([
    [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ],
    [
      { x: 0, y: 50 },
      { x: 100, y: 50 },
    ],
  ]);
  const send = (source = traffic) => {
    const packet = sender.encode(source, buffer);
    const capacity = packet.buffer.byteLength;
    const received = structuredClone(packet, { transfer: [packet.buffer] });
    expect(packet.buffer.byteLength).toBe(0);
    receiver.apply(received);
    buffer = structuredClone(received.buffer, { transfer: [received.buffer] });
    expect(buffer.byteLength).toBe(capacity);
    const target = receiver.traffic;
    same(target.data, source.data);
    expect(target.now).toBe(source.now);
    expect(target.running).toBe(source.running);
    expect(target.head).toBe(source.head);
    expect(target.writes).toBe(source.writes);
    same(target.traces.data, source.traces.data);
    same(target.traces.bounds, source.traces.bounds);
    same(target.traces.sizes, source.traces.sizes);
    same(target.streamData, source.streamData);
    return packet;
  };
  return { traffic, receiver, send };
}

it("sends exact ring changes across skipped frames, wrap, full overwrite and epoch reset", () => {
  const { traffic, receiver, send } = fixture();
  put(traffic, 20, 1);
  expect(send().chunks.some((chunk) => chunk.target === "data")).toBe(true);
  expect(send().floats).toBe(0);
  put(traffic, PULSE_CAPACITY - 24, 100);
  send();
  put(traffic, 30, 200);
  expect(send().chunks.filter((chunk) => chunk.target === "data")).toHaveLength(2);
  put(traffic, PULSE_CAPACITY * 2 + 57, 300);
  const full = send();
  expect(
    full.chunks
      .filter((chunk) => chunk.target === "data")
      .reduce((n, chunk) => n + chunk.length, 0),
  ).toBe(PULSE_CAPACITY * PULSE_FLOATS);
  const reset = receiver.traffic.resetRevision;
  traffic.clear();
  put(traffic, 3, 9);
  send();
  expect(receiver.traffic.resetRevision).toBeGreaterThan(reset);
  traffic.now = 921.125;
  traffic.running = false;
  expect(send().floats).toBe(0);
});

it("keeps monotonic GPU revisions when a replacement source reuses all source revisions", () => {
  const { traffic, receiver, send } = fixture();
  traffic.streamData[1] = 0.25;
  send();
  const trace = receiver.traffic.traces.revision,
    topology = receiver.traffic.traces.topologyRevision;
  const stream = receiver.traffic.streamRevision;
  const other = new Traffic();
  other.traces.build([
    [
      { x: 10, y: 30 },
      { x: 40, y: 50 },
    ],
  ]);
  other.streamData[1] = 0.75;
  send(other);
  expect(receiver.traffic.traces.revision).toBeGreaterThan(trace);
  expect(receiver.traffic.traces.topologyRevision).toBeGreaterThan(topology);
  expect(receiver.traffic.streamRevision).toBeGreaterThan(stream);
});

it("copies changed trace rows, independent size edits and density, and retains storage during camera-only frames", () => {
  const { traffic, receiver, send } = fixture();
  send();
  const data = receiver.traffic.traces.data;
  traffic.traces.update([
    [
      { x: 0, y: 0 },
      { x: 120, y: 10 },
    ],
    [
      { x: 0, y: 50 },
      { x: 100, y: 50 },
    ],
  ]);
  const packet = send();
  expect(packet.chunks.some((chunk) => chunk.target === "traces")).toBe(true);
  expect(receiver.traffic.traces.data).toBe(data);
  traffic.traces.sizes[0] = 300;
  traffic.traces.sizeRevision++;
  expect(send().chunks.map((chunk) => chunk.target)).toEqual(["sizes"]);
  traffic.streamData[0] = 47;
  traffic.streamData[1] = 0.3;
  traffic.streamRevision++;
  expect(send().chunks.map((chunk) => chunk.target)).toEqual(["streamData"]);
  expect(send().floats).toBe(0);
  traffic.traces.build([]);
  traffic.clear();
  send();
});

it("gives the same pulse and stream visibility after transfer for pan, zoom and pause", () => {
  const { traffic, receiver, send } = fixture();
  traffic.running = true;
  traffic.streamData[0] = 30;
  traffic.streamData[1] = 0.4;
  put(traffic, 400, 0);
  const sourceVisibility = new PulseVisibility(),
    targetVisibility = new PulseVisibility();
  for (const [zoom, now, running] of [
    [1, 0, true],
    [0.2, 200, true],
    [2, 350, false],
    [2, 350, false],
    [1, 600, true],
  ] as const) {
    traffic.now = now;
    traffic.running = running;
    send();
    const camera = { x: 10, y: 20, zoom };
    for (const source of [traffic, receiver.traffic]) source.streams.update(source, zoom);
    sourceVisibility.update(traffic, camera, 500, 300);
    targetVisibility.update(receiver.traffic, camera, 500, 300);
    expect(targetVisibility.count).toBe(sourceVisibility.count);
    same(targetVisibility.data, sourceVisibility.data);
    same(receiver.traffic.streams.data, traffic.streams.data);
    same(receiver.traffic.streams.pulseEnabled, traffic.streams.pulseEnabled);
  }
});
