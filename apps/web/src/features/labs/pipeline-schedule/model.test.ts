import { expect, it } from "vitest";
import { schedule } from "./model";

it("1F1B saves memory at the same idle fraction", () => {
  const all = schedule(8, "flush"),
    one = schedule(8, "alternate");
  expect(all.ms).toBe(44);
  expect(one.ms).toBe(all.ms);
  expect(one.idle).toBeCloseTo(3 / 11);
  expect([all.peak, one.peak]).toEqual([8, 4]);
});
it("executes each virtual stage once per direction in dependency order", () => {
  const result = schedule(8, "split");
  expect(result.ms).toBe(38);
  expect(result.peak).toBe(5.5);
  for (let i = 0; i < 8; i++) {
    const path = result.rows
      .flat()
      .filter((s) => s.batch === i)
      .sort((a, b) => a.start - b.start);
    expect(path.map((s) => s.layer)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 7, 6, 5, 4, 3, 2, 1, 0]);
    expect(new Set(path.map((s) => s.start)).size).toBe(16);
  }
});
