import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { partName } from "@cogore/board";
import { afterEach, expect, test } from "vitest";
import {
  challengeImageInputs,
  challengePartLabels,
  PATH_PART_NAMES,
  pathPartName,
  readPathStageCatalogs,
} from "../../../../tools/challenge-seo-images.mjs";

const scratch: string[] = [];
afterEach(() => {
  for (const path of scratch.splice(0)) rmSync(path, { recursive: true, force: true });
});
const sha = (raw: string) => createHash("sha256").update(raw).digest("hex");
const json = (file: string) => JSON.parse(readFileSync(file, "utf8"));

/** One checked Path pack in a content folder, as the development build publishes it. */
function pathPack(stageId: string) {
  const root = mkdtempSync(resolve(tmpdir(), "cogore-path-images-"));
  scratch.push(root);
  const folder = resolve(root, "path/dev-path-test");
  mkdirSync(folder, { recursive: true });
  const asset = (name: string, value: unknown) => {
    const raw = JSON.stringify(value);
    writeFileSync(resolve(folder, name), raw);
    return { path: name, bytes: Buffer.byteLength(raw), sha256: sha(raw) };
  };
  const fixture = "crates/cli/src/path_pack/fixtures/frame";
  const extension = json(`${fixture}/extension.json`);
  const map = json(`${fixture}/map.json`);
  const base = {
    version: "1",
    parts: { "client.web": json("packages/content/catalog/parts/client.web.json") },
  };
  const core = asset("core.json", { catalog: base, levels: { [stageId]: {} } });
  const resources = asset("path.json", {
    partsExtension: asset("extension.json", extension),
    partMap: asset("map.json", map),
  });
  const manifest = asset("manifest.json", { core, path: resources, locales: {} });
  writeFileSync(
    resolve(root, "path-builds.json"),
    JSON.stringify({
      schema: 1,
      packs: [{ ...manifest, path: "path/dev-path-test/manifest.json" }],
    }),
  );
  return { root, folder, extension, map };
}

function challenge(stageId: string, catalogVersion: string) {
  return {
    spec: {
      id: "path-challenge",
      stages: [
        {
          id: "s1",
          level: {
            id: stageId,
            lab: { kind: "path" },
            given: { catalogVersion, parts: [], connections: [], zones: [] },
          },
        },
      ],
    },
    stages: {},
  };
}

test("a Path first stage draws with the catalog of its own Path pack", async () => {
  const pack = pathPack("path-challenge-s1");
  const catalogs = (await readPathStageCatalogs(pack.root, ["path-challenge-s1"])) as Record<
    string,
    { version: string; parts: Record<string, unknown> }
  >;
  const catalog = catalogs["path-challenge-s1"];
  expect(catalog?.version).toBe(pack.map.partCatalog.version);
  expect(Object.keys(catalog?.parts ?? {}).sort()).toEqual(
    ["client.web", ...Object.keys(pack.extension.parts)].sort(),
  );
  const core = {
    catalog: { version: "1", parts: {} },
    challenges: { "path-challenge": challenge("path-challenge-s1", catalog?.version ?? "") },
  };
  const texts = {
    en: { challenges: { "path-challenge": { title: "Path challenge", focus: "Focus" } } },
  };
  const metadata = {
    locales: { en: { catalog: { title: "Challenges" }, challenges: { "path-challenge": {} } } },
  };
  const scope = { mode: "development" };
  const inputs = challengeImageInputs(core, texts, metadata, { en: {} }, scope, catalogs);
  const cards = inputs.cards as Record<string, { catalog: unknown }>;
  expect(cards["challenge-en-path-challenge"]?.catalog).toBe(catalog);
  // Without its Path pack the preview has no catalog for the stage.
  expect(() => challengeImageInputs(core, texts, metadata, { en: {} }, scope)).toThrow(
    /catalog does not match/u,
  );
  // A changed Path asset is rejected.
  writeFileSync(resolve(pack.folder, "extension.json"), "{}");
  await expect(readPathStageCatalogs(pack.root, ["path-challenge-s1"])).rejects.toThrow(
    /descriptor/u,
  );
  expect(await readPathStageCatalogs(pack.root, [])).toEqual({});
});

test("Path part and zone names on page images are the names of the web board", () => {
  const types = new Set<string>(Object.keys(PATH_PART_NAMES));
  const content = resolve(import.meta.dirname, "../../../../packages/content");
  const extensions = [
    resolve(content, "catalog/path/extension.json"),
    ...readdirSync(resolve(content, "path"), { withFileTypes: true })
      .filter((entry) => entry.isDirectory())
      .map((entry) => resolve(content, "path", entry.name, "extension.json")),
  ];
  for (const file of extensions) {
    let parts: Record<string, unknown>;
    try {
      parts = json(file).parts;
    } catch {
      continue;
    }
    for (const type of Object.keys(parts)) types.add(type);
  }
  expect(types.has("hw.gpu.h100")).toBe(true);
  for (const type of types) expect(pathPartName(type), type).toBe(partName(type));
});

test("a Path stage names each part and zone type; other stages keep their labels", () => {
  const given = {
    parts: [
      { id: "a", type: "hw.gpu.h100" },
      { id: "b", type: "hw.gpu.h100" },
      { id: "c", type: "net.ib.ndr" },
    ],
    zones: [{ id: "z", type: "zone.datacenter" }],
  };
  expect(challengePartLabels({ lab: { kind: "path" }, given })).toEqual({
    "hw.gpu.h100": "GPU (H100)",
    "net.ib.ndr": "InfiniBand switch",
    "zone.datacenter": "Data center",
  });
  // A normal stage sends no labels, so its page image input stays the same.
  expect(challengePartLabels({ given })).toBeUndefined();
});
