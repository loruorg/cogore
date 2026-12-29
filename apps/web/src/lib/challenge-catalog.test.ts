import { readFileSync } from "node:fs";
import type { BuiltChallenge, CorePack } from "@cogore/schema";
import { expect, test } from "vitest";
import { challengeCatalog } from "./challenge-catalog";

const json = (file: string) => JSON.parse(readFileSync(file, "utf8"));
const frozen = json(
  "packages/sim/history/work-queue-v1/16d5181674c966b1ff2d99afa2f28bfceee763db3a067320d85b62ee43c2accb/packs/dev-65686d5fddbb2595/core.json",
).challenges["work-queue"];
function fixture() {
  const queue = json("packages/board/src/model/queue-v2.fixture.json");
  const old: BuiltChallenge = {
    spec: structuredClone(frozen.spec),
    stages: {},
  };
  const current: BuiltChallenge = { spec: queue.challenge, stages: {} };
  const core: CorePack = {
    schema: 1,
    contentVersion: "catalog-test",
    simVersion: "1.1.0",
    catalog: {
      version: "1",
      parts: {
        "queue.work": json("packages/content/catalog/parts/queue.work.json"),
        "cache.redis": json("packages/content/catalog/parts/cache.redis.json"),
      },
    },
    workQueueV2Catalog: queue.catalog,
    protocols: json("packages/content/catalog/protocols.json"),
    network: json("packages/content/catalog/network.json"),
    levels: {},
    dailyReserve: {},
    challenges: { current, old },
    comparisons: {},
    concepts: {},
    prices: {},
    duelPool: [],
  };
  return { core, old, current };
}

test("list restore receives both trusted catalogs while each challenge keeps its own parts", () => {
  const { core, old, current } = fixture();
  const all = challengeCatalog(core, [old, current]);
  expect(all.map((part) => part.id)).toEqual([
    "queue.work",
    ...Object.keys(core.workQueueV2Catalog?.parts ?? {}),
  ]);
  expect(new Set(all.map((part) => part.id)).size).toBe(all.length);
  expect(challengeCatalog(core, [old]).map((part) => part.id)).toEqual(["queue.work"]);
  expect(challengeCatalog(core, [current]).map((part) => part.id)).not.toContain("queue.work");
  expect(all).not.toContain(core.catalog.parts["cache.redis"]);
  expect(all.find((part) => part.id === "queue.inbox")).toBe(
    core.workQueueV2Catalog?.parts["queue.inbox"],
  );
});

test("missing V2 resources cannot produce a list or a challenge palette", () => {
  const { core, current } = fixture();
  delete core.workQueueV2Catalog;
  expect(() => challengeCatalog(core, [current])).toThrow(/missing/u);
});

test("a Path stage adds no base parts and does not need the base catalog identity", () => {
  const { core, current } = fixture();
  const frame = json("crates/cli/src/path_pack/fixtures/frame/level.json");
  const spec = structuredClone(frame.spec);
  spec.given.catalogVersion = "1-2026-10-path-1";
  const path: BuiltChallenge = {
    spec: {
      ...structuredClone(current.spec),
      id: "path",
      stages: [{ id: "s1", level: spec, carryBoard: false }],
    },
    stages: {},
  };
  expect(challengeCatalog(core, [path])).toEqual([]);
  expect(challengeCatalog(core, [path, current]).map((part) => part.id)).toEqual(
    challengeCatalog(core, [current]).map((part) => part.id),
  );
});
