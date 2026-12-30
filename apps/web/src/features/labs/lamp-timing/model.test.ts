import { describe, expect, it } from "vitest";
import { atTone, lampAt } from "./model";

describe("lamp timing", () => {
  it("assigns the switch instant to the second lamp", () => {
    expect(lampAt(999, "A")).toBe("A");
    expect(lampAt(1000, "A")).toBe("B");
    expect([949, 950, 980, 1000, 1049, 1050].map((t) => atTone(t, "A"))).toEqual([
      "A",
      "?",
      "?",
      "?",
      "?",
      "B",
    ]);
  });
  it("changes the answer with either input", () => {
    for (const first of ["A", "B"] as const) {
      expect(atTone(400, first)).toBe(first);
      expect(atTone(1400, first)).not.toBe(first);
      for (let t = 200; t <= 1800; t += 20) {
        const possible = new Set(Array.from({ length: 101 }, (_, i) => lampAt(t + i - 50, first)));
        expect(atTone(t, first)).toBe(possible.size === 1 ? lampAt(t, first) : "?");
      }
    }
  });
});
