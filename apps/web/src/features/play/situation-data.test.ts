import type { BoardSnapshot, LevelSpec, PartSpec, PriceTable } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import redis from "../../../../../packages/content/catalog/parts/cache.redis.json";
import client from "../../../../../packages/content/catalog/parts/client.web.json";
import postgres from "../../../../../packages/content/catalog/parts/db.postgres.json";
import api from "../../../../../packages/content/catalog/parts/svc.api.fast.json";
import limiter from "../../../../../packages/content/catalog/parts/svc.ratelimit.json";
import signal01 from "../../../../../packages/content/levels/signal/signal-01.json";
import signal11 from "../../../../../packages/content/levels/signal/signal-11.json";
import signal20 from "../../../../../packages/content/levels/signal/signal-20.json";
import prices from "../../../../../packages/content/prices/2026-10.json";
import {
  billRows,
  bottleneckStep,
  hostSize,
  limitingPart,
  ratePeak,
  roundRate,
  staticInvoice,
  trafficRows,
  trayCost,
} from "./situation-data";

const catalog = [redis, client, postgres, limiter, api] as unknown as PartSpec[];
const table = prices as unknown as PriceTable;
const level1 = signal01 as unknown as LevelSpec;
const level11 = signal11 as unknown as LevelSpec;
const level20 = signal20 as unknown as LevelSpec;

describe("traffic", () => {
  it("reads the rate and the read share of each class", () => {
    expect(trafficRows(level1)).toEqual([
      { id: "browse", rate: 2000, peak: 2000, readRatio: 0.95 },
    ]);
  });
  it("finds the peak of a curve and of survive waves", () => {
    expect(
      ratePeak({ base: 100, curve: "spike", spikeAt: 5, factor: 4, duration: 2, points: [] }),
    ).toEqual({ base: 100, peak: 400 });
    expect(
      ratePeak({
        base: 0,
        curve: "points",
        spikeAt: null,
        factor: null,
        duration: null,
        points: [
          { at: 0, rate: 100 },
          { at: 20, rate: 0 },
        ],
      }),
    ).toEqual({ base: 100, peak: 100 });
    const [row] = trafficRows(level20);
    expect(row?.rate).toBe(800);
    expect(row?.peak).toBeGreaterThan(800);
  });
});

describe("capacity", () => {
  it("names Postgres as the limit of level 1: 0.5 vCPU at 2,000 reads per vCPU", () => {
    expect(limitingPart(level1.given, catalog, 0.95)).toEqual({
      partId: "db",
      type: "db.postgres",
      rate: 1000,
      unit: "reads",
      vcpu: 0.5,
    });
  });
  it("names the API server on the rate limit level", () => {
    const limit = limitingPart(level11.given, catalog, 1);
    expect(limit?.partId).toBe("api");
    expect(roundRate(limit?.rate ?? 0)).toBe(3300);
  });
  it("rounds to two significant digits", () => {
    expect(roundRate(3333.3)).toBe(3300);
    expect(roundRate(1010)).toBe(1000);
    expect(roundRate(480)).toBe(480);
    expect(roundRate(25_000)).toBe(25_000);
  });
  it("takes the first cause step that names a part on the board", () => {
    const step = (partId: string | null) => ({
      tick: 1,
      partId,
      connectionId: null,
      metric: "cpu",
      value: 1,
      threshold: 1,
      textKey: "sim.cause.cpu",
      params: {},
    });
    expect(
      bottleneckStep(
        { bottleneck: { targetIndex: 0, tick: 1, chain: [step(null), step("gone"), step("db")] } },
        level1.given,
      )?.partId,
    ).toBe("db");
    expect(bottleneckStep(null, level1.given)).toBeNull();
  });
});

describe("bill", () => {
  it("bills the VPS of level 1 and nothing inside it", () => {
    const invoice = staticInvoice(level1.given, catalog, table);
    // Like the simulator, the free client keeps a line of 0 USD.
    expect(invoice.filter((line) => line.costUsdMonth > 0)).toEqual([
      {
        item: "host.vps.2-8",
        partId: "box-a",
        quantity: 1,
        unit: "month",
        unitCostUsd: 16,
        costUsdMonth: 16,
      },
    ]);
    expect(billRows(invoice, level1.given, catalog)).toEqual([
      {
        key: "host:vps:2:8:16",
        source: { kind: "host", item: "host.vps.2-8", host: { kind: "vps", vcpu: 2, ramGb: 8 } },
        count: 1,
        usd: 16,
      },
    ]);
  });
  it("bills parts outside a host and drops free clients", () => {
    const invoice = staticInvoice(level11.given, catalog, table);
    expect(invoice.map((line) => [line.partId, line.costUsdMonth])).toEqual([
      ["users", 0],
      ["limit", 4],
      ["api", 4],
    ]);
    expect(billRows(invoice, level11.given, catalog).map((row) => row.usd)).toEqual([4, 4]);
  });
  it("groups the same host into one row with a count", () => {
    const board: Pick<BoardSnapshot, "parts" | "zones"> = {
      parts: [],
      zones: (["a", "b"] as const).map((id) => ({
        id,
        type: "zone.host" as const,
        x: 0,
        y: 0,
        w: 1,
        h: 1,
        parent: null,
        locked: true,
        props: { priceItem: "host.vps.2-8", vcpu: 2, ramGb: 8 },
      })),
    };
    const rows = billRows(staticInvoice(board, catalog, table), board, catalog);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ count: 2, usd: 32 });
  });
  it("reads the host size from the zone, else from the price item", () => {
    expect(hostSize("host.ded.8-32")).toEqual({ kind: "ded", vcpu: 8, ramGb: 32 });
    expect(hostSize("host.vps.2-8", { vcpu: 4, ramGb: 16 })).toEqual({
      kind: "vps",
      vcpu: 4,
      ramGb: 16,
    });
  });
});

describe("tray cost", () => {
  it("says a cache on the guided link of level 1 runs on the VPS", () => {
    expect(trayCost("cache.redis", level1, catalog, table, "api-db")).toEqual({
      kind: "host",
      host: "vps",
    });
  });
  it("gives the monthly price when the level has no host", () => {
    expect(trayCost("cache.redis", level11, catalog, table)).toEqual({ kind: "price", usd: 4 });
  });
  it("gives both when a part may land in or out of a host", () => {
    expect(trayCost("svc.api.fast", level20, catalog, table)).toEqual({
      kind: "hostOrPrice",
      host: "vps",
      usd: 4,
    });
  });
});
