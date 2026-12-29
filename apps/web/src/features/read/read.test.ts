import type { CorePack, PartSpec, PriceTable } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import network from "../../../../../packages/content/catalog/network.json";
import physics from "../../../../../packages/content/catalog/physics.json";
import { conceptName, type LevelRef, nextLevel, relatedLevels, whereOf } from "./level-data";
import { ladderSteps, lightMs, linkRows, priceRows, rateRows } from "./numbers-data";
import {
  compareLine,
  decades,
  inSentence,
  lengthText,
  rateText,
  ratioText,
  timeText,
  timeUnit,
} from "./numbers-format";

const parts = import.meta.glob<PartSpec>("../../../../../packages/content/catalog/parts/*.json", {
  eager: true,
  import: "default",
});
const core = {
  catalog: { version: "1", parts: Object.fromEntries(Object.values(parts).map((p) => [p.id, p])) },
  network,
} as unknown as Pick<CorePack, "catalog" | "network">;

const level = (id: string, world: string, order: number, concepts: string[] = []): LevelRef => ({
  id,
  title: id,
  type: "build",
  world,
  order,
  concepts,
});

describe("level page data", () => {
  const all = [
    level("signal-01", "signal", 1, ["cache"]),
    level("signal-02", "signal", 2),
    level("signal-03", "signal", 3),
    level("signal-05", "signal", 5),
    level("cache-04", "cache", 4, ["Cache"]),
    level("store-01", "store", 1),
  ];
  it("puts the next level first, then shared concepts, then the nearest in the world", () => {
    const related = relatedLevels(all[1] as LevelRef, all, "signal-03");
    expect(related.map((item) => [item.id, item.reason])).toEqual([
      ["signal-03", "next"],
      ["signal-01", "world"],
      ["signal-05", "world"],
    ]);
    const cache = relatedLevels(all[0] as LevelRef, all, "signal-02", 3);
    expect(cache.map((item) => item.id)).toEqual(["signal-02", "cache-04", "signal-03"]);
  });
  it("never lists the level itself and respects the limit", () => {
    const related = relatedLevels(all[0] as LevelRef, all, "signal-01", 2);
    expect(related.map((item) => item.id)).not.toContain("signal-01");
    expect(related).toHaveLength(2);
  });
  it("places a level on the core path, else in its world", () => {
    expect(
      whereOf({ id: "signal-02", world: "signal", order: 2 }, ["signal-01", "signal-02"]),
    ).toEqual({
      kind: "core",
      number: 2,
      total: 2,
    });
    expect(whereOf({ id: "store-01", world: "store", order: 1 }, ["signal-01"])).toEqual({
      kind: "world",
      world: "store",
      number: 1,
    });
    expect(nextLevel(all[3] as LevelRef, all, null)).toBeNull();
    expect(nextLevel(all[1] as LevelRef, all, null)).toBe("signal-03");
    expect(nextLevel(all[1] as LevelRef, all, "cache-04")).toBe("cache-04");
  });
  it("turns concept ids into words and keeps phrases and acronyms", () => {
    expect(conceptName("data-placement")).toBe("Data placement");
    expect(conceptName("pub/sub")).toBe("Pub/sub");
    expect(conceptName("KV cache")).toBe("KV cache");
    expect(conceptName("read load")).toBe("Read load");
  });
});

describe("numbers page data", () => {
  it("builds the ladder from the content, fastest first, from ns to s", () => {
    const steps = ladderSteps(core);
    expect(steps.map((step) => step.ms)).toEqual(
      [...steps.map((step) => step.ms)].sort((a, b) => a - b),
    );
    expect(new Set(steps.map((step) => timeUnit(step.ms)))).toEqual(
      new Set(["ns", "us", "ms", "s"]),
    );
    expect(new Set(steps.map((step) => step.id)).size).toBe(steps.length);
    const fiber = physics.media.find((medium) => medium.medium === "smf")?.groupIndexPpm ?? 0;
    const rack = steps.find((step) => step.id === "fiberRack");
    expect(rack?.lengthM).toBe(physics.placementLengthsUm.rack / 1_000_000);
    expect(rack?.ms).toBeCloseTo(lightMs(2, fiber, physics.lightSpeedMps), 12);
    // Light in fiber around the planet: about 196 ms.
    expect(steps.find((step) => step.id === "planet")?.ms).toBeCloseTo(196, 0);
    const continent = steps.find((step) => step.id === "crossContinent");
    expect(continent?.range).toEqual([network.crossContinentMs.min, network.crossContinentMs.max]);
  });
  it("reads throughput and link rates from the catalog and the physics profiles", () => {
    const rates = rateRows(core);
    expect(rates[0]?.perVcpu).toBeGreaterThanOrEqual(rates.at(-1)?.perVcpu ?? 0);
    expect(rates.every((row) => row.perVcpu > 0)).toBe(true);
    const links = linkRows(core);
    expect(links.find((row) => row.id === "vps")?.bitsPerSecond).toBe(network.defaultNicMbps * 1e6);
    expect(links.every((row) => (row.bitsPerSecond ?? row.bytesPerSecond ?? 0) > 0)).toBe(true);
  });
  it("splits a price table into hosts, usage and the shared flat price", () => {
    const table: PriceTable = {
      version: "t",
      currency: "USD",
      items: {
        "host.vps.2-8": { unit: "month", usd: 16 },
        "host.vps.1-2": { unit: "month", usd: 6 },
        "cache.redis": { unit: "month", usd: 4 },
        "queue.rabbit": { unit: "month", usd: 4 },
        "client.web": { unit: "month", usd: 0 },
        "egress.cdn": { unit: "gb", usd: 0.01 },
      },
    };
    const rows = priceRows(table);
    expect(rows.hosts.map((row) => row.id)).toEqual(["host.vps.1-2", "host.vps.2-8"]);
    expect(rows.usage.map((row) => row.id)).toEqual(["egress.cdn"]);
    expect(rows.flat).toBe(4);
  });
});

describe("numbers page words", () => {
  it("writes times with a unit and at most 3 significant digits", () => {
    expect(timeText(0.000001)).toBe("1 ns");
    expect(timeText(0.0000097886)).toBe("9.79 ns");
    expect(timeText(0.075)).toBe("75 µs");
    expect(timeText(1.5)).toBe("1.5 ms");
    expect(timeText(196.04)).toBe("196 ms");
    expect(timeText(90_000)).toBe("90 s");
  });
  it("writes ratios for a sentence", () => {
    expect(ratioText(3.75)).toBe("3.8");
    expect(ratioText(90)).toBe("90");
    expect(ratioText(833.3)).toBe("833");
    expect(ratioText(1234)).toBe("1,200");
    expect(ratioText(9e10)).toBe("90,000,000,000");
  });
  it("compares two steps in either order", () => {
    const text = {
      hint: "Tap two steps to compare them.",
      one: "{step}: {time}. Tap one more step.",
      result: "{fast} is {ratio} times faster than {slow}.",
      same: "{a} and {b} take about the same time.",
    };
    const l1 = { name: "L1 cache read", time: "1 ns", ms: 0.000001 };
    const dram = { name: "Main memory read", time: "90 ns", ms: 0.00009 };
    expect(compareLine([], text, "en")).toBe(text.hint);
    expect(compareLine([dram], text, "en")).toBe("Main memory read: 90 ns. Tap one more step.");
    expect(compareLine([dram, l1], text, "en")).toBe(
      "L1 cache read is 90 times faster than main memory read.",
    );
    expect(compareLine([l1, { ...l1, name: "L1 again" }], text, "en")).toBe(
      "L1 cache read and L1 again take about the same time.",
    );
  });
  it("keeps acronyms at the start of a name inside a sentence", () => {
    expect(inSentence("L3 cache read", "en")).toBe("L3 cache read");
    expect(inSentence("Flash (NVMe) read", "en")).toBe("flash (NVMe) read");
    expect(inSentence("Main memory read", "de")).toBe("Main memory read");
  });
  it("writes rates, lengths and log gaps", () => {
    expect(rateText(3.35e12, true)).toBe("3.35 TB/s");
    expect(rateText(25e9, false)).toBe("25 Gb/s");
    expect(rateText(300e6, false)).toBe("300 Mb/s");
    expect(lengthText(2)).toBe("2 m");
    expect(lengthText(2000)).toBe("2 km");
    expect(decades(1, 1000)).toBe(3);
    expect(decades(5, 5)).toBe(0);
  });
});
