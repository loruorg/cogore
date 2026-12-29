import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import {
  clampOffset,
  dropIndex,
  edgeSpeed,
  moveItem,
  pitch,
  restOffset,
  type Slot,
  shiftFor,
  swapItems,
} from "./drag";
import { glyphPaths, stepGlyph } from "./glyphs";
import {
  bandRange,
  decadeLabel,
  decades,
  domainFor,
  formatQuantity,
  formatTime,
  logPosition,
  logValue,
  majorDecade,
  relativeError,
  roundValue,
  rulerDomain,
  unitFor,
  unitText,
} from "./scale";
import { briefParts } from "./tokens";
import { closestSolution, orderResult, orderTerms, stepSeconds, sumShares } from "./worked";

// Four cards of 56 px with 8 px gaps.
const even: Slot[] = [0, 64, 128, 192].map((top) => ({ top, height: 56 }));

describe("order drag geometry", () => {
  it("keeps the slot until the lifted card covers the next center", () => {
    expect(dropIndex(even, 0, 0)).toBe(0);
    // Bottom edge at 56 + dy; the next center is at 92.
    expect(dropIndex(even, 0, 35)).toBe(0);
    expect(dropIndex(even, 0, 37)).toBe(1);
    expect(dropIndex(even, 0, 101)).toBe(2);
    expect(dropIndex(even, 0, 1000)).toBe(3);
  });
  it("moves up when the top edge covers the previous center", () => {
    expect(dropIndex(even, 3, -35)).toBe(3);
    expect(dropIndex(even, 3, -37)).toBe(2);
    expect(dropIndex(even, 3, -1000)).toBe(0);
    expect(dropIndex(even, 2, -37)).toBe(1);
  });
  it("gives the same index for the same offset on the way down and back", () => {
    const down = [0, 20, 40, 60, 80, 100, 140].map((dy) => dropIndex(even, 1, dy));
    const up = [140, 100, 80, 60, 40, 20, 0].map((dy) => dropIndex(even, 1, dy)).reverse();
    expect(down).toEqual(up);
  });
  it("handles cards of different heights", () => {
    const mixed: Slot[] = [
      { top: 0, height: 56 },
      { top: 64, height: 96 },
      { top: 168, height: 56 },
    ];
    // Lifted card 0: its bottom passes the tall card center (112) at dy 57.
    expect(dropIndex(mixed, 0, 55)).toBe(0);
    expect(dropIndex(mixed, 0, 57)).toBe(1);
    expect(restOffset(mixed, 0, 1)).toBe(64 + 96 - 56);
    expect(restOffset(mixed, 2, 0)).toBe(-168);
  });
  it("opens a gap the size of the lifted card", () => {
    expect(pitch(even, 0)).toBe(64);
    expect(pitch(even, 3)).toBe(64);
    // Card 1 goes to slot 3: cards 2 and 3 move up, card 0 stays.
    expect([0, 1, 2, 3].map((index) => shiftFor(even, 1, 3, index))).toEqual([0, 0, -64, -64]);
    // Card 3 goes to slot 1: cards 1 and 2 move down.
    expect([0, 1, 2, 3].map((index) => shiftFor(even, 3, 1, index))).toEqual([0, 64, 64, 0]);
    expect([0, 1, 2, 3].map((index) => shiftFor(even, 2, 2, index))).toEqual([0, 0, 0, 0]);
  });
  it("lands the card exactly in the gap", () => {
    expect(restOffset(even, 0, 2)).toBe(128);
    expect(restOffset(even, 3, 0)).toBe(-192);
    expect(restOffset(even, 1, 1)).toBe(0);
  });
  it("keeps the lifted card near the list", () => {
    expect(clampOffset(even, 0, -500)).toBe(-24);
    expect(clampOffset(even, 0, 500)).toBe(192 + 24);
    expect(clampOffset(even, 2, 10)).toBe(10);
  });
  it("moves and swaps items without changing the input", () => {
    const list = ["a", "b", "c", "d"];
    expect(moveItem(list, 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(moveItem(list, 3, 0)).toEqual(["d", "a", "b", "c"]);
    expect(moveItem(list, 1, 9)).toEqual(list);
    expect(swapItems(list, "a", "d")).toEqual(["d", "b", "c", "a"]);
    expect(list).toEqual(["a", "b", "c", "d"]);
  });
  it("scrolls faster near the edges of the visible area", () => {
    expect(edgeSpeed(400, 100, 800)).toBe(0);
    expect(edgeSpeed(100, 100, 800)).toBe(-18);
    expect(edgeSpeed(800, 100, 800)).toBe(18);
    expect(edgeSpeed(900, 100, 800)).toBe(18);
    expect(edgeSpeed(136, 100, 800)).toBeCloseTo(-4.5);
    // An area too small for two zones never scrolls.
    expect(edgeSpeed(110, 100, 200)).toBe(0);
  });
});

describe("log scale", () => {
  const domain = { lo: -9, hi: 0 };
  it("maps powers of ten to even steps", () => {
    expect(logPosition(1e-9, domain)).toBe(0);
    expect(logPosition(1, domain)).toBe(1);
    expect(logPosition(1e-6, domain)).toBeCloseTo(1 / 3);
    expect(logPosition(0, domain)).toBe(0);
    expect(logPosition(1e6, domain)).toBe(1);
    expect(logValue(1 / 3, domain)).toBeCloseTo(1e-6);
    expect(logValue(logPosition(0.004, domain), domain)).toBeCloseTo(0.004);
  });
  it("finds a domain of whole powers of ten", () => {
    expect(domainFor([1e-9, 0.12])).toEqual({ lo: -9, hi: 0 });
    expect(domainFor([100, 1000])).toEqual({ lo: 2, hi: 3 });
    expect(domainFor([5], 1)).toEqual({ lo: -1, hi: 2 });
    expect(domainFor([])).toEqual({ lo: 0, hi: 1 });
    expect(decades({ lo: -1, hi: 2 })).toEqual([-1, 0, 1, 2]);
  });
  it("labels marks in the clearest time unit", () => {
    expect(decadeLabel(0, "us")).toBe("1 µs");
    expect(decadeLabel(2, "us")).toBe("100 µs");
    expect(decadeLabel(3, "us")).toBe("1 ms");
    expect(decadeLabel(-1, "us")).toBe("100 ns");
    expect(decadeLabel(1, "seconds")).toBe("10 s");
    expect(decadeLabel(3, "hosts")).toBe("1,000");
    expect(decadeLabel(6, "TB")).toBe("1M");
    expect(decadeLabel(-2, "TB")).toBe("0.01");
    expect(decadeLabel(-5, "TB")).toBe("10⁻⁵");
    expect([-9, -6, -3, 0, 3].every(majorDecade)).toBe(true);
    expect([-8, -1, 1, 4].some(majorDecade)).toBe(false);
  });
  it("formats values and units for players", () => {
    expect(formatTime(1e-9)).toBe("1 ns");
    expect(formatTime(0.0001)).toBe("100 µs");
    expect(formatTime(0.0005)).toBe("500 µs");
    expect(formatTime(0.12)).toBe("120 ms");
    expect(formatTime(2.5)).toBe("2.5 s");
    expect(formatQuantity(1004, "us", true)).toBe("1,004 µs");
    expect(formatQuantity(2550, "USD/month")).toBe("2,550 USD/mo");
    expect(formatQuantity(23.268559093, "ms", true)).toBe("23.27 ms");
    expect(unitText("us")).toBe("µs");
    expect(formatQuantity(1, "hosts")).toBe("1 host");
    expect(formatQuantity(3, "hosts")).toBe("3 hosts");
    expect(unitFor(1, "TB")).toBe("TB");
  });
  it("keeps the answer inside the ruler but away from its center", () => {
    const centers = new Set<number>();
    for (const [answer, seed] of [
      [1004, "metal-01"],
      [3, "signal-05"],
      [0.0001, "x"],
      [86.335, "guard-17"],
      [4000, "agent-01"],
    ] as const) {
      const domain = rulerDomain(answer, seed);
      const at = logPosition(answer, domain);
      expect(at, seed).toBeGreaterThan(0.15);
      expect(at, seed).toBeLessThan(0.85);
      expect(domain.hi - domain.lo, seed).toBeGreaterThanOrEqual(6);
      expect(domain.hi - domain.lo, seed).toBeLessThanOrEqual(9);
      centers.add(Math.round(at * 100));
    }
    expect(centers.size).toBeGreaterThan(1);
  });
  it("starts a count ruler at 1 and ends a percent ruler at 100", () => {
    const hosts = rulerDomain(3, "signal-05", "hosts");
    expect(hosts.lo).toBe(0);
    expect(hosts.hi).toBeGreaterThanOrEqual(4);
    expect(hosts.hi).toBeLessThanOrEqual(5);
    expect(logPosition(3, hosts)).toBeGreaterThan(0);
    const share = rulerDomain(86.335, "guard-17", "percent");
    expect(share.hi).toBe(2);
    expect(logPosition(86.335, share)).toBeLessThan(1);
  });
  it("rounds ruler values to two digits and measures bands like the grader", () => {
    expect(roundValue(1187.3)).toBe(1200);
    expect(roundValue(0.04567)).toBe(0.046);
    expect(roundValue(-1)).toBe(0);
    expect(bandRange(1000, 0.1)).toEqual([900, 1100]);
    expect(relativeError(1100, 1000)).toBeCloseTo(0.1);
  });
});

describe("step glyphs", () => {
  it("names the kind of common steps", () => {
    expect(stepGlyph("cpu-cache", "CPU cache read")).toBe("cpu");
    expect(stepGlyph("ram")).toBe("memory");
    expect(stepGlyph("nvme")).toBe("disk");
    expect(stepGlyph("redis")).toBe("cache");
    expect(stepGlyph("database", "Indexed database read")).toBe("database");
    expect(stepGlyph("mobile", "Mobile round trip")).toBe("wireless");
    expect(stepGlyph("ocean", "Cross-ocean round trip")).toBe("globe");
    expect(stepGlyph("dns")).toBe("dns");
    expect(stepGlyph("tcp")).toBe("network");
    expect(stepGlyph("tls")).toBe("lock");
    expect(stepGlyph("request")).toBe("send");
    expect(stepGlyph("response")).toBe("receive");
    expect(stepGlyph("render")).toBe("render");
    expect(stepGlyph("dual_write")).toBe("write");
    expect(stepGlyph("new-term")).toBe("vote");
    expect(stepGlyph("geo", "Geostationary hop")).toBe("satellite");
  });
  it("reads the label when the id says nothing", () => {
    expect(stepGlyph("expand", "Add the new nullable column")).toBe("database");
    expect(stepGlyph("authorize", "Approve the authorization and record the temporary hold")).toBe(
      "card",
    );
    expect(stepGlyph("x1", "Warte auf die Warteschlange")).toBe("step");
    expect(stepGlyph("", "")).toBe("step");
  });
  it("draws every glyph", () => {
    for (const path of Object.values(glyphPaths)) expect(path).toMatch(/^M[\d.]/);
  });
  it("gives every step of the shipped Order levels a kind", () => {
    const root = fileURLToPath(new URL("../../../../../../packages/content/", import.meta.url));
    const plain: string[] = [];
    let count = 0;
    for (const world of readdirSync(join(root, "levels"))) {
      for (const file of readdirSync(join(root, "levels", world))) {
        if (!/^[a-z]+-\d+\.json$/.test(file)) continue;
        const level = JSON.parse(readFileSync(join(root, "levels", world, file), "utf8"));
        if (level.type !== "order") continue;
        const words = JSON.parse(
          readFileSync(join(root, "text/en/levels", world, file), "utf8"),
        ) as { steps: Record<string, string> };
        for (const [id, label] of Object.entries(words.steps)) {
          count += 1;
          if (stepGlyph(id, label) === "step") plain.push(`${file}:${id}`);
        }
      }
    }
    expect(count).toBeGreaterThan(50);
    expect(plain).toEqual([]);
  }, 30_000);
});

describe("brief tokens", () => {
  const numbers = (text: string) =>
    briefParts(text)
      .filter((part) => part.number)
      .map((part) => part.text);
  it("marks numbers with their units", () => {
    expect(
      numbers(
        "It reads RAM 40 times at 100 ns each and NVMe 10 times at 100 µs each. Peak load is 7,200 requests/s.",
      ),
    ).toEqual(["40", "100 ns", "10", "100 µs", "7,200 requests/s"]);
    expect(
      numbers("How many 2-vCPU hosts at 60 percent CPU use? One server fails at 0:40."),
    ).toEqual(["2-vCPU", "60 percent", "0:40"]);
    expect(numbers("4 H100 GPUs read 3.35 TB/s; 2 x 7/8 of 10 GB")).toEqual([
      "4",
      "3.35 TB/s",
      "2",
      "7/8",
      "10 GB",
    ]);
    expect(numbers("Store 5 million writes per day at 0.015 USD/GB-month, 95% of it")).toEqual([
      "5 million",
      "0.015 USD/GB-month",
      "95%",
    ]);
    expect(numbers("7.200 Anfragen/s und 0,5 ms")).toEqual(["7.200 Anfragen/s", "0,5 ms"]);
    expect(numbers("7\u202f200 requêtes")).toEqual(["7\u202f200"]);
  });
  it("keeps every character of the brief", () => {
    const text = "One request makes 50 reads in sequence. It reads 40 times at 100 ns each.";
    expect(
      briefParts(text)
        .map((part) => part.text)
        .join(""),
    ).toBe(text);
    expect(briefParts("No numbers here.")).toEqual([{ text: "No numbers here.", number: false }]);
  });
});

describe("worked answer data", () => {
  const ladder = {
    steps: ["b", "a", "c"],
    solution: ["a", "b", "c"],
    alternativeSolutions: [["b", "a", "c"]],
    consequences: [
      { textKey: "a", operands: [1e-6], operation: "identity", result: 1e-6, unit: "ms" },
      { textKey: "b", operands: [0.1], operation: "identity", result: 0.1, unit: "ms" },
      { textKey: "c", operands: [60], operation: "identity", result: 60, unit: "ms" },
      { textKey: "sum", operands: [30, 30, 30], operation: "add", result: 90, unit: "ms" },
    ],
  } as const;
  const puzzle = JSON.parse(JSON.stringify(ladder));
  it("reads one time per step", () => {
    const times = stepSeconds(puzzle);
    expect(times?.get("a")).toBeCloseTo(1e-9);
    expect(times?.get("c")).toBeCloseTo(0.06);
    expect(stepSeconds({ ...puzzle, steps: ["a", "z"] })).toBeNull();
    expect(orderTerms(puzzle).map((item) => item.textKey)).toEqual(["sum"]);
  });
  it("shows the closest accepted order and the player's places", () => {
    expect(closestSolution(puzzle, ["a", "c", "b"])).toEqual(["a", "b", "c"]);
    expect(closestSolution(puzzle, ["b", "a", "c"])).toEqual(["b", "a", "c"]);
    const result = orderResult(puzzle, ["c", "b", "a"], false);
    expect(result.shown).toEqual(["a", "b", "c"]);
    expect(result.marks.get("b")).toEqual({ right: true, was: 2 });
    expect(result.marks.get("c")).toEqual({ right: false, was: 1 });
  });
  it("splits a sum into shares", () => {
    expect(
      sumShares({ textKey: "t", operands: [4, 1000], operation: "add", result: 1004, unit: "us" }),
    ).toEqual([4 / 1004, 1000 / 1004]);
    expect(
      sumShares({ textKey: "t", operands: [4, 2], operation: "multiply", result: 8, unit: "" }),
    ).toBeNull();
  });
});
