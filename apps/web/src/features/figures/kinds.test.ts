import { builds } from "@cogore/figures";
import { SET_WORDS } from "@cogore/figures/words";
import { describe, expect, it } from "vitest";
import taxonomy from "../../../../../packages/content/concepts/taxonomy.json";
import {
  BRIEF_CONCEPT_FIGURES,
  CONCEPT_FIGURES,
  conceptFigure,
  conceptRef,
  SUB_FIGURES,
  VS_SETS,
  vsRefs,
} from "./concepts";
import { levelFigure, readFigure } from "./kinds";

describe("figure choice", () => {
  it("picks the brief figure from the world, the span and the concepts", () => {
    expect(levelFigure("light", "planet")).toBe("planet");
    expect(levelFigure("metal", "node", ["memory-hierarchy", "latency"])).toBe("chip");
    expect(levelFigure("metal", "chip")).toBe("chip");
    expect(levelFigure("metal", "node", ["bandwidth", "capacity"])).toBe("one-machine");
    expect(levelFigure("metal", "rack")).toBe("rack");
    expect(levelFigure("metal", "datacenter", ["failure-domains"])).toBe("datacenter");
    expect(levelFigure("signal", "region")).toBeNull();
  });

  it("gives every taxonomy concept a figure", () => {
    const missing = taxonomy.concepts
      .map((concept) => concept.id)
      .filter((id) => !conceptFigure(id));
    expect(missing).toEqual([]);
    expect(taxonomy.concepts.length).toBe(40);
  });

  it("shows the concept figure of the first concept in other briefs", () => {
    expect(levelFigure("wire", undefined, ["transport", "latency"])).toBe("streams");
    expect(levelFigure("store", undefined, ["indexing"])).toBe("lookup");
    expect(levelFigure("guard", "region", ["deadlines"])).toBe("timeout");
    // Only the first concept counts, and only a figure made for briefs.
    expect(levelFigure("cache", undefined, ["caching", "latency"])).toBeNull();
    expect(levelFigure("metal", "node", ["transport"])).toBe("one-machine");
    for (const kind of BRIEF_CONCEPT_FIGURES) expect(builds[kind]).toBeTruthy();
  });

  it("maps concepts to figures that exist, and sub-concepts to their parent", () => {
    for (const kind of Object.values(CONCEPT_FIGURES)) expect(kind && builds[kind]).toBeTruthy();
    expect(conceptFigure("partitioning")).toBe("ring");
    expect(conceptFigure("consistent-hashing", "partitioning")).toBe("ring");
    expect(conceptFigure("cryptography")).toBe("envelope");
    expect(Object.keys(CONCEPT_FIGURES).length).toBeGreaterThanOrEqual(40);
  });

  it("gives sub-concepts their own data set, with words for every mode", () => {
    for (const [id, kind] of Object.entries(SUB_FIGURES)) {
      expect(kind && builds[kind], id).toBeTruthy();
      expect(kind && SET_WORDS[kind]?.[id], id).toBeTruthy();
      expect(conceptRef(id, "any")).toEqual({ kind, set: id });
    }
    expect(conceptFigure("least-connections", "load-balancing")).toBe("spread");
    expect(conceptRef("backoff-and-jitter", "retries")).toEqual({ kind: "retries" });
  });

  it("shows a figure on every level page: the brief figure, else the first concept", () => {
    expect(readFigure("light", "planet")).toBe("planet");
    expect(readFigure("cache", undefined, ["caching", "latency"])).toBe("caching");
    expect(readFigure("wire", undefined, ["transport"])).toBe("streams");
    expect(readFigure("signal", "region")).toBeNull();
  });

  it("puts two figures side by side on a comparison page", () => {
    expect(vsRefs("lru-vs-lfu", ["caching"])).toEqual([
      { kind: "hitpath", set: "scan-resistant-eviction", mode: 0 },
      { kind: "hitpath", set: "scan-resistant-eviction", mode: 1 },
    ]);
    expect(vsRefs("b-tree-vs-lsm-tree", ["storage", "indexing"])).toEqual([
      { kind: "disk" },
      { kind: "lookup" },
    ]);
    expect(vsRefs("lease-vs-fencing-token", ["coordination"])).toEqual([{ kind: "lease" }]);
    for (const pair of Object.values(VS_SETS))
      expect(pair && SET_WORDS[pair.kind]?.[pair.set]).toBeTruthy();
  });
});
