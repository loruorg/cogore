import { describe, expect, it } from "vitest";
import dram from "../../content/catalog/path/parts/hw.dram.json";
import l1 from "../../content/catalog/path/parts/hw.l1.json";
import l2 from "../../content/catalog/path/parts/hw.l2.json";
import l3 from "../../content/catalog/path/parts/hw.l3.json";
import nvme from "../../content/catalog/path/parts/hw.nvme.json";
import english from "../../i18n/messages/en.json";
import type { FigureKind } from "./figure";
import { BUCKET, bucket } from "./models/bucket";
import { CHIP_LEVELS, chipRead, chipTracks } from "./models/chip";
import { DC, PLACEMENTS, rackUp, survivors } from "./models/datacenter";
import { dedupe, isCopy, losesAck } from "./models/dedupe";
import {
  FAILED_DEFAULT,
  failedData,
  failedSegments,
  failedWord,
  resolveFailed,
} from "./models/failed";
import { fill, nanos, span } from "./models/format";
import { link } from "./models/link";
import { asked, overlap, written } from "./models/quorum";
import { retryCalls, retryLoad, retryPeak } from "./models/retries";
import { keyAt, moved, owner, RING, ringPath, ringPoint } from "./models/ring";
import { ttl } from "./models/ttl";
import { VALVE, valve } from "./models/valve";
import { builds } from "./registry";
import { FIGURE_WORDS } from "./words";

describe("chip model", () => {
  it("uses the read times of the path parts", () => {
    const ms = [l1, l2, l3, dram, nvme].map((part) => part.latency.median);
    expect(CHIP_LEVELS.map((level) => level.ns / 1_000_000)).toEqual(ms);
  });
  it("grows down the ladder and walks outward", () => {
    for (let i = 1; i < CHIP_LEVELS.length; i++)
      expect(chipRead(i).ns).toBeGreaterThan(chipRead(i - 1).ns);
    const { head, dram: toDram, nvme: toNvme } = chipTracks();
    expect(head.map((point) => point[0])).toEqual(
      [...head.map((point) => point[0])].sort((a, b) => a - b),
    );
    expect(toDram.at(-1)?.[0]).toBeGreaterThan(head.at(-1)?.[0] ?? 0);
    expect(toNvme.at(-1)?.[0]).toBeGreaterThan(toDram.at(-1)?.[0] ?? 0);
  });
  it("writes ns, µs and ms", () => {
    expect(nanos(1)).toBe("1 ns");
    expect(nanos(90)).toBe("90 ns");
    expect(nanos(75_000)).toBe("75 µs");
    expect(nanos(2_500_000)).toBe("2.5 ms");
  });
});

describe("datacenter model", () => {
  it("counts the replicas each placement keeps", () => {
    expect([0, 1, 2].map((step) => survivors(0, step).up)).toEqual([3, 0, 0]);
    expect([0, 1, 2].map((step) => survivors(1, step).up)).toEqual([3, 2, 0]);
    expect([0, 1, 2].map((step) => survivors(2, step).up)).toEqual([3, 3, 2]);
    expect(survivors(2, 2).served).toBe(true);
    expect(survivors(1, 2).served).toBe(false);
  });
  it("stops one rack, then one row", () => {
    expect(rackUp(DC.badRack.row, DC.badRack.rack, 1)).toBe(false);
    expect(rackUp(1 - DC.badRow, 0, 2)).toBe(true);
    expect(PLACEMENTS.every((slots) => slots.length === DC.replicas)).toBe(true);
  });
});

describe("failed part", () => {
  const step = (
    metric: string,
    value: number,
    threshold: number,
    partId: string | null = "db",
  ) => ({
    partId,
    connectionId: partId ? null : "c1",
    metric,
    value,
    threshold,
  });
  it("picks a shape and a state from the first cause", () => {
    expect(failedData(step("cpu", 1.4, 1), "compute.vm", "0:47")).toMatchObject({
      shape: "server",
      state: "overload",
      load: 1.4,
    });
    expect(failedData(step("failure", 1, 0), "db.postgres", "0:31")).toMatchObject({
      shape: "store",
      state: "down",
    });
    expect(failedData(step("disk", 110, 100), "db.postgres", "1:02").state).toBe("full");
    expect(failedData(step("bandwidth", 1600, 1000, null), null, "0:20")).toMatchObject({
      shape: "link",
      state: "overload",
      load: 1.6,
    });
    expect(failedData(step("cut", 0, 0, null), null, "0:40").state).toBe("cut");
  });
  it("reads the report input in the drawing code", () => {
    const step = {
      partId: null,
      connectionId: "c1",
      metric: "bandwidth",
      value: 1600,
      threshold: 1000,
    };
    expect(resolveFailed({ step, partType: null, at: "0:20" })).toMatchObject({
      shape: "link",
      load: 1.6,
    });
    expect(resolveFailed(undefined)).toBe(FAILED_DEFAULT);
  });
  it("fills the queue at capacity and names the state", () => {
    const data = failedData(step("cpu", 1.4, 1), null, "0:47");
    expect(failedSegments(data)).toBe(8);
    expect(failedWord(data)).toBe("overload");
    expect(fill(english["figures.failed.overload"], { load: "140%" })).toContain("140%");
  });
});

describe("hash ring", () => {
  it("moves about one key in four on the ring and most with modulo", () => {
    expect(moved(4, "ring").length).toBeLessThanOrEqual(RING.keys / 4 + 1);
    expect(moved(4, "modulo").length).toBeGreaterThanOrEqual((RING.keys * 2) / 3);
  });
  it("gives a key to the first node after it", () => {
    for (let i = 0; i < RING.keys; i++) expect(owner(i, 3, "ring")).toBeGreaterThanOrEqual(0);
    expect(keyAt(0)).toBeGreaterThanOrEqual(0);
    expect(ringPoint(0).n).toEqual([1, 0]);
    expect(ringPath(0, 1).length).toBe(10);
  });
});

describe("quorums, buffers, retries", () => {
  it("overlaps when W + R > N", () => {
    expect(overlap(3, 3)).toBe(1);
    expect(overlap(3, 2)).toBe(0);
    expect(written(3)).toEqual([0, 1, 2]);
    expect(asked(2)).toEqual([3, 4]);
  });
  it("turns away the same share at any buffer size", () => {
    expect(valve(0).waitMs).toBe(100);
    expect(valve(3).waitMs).toBe(100_000);
    expect(valve(0).rejected).toBeCloseTo(1 / 6);
    expect(valve(3).rejected).toBe(valve(0).rejected);
    expect(VALVE.sizes.map((_, i) => valve(i).modules)).toEqual([1, 2, 3, 4]);
  });
  it("makes waves with no jitter and spreads them with jitter", () => {
    expect(retryPeak(0, false)).toBe(1);
    expect(retryPeak(3, false)).toBeGreaterThan(retryPeak(3, true));
    expect(retryPeak(1, false)).toBeGreaterThan(retryPeak(1, true));
    expect(retryCalls(3, true)).toEqual(retryCalls(3, true));
    expect(retryLoad(retryCalls(0, false)).every((value) => value <= 1)).toBe(true);
  });
});

describe("rates, copies, time to live", () => {
  it("needs days to try every code at one guess a second", () => {
    expect(bucket(0).searchSeconds / 86_400).toBeCloseTo(11.57, 1);
    expect(span(bucket(0).searchSeconds)).toBe("12 days");
    expect(span(bucket(BUCKET.rates.length - 1).searchSeconds)).toBe("17 minutes");
  });
  it("charges a copy twice only without the ID check", () => {
    expect(dedupe(true)).toMatchObject({ deliveries: 13, applied: 10, doubled: 0 });
    expect(dedupe(false)).toMatchObject({ applied: 13, doubled: 3 });
    expect([2, 3].map(isCopy)).toEqual([false, true]);
    expect(losesAck(2)).toBe(true);
  });
  it("does not fit 1,600 Mbps on 1,000 Mbps", () => {
    expect(link(3, 0)).toMatchObject({ demand: 1600, capacity: 1000, fits: false, lanes: 1 });
    expect(link(3, 1).fits).toBe(true);
  });
  it("trades lookups for freshness", () => {
    expect(ttl(0).lookupsPerHour).toBe(120);
    expect(ttl(2).lookupsPerHour).toBe(12);
  });
});

describe("round 2 figures build", () => {
  const kinds: FigureKind[] = [
    "chip",
    "datacenter",
    "failed",
    "ring",
    "quorum",
    "valve",
    "retries",
    "bucket",
    "dedupe",
    "link",
    "ttl",
  ];
  const words = (kind: FigureKind) =>
    Object.fromEntries(
      (FIGURE_WORDS[kind] ?? []).map((word) => [
        word,
        (english as Record<string, string>)[`figures.${kind}.${word}`] ?? "",
      ]),
    );
  it.each(kinds)("%s draws a complete static frame", (kind) => {
    const figure = builds[kind];
    const built = figure.build("A figure");
    expect(built.svg).toContain('data-cam="');
    expect(built.svg).not.toMatch(/NaN|undefined|#[0-9a-f]{3,6}\b/i);
    expect(built.svg).toContain('data-k="marks"');
    const template = (english as Record<string, string>)[`figures.${kind}.readout`] ?? "";
    const text = fill(template, figure.end("en", words(kind)));
    expect(text).not.toMatch(/\{[a-z]+\}/i);
    expect(text.length).toBeGreaterThan(5);
  });
});
