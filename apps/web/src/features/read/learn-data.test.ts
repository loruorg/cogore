import type { BoardPair, BoardRun, Target, Traffic } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import { numberText, resultRows } from "./learn-data";

const run = (pass: boolean, p99: number, extra: Partial<BoardRun> = {}): BoardRun => ({
  board: {
    schema: 1,
    catalogVersion: "1",
    priceTable: "2026-10",
    parts: [],
    connections: [],
    zones: [],
  } as unknown as BoardRun["board"],
  pass,
  p50Ms: p99 / 2,
  p99Ms: p99,
  costUsdMonth: 16,
  parts: 3,
  errorRate: pass ? 0 : 0.5,
  availability: pass ? 1 : 0.5,
  targets: [{ metric: "p99", class: "browse", measured: p99, min: null, max: 200, pass }],
  failedLimits: [],
  ...extra,
});
const traffic = { classes: [{ id: "browse" }], primaryClass: "browse" } as unknown as Traffic;
const targets: Target[] = [{ metric: "p99", class: "browse", min: null, max: 200 }];

describe("concept and comparison result tables", () => {
  it("shows each target with its goal, then cost and error rate", () => {
    const pair: BoardPair = { a: run(false, 10112), b: run(true, 68) };
    const rows = resultRows(pair, targets, traffic);
    expect(rows.map((row) => row.label)).toEqual(["p99 latency", "Monthly cost", "Error rate"]);
    expect(rows[0]).toMatchObject({
      goal: "under 200 ms",
      a: { value: "10.1 s", pass: false },
      b: { value: "68 ms", pass: true },
    });
    expect(rows[1]?.a).toEqual({ value: "16 USD/mo", pass: null });
  });
  it("names broken level rules and hides a p99 that no board measures", () => {
    const pair: BoardPair = {
      a: run(false, 0, { targets: [], failedLimits: ["hostCapacity"] }),
      b: run(true, 0, { targets: [] }),
    };
    const rows = resultRows(pair, [], traffic);
    expect(rows.map((row) => row.key)).toEqual(["cost", "errorRate", "limits"]);
    expect(rows[2]?.a).toEqual({ value: "Host capacity", pass: false });
    expect(rows[2]?.b).toEqual({ value: "", pass: true });
  });
  it("writes numbers with their units", () => {
    expect(numberText(0.1, "ms")).toBe("0.1 ms");
    expect(numberText(100000, "ops/s")).toBe("100,000 ops/s");
    expect(numberText(50, "%")).toBe("50%");
  });
});
