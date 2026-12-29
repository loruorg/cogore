import { readFileSync } from "node:fs";
import type { LevelSpec, PartCatalog } from "@cogore/schema";
import { expect, test } from "vitest";
import { catalogForLevel, validatePackCatalogs } from "./catalog";

const json = (path: string) => JSON.parse(readFileSync(path, "utf8"));
const frozen = json(
  "packages/sim/history/work-queue-v1/16d5181674c966b1ff2d99afa2f28bfceee763db3a067320d85b62ee43c2accb/packs/dev-65686d5fddbb2595/core.json",
).challenges["work-queue"];
function fixture() {
  const queue = json("packages/board/src/model/queue-v2.fixture.json");
  const catalog: PartCatalog = {
    version: "1",
    parts: { "queue.work": json("packages/content/catalog/parts/queue.work.json") },
  };
  const workQueueV2Catalog: PartCatalog = queue.catalog;
  const v2: LevelSpec = queue.challenge.stages[0].level;
  const v1: LevelSpec = structuredClone(frozen.spec.stages[0].level);
  const ordinary: LevelSpec = json("packages/content/levels/queue/queue-02.json");
  return { core: { catalog, workQueueV2Catalog }, v1, v2, ordinary };
}

test("trusted level source selects the catalog in a mixed pack", () => {
  const f = fixture();
  expect(catalogForLevel(f.core, f.v2)).toBe(f.core.workQueueV2Catalog);
  expect(catalogForLevel(f.core, f.v1)).toBe(f.core.catalog);
  expect(catalogForLevel(f.core, f.ordinary)).toBe(f.core.catalog);
  const old = { catalog: f.core.catalog };
  expect(catalogForLevel(old, f.v1)).toBe(old.catalog);
  expect(catalogForLevel(old, f.ordinary)).toBe(old.catalog);
  expect(() => catalogForLevel(old, f.v2)).toThrow(/missing/u);
});

test("board identity cannot select another catalog or permit a V2 fallback", () => {
  const f = fixture();
  f.v2.given.catalogVersion = f.core.catalog.version;
  expect(() => catalogForLevel(f.core, f.v2)).toThrow(/identity/u);
  f.v1.given.catalogVersion = f.core.workQueueV2Catalog.version;
  expect(() => catalogForLevel(f.core, f.v1)).toThrow(/identity/u);
  f.ordinary.given.catalogVersion = f.core.workQueueV2Catalog.version;
  expect(() => catalogForLevel(f.core, f.ordinary)).toThrow(/identity/u);
  if (f.v2.lab?.kind !== "workQueue") throw new Error("The fixture source is not a queue.");
  Reflect.set(f.v2.lab.source, "schema", 3);
  expect(() => catalogForLevel(f.core, f.v2)).toThrow(/model is not supported/u);
});

test("each V2 role is required and map identities cannot replace one another", () => {
  for (const id of Object.keys(fixture().core.workQueueV2Catalog.parts)) {
    const missing = fixture();
    delete missing.core.workQueueV2Catalog.parts[id];
    expect(() => validatePackCatalogs(missing.core)).toThrow(/six role/u);
    const swapped = fixture();
    const part = swapped.core.workQueueV2Catalog.parts[id];
    if (!part) throw new Error("Fixture role is missing.");
    part.id = "other";
    expect(() => validatePackCatalogs(swapped.core)).toThrow(/six role/u);
  }
});

test("extra roles, base collisions and empty or shared versions reject before selection", () => {
  const extra = fixture();
  const basePart = extra.core.catalog.parts["queue.work"];
  if (!basePart) throw new Error("Fixture part is missing.");
  extra.core.workQueueV2Catalog.parts[basePart.id] = basePart;
  expect(() => validatePackCatalogs(extra.core)).toThrow(/six role/u);
  const collision = fixture();
  Object.assign(collision.core.catalog.parts, collision.core.workQueueV2Catalog.parts);
  expect(() => validatePackCatalogs(collision.core)).toThrow(/base catalog/u);
  for (const version of ["", "1"]) {
    const f = fixture();
    f.core.workQueueV2Catalog.version = version;
    expect(() => validatePackCatalogs(f.core)).toThrow(/own version/u);
  }
  const wrongBase = fixture();
  wrongBase.core.catalog.version = "work-queue-v2";
  expect(() => validatePackCatalogs(wrongBase.core)).toThrow(/base catalog version/u);
});
