/** Temporary text adapter. Renderer code uses FrameView directly. */
import type { FrameSnapshot, PartState, TargetResult } from "@cogore/schema";
import {
  type DisplayVersion,
  decodeLatencyNs,
  encodeLatencyNs,
  latencyToLegacyTenths,
} from "@cogore/schema/display-latency";
import type { GaugeFrameMessage } from "./api";
import type { FrameLayout, FrameView } from "./packet";

const states: PartState[] = [
  "ready",
  "busy",
  "saturated",
  "failed",
  "starting",
  "breakerOpen",
  "halfOpen",
];
const correctnessKeys = [
  "lostWrites",
  "staleReads",
  "readYourWritesViolations",
  "duplicates",
  "doubleSpends",
  "doubleBookings",
  "outOfOrder",
  "lateEventsDropped",
  "splitBrainWrites",
] as const;
export function frameSnapshot(view: FrameView, layout: FrameLayout): FrameSnapshot {
  const correctness = {
    lostWrites: 0,
    staleReads: 0,
    readYourWritesViolations: 0,
    duplicates: 0,
    doubleSpends: 0,
    doubleBookings: 0,
    outOfOrder: 0,
    lateEventsDropped: 0,
    splitBrainWrites: 0,
  };
  for (let i = 0; i < correctnessKeys.length; i++) {
    const key = correctnessKeys[i];
    if (key) correctness[key] = view.correctness.bytes.getFloat64(i * 8, true);
  }
  return {
    tick: view.tick,
    costUsdMonth: view.costUsdMonth,
    correctness,
    parts: Array.from({ length: view.parts.count }, (_, i) => {
      const b = view.parts.bytes,
        at = i * 8;
      return {
        cpu: b.getUint8(at),
        ram: b.getUint8(at + 1),
        disk: b.getUint8(at + 2),
        err: b.getUint8(at + 3),
        queue: b.getUint16(at + 4, true),
        state: states[b.getUint8(at + 6)] ?? "ready",
      };
    }),
    connections: Array.from({ length: view.links.count }, (_, i) => {
      const b = view.links.bytes,
        at = i * 8;
      return {
        util: b.getUint8(at),
        cut: !!b.getUint8(at + 1),
        latencyLog2:
          view.version === 2
            ? b.getUint16(at + 2, true)
            : encodeLatencyNs(decodeLatencyNs(b.getUint16(at + 2, true), 1)),
        queue: b.getUint16(at + 4, true),
      };
    }),
    classes: Array.from({ length: view.classes.count }, (_, i) => {
      const b = view.classes.bytes,
        at = i * 40;
      return {
        rate: b.getFloat64(at, true),
        servedRate: b.getFloat64(at + 8, true),
        errorRate: b.getFloat64(at + 16, true),
        p50Ms: b.getFloat64(at + 24, true),
        p99Ms: b.getFloat64(at + 32, true),
      };
    }),
    targets: layout.targets.map((target, i) => {
      const at = i * 16,
        failed = view.targets.bytes.getUint32(at + 8, true);
      return {
        ...target,
        measured: view.targets.bytes.getFloat64(at, true),
        firstFailedTick: failed === 0xffffffff ? null : failed,
        pass: !!view.targets.bytes.getUint8(at + 12),
      } as TargetResult;
    }),
  };
}
export function legacyGaugeFrame(view: FrameView, layout: FrameLayout): GaugeFrameMessage {
  const frame = frameSnapshot(view, layout);
  const gauges = new ArrayBuffer(view.parts.count * 7 + view.links.count * 6),
    b = new DataView(gauges);
  let at = 0;
  for (let i = 0; i < view.parts.count; i++) {
    const p = view.parts.bytes,
      base = i * 8;
    b.setUint8(at++, p.getUint8(base));
    b.setUint8(at++, p.getUint8(base + 1));
    b.setUint8(at++, p.getUint8(base + 2));
    b.setUint16(at, p.getUint16(base + 4, true), true);
    at += 2;
    b.setUint8(at++, p.getUint8(base + 3));
    b.setUint8(at++, p.getUint8(base + 6));
  }
  for (let i = 0; i < view.links.count; i++) {
    const p = view.links.bytes,
      base = i * 8;
    b.setUint8(at++, p.getUint8(base));
    b.setUint16(at, latencyToLegacyTenths(p.getUint16(base + 2, true), view.version), true);
    at += 2;
    b.setUint16(at, p.getUint16(base + 4, true), true);
    at += 2;
    b.setUint8(at++, p.getUint8(base + 1));
  }
  return {
    type: "frame",
    tick: view.tick,
    partCount: view.parts.count,
    connectionCount: view.links.count,
    gauges,
    classes: frame.classes,
    targets: frame.targets,
    correctness: frame.correctness,
    costUsdMonth: frame.costUsdMonth,
    pulses: [],
    densities: [],
  };
}

/** JSON from a matched host is still checked at the display version boundary. */
export function normalizeDisplayFrame(
  frame: unknown,
  version: DisplayVersion,
): FrameSnapshot | null {
  if (frame === null) return null;
  if (!frame || typeof frame !== "object" || !Array.isArray((frame as FrameSnapshot).connections))
    throw new Error("Invalid simulator display result.");
  if (version !== 1 && version !== 2) throw new Error("Invalid simulator display version.");
  const input = frame as FrameSnapshot;
  const field = version === 1 ? "latencyMsTenths" : "latencyLog2";
  const connections = input.connections.map((value) => {
    if (!value || typeof value !== "object") throw new Error("Invalid simulator display result.");
    const row = value as unknown as Record<string, unknown>;
    if (
      Object.keys(row).length !== 4 ||
      !Object.hasOwn(row, field) ||
      typeof row.util !== "number" ||
      !Number.isInteger(row.util) ||
      row.util < 0 ||
      row.util > 255 ||
      typeof row.queue !== "number" ||
      !Number.isInteger(row.queue) ||
      row.queue < 0 ||
      row.queue > 65535 ||
      typeof row.cut !== "boolean" ||
      typeof row[field] !== "number"
    )
      throw new Error("Invalid simulator display result.");
    const latency = row[field] as number;
    const ns = decodeLatencyNs(latency, version);
    return {
      util: row.util,
      queue: row.queue,
      cut: row.cut,
      latencyLog2: version === 2 ? latency : encodeLatencyNs(ns),
    };
  });
  return { ...input, connections };
}

/** Live text uses 4 Hz. A discrete step or pause must show its final state. */
export class TextFrameCadence {
  #next = Number.NEGATIVE_INFINITY;
  #forced = false;
  reset(): void {
    this.#next = Number.NEGATIVE_INFINITY;
    this.#forced = false;
  }
  flushNext(): void {
    this.#forced = true;
  }
  accept(now: number, final = false): boolean {
    if (!this.#forced && !final && now < this.#next) return false;
    this.#forced = false;
    this.#next = now + 250;
    return true;
  }
}
