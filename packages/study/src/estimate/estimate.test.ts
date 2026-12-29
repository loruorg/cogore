import { readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { num } from "../drill/number.ts";
import { calendar } from "./calendar.ts";
import {
  calculate,
  firstDay,
  judge,
  nextEstimate,
  outcome,
  playDay,
  questionOfDay,
  shiftDay,
  utcDay,
} from "./index.ts";

describe("the daily estimate", () => {
  it("changes at midnight UTC and accepts only real past dates for practice", () => {
    const before = Date.parse("2027-01-05T03:59:59.999+04:00");
    expect(utcDay(before)).toBe("2027-01-04");
    const today = utcDay(before + 1);
    expect(today).toBe("2027-01-05");
    expect(playDay("2027-01-04", today)).toBe("2027-01-04");
    for (const day of [null, "", "2027-01-06", "2026-02-29", "2026-5-4", "2026-01-01Z"])
      expect(playDay(day, today)).toBe(today);
    expect(playDay("2028-02-29", "2028-03-01")).toBe("2028-02-29");
    expect(() => questionOfDay("2027-02-30")).toThrow(RangeError);
    expect(questionOfDay("2027-01-04")).toMatchObject({
      kind: "checkpoint-copy",
      answer: 32,
      unit: "s",
    });
  });

  it("keeps each kind out of the next 20 days, including across cycles", () => {
    expect(calendar).toHaveLength(90);
    const lessons = new Set(
      readdirSync(new URL("../../../content/study/lessons", import.meta.url), {
        encoding: "utf8",
        recursive: true,
      }).map((path) => path.split("/").at(-1)),
    );
    const seen = new Map<string, number>();
    const draws = new Set<string>();
    for (let i = -30; i < 210; i++) {
      const date = shiftDay(firstDay, i);
      const q = questionOfDay(date);
      expect(questionOfDay(date)).toEqual(q);
      expect(i - (seen.get(q.kind) ?? -100), date).toBeGreaterThan(20);
      seen.set(q.kind, i);
      expect(lessons.has(`${q.lesson}.yaml`), q.lesson).toBe(true);
      expect(q.answer).toBeGreaterThan(0);
      expect(q.answer).toBeLessThan(1e15);
      expect(q.steps.length).toBeGreaterThan(1);
      expect(
        [3, 5].some((digits) => q.steps.at(-1)?.includes(num(q.answer, digits))),
        date,
      ).toBe(true);
      expect([q.assumption, q.why, q.prompt, q.unit].every(Boolean)).toBe(true);
      expect(JSON.stringify(q)).not.toMatch(/NaN|Infinity|undefined|[;\u2014]/u);
      if (i >= 0 && i < 90) draws.add(JSON.stringify([q.kind, q.given]));
    }
    expect(seen.size).toBeGreaterThanOrEqual(45);
    expect(draws.size).toBe(90);
  });

  it("checks new answers from the visible inputs in display order", () => {
    type Formula = (a: number, b: number, c: number, d: number, e: number) => number;
    const check: Record<string, Formula> = {
      "crawl-yield": (a, b, c) => (a * b * 1e7) / c,
      "duplicate-pairs": (a) => (a * a - a) / 2,
      "context-budget": (a, b, c, d) => Math.floor((a - b - c) / d),
      "packed-batches": (a, b, c) => Math.ceil((a * 100) / b / c),
      "image-patches": (a, b, c) => (a * b) / c ** 2,
      "vector-table": (a, b, c, d) => (a * b * c * d) / 1e9,
      "index-probes": (a, b, c) => (a * c) / b,
      "chat-cache": (a, b, c) => (a * b * c) / 1e6,
      "prefix-savings": (a, b) => a * b - b,
      "answer-time": (a, b, c) => ((a * c) / 1000 + b - 1) / c,
      "in-flight": (a, b) => (a * b) / 1000,
      "queue-drain": (a, b, c) => a / (c - b),
      "replica-count": (a, b, c) => Math.ceil((a * 100) / b / c),
      "cache-misses": (a, b) => a - (a * b) / 100,
      "uplink-ratio": (a, b, c, d) => (a / c) * (b / d),
      "checkpoint-copy": (a, b, c) => (a * 800) / b / c,
      "checkpoint-retention": (a, b, c) => (c * 1.44 * a) / b,
      "log-retention": (a, b, c) => (a * b * c * 864) / 1e9,
      "power-budget": (a, b, c) => Math.floor((a * 1000 - b * 1000) / c),
      "electricity-bill": (a, b, c) => a * b * c * 1000,
      "agent-bill": (a, b, c, d, e) => (a * (b * d + c * e)) / 1e6,
    };
    const checked = new Set<string>();
    for (let i = 0; i < 360; i++) {
      const q = questionOfDay(shiftDay(firstDay, i));
      const formula = check[q.kind];
      if (!formula) continue;
      const [a = 0, b = 0, c = 0, d = 0, e = 0] = q.given.map((v) => v.value);
      expect(formula(a, b, c, d, e) / q.answer, q.kind).toBeCloseTo(1, 10);
      checked.add(q.kind);
    }
    expect(checked.size).toBe(21);
  });
});

it.each([
  [100, "bullseye"],
  [95, "bullseye"],
  [105, "bullseye"],
  [94.999, "hit"],
  [80, "hit"],
  [120, "hit"],
  [79.99, "twice"],
  [120.01, "twice"],
  [50, "twice"],
  [200, "twice"],
  [20, "five"],
  [500, "five"],
  [10, "ten"],
  [1000, "ten"],
  [9.9, "more"],
  [1001, "more"],
] as const)("grades %s of 100", (value, grade) => expect(judge(value, 100)).toBe(grade));

it("ends on a hit or the fourth miss", () => {
  expect(outcome([], 100)).toBe("open");
  expect(outcome([2, 4, 8], 100)).toBe("open");
  expect(outcome([2, 4, 8, 16], 100)).toBe("miss");
  expect(outcome([2, 4, 8, 90], 100)).toBe("hit");
  expect(outcome([100], 100)).toBe("bullseye");
});

it.each([
  ["70e9 * 2 / 8", "GB", 17.5e9],
  ["12 GB", "GB", 12],
  ["3k", "GB", 3000],
  ["3k", "tokens", 3000],
  ["3k / 4", "tokens", 750],
  ["2 * 100", "GB", 200],
  ["3 × (2 + 6) ÷ 4", "s", 6],
  ["1200 MB", "GB", 1.2],
  ["12 GB / 2", "MB", 6000],
  ["2 h", "s", 7200],
  ["1,5", "GB", 1.5],
  ["sqrt(81)", "s", 9],
  ["64*8000*64/1e6", "GB", 32.768],
  ["0.1+0.2", "USD", 0.3],
  ["1.5e-2", "USD", 0.015],
] as const)("calculates %s in %s", (text, unit, value) =>
  expect(calculate(text, unit)).toBeCloseTo(value, 9),
);

it.each([
  "",
  "1/0",
  "Infinity",
  "1e999",
  "0",
  "-5",
  "3 s",
  "2 *",
  "1)(",
  "alert(1)",
  "9".repeat(121),
])("refuses %s without a try", (text) => expect(calculate(text, "GB")).toBeUndefined());

it("draws a new answer for each daily problem without changing the daily seed", () => {
  for (const [i, [kind]] of calendar.entries()) {
    const day = shiftDay(firstDay, i);
    const original = questionOfDay(day);
    const practice = nextEstimate(original);
    expect(practice?.kind, kind).toBe(kind);
    expect(practice?.answer).not.toEqual(original.answer);
    expect(questionOfDay(day)).toEqual(original);
  }
});
