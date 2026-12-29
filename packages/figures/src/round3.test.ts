import { describe, expect, it } from "vitest";
import english from "../../i18n/messages/en.json";
import type { FigureKind } from "./figure";
import { CANARY, canary } from "./models/canary";
import { disk } from "./models/disk";
import { fill, span } from "./models/format";
import { LEASE, lease, leaseRoutes, writeRoutes } from "./models/lease";
import { index } from "./models/lookup";
import { OUTBOX, outbox } from "./models/outbox";
import { probes } from "./models/probes";
import { lastBackup, restore } from "./models/restore";
import { streams } from "./models/streams";
import { slowPage, TAIL, tail } from "./models/tail";
import { slowerThan, TIMEOUT, timeout } from "./models/timeout";
import { builds } from "./registry";
import { FIGURE_WORDS } from "./words";

const octilinear = (points: readonly (readonly [number, number])[]) =>
  points.slice(1).every((point, i) => {
    const prev = points[i] as readonly [number, number];
    const dx = Math.abs(point[0] - prev[0]);
    const dy = Math.abs(point[1] - prev[1]);
    return dx < 1e-6 || dy < 1e-6 || Math.abs(dx - dy) < 1e-6;
  });

describe("latency", () => {
  it("makes a page wait for a slow call more often as it makes more calls", () => {
    expect(tail(0).slowPages).toBeCloseTo(0.01, 6);
    expect(tail(2).slowPages).toBeCloseTo(0.182, 3);
    expect(tail(3).slowPages).toBeCloseTo(0.634, 3);
    const share = tail(TAIL.start).slowPages;
    const hot = Array.from({ length: TAIL.pages }, (_, k) => slowPage(k, share)).filter(Boolean);
    expect(hot.length).toBe(Math.round(share * TAIL.pages));
  });
});

describe("deadlines", () => {
  it("holds calls/s x timeout workers in a fault", () => {
    expect(timeout(0)).toMatchObject({ ms: 200, held: 22, full: false });
    expect(timeout(1)).toMatchObject({ ms: 400, held: 42, full: false });
    expect(timeout(TIMEOUT.start)).toMatchObject({ ms: 10_000, held: 64, full: true });
  });
  it("cuts healthy calls only when the timeout is under the normal p99", () => {
    expect(slowerThan(TIMEOUT.medianMs)).toBeCloseTo(0.5, 6);
    expect(slowerThan(TIMEOUT.p99Ms)).toBeCloseTo(0.01, 3);
    expect(timeout(0).cut).toBeGreaterThan(0.15);
    expect(timeout(1).cut).toBeLessThan(0.001);
  });
});

describe("coordination", () => {
  it("rejects the late write only with fencing", () => {
    expect(lease(true)).toMatchObject({ old: 33, token: 34, accepted: false });
    expect(lease(false).accepted).toBe(true);
    expect(lease(true, 2).old).toBe(LEASE.firstToken + 2);
  });
  it("routes every lane at 0, 45 or 90 degrees", () => {
    for (const r of [0, 1] as const) {
      const a = leaseRoutes(r);
      const b = writeRoutes(r);
      for (const route of [a.ask, a.grant, b.write, b.answer]) expect(octilinear(route)).toBe(true);
    }
  });
});

describe("transactions, indexing, storage, recovery", () => {
  it("loses an event only without the outbox", () => {
    expect(outbox(true)).toMatchObject({ orders: 10, events: 10, lost: 0 });
    expect(outbox(false)).toMatchObject({ orders: 10, events: 8, lost: 2 });
    expect(outbox(false, 4).lost).toBe(1);
    expect(OUTBOX.crashes.length).toBe(2);
  });
  it("reads 4 pages with the index and every row without it", () => {
    expect(index(true)).toMatchObject({ depth: 3, reads: 4, writes: 2 });
    expect(index(false)).toMatchObject({ reads: 1_000_000, writes: 1 });
  });
  it("fills 10 GB at 5 MB/s in about 33 minutes", () => {
    expect(disk(1, false).fullSeconds).toBe(2000);
    expect(span(disk(1, false).fullSeconds)).toBe("33 minutes");
    expect(disk(1, true).localMb).toBe(100);
  });
  it("restores 500 GB at 100 Mbps in about 11 hours", () => {
    expect(restore(0, false).rtoS).toBe(40_000);
    expect(span(restore(0, false).rtoS)).toBe("11 hours");
    expect(restore(0, true).rtoS).toBe(4000);
    expect(restore(1, false).rpoS).toBe(900);
    expect([60, 15, 4].map(lastBackup)).toEqual([0, 45, 56]);
  });
});

describe("observability, deployment, transport", () => {
  it("shows the full disk only with a probe on it", () => {
    expect(probes(false)).toMatchObject({ found: false, scales: false, waiting: 10_000 });
    expect(probes(true).use.disk).toBe(1);
  });
  it("fails 5% for 15 s with a canary, all requests for 105 s at once", () => {
    expect(canary(true)).toMatchObject({ share: 0.05, seconds: 15, failed: 750 });
    expect(canary(false)).toMatchObject({ share: 1, seconds: 105, failed: 105_000 });
    expect(CANARY.checkS * CANARY.strikes).toBe(15);
  });
  it("needs 7, 3 and 2 round trips for 30 files", () => {
    expect([0, 1, 2].map((i) => streams(i).trips)).toEqual([7, 3, 2]);
    expect(streams(0).ms).toBe(630);
    expect(streams(2)).toMatchObject({ connections: 1, ms: 180 });
  });
});

describe("round 3 figures build", () => {
  const kinds: FigureKind[] = [
    "tail",
    "timeout",
    "lease",
    "outbox",
    "lookup",
    "disk",
    "restore",
    "probes",
    "canary",
    "streams",
  ];
  const en = english as Record<string, string>;
  const words = (kind: FigureKind) =>
    Object.fromEntries(
      (FIGURE_WORDS[kind] ?? []).map((word) => [word, en[`figures.${kind}.${word}`] ?? ""]),
    );
  it.each(kinds)("%s draws a complete static frame", (kind) => {
    const figure = builds[kind];
    const built = figure.build("A figure");
    expect(built.svg).toContain('data-cam="');
    expect(built.svg).not.toMatch(/NaN|undefined|#[0-9a-f]{3,6}\b/i);
    expect(built.svg).toContain('data-k="marks"');
    const text = fill(en[`figures.${kind}.readout`] ?? "", figure.end("en", words(kind)));
    expect(text).not.toMatch(/\{[a-z]+\}/i);
    expect(text.length).toBeGreaterThan(5);
    for (const part of ["title", "hint", "readout", "alt", "control"])
      expect(en[`figures.${kind}.${part}`]?.length ?? 0).toBeGreaterThan(2);
  });
});
