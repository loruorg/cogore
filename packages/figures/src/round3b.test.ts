import { describe, expect, it } from "vitest";
import type { FigureKind } from "./figure";
import { APPROVAL, approval } from "./models/approval";
import { BATCH, batch, jobTime } from "./models/batch";
import { BILL, bill } from "./models/bill";
import { DECODE, decode, decodeLane, usedLanes } from "./models/decode";
import { brandPages, DOCS, docs, PAGES, readPages, region } from "./models/docs";
import { EMBED, embed, embedTime } from "./models/embed";
import { callsText, ENVELOPE, envelope } from "./models/envelope";
import { latency, num } from "./models/format";
import { attackPasses, READER, reader, toolRoute } from "./models/reader";
import { differs, featureOf, inOutage, SKEW, skew, skewRoutes } from "./models/skew";
import { builds } from "./registry";
import { FIGURE_WORDS } from "./words";

describe("decode", () => {
  it("shares one weight read across the batch", () => {
    const at = (batch: number) => decode(DECODE.batches.indexOf(batch as never));
    expect(at(32).stepMs).toBeCloseTo(12.8);
    expect(at(32).tokensPerSecond).toBeCloseTo(2500);
    expect(latency(at(32).answerMs)).toBe("2.6 s");
    expect(Math.round(at(1).tokensPerSecond)).toBe(123);
    expect(latency(at(1).answerMs)).toBe("1.6 s");
    expect(num(at(64).tokensPerSecond)).toBe("3,636");
    expect(latency(at(64).answerMs)).toBe("3.5 s");
    expect(decode(DECODE.start).batch).toBe(32);
  });
  it("routes the bus at 0 and 45 degrees and uses one lane per 16 slots", () => {
    for (let k = 0; k < DECODE.lanes; k++) {
      const route = decodeLane(k);
      for (let i = 1; i < route.length; i++) {
        const [ax, ay] = route[i - 1] as [number, number];
        const [bx, by] = route[i] as [number, number];
        const dx = Math.abs(bx - ax);
        const dy = Math.abs(by - ay);
        expect(dy < 1e-6 || dx < 1e-6 || Math.abs(dx - dy) < 1e-6).toBe(true);
      }
    }
    expect(DECODE.batches.map(usedLanes)).toEqual([1, 1, 1, 2, 4]);
  });
});

describe("batch", () => {
  it("moves 1 TB at 125 MB/s per card", () => {
    expect(BATCH.workers.map((_, i) => batch(i).seconds)).toEqual([8000, 4000, 2000, 1000]);
    expect(BATCH.workers.map((_, i) => jobTime(batch(i).seconds))).toEqual([
      "2.2 h",
      "1.1 h",
      "33 min",
      "17 min",
    ]);
    expect(batch(BATCH.start).workers).toBe(2);
  });
});

describe("bill", () => {
  it("needs ceil(load / capacity) hosts at 70% use", () => {
    expect(bill(1, 0)).toMatchObject({ load: 1500, capacity: 700, hosts: 3, cost: 18 });
    expect(bill(1, 0).use).toBeCloseTo(0.5);
    expect(bill(1, 1).capacity).toBeCloseTo(2333.33, 1);
    expect(bill(1, 1)).toMatchObject({ hosts: 1, cost: 6 });
    expect(bill(3, 0)).toMatchObject({ hosts: 9, cost: 54 });
    expect(bill(3, 1)).toMatchObject({ hosts: 3, cost: 18 });
    expect(bill(0, 0)).toMatchObject({ hosts: 1, cost: 6 });
    expect(bill(BILL.start, BILL.runtime).runtime).toBe("node");
  });
});

describe("approval", () => {
  it("holds 60 of 64 workers on one queue (Little's law)", () => {
    expect(approval(false)).toMatchObject({ held: 60, free: 4, safeRuns: false, verdict: "wait" });
    expect(approval(true)).toMatchObject({ held: 0, waiting: 60, safeRuns: true, verdict: "run" });
    expect(approval(false).heldHalves).toBe(15);
    expect(approval(true).queuedCells).toBe(15);
    expect(APPROVAL.start).toBe(false);
  });
});

describe("envelope", () => {
  it("calls the key service once per data key", () => {
    expect(envelope(false)).toMatchObject({ calls: 20_000, throttled: 10_000, sealed: 0.5 });
    expect(envelope(true).calls).toBeCloseTo(1 / 300);
    expect(envelope(true).sealed).toBe(1);
    expect(callsText(envelope(true).calls)).toBe("< 1");
    expect(callsText(envelope(false).calls)).toBe("20,000");
    expect(ENVELOPE.start).toBe(true);
  });
});

describe("reader", () => {
  it("lets 24 of 100 attacks reach a tool without the reader, 0 with it", () => {
    expect(reader(false)).toMatchObject({ knownPass: 4, newPass: 20, passed: 24 });
    expect(reader(true).passed).toBe(0);
    const passes = Array.from({ length: READER.attacks }, (_, i) => attackPasses(i));
    expect(passes.filter(Boolean).length).toBe(24);
    expect(READER.start).toBe(true);
  });
  it("routes the tool traces at 0, 45 and 90 degrees", () => {
    for (let t = 0; t < READER.tools; t++) {
      const route = toolRoute(t);
      for (let i = 1; i < route.length; i++) {
        const [ax, ay] = route[i - 1] as [number, number];
        const [bx, by] = route[i] as [number, number];
        const dx = Math.abs(bx - ax);
        const dy = Math.abs(by - ay);
        expect(dy < 1e-6 || dx < 1e-6 || Math.abs(dx - dy) < 1e-6).toBe(true);
      }
    }
  });
});

describe("docs", () => {
  it("joins three places in tables and copies the brand into four documents", () => {
    expect(docs(false)).toMatchObject({ reads: 3, readMs: 0.5, opsPerSecond: 15_000, writes: 1 });
    expect(docs(true)).toMatchObject({ reads: 1, readMs: 0.3, opsPerSecond: 30_000, writes: 4 });
    for (let n = 0; n < 8; n++) {
      expect(readPages(false, n).map(region)).toEqual(["p", "a", "c"]);
      expect(readPages(true, n)).toHaveLength(1);
    }
    expect(brandPages(false).map(region)).toEqual(["a"]);
    expect(new Set(brandPages(true)).size).toBe(4);
    expect(Math.max(...brandPages(true))).toBeLessThan(PAGES);
    expect(DOCS.start).toBe(false);
  });
});

describe("skew", () => {
  it("loses 4 of 16 served features on two write paths and none with a change feed", () => {
    expect(skew(false)).toMatchObject({ differ: 4, features: 16 });
    expect(skew(true).differ).toBe(0);
    const lost = new Set<number>();
    for (let n = 0; n < 64; n++) if (inOutage(n)) lost.add(featureOf(n));
    expect([...lost].sort((a, b) => a - b)).toEqual([12, 13, 14, 15]);
    expect(Array.from({ length: 16 }, (_, f) => differs(f)).filter(Boolean).length).toBe(4);
    expect(SKEW.start).toBe(false);
  });
  it("routes every trace at 0, 45 and 90 degrees", () => {
    for (const route of Object.values(skewRoutes()))
      for (let i = 1; i < route.length; i++) {
        const [ax, ay] = route[i - 1] as [number, number];
        const [bx, by] = route[i] as [number, number];
        const dx = Math.abs(bx - ax);
        const dy = Math.abs(by - ay);
        expect(dy < 1e-6 || dx < 1e-6 || Math.abs(dx - dy) < 1e-6).toBe(true);
      }
  });
});

describe("embed", () => {
  it("costs the same with more GPUs and less with a full batch", () => {
    expect(embed(0, 0).perGpu).toBe(200);
    expect(Math.round(embed(0, 1).perGpu)).toBe(941);
    expect(embedTime(embed(0, 0).seconds)).toBe("13.9 h");
    expect(embed(0, 0).cost).toBeCloseTo(9.9, 1);
    expect(embedTime(embed(0, 1).seconds)).toBe("3.0 h");
    expect(embed(0, 1).cost).toBeCloseTo(2.1, 1);
    expect(embedTime(embed(2, 1).seconds)).toBe("44 min");
    expect(embed(2, 1).cost).toBeCloseTo(embed(0, 1).cost);
    expect(embed(EMBED.start, EMBED.batch)).toMatchObject({ gpus: 2, batch: 64 });
  });
});

describe("round 3b figures build", () => {
  const kinds: FigureKind[] = [
    "decode",
    "batch",
    "bill",
    "approval",
    "envelope",
    "reader",
    "docs",
    "skew",
    "embed",
  ];
  it.each(kinds)("%s draws a complete static frame", (kind) => {
    const figure = builds[kind];
    const built = figure.build("A figure");
    expect(built.svg).toContain('data-cam="');
    expect(built.svg).not.toMatch(/NaN|undefined|#[0-9a-f]{3,6}\b/i);
    expect(built.svg).toContain('data-k="marks"');
    const words = Object.fromEntries((FIGURE_WORDS[kind] ?? []).map((word) => [word, word]));
    const values = Object.values(figure.end("en", words));
    expect(values.length).toBeGreaterThan(0);
    for (const value of values) {
      expect(value).not.toBe("");
      expect(value).not.toMatch(/NaN|undefined|Infinity/);
    }
  });
});
