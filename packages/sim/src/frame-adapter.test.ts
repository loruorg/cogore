import { decodeLatencyNs, encodeLatencyNs } from "@cogore/schema/display-latency";
import { expect, it } from "vitest";
import legacyFixture from "../../schema/fixtures/visual-packet-v1.json";
import fixture from "../../schema/generated/visual-packet.fixture.json";
import {
  frameSnapshot,
  legacyGaugeFrame,
  normalizeDisplayFrame,
  TextFrameCadence,
} from "./frame-adapter";
import { type FrameLayout, readFrame } from "./packet";

it("dispatches old and new link words without changing other frame bytes", () => {
  for (const version of [1, 2] as const) {
    const buffer = Uint8Array.from(legacyFixture.bytes).buffer;
    const bytes = new DataView(buffer);
    const link = bytes.getUint32(88, true);
    const raw = version === 1 ? 1623 : encodeLatencyNs(80);
    bytes.setUint16(4, version, true);
    bytes.setUint16(link + 2, raw, true);
    const before = new Uint8Array(buffer).slice();
    const view = readFrame(buffer, legacyFixture.layout as FrameLayout, version);
    const frame = frameSnapshot(view, legacyFixture.layout as FrameLayout);
    const gauge = frame.connections[0];
    if (!gauge) throw new Error("Missing connection gauge.");
    const ns = decodeLatencyNs(gauge.latencyLog2, 2);
    expect(
      Math.abs(ns - (version === 1 ? 162300000 : 80)) / (version === 1 ? 162300000 : 80),
    ).toBeLessThan(0.01);
    const legacy = legacyGaugeFrame(view, legacyFixture.layout as FrameLayout);
    expect(new DataView(legacy.gauges).getUint16(view.parts.count * 7 + 1, true)).toBe(
      version === 1 ? raw : 0,
    );
    expect(new Uint8Array(buffer)).toEqual(before);
  }
});

it("validates legacy and new JSON gauges before normalizing a frame", () => {
  const old = { tick: 17, connections: [{ util: 4, latencyMsTenths: 1623, queue: 5, cut: true }] };
  const current = { tick: 17, connections: [{ util: 4, latencyLog2: 1623, queue: 5, cut: true }] };
  expect(normalizeDisplayFrame(old, 1)?.connections[0]?.latencyLog2).toBe(
    encodeLatencyNs(162300000),
  );
  expect(normalizeDisplayFrame(current, 2)).toEqual(current);
  expect(normalizeDisplayFrame(null, 2)).toBeNull();
  for (const [frame, version] of [
    [old, 2],
    [current, 1],
    [{}, 1],
    [undefined, 1],
  ] as const)
    expect(() => normalizeDisplayFrame(frame, version)).toThrow();
  for (const bad of [
    { ...old.connections[0], latencyLog2: 0 },
    { ...old.connections[0], latencyMsTenths: 65536 },
    { ...old.connections[0], latencyMsTenths: "12" },
    { ...old.connections[0], util: -1 },
    { ...old.connections[0], queue: 1.5 },
    { ...old.connections[0], cut: 1 },
  ])
    expect(() => normalizeDisplayFrame({ connections: [bad] }, 1)).toThrow();
});
it("shows each millisecond step and the final pause while live text stays at 4 Hz", () => {
  const gate = new TextFrameCadence();
  const make = (tick: number) => {
    const buffer = Uint8Array.from(fixture.bytes).buffer;
    const bytes = new DataView(buffer);
    bytes.setUint32(24, tick, true);
    bytes.setUint32(28, tick, true);
    return readFrame(buffer);
  };
  const times: number[] = [];
  gate.flushNext();
  if (gate.accept(0))
    times.push((legacyGaugeFrame(make(0), fixture.layout as FrameLayout).tick + 1) * 0.001);
  gate.flushNext();
  if (gate.accept(20))
    times.push((legacyGaugeFrame(make(1), fixture.layout as FrameLayout).tick + 1) * 0.001);
  expect(times).toEqual([0.001, 0.002]);
  const live: number[] = [];
  for (let now = 40; now < 1040; now += 17) if (gate.accept(now)) live.push(now);
  expect(live.length).toBeLessThanOrEqual(4);
  gate.flushNext();
  expect(gate.accept(1040)).toBe(true);
  expect(gate.accept(1041)).toBe(false);
});
