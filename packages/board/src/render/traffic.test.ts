import type { Span } from "@cogore/schema";
import { encodeLatencyNs } from "@cogore/schema/display-latency";
import { describe, expect, it } from "vitest";
import { cssBoardColors } from "./svg";
import {
  PULSE_CAPACITY,
  PULSE_FLOATS,
  pulseTravelMs,
  streamLoad,
  Traffic,
  type TrafficFrame,
  TrafficTraces,
} from "./traffic";

const layout = { epoch: 1, revision: 1, connectionIds: ["a", "b"] };
function frame(count = 1, sequence = 0): TrafficFrame {
  const pulses = new DataView(new ArrayBuffer(count * 16));
  for (let i = 0; i < count; i++) {
    pulses.setFloat32(i * 16 + 8, 100, true);
    pulses.setUint8(i * 16 + 13, 16);
  }
  const groups = new DataView(new ArrayBuffer(12));
  groups.setUint32(8, count, true);
  return {
    version: 1,
    epoch: 1,
    sequence,
    timeOrigin: 1,
    time: 1,
    complete: false,
    pulses: { count, bytes: pulses },
    groups: { count: 1, bytes: groups },
    densities: { count: 0, bytes: new DataView(new ArrayBuffer(0)) },
  };
}
describe("binary traffic display", () => {
  it("uses all six physical reference times and keeps region times exact", () => {
    const references: [Span, number][] = [
      ["chip", 1],
      ["node", 100],
      ["rack", 1000],
      ["datacenter", 1000],
      ["region", 1_000_000],
      ["planet", 1_000_000],
    ];
    for (const [span, ns] of references) {
      expect(pulseTravelMs(ns / 1e6, span)).toBeCloseTo(320 * (1 + Math.log10(2)), 10);
      expect(pulseTravelMs(0, span)).toBe(320);
      expect(pulseTravelMs(1e30, span)).toBe(2000);
    }
    expect(pulseTravelMs(80 / 1e6, "chip") / pulseTravelMs(1 / 1e6, "chip")).toBeGreaterThanOrEqual(
      2,
    );
    for (const latency of [-1, 0, 0.000001, 0.00008, 0.1, 1, 10, 100, 1000, 1e30]) {
      const old = Math.max(260, Math.min(2000, 320 * (1 + Math.log10(1 + Math.max(0, latency)))));
      expect(pulseTravelMs(latency)).toBe(old);
      expect(pulseTravelMs(latency, "region")).toBe(old);
      expect(pulseTravelMs(latency, "planet")).toBe(old);
    }
  });
  it("applies the selected span to pulse groups and stream gauges across resets", () => {
    for (const span of ["chip", "node", "rack", "datacenter", "region", "planet"] as const) {
      const traffic = new Traffic(span);
      const input = frame(4);
      const links = new DataView(new ArrayBuffer(16));
      for (const [link, ns] of [1, 80].entries())
        links.setUint16(link * 8 + 2, encodeLatencyNs(ns), true);
      const groups = new DataView(new ArrayBuffer(24));
      groups.setUint32(8, 2, true);
      groups.setUint32(12 + 4, 2, true);
      groups.setUint32(12 + 8, 2, true);
      for (let i = 0; i < 4; i++) {
        const link = i < 2 ? 0 : 1;
        input.pulses.bytes.setUint16(i * 16, link, true);
        input.pulses.bytes.setFloat32(i * 16 + 8, 1e9 / (link ? 80 : 1), true);
        input.pulses.bytes.setUint8(i * 16 + 14, i % 2);
      }
      const packet = {
        ...input,
        version: 2 as const,
        links: { count: 2, bytes: links },
        groups: { count: 2, bytes: groups },
      };
      for (const epoch of [1, 2]) {
        traffic.ingest(packet, { ...layout, epoch }, 0);
        for (const [link, ns] of [1, 80].entries()) {
          const at = link * 2 * PULSE_FLOATS;
          const expected = pulseTravelMs(ns / 1e6, span);
          expect(traffic.data[at + 2]).toBeCloseTo(expected, 3);
          expect(traffic.data[at + PULSE_FLOATS + 1]).toBeCloseTo(expected, 3);
          const decoded = 2 ** (encodeLatencyNs(ns) / 256) - 1;
          expect(traffic.streamData[link * 4 + 3]).toBeCloseTo(
            pulseTravelMs(decoded / 1e6, span),
            3,
          );
        }
      }
    }
  });
  it("rejects unknown spans before it can replace the current reference", () => {
    const traffic = new Traffic("chip");
    for (const span of [null, "", "scale", "toString", "__proto__"]) {
      expect(() => traffic.setSpan(span as Span)).toThrow(/span/);
      expect(() => pulseTravelMs(1, span as Span)).toThrow(/span/);
    }
    const input = frame();
    input.pulses.bytes.setFloat32(8, 1e9, true);
    traffic.ingest(input, layout, 0);
    expect(traffic.data[2]).toBeCloseTo(pulseTravelMs(0.000001, "chip"), 3);
  });
  it("decodes the latency word by its declared version before pulse timing", () => {
    for (const version of [1, 2] as const) {
      const traffic = new Traffic();
      const bytes = new DataView(new ArrayBuffer(8));
      bytes.setUint16(2, 1623, true);
      const input = { ...frame(0), version, links: { count: 1, bytes } };
      traffic.ingest(input, layout, 0);
      const milliseconds = version === 1 ? 162.3 : (2 ** (1623 / 256) - 1) / 1e6;
      expect(traffic.streamData[3]).toBeCloseTo(pulseTravelMs(milliseconds), 3);
      if (version === 2) expect(Math.abs(milliseconds * 1e6 - 80) / 80).toBeLessThan(0.01);
    }
  });

  it("rejects an absent or unknown version before changing traffic state", () => {
    const traffic = new Traffic();
    traffic.ingest(frame(1), layout, 0);
    const before = traffic.data.slice();
    for (const version of [undefined, 0, 3, "2"]) {
      expect(() =>
        traffic.ingest({ ...frame(1, 1), version } as TrafficFrame, layout, 100),
      ).toThrow(/version/);
      expect(Buffer.from(traffic.data.buffer).equals(Buffer.from(before.buffer))).toBe(true);
    }
  });
  it("copies density, utilization, and latency, and counts visual spawns per display second", () => {
    const traffic = new Traffic();
    const density = new DataView(new ArrayBuffer(16)),
      links = new DataView(new ArrayBuffer(8));
    density.setFloat32(8, 100, true);
    density.setUint8(12, 128);
    links.setUint8(0, 200);
    links.setUint16(2, 1000, true);
    const input = {
      ...frame(30),
      densities: { count: 1, bytes: density },
      links: { count: 1, bytes: links },
    };
    traffic.ingest(input, layout, 0);
    expect(traffic.streamData[0]).toBe(30);
    // Load is the log of the measured attempt rate, not a capped sampled density.
    expect(traffic.streamData[1]).toBeCloseTo(streamLoad(100));
    expect(traffic.streamData[2]).toBeCloseTo(200 / 255);
    expect(traffic.streamData[3]).toBeCloseTo(pulseTravelMs(100), 3);
    traffic.ingest({ ...input, sequence: 1 }, layout, 100);
    expect(traffic.streamData[0]).toBe(30);
    traffic.control(true, 4, 100);
    for (let time = 2; time <= 5; time++)
      traffic.ingest({ ...input, sequence: time, time }, layout, 100 * time);
    expect(traffic.streamData[0]).toBe(120);
    traffic.ingest({ ...frame(0, 6), time: 9 }, layout, 900);
    expect(traffic.streamData[0]).toBe(0);
    expect(traffic.streamData[1]).toBe(0);
  });
  it("uses measured density with no marks, sums classes, and replaces repeated or idle windows", () => {
    const traffic = new Traffic();
    const density = new DataView(new ArrayBuffer(48));
    density.setFloat32(8, 20, true);
    density.setUint32(16 + 4, 1, true);
    density.setFloat32(16 + 8, 7.5, true);
    density.setUint16(32, 1, true);
    density.setFloat32(32 + 8, 4, true);
    const input = { ...frame(0), densities: { count: 3, bytes: density } };
    traffic.ingest(input, layout, 0);
    expect([...traffic.rates]).toEqual([
      [0, 27.5],
      [1, 4],
    ]);
    traffic.ingest({ ...input, sequence: 1 }, layout, 100);
    expect(traffic.rates.get(0)).toBe(27.5);
    structuredClone(density.buffer, { transfer: [density.buffer as ArrayBuffer] });
    expect(traffic.rates.get(1)).toBe(4);
    traffic.ingest(frame(40, 2), layout, 200);
    expect([...traffic.rates.values()]).toEqual([0, 0]);
  });
  it("keeps every bend inside the culling bounds and replaces old bounds", () => {
    const traces = new TrafficTraces();
    traces.build([
      [
        { x: -50, y: 100 },
        { x: 250, y: -20 },
        { x: -30, y: 110 },
      ],
      [],
    ]);
    expect([...traces.bounds.slice(0, 8)]).toEqual([-50, -20, 250, 110, 0, 0, 0, 0]);
    traces.build([
      [
        { x: 1, y: 2 },
        { x: 3, y: 4 },
      ],
    ]);
    expect([...traces.bounds.slice(0, 4)]).toEqual([1, 2, 3, 4]);
  });
  it("maps transport time to the specified display duration", () => {
    for (const [latency, duration] of [
      [1, 416],
      [10, 653],
      [100, 961],
      [1000, 1280],
      [10000, 1600],
    ]) {
      expect(Math.abs(pulseTravelMs(latency ?? 0) - (duration ?? 0))).toBeLessThan(1);
    }
    expect(pulseTravelMs(1e30)).toBe(2000);
  });
  it("copies borrowed pulse bytes before the worker detaches them", () => {
    const traffic = new Traffic(),
      input = frame();
    input.pulses.bytes.setFloat32(4, -0.05, true);
    traffic.ingest(input, layout, 100);
    const start = traffic.data[1];
    structuredClone(input.pulses.bytes.buffer, {
      transfer: [input.pulses.bytes.buffer as ArrayBuffer],
    });
    expect(traffic.count).toBe(1);
    expect(traffic.data[1]).toBe(start);
    expect(start).toBeCloseTo(-50, 3);
    expect(traffic.data[2]).toBeCloseTo(653.245659, 3);
  });
  it("freezes existing marks on pause and hidden pages, with no jump on resume", () => {
    const traffic = new Traffic();
    traffic.control(true, 1, 100);
    traffic.ingest(frame(), layout, 100);
    traffic.advance(300);
    expect(traffic.now).toBe(200);
    traffic.control(false, 1, 300);
    traffic.advance(2300);
    expect(traffic.now).toBe(200);
    traffic.control(true, 16, 2300);
    traffic.advance(2400);
    expect(traffic.now).toBe(300);
    traffic.visibility(false, 2400);
    traffic.advance(12400);
    expect(traffic.now).toBe(300);
    traffic.visibility(true, 12400);
    traffic.advance(12500);
    expect(traffic.now).toBe(400);
    expect(traffic.data[2]).toBeCloseTo(pulseTravelMs(10), 3);
  });
  it("changes future spawn spacing without moving an existing mark", () => {
    const traffic = new Traffic();
    traffic.control(true, 1, 0);
    traffic.ingest(frame(), layout, 0);
    const before = traffic.data.slice(0, PULSE_FLOATS);
    traffic.control(true, 4, 0);
    const next = frame(1, 1);
    next.pulses.bytes.setFloat32(4, 1, true);
    traffic.ingest(next, layout, 0);
    expect(traffic.data.slice(0, PULSE_FLOATS)).toEqual(before);
    expect(traffic.data[PULSE_FLOATS + 1]).toBe(250);
  });
  it("bounds overflow and keeps marks of surviving links across a new epoch by id", () => {
    const traffic = new Traffic();
    traffic.control(true, 1, 0);
    for (let i = 0; i < 9; i++) traffic.ingest(frame(4096, i), layout, 0);
    expect(traffic.count).toBe(PULSE_CAPACITY);
    expect(traffic.dropped).toBe(4096);
    expect(traffic.data.length).toBe(PULSE_CAPACITY * PULSE_FLOATS);
    // Link "a" moves to index 1 in the next layout. Link "b" is gone.
    const second = frame(4096, 9);
    for (let i = 0; i < 4096; i++) second.pulses.bytes.setUint16(i * 16, 1, true);
    traffic.ingest(second, layout, 0);
    const reset = traffic.resetRevision;
    traffic.ingest(frame(0), { epoch: 2, revision: 1, connectionIds: ["c", "a"] }, 10);
    expect(traffic.resetRevision).toBeGreaterThan(reset);
    let kept = 0,
      ended = 0;
    for (let slot = 0; slot < traffic.count; slot++) {
      const at = slot * PULSE_FLOATS;
      if ((traffic.data[at + 8] ?? 0) > traffic.now) {
        kept++;
        expect(traffic.data[at]).toBe(1);
      } else ended++;
    }
    expect(kept).toBe(PULSE_CAPACITY - 4096);
    expect(ended).toBe(4096);
    expect(traffic.lastSequence).toBe(0);
  });
  it("fades marks on links removed by an edit, or ends them at once when paused", () => {
    const traffic = new Traffic();
    traffic.control(true, 1, 0);
    traffic.ingest(frame(2), layout, 0);
    traffic.retain(new Set(["b"]));
    expect(traffic.fading(0)).toBe(true);
    expect(traffic.streamData[1]).toBe(-1);
    traffic.advance(200);
    expect(traffic.settleFades()).toBe(true);
    expect(traffic.fading(0)).toBe(false);
    for (let slot = 0; slot < 2; slot++) expect(traffic.data[slot * PULSE_FLOATS + 8]).toBe(200);
    const paused = new Traffic();
    paused.ingest(frame(2), layout, 0);
    paused.retain(new Set(["b"]));
    expect(paused.fading(0)).toBe(false);
    expect(paused.data[8]).toBe(0);
  });
  it("starts marks on a new link only after its energize head has crossed it", () => {
    const traffic = new Traffic();
    traffic.control(true, 1, 0);
    traffic.ingest(frame(1), { ...layout, epoch: 5 }, 0, [400, 0]);
    expect(traffic.data[1]).toBe(400);
  });
  it("keeps one mark in four as a sparse direction mark", () => {
    const traffic = new Traffic();
    traffic.ingest(frame(8), layout, 0);
    const flags = Array.from({ length: 8 }, (_, slot) => traffic.data[slot * PULSE_FLOATS + 10]);
    expect(flags).toEqual([1, 0, 0, 0, 1, 0, 0, 0]);
  });
  it("rejects duplicate and old frames, and does not turn a response into a second mark", () => {
    const traffic = new Traffic(),
      input = frame(1, 3);
    input.pulses.bytes.setUint8(14, 1);
    input.pulses.bytes.setUint8(15, 1);
    input.pulses.bytes.setUint8(12, 255);
    input.pulses.bytes.setUint8(13, 11);
    traffic.ingest(input, layout, 0);
    traffic.ingest(input, layout, 0);
    traffic.ingest(frame(1, 2), layout, 0);
    expect(traffic.count).toBe(1);
    expect(traffic.data[3]).toBe(11 / 16);
    expect(traffic.data[6]).toBe(1);
    expect(traffic.data[7]).toBe(1);
  });
  it("delays a response and retry relaunch until the drawn previous leg is complete", () => {
    const traffic = new Traffic(),
      input = frame(4);
    input.pulses.bytes.setUint8(16 + 14, 1);
    input.pulses.bytes.setUint8(32 + 3, 1);
    input.pulses.bytes.setUint8(48 + 15, 4);
    traffic.ingest(input, layout, 0);
    expect(traffic.data[PULSE_FLOATS + 1]).toBeCloseTo(pulseTravelMs(10), 3);
    expect(traffic.data[PULSE_FLOATS * 3 + 1]).toBeCloseTo(pulseTravelMs(10) * 2, 3);
  });
});
describe("retained trace coordinates", () => {
  it("uses fixed arrows every 64 CSS pixels on each active trace, with no text of its own", () => {
    const traffic = new Traffic();
    traffic.traces.build(
      [
        [
          { x: 0, y: 0 },
          { x: 200, y: 0 },
        ],
        [
          { x: 0, y: 0 },
          { x: 200, y: 0 },
        ],
      ],
      [true, false],
    );
    traffic.rates.set(0, 24);
    traffic.rates.set(1, 12);
    const normal = traffic.reducedPrimitives(cssBoardColors, 1);
    expect(normal.filter((item) => item.kind === "path")).toHaveLength(3);
    // The link label shows the measured rate in every motion setting.
    expect(normal.filter((item) => item.kind === "text")).toEqual([]);
    const zoom = traffic.reducedPrimitives(cssBoardColors, 0.5);
    expect(zoom.filter((item) => item.kind === "path")).toHaveLength(2);
    expect(traffic.reducedPrimitives(cssBoardColors, 1)).toEqual(normal);
  });

  it("follows exact segment distance and disables cut or missing routes", () => {
    const traces = new TrafficTraces();
    traces.build(
      [
        [
          { x: 0, y: 0 },
          { x: 30, y: 0 },
          { x: 30, y: 40 },
        ],
        [],
      ],
      [true, false],
    );
    expect(traces.at(0, 0.5)).toEqual({ x: 30, y: 5, dx: 0, dy: 1 });
    expect(traces.at(0, 0)).toEqual({ x: 0, y: 0, dx: 1, dy: 0 });
    expect(traces.at(0, 1)).toEqual({ x: 30, y: 40, dx: 0, dy: 1 });
    expect(traces.data[7]).toBe(0);
  });
});
