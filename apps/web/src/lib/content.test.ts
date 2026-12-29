import { createHash } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { type CorePack, LAB_ONLY_PARTS, type PriceTable } from "@cogore/schema";
import { afterEach, expect, test } from "vitest";
import fixture from "../../../../packages/board/src/model/queue-v2.fixture.json";
import { readContent, readPrerequisites } from "./content";

const scratch: string[] = [];
const queueRoleIds = new Set<string>(
  LAB_ONLY_PARTS.filter(([, scope]) => scope === "workQueueV2").map(([id]) => id),
);
afterEach(() => {
  for (const path of scratch.splice(0)) rmSync(path, { recursive: true, force: true });
});
const sha = (raw: string) => createHash("sha256").update(raw).digest("hex");
function setup() {
  const directory = mkdtempSync(resolve(tmpdir(), "cogore-checked-pack-"));
  scratch.push(directory);
  mkdirSync(resolve(directory, "test"));
  const basePrice: PriceTable = JSON.parse(
    readFileSync(resolve("packages/content/prices/2026-10.json"), "utf8"),
  );
  const price = structuredClone(basePrice);
  const priceVersion = fixture.challenge.stages[0]?.level.priceTable;
  if (!priceVersion) throw new Error("Fixture price version is missing.");
  price.version = priceVersion;
  const prices: CorePack["prices"] = { [basePrice.version]: basePrice, [price.version]: price };
  const core = {
    schema: 1,
    contentVersion: "test",
    simVersion: "1.1.0",
    catalog: {
      version: "1",
      parts: Object.fromEntries(
        readdirSync("packages/content/catalog/parts")
          .map((file) => {
            const part = JSON.parse(
              readFileSync(resolve("packages/content/catalog/parts", file), "utf8"),
            );
            return [part.id, part];
          })
          .filter(([id]) => !queueRoleIds.has(id)),
      ),
    },
    workQueueV2Catalog: structuredClone(fixture.catalog),
    protocols: JSON.parse(readFileSync(resolve("packages/content/catalog/protocols.json"), "utf8")),
    network: JSON.parse(readFileSync(resolve("packages/content/catalog/network.json"), "utf8")),
    prices,
    levels: {},
    dailyReserve: {},
    concepts: {},
    comparisons: {},
    duelPool: [],
    challenges: {
      "work-queue": {
        spec: structuredClone(fixture.challenge),
        stages: Object.fromEntries(
          fixture.challenge.stages.map((stage) => [
            stage.id,
            {
              spec: structuredClone(stage.level),
              par: { costUsdMonth: 32, p99Ms: 1, parts: 9 },
              boards: {},
            },
          ]),
        ),
      },
    },
  };
  const locale = (name: string) => ({
    schema: 1,
    contentVersion: "test",
    locale: name,
    levels: {},
    dailyReserve: {},
    challenges: {},
    concepts: {},
    comparisons: {},
  });
  const manifest = {
    schema: 1,
    contentVersion: "test",
    simVersion: "1.1.0",
    core: { path: "", bytes: 0, sha256: "" },
    locales: { en: { path: "", bytes: 0, sha256: "" }, fr: { path: "", bytes: 0, sha256: "" } },
  };
  const asset = (name: string, value: unknown) => {
    const raw = JSON.stringify(value);
    writeFileSync(resolve(directory, "test", name), raw);
    return { path: `test/${name}`, bytes: Buffer.byteLength(raw), sha256: sha(raw) };
  };
  const save = () => writeFileSync(resolve(directory, "manifest.json"), JSON.stringify(manifest));
  const saveCore = () => {
    manifest.core = asset("core.json", core);
    save();
  };
  manifest.locales.en = asset("en.json", locale("en"));
  manifest.locales.fr = asset("fr.json", locale("fr"));
  saveCore();
  return { directory, core, manifest, asset, save, saveCore, locale };
}

test("build reads exact checked core and both locale identities", () => {
  const f = setup();
  const result = readContent("fr", f.directory);
  expect(result.core.contentVersion).toBe("test");
  expect(result.text.locale).toBe("en");
  expect(result.local.locale).toBe("fr");
  expect(result.core.catalog.version).toBe("1");
  expect(Object.keys(result.core.catalog.parts).some((id) => queueRoleIds.has(id))).toBe(false);
  expect(result.core.workQueueV2Catalog?.version).toBe(fixture.catalog.version);
});

test("build rejects changed bytes, size, descriptor paths and schema fields", () => {
  for (const kind of ["hash", "size", "path", "schema"]) {
    const f = setup();
    if (kind === "hash") f.manifest.core.sha256 = "0".repeat(64);
    if (kind === "size") f.manifest.core.bytes++;
    if (kind === "path") f.manifest.core.path = "../core.json";
    if (kind === "schema") f.manifest.schema = 2;
    f.save();
    expect(() => readContent("en", f.directory)).toThrow();
  }
  const f = setup();
  writeFileSync(resolve(f.directory, "test/core.json"), "{}");
  expect(() => readContent("en", f.directory)).toThrow(/size/u);
});

test("build rejects hash-valid mixed core and locale versions", () => {
  const f = setup();
  f.core.contentVersion = "other";
  f.saveCore();
  expect(() => readContent("en", f.directory)).toThrow(/versions/u);
  const g = setup();
  g.core.simVersion = "other";
  g.saveCore();
  expect(() => readContent("en", g.directory)).toThrow(/versions/u);
  const h = setup();
  h.manifest.locales.fr = h.manifest.locales.en;
  h.save();
  expect(() => readContent("fr", h.directory)).toThrow(/locale identity/u);
});

test("build uses real catalog and price identity before queue props are made", () => {
  for (const kind of ["catalog", "price", "stage", "sim"]) {
    const f = setup();
    const first = f.core.challenges["work-queue"].spec.stages[0];
    const built = f.core.challenges["work-queue"].stages.s1;
    if (!first || !built) throw new Error("Fixture stage is missing.");
    if (kind === "catalog") f.core.workQueueV2Catalog.version = "different";
    if (kind === "price") {
      const prices = f.core.prices[first.level.priceTable];
      if (!prices) throw new Error("Fixture prices are missing.");
      prices.version = "different";
    }
    if (kind === "stage") built.spec.given.catalogVersion = "different";
    if (kind === "sim") first.level.simVersion = "different";
    f.saveCore();
    expect(() => readContent("en", f.directory)).toThrow(/Queue resources|catalog identity/u);
  }
});

test("hash-valid mixed packs retain the base catalog and select only the V2 extension", () => {
  const f = prerequisitePack();
  const result = readContent("en", f.directory);
  expect(result.core.levels["queue-02"]?.spec.given.catalogVersion).toBe("1");
  expect(result.core.catalog.parts["queue.work"]?.id).toBe("queue.work");
  expect(result.core.catalog.parts["queue.inbox"]).toBeUndefined();
  expect(result.core.workQueueV2Catalog?.parts["queue.inbox"]?.id).toBe("queue.inbox");
});

test("mixed packs check the ordinary level's price identity without a V2 fallback", () => {
  for (const kind of ["missing", "version", "given"]) {
    const f = prerequisitePack();
    if (kind === "missing") delete f.core.prices["2026-10"];
    if (kind === "version") {
      const prices = f.core.prices["2026-10"];
      if (!prices) throw new Error("Fixture prices are missing.");
      prices.version = "other";
    }
    if (kind === "given") {
      const spec = JSON.parse(readFileSync("packages/content/levels/queue/queue-02.json", "utf8"));
      spec.given.priceTable = f.core.workQueueV2Catalog.version;
      Object.assign(f.core.levels, {
        "queue-02": { spec, par: { costUsdMonth: 1, p99Ms: 1, parts: 1 }, boards: {} },
      });
    }
    f.saveCore();
    expect(() => readContent("en", f.directory)).toThrow(/Queue resources/u);
  }
});

test("an extension without a trusted V2 level is rejected", () => {
  const f = setup();
  f.manifest.core = f.asset("core.json", { ...f.core, challenges: {} });
  f.save();
  expect(() => readContent("en", f.directory)).toThrow(/no matching trusted level/u);
});

test("hash-valid missing or mixed extension roles fail before challenge props", () => {
  for (const role of Object.keys(fixture.catalog.parts)) {
    const f = setup();
    const parts = Object.fromEntries(
      Object.entries(f.core.workQueueV2Catalog.parts).filter(([id]) => id !== role),
    );
    f.manifest.core = f.asset("core.json", {
      ...f.core,
      workQueueV2Catalog: { ...f.core.workQueueV2Catalog, parts },
    });
    f.save();
    expect(() => readContent("en", f.directory)).toThrow(/six role/u);
  }
  const missing = setup();
  const { workQueueV2Catalog: _extension, ...core } = missing.core;
  missing.manifest.core = missing.asset("core.json", core);
  missing.save();
  expect(() => readContent("en", missing.directory)).toThrow(/catalog is missing/u);
  const mixed = setup();
  Object.assign(mixed.core.catalog.parts, mixed.core.workQueueV2Catalog.parts);
  mixed.saveCore();
  expect(() => readContent("en", mixed.directory)).toThrow(/base catalog/u);
});

test("ordinary source cannot select a V2 catalog through its given board", () => {
  const f = prerequisitePack();
  const spec = JSON.parse(readFileSync("packages/content/levels/queue/queue-02.json", "utf8"));
  spec.given.catalogVersion = f.core.workQueueV2Catalog.version;
  Object.assign(f.core.levels, {
    "queue-02": { spec, par: { costUsdMonth: 1, p99Ms: 1, parts: 1 }, boards: {} },
  });
  f.saveCore();
  expect(() => readContent("en", f.directory)).toThrow(/catalog identity/u);
});

test("old V1 packs omit the extension and retain their own catalog and prices", () => {
  const f = setup();
  const spec = JSON.parse(
    readFileSync(
      "packages/sim/history/work-queue-v1/16d5181674c966b1ff2d99afa2f28bfceee763db3a067320d85b62ee43c2accb/packs/dev-65686d5fddbb2595/core.json",
      "utf8",
    ),
  ).challenges["work-queue"].spec;
  const price = JSON.parse(readFileSync("packages/content/prices/2026-10.json", "utf8"));
  const { workQueueV2Catalog: _extension, ...base } = f.core;
  const core = {
    ...base,
    prices: { [price.version]: price },
    challenges: {
      "work-queue": {
        spec,
        stages: Object.fromEntries(
          spec.stages.map((stage: { id: string; level: unknown }) => [
            stage.id,
            { spec: stage.level, par: { costUsdMonth: 1, p99Ms: 1, parts: 1 }, boards: {} },
          ]),
        ),
      },
    },
  };
  f.manifest.core = f.asset("core.json", core);
  f.save();
  const result = readContent("en", f.directory);
  expect(result.core.workQueueV2Catalog).toBeUndefined();
  expect(result.core.catalog.version).toBe("1");
  expect(result.core.prices[price.version]?.version).toBe(price.version);
});

test("V2 prices cannot fall back to another table or a different given-board identity", () => {
  for (const kind of ["missing", "given", "level"]) {
    const f = setup();
    const first = f.core.challenges["work-queue"].spec.stages[0];
    if (!first) throw new Error("Fixture stage is missing.");
    if (kind === "missing") delete f.core.prices[first.level.priceTable];
    if (kind === "given") first.level.given.priceTable = "2026-10";
    if (kind === "level") first.level.priceTable = "2026-10";
    f.saveCore();
    expect(() => readContent("en", f.directory)).toThrow(/Queue resources/u);
  }
});

test("build rejects closed-shape violations and asset symlink escapes", () => {
  const f = setup();
  const malformed = { ...f.core, extra: true };
  f.manifest.core = f.asset("core.json", malformed);
  f.save();
  expect(() => readContent("en", f.directory)).toThrow();
  const g = setup();
  const outside = mkdtempSync(resolve(tmpdir(), "cogore-other-pack-"));
  scratch.push(outside);
  const file = resolve(g.directory, "test/core.json");
  writeFileSync(resolve(outside, "core.json"), readFileSync(file));
  rmSync(file);
  symlinkSync(resolve(outside, "core.json"), file);
  expect(() => readContent("en", g.directory)).toThrow(/path/u);
});

function prerequisitePack() {
  const f = setup();
  const spec = JSON.parse(readFileSync("packages/content/levels/queue/queue-02.json", "utf8"));
  const words = JSON.parse(
    readFileSync("packages/content/text/en/levels/queue/queue-02.json", "utf8"),
  );
  Object.assign(f.core.levels, {
    "queue-02": { spec, par: { costUsdMonth: 1, p99Ms: 1, parts: 1 }, boards: {} },
  });
  f.manifest.locales.en = f.asset("en.json", {
    ...f.locale("en"),
    levels: { "queue-02": words },
  });
  f.saveCore();
  return { ...f, words };
}

test("declared missing prerequisites use only checked navigation from the second pack", () => {
  const f = setup();
  const extra = prerequisitePack();
  const current = readContent("en", f.directory);
  const before = JSON.stringify(current);
  expect(readPrerequisites(["queue-02"], current, extra.directory)).toEqual([
    { id: "queue-02", title: extra.words.title, href: "/play/queue-02" },
  ]);
  expect(JSON.stringify(current)).toBe(before);
  expect(Object.keys(current.core.levels)).toEqual([]);
  expect(readPrerequisites([], current, "/missing-unused-pack")).toEqual([]);
  const primary = readContent("en", extra.directory);
  expect(readPrerequisites(["queue-02"], primary, "/missing-unused-pack")[0]?.title).toBe(
    extra.words.title,
  );
});

test("prerequisite fallback rejects missing records and changed checked assets", () => {
  const current = readContent("en", setup().directory);
  expect(() => readPrerequisites(["queue-02"], current, "")).toThrow(/missing/u);
  const missing = setup();
  expect(() => readPrerequisites(["queue-02"], current, missing.directory)).toThrow(/missing/u);
  const changed = prerequisitePack();
  changed.manifest.core.sha256 = "0".repeat(64);
  changed.save();
  expect(() => readPrerequisites(["queue-02"], current, changed.directory)).toThrow(/hash/u);
});

test("a challenge with Path stages reads: the stages take catalog and prices from their Path packs", () => {
  const f = setup();
  const frame = JSON.parse(
    readFileSync("crates/cli/src/path_pack/fixtures/frame/level.json", "utf8"),
  );
  const spec = structuredClone(frame.spec);
  spec.id = "path-challenge-s1";
  spec.given.catalogVersion = "1-2026-10-path-1";
  spec.given.priceTable = "2026-10-path-1";
  spec.priceTable = "2026-10-path-1";
  const queue = f.core.challenges["work-queue"];
  Object.assign(f.core.challenges, {
    "path-challenge": {
      spec: {
        ...structuredClone(queue.spec),
        id: "path-challenge",
        stages: [{ id: "s1", level: spec, carryBoard: false }],
      },
      stages: { s1: { spec, par: frame.par, boards: {} } },
    },
  });
  f.saveCore();
  const result = readContent("en", f.directory);
  expect(result.core.challenges["path-challenge"]?.stages.s1?.spec.lab?.kind).toBe("path");
  // A queue stage with the same foreign catalog still fails.
  const first = f.core.challenges["work-queue"].stages.s1;
  if (!first) throw new Error("Fixture stage is missing.");
  first.spec.given.catalogVersion = "1-2026-10-path-1";
  f.saveCore();
  expect(() => readContent("en", f.directory)).toThrow(/Queue resources|catalog identity/u);
});
