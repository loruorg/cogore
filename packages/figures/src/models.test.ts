import { describe, expect, it } from "vitest";
import physics from "../../content/catalog/physics.json";
import {
  availability,
  CACHE,
  caching,
  commitMs,
  erlangC,
  fleet,
  harmonic,
  machine,
  QUEUE,
  queueSteady,
  queueStep,
  SHARDS,
  shardLoads,
} from "./models/chapters";
import { fill, latency, percent } from "./models/format";
import { CITIES, LIGHT, lightPath, route, surfaceKm } from "./models/planet";
import { rackFeeds } from "./models/rack";
import { dbLoad, heatOf, p99, queueSegments, STORY } from "./models/story";

describe("story model", () => {
  it("melts Postgres without the cache and meets the goal with it", () => {
    expect(dbLoad(false)).toBeGreaterThan(1);
    expect(p99(false)).toBe(STORY.timeout);
    expect(dbLoad(true)).toBeCloseTo(0.16, 3);
    expect(p99(true)).toBeLessThan(STORY.goal);
    expect(heatOf(dbLoad(false))).toBe(1);
    expect(heatOf(dbLoad(true))).toBe(0);
    expect(queueSegments(p99(false))).toBe(8);
    expect(queueSegments(p99(true))).toBe(0);
  });
});

describe("queueing models", () => {
  it("matches known Erlang C values", () => {
    // One server: the chance to wait is the utilization.
    expect(erlangC(1, 0.6)).toBeCloseTo(0.6, 9);
    expect(erlangC(2, 1)).toBeCloseTo(1 / 3, 9);
    expect(erlangC(4, 4)).toBe(1);
  });

  it("slows one machine down as it fills", () => {
    const low = machine(80);
    const high = machine(360);
    expect(low.util).toBeCloseTo(0.2);
    expect(high.meanMs).toBeGreaterThan(low.meanMs);
    expect(machine(400).meanMs).toBe(Number.POSITIVE_INFINITY);
  });

  it("spreads load over more servers", () => {
    expect(fleet(1).p99Ms).toBe(Number.POSITIVE_INFINITY);
    expect(fleet(5).util).toBeCloseTo(0.72);
    expect(fleet(6).p99Ms).toBeLessThan(fleet(5).p99Ms);
  });

  it("grows the queue when workers fall behind and drains it when they catch up", () => {
    expect(queueSteady(3)).toBe(QUEUE.room);
    expect(queueSteady(4)).toBeGreaterThan(0);
    expect(queueSteady(4)).toBeLessThan(10);
    expect(queueStep(10, 3, 1)).toBeCloseTo(20);
    expect(queueStep(30, 4, 1)).toBeCloseTo(10);
    expect(queueStep(QUEUE.room, 1, 1)).toBe(QUEUE.room);
  });
});

describe("cache, copies, failure, partitions", () => {
  it("has diminishing returns as the cache grows", () => {
    expect(harmonic(10)).toBeCloseTo(2.928968, 5);
    expect(harmonic(1000)).toBeCloseTo(7.485471, 4);
    const sizes = [1, 2, 4, 8, 16, 32].map((cells) => caching(cells).hit);
    for (let i = 1; i < sizes.length; i++) expect(sizes[i]).toBeGreaterThan(sizes[i - 1] as number);
    expect(caching(CACHE.cells).hit).toBeCloseTo(0.88, 2);
    expect(caching(CACHE.start).meanMs).toBeLessThan(CACHE.dbMs);
  });

  it("adds nines with each replica", () => {
    expect(availability(3)).toBeCloseTo(0.999999, 9);
    expect(availability(1)).toBeCloseTo(0.99, 9);
    expect(availability(0)).toBe(0);
  });

  it("waits for the slowest acknowledgment in the quorum", () => {
    expect(commitMs(1)).toBe(1);
    expect(commitMs(2)).toBe(9);
    expect(commitMs(3)).toBe(71);
  });

  it("keeps the traffic total when one key is hot", () => {
    const loads = shardLoads(0.4);
    const total = loads.reduce((sum, load) => sum + load, 0);
    expect(total).toBeCloseTo(SHARDS.rate / SHARDS.capacity);
    expect(Math.max(...loads)).toBe(loads[SHARDS.hot]);
  });
});

describe("planet model", () => {
  it("uses the catalog physics", () => {
    expect(LIGHT.c).toBe(physics.lightSpeedMps);
    expect(LIGHT.radiusM).toBe(physics.sphereRadiusM);
    const index = (medium: string) =>
      (physics.media.find((item) => item.medium === medium)?.groupIndexPpm ?? 0) / 1e6;
    expect(LIGHT.index.smf).toBe(index("smf"));
    expect(LIGHT.index.air).toBe(index("air"));
    expect(LIGHT.index.vacuum).toBe(index("vacuum"));
    expect(LIGHT.landRoute).toBe(physics.defaultRegionRouteFactorPpm / 1e6);
  });

  it("measures real distances", () => {
    expect(surfaceKm(CITIES.newYork, CITIES.london)).toBeGreaterThan(5540);
    expect(surfaceKm(CITIES.newYork, CITIES.london)).toBeLessThan(5600);
    expect(surfaceKm(CITIES.chicago, CITIES.newYork)).toBeGreaterThan(1130);
    expect(surfaceKm(CITIES.chicago, CITIES.newYork)).toBeLessThan(1160);
  });

  it("lets air beat glass over land and orbit beat glass over the sea", () => {
    expect(route("land-microwave").ms).toBeLessThan(route("land-fiber").ms);
    expect(route("sea-laser").ms).toBeLessThan(route("sea-fiber").ms);
    // Over a short hop the climb to orbit costs more than it saves.
    expect(lightPath("laser", CITIES.chicago, CITIES.newYork).ms).toBeGreaterThan(
      route("land-microwave").ms,
    );
  });
});

describe("rack model", () => {
  it("shares power over two feeds and trips one feed over its limit", () => {
    expect(rackFeeds(300, true)).toMatchObject({ a: 1200, b: 1200, tripped: false });
    expect(rackFeeds(300, false)).toMatchObject({ a: 0, b: 2400, tripped: false });
    expect(rackFeeds(350, false).tripped).toBe(true);
  });
});

describe("readout formats", () => {
  it("writes latency with the product units", () => {
    expect(latency(43)).toBe("43 ms");
    expect(latency(1234)).toBe("1.2 s");
    expect(latency(4.25)).toBe("4.3 ms");
    expect(percent(0.175)).toBe("18%");
    expect(fill("p99 {p99} · {load}", { p99: "43 ms", load: "18%" })).toBe("p99 43 ms · 18%");
  });
});
