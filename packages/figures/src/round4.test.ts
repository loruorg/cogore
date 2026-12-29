import { describe, expect, it } from "vitest";
import english from "../../i18n/messages/en.json";
import { composite, DUEL, duel, duelLane } from "./models/duel";
import { fill } from "./models/format";
import { CELLS, cellTone, HITPATH_SETS, hitLanes } from "./models/hitpath";
import { HOPS_SETS, legRoute, total, trips } from "./models/hops";
import { notfoundRoute } from "./models/notfound";
import { columns, padPlans, RANKS, rankOf, sameScore, slabs, yourColumn } from "./models/ranks";
import { setRef } from "./models/sets";
import { placeRoute, SPREAD_SETS, use } from "./models/spread";
import {
  packStages,
  STAGES_EXAMPLE,
  sourceStub,
  stageCounts,
  stageRoute,
  stagesData,
  unpackStages,
} from "./models/stages";
import { builds } from "./registry";
import { FIGURE_WORDS, SET_WORDS } from "./words";

type Point = readonly [number, number];
const octilinear = (points: readonly Point[]) =>
  points.slice(1).every((point, i) => {
    const prev = points[i] as Point;
    const dx = Math.abs(point[0] - prev[0]);
    const dy = Math.abs(point[1] - prev[1]);
    return dx < 1e-6 || dy < 1e-6 || Math.abs(dx - dy) < 1e-6;
  });
const words = english as Record<string, string>;

describe("data sets", () => {
  it("reads a set and a start mode from page data, and falls back to the last mode", () => {
    const sets = { a: { modes: [1, 2] }, b: { modes: [1, 2, 3] } };
    expect(setRef("b:0", sets, "a")).toEqual({ id: "b", mode: 0 });
    expect(setRef("b", sets, "a")).toEqual({ id: "b", mode: 2 });
    expect(setRef("b:9", sets, "a")).toEqual({ id: "b", mode: 2 });
    expect(setRef("nope", sets, "a")).toEqual({ id: "a", mode: 1 });
    expect(setRef(undefined, sets, "a")).toEqual({ id: "a", mode: 1 });
  });
});

describe("stage strip", () => {
  const data = stagesData(STAGES_EXAMPLE);
  it("places each given part once, at the stage where it first shows", () => {
    expect(data.parts.map((part) => [part.id, part.stage])).toEqual([
      ["web", 0],
      ["api", 0],
      ["db", 1],
      ["cache", 1],
      ["mobile", 2],
      ["jobs", 2],
    ]);
    expect(data.parts.find((part) => part.id === "db")?.fails).toEqual([2]);
    expect(stageCounts(data, 0)).toEqual({ parts: 2, links: 1 });
    expect(stageCounts(data, 2)).toEqual({ parts: 6, links: 3 });
    expect(unpackStages(packStages(data))).toEqual([
      { rate: 1000, parts: 2 },
      { rate: 4000, parts: 4 },
      { rate: 9000, parts: 6 },
    ]);
  });
  it("routes links and stubs at 0, 45 or 90 degrees", () => {
    for (const [a, b] of [
      [
        [0, 0],
        [40, 10],
      ],
      [
        [0, 0],
        [10, 40],
      ],
      [
        [30, 30],
        [0, 0],
      ],
    ] as [Point, Point][])
      expect(octilinear(stageRoute(a, b))).toBe(true);
    for (const part of data.parts) expect(octilinear(sourceStub(part))).toBe(true);
  });
  it("draws only the given boards: the static frame is the last stage", () => {
    const built = builds.stages.build("x", { data });
    expect(built.svg).toContain('data-stages="1000,2|4000,4|9000,6"');
    expect((built.svg.match(/data-k="p-/g) ?? []).length).toBe(6);
    const end = builds.stages.end("en", { load: "{rate} requests/s", lab: "lab" }, { data });
    expect(end).toMatchObject({ n: "3", total: "3", parts: "6", load: "9,000 requests/s" });
    const thumb = builds.stages.build("", { data, thumb: true }).svg;
    expect(thumb).not.toContain('data-k="marks"');
    expect(thumb.length).toBeLessThan(built.svg.length);
  });
});

describe("cache sets", () => {
  it("has two modes, the fix last, with cells that fit the cache", () => {
    for (const [id, set] of Object.entries(HITPATH_SETS)) {
      expect(set.modes.length, id).toBe(2);
      for (const mode of set.modes) {
        const { on, dup = 0, neg = 0 } = mode.cells;
        expect(on + dup + neg, id).toBeLessThanOrEqual(CELLS);
        const tones = Array.from({ length: CELLS }, (_, i) => cellTone(mode, i));
        expect(tones.filter((tone) => tone === "on").length, id).toBe(on);
      }
      expect(SET_WORDS.hitpath?.[id]).toEqual(["m0", "m1"]);
    }
    for (const lane of Object.values(hitLanes())) expect(octilinear(lane)).toBe(true);
  });
  it("gives the numbers of the sub-concept texts", () => {
    const value = (id: string, mode: number) =>
      HITPATH_SETS[id]?.values(mode, "en", (name) => name) ?? {};
    expect(value("cache-key-normalization", 0)).toMatchObject({ hit: "3%", miss: "97" });
    expect(value("cache-key-normalization", 1)).toMatchObject({ hit: "90%", miss: "10" });
    expect(value("scan-resistant-eviction", 0)).toMatchObject({ hit: "43%", db: "2,850" });
    expect(value("semantic-cache", 1)).toMatchObject({ hit: "66%", gpu: "14" });
    expect(value("edge-offload", 0).gb).toBe("6.0");
    expect(value("edge-offload", 1).gb).toBe("0.6");
    expect(value("prefix-cache", 1)).toMatchObject({ tokens: "600", work: "25%" });
    expect(value("request-coalescing", 0).reads).toBe("5,000");
  });
});

describe("spread sets", () => {
  it("loads the busiest place by the set numbers", () => {
    const shards = SPREAD_SETS["shard-key-choice"];
    expect(shards?.modes.map((mode) => Math.max(...mode.loads))).toEqual([12_000, 18_000, 6_000]);
    const lc = SPREAD_SETS["least-connections"];
    if (!lc) throw new Error("missing set");
    expect(use(lc, 150, 1)).toBeCloseTo(3.75, 6);
    expect(lc.values(1, "en", (n) => n)).toMatchObject({ slow: "6", cpu: "15%" });
    expect(SPREAD_SETS["sharded-counter"]?.values(0, "en", (n) => n)).toMatchObject({
      wait: "500",
    });
    expect(SPREAD_SETS["coin-or-account-model"]?.values(0, "en", (n) => n).wait).toBe("1,500");
    expect(SPREAD_SETS["cell-architecture"]?.values(1, "en", (n) => n).ok).toBe("75%");
    for (let n = 2; n <= 4; n++)
      for (let i = 0; i < n; i++) expect(octilinear(placeRoute(i, n))).toBe(true);
  });
});

describe("call sets", () => {
  const ms = (id: string) => HOPS_SETS[id]?.modes.map(total);
  it("adds the legs of each step, step after step", () => {
    expect(ms("parallel-fan-out")).toEqual([185, 85]);
    expect(ms("n-plus-one-queries")).toEqual([25.5, 1]);
    expect(ms("service-boundary-cost")).toEqual([10, 70, 22]);
    expect(ms("connection-reuse")).toEqual([270, 90]);
    expect(ms("zero-rtt-early-data")).toEqual([180, 90]);
    expect(HOPS_SETS["n-plus-one-queries"]?.modes.map(trips)).toEqual([51, 2]);
  });
  it("routes every leg at 0, 45 or 90 degrees", () => {
    for (const set of Object.values(HOPS_SETS))
      for (const mode of set.modes)
        for (const step of mode.steps)
          for (const leg of step) expect(octilinear(legRoute(set, leg.from, leg.to))).toBe(true);
  });
});

describe("ranks", () => {
  it("shares a rank between equal scores", () => {
    expect(rankOf(860)).toBe(3);
    expect(sameScore(860)).toBe(3);
    expect(rankOf(950)).toBe(1);
    expect(rankOf(640)).toBe(11);
    expect(yourColumn(860)).toBe(2);
    expect(columns(860).slice(0, 5)).toEqual([940, 900, 860, 860, 860]);
    expect(padPlans(860).filter((pad) => pad.shared).length).toBe(2);
    expect(slabs(RANKS.max)).toBe(18);
  });
});

describe("duel", () => {
  it("scores a pass by cost, p99 and parts against par, and a failed run 0", () => {
    expect(composite(DUEL.a)).toBe(667);
    expect(DUEL.b.map((run) => composite(run))).toEqual([0, 624, 709]);
    expect(duel(0).winner).toBe("a");
    expect(duel(2).winner).toBe("b");
    expect(octilinear(duelLane(0))).toBe(true);
    expect(octilinear(duelLane(1))).toBe(true);
  });
});

describe("not found", () => {
  it("runs the traces straight to the broken edge", () => {
    for (let i = 0; i < 3; i++) expect(octilinear(notfoundRoute(i))).toBe(true);
  });
});

describe("round 4 cards", () => {
  it("fill every readout placeholder from the static end values", () => {
    const sets: [string, Record<string, unknown>][] = [
      ["hitpath", HITPATH_SETS],
      ["spread", SPREAD_SETS],
      ["hops", HOPS_SETS],
    ];
    for (const [kind, all] of sets)
      for (const id of Object.keys(all)) {
        const set = all[id] as { modes: unknown[] };
        for (let mode = 0; mode < set.modes.length; mode++) {
          const build = builds[kind as "hitpath"];
          const prefix = `figures.${kind}.${id}.`;
          const own = Object.fromEntries(
            Object.entries(words)
              .filter(([key]) => key.startsWith(prefix))
              .map(([key, text]) => [key.slice(prefix.length), text]),
          );
          const template = own.readout ?? "";
          expect(template, `${kind} ${id}`).not.toBe("");
          const text = fill(template, build.end("en", own, `${id}:${mode}`));
          expect(text, `${kind} ${id} ${mode}`).not.toMatch(/\{[a-z]+\}/i);
          const svg = build.build("x", `${id}:${mode}`).svg;
          expect(svg).toContain(`data-set="${id}"`);
          expect(svg).toContain(`data-mode="${mode}"`);
        }
      }
    for (const kind of ["ranks", "duel"] as const) {
      const own = Object.fromEntries(
        (FIGURE_WORDS[kind] ?? []).map((name) => [name, words[`figures.${kind}.${name}`] ?? ""]),
      );
      const text = fill(words[`figures.${kind}.readout`] ?? "", builds[kind].end("en", own));
      expect(text).not.toMatch(/\{[a-z]+\}/i);
    }
  });
});
