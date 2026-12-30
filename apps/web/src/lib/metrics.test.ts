import { describe, expect, it, test } from "vitest";
import { levelDescription, metricValue, targetText } from "./metrics";

test("times below 0.1 ms read in µs or ns; larger times keep their text", () => {
  expect(metricValue("p99", 2e-5)).toBe("20 ns");
  expect(metricValue("p99", 0.015)).toBe("15 µs");
  expect(metricValue("p99", 0.0167)).toBe("17 µs");
  expect(metricValue("p99", 0.0012)).toBe("1.2 µs");
  expect(metricValue("p99", 0.1)).toBe("0.1 ms");
  expect(metricValue("p99", 16.7)).toBe("17 ms");
  expect(metricValue("p99", 2450)).toBe("2.5 s");
  expect(metricValue("p99", 0)).toBe("0 ms");
});

test("a Path completion time is in ms; other levels keep seconds", () => {
  expect(metricValue("completionTime", 437_900, "path")).toBe("437.9 s");
  expect(metricValue("completionTime", 1.5, "path")).toBe("1.5 ms");
  expect(metricValue("completionTime", 0.2, "path")).toBe("0.2 ms");
  expect(metricValue("completionTime", 120)).toBe("120 s");
  expect(metricValue("completionTime", 0.12)).toBe("0.12 s");
  // The scope changes only the metrics that a Path run measures in other units.
  expect(metricValue("p99", 16.7, "path")).toBe(metricValue("p99", 16.7));
  const goal = { metric: "completionTime" as const, class: null, min: null, max: 505_000 };
  expect(targetText(goal, undefined, "path")).toBe("under 505 s");
  expect(targetText(goal)).toBe("under 505,000 s");
});

describe("level descriptions", () => {
  const size = (text: string) => [...text].length;
  it("ends with a whole sentence of the brief", () => {
    const text = levelDescription(
      "Weights plus KV cache",
      "A 70B model with 16-bit weights is 140 GB. The KV cache holds 64 users x 8,192 tokens at 320 KiB per token. 4 H100 GPUs with 80 GB each split weights and cache evenly. How many GB does each GPU hold?",
    );
    expect(text).toContain("at 320 KiB per token. ");
    expect(text).not.toContain("split weights");
    expect(size(text)).toBeLessThanOrEqual(155);
  });
  it("cuts one long sentence at a comma", () => {
    const text = levelDescription(
      "Long",
      `A service gets ${"many ".repeat(12)}requests, keeps them in a queue, and ${"sends ".repeat(20)}them.`,
    );
    expect(text).toMatch(/[.]$/);
    expect(size(text)).toBeGreaterThanOrEqual(120);
    expect(size(text)).toBeLessThanOrEqual(155);
  });
});
