import { describe, expect, it } from "vitest";
import { avatarTraces } from "./avatar-pattern";
import {
  barOf,
  type Entry,
  histogramBars,
  parseView,
  rankRows,
  runText,
  scopeOf,
  shownRunColumns,
  topPercent,
  viewQuery,
} from "./data";

const entry = (rank: number, userId: string, score = 100): Entry => ({
  rank,
  userId,
  handle: userId,
  score,
  submittedAt: "2026-10-12T10:00:00Z",
  highlightEligible: true,
  costUsdMonth: null,
  p99Ms: null,
  parts: null,
  solveMs: null,
});
const defaults = { day: 285, level: "signal-01", levels: new Set(["signal-01", "cache-02"]) };

describe("ranks view", () => {
  it("reads a link and falls back to safe defaults", () => {
    expect(
      parseView("?tab=levels&level=cache-02&metric=p99&period=week&friends=1", defaults),
    ).toMatchInlineSnapshot(`
      {
        "day": 285,
        "friends": true,
        "level": "cache-02",
        "metric": "p99",
        "period": "week",
        "tab": "levels",
      }
    `);
    const odd = parseView("?tab=x&level=nope&metric=y&period=z&day=999", defaults);
    expect(odd).toMatchObject({ tab: "daily", level: "signal-01", metric: "cost", day: 285 });
  });
  it("writes only changed values and builds the API scope", () => {
    const view = parseView("?tab=levels&level=cache-02&metric=parts", defaults);
    expect(viewQuery(view, defaults)).toBe("?tab=levels&level=cache-02&metric=parts");
    expect(viewQuery(parseView("", defaults), defaults)).toBe("");
    expect(scopeOf(view)).toBe("level:cache-02:parts");
    expect(scopeOf({ ...view, tab: "daily", day: 12 })).toBe("daily:12");
    expect(scopeOf({ ...view, tab: "duels" })).toBe("duel");
  });
});

describe("rank rows", () => {
  it("marks equal ranks from the API as shared and pins the player", () => {
    const items = [entry(1, "a", 900), entry(2, "b", 800), entry(2, "c", 800), entry(4, "d")];
    const { rows, pinned } = rankRows(items, items[2], "c");
    expect(rows.map((row) => row.shared)).toEqual([false, true, true, false]);
    expect(rows.map((row) => row.mine)).toEqual([false, false, true, false]);
    expect(pinned?.entry.userId).toBe("c");
  });
  it("counts a pinned row outside the page and never ranks by itself", () => {
    const { rows, pinned } = rankRows(
      [entry(1, "a", 5), entry(2, "b", 5)],
      entry(2, "me", 5),
      "me",
    );
    expect(rows.map((row) => row.entry.rank)).toEqual([1, 2]);
    expect(rows[1]?.shared).toBe(true);
    expect(pinned?.shared).toBe(true);
    expect(rankRows([entry(1, "a")], null, null).pinned).toBeNull();
  });
});

describe("run columns and rank share", () => {
  const run = {
    ...entry(1, "a"),
    costUsdMonth: 38.2,
    p99Ms: 1250,
    parts: 1204,
    solveMs: 125_400,
  };
  it("shows only columns with a value and skips the board's own metric", () => {
    expect(shownRunColumns([entry(1, "a"), entry(2, "b")])).toEqual([]);
    expect(shownRunColumns([entry(1, "a"), run])).toEqual(["cost", "p99", "parts", "time"]);
    expect(shownRunColumns([run], "cost")).toEqual(["p99", "parts", "time"]);
    expect(shownRunColumns([{ ...entry(1, "a"), solveMs: 9000 }])).toEqual(["time"]);
  });
  it("formats each value and leaves a null cell empty", () => {
    expect(runText(run, "cost", "en")).toBe("38 USD/mo");
    expect(runText(run, "p99", "en")).toBe("1.3 s");
    expect(runText(run, "parts", "en")).toBe("1,204");
    expect(runText(run, "time", "en")).toBe("2:05");
    expect(runText(entry(1, "a"), "time", "en")).toBe("");
  });
  it("gives the top share as a whole percent from 1 to 100", () => {
    expect(topPercent(41, 1203)).toBe(4);
    expect(topPercent(1, 1203)).toBe(1);
    expect(topPercent(1203, 1203)).toBe(100);
    expect(topPercent(2, 1)).toBe(100);
    expect(topPercent(1, 0)).toBeNull();
    expect(topPercent(1, undefined)).toBeNull();
  });
});

describe("histograms", () => {
  it("fills empty log bins and finds the player's bin", () => {
    const bars = histogramBars("cost", [
      { lower: 32, upper: 64, count: 4 },
      { lower: 8, upper: 16, count: 2 },
    ]);
    expect(bars.map((bar) => [bar.lower, bar.count])).toEqual([
      [8, 2],
      [16, 0],
      [32, 4],
    ]);
    expect(barOf(bars, 40)).toBe(2);
    expect(barOf(bars, 16)).toBe(1);
    expect(barOf(bars, 4)).toBe(-1);
    expect(barOf(bars, undefined)).toBe(-1);
  });
  it("keeps the zero bin and whole part counts", () => {
    const zero = histogramBars("p99", [
      { lower: 0, upper: 0, count: 1 },
      { lower: 2, upper: 4, count: 3 },
    ]);
    expect(barOf(zero, 0)).toBe(0);
    const parts = histogramBars("parts", [
      { lower: 3, upper: 4, count: 1 },
      { lower: 6, upper: 7, count: 2 },
    ]);
    expect(parts.map((bar) => bar.lower)).toEqual([3, 4, 5, 6]);
  });
});

describe("trace avatars", () => {
  it("draws the same pattern for one id and stays inside the avatar", () => {
    expect(avatarTraces("user-1")).toEqual(avatarTraces("user-1"));
    expect(avatarTraces("user-1")).not.toEqual(avatarTraces("user-2"));
    for (const id of ["a", "b", "00000000-0000-7000-8000-000000000001", "z".repeat(64)]) {
      const traces = avatarTraces(id);
      expect(traces.length).toBeGreaterThan(0);
      for (const { points } of traces)
        for (const [x, y] of points) {
          expect(x).toBeGreaterThanOrEqual(4);
          expect(y).toBeLessThanOrEqual(20);
        }
    }
  });
  it("never draws an empty avatar", () => {
    for (let index = 0; index < 500; index++)
      expect(
        avatarTraces(`00000000-0000-7000-8000-${String(index).padStart(12, "0")}`).length,
      ).toBeGreaterThanOrEqual(2);
  });
});
