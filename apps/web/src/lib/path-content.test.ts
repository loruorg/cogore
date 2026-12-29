import { createHash } from "node:crypto";
import {
  cpSync,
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
import type { CorePack, PackAsset } from "@cogore/schema";
import { afterEach, expect, test } from "vitest";
import { publishedPrerequisites } from "./challenge-seo-build";
import { readPrerequisites } from "./content";
import {
  pathBurnInId,
  pathLevelTitle,
  readChallengePathStages,
  readPathContent,
} from "./path-content";

const scratch: string[] = [];
afterEach(() => {
  for (const p of scratch.splice(0)) rmSync(p, { recursive: true, force: true });
});
const sha = (raw: Buffer | string) => createHash("sha256").update(raw).digest("hex");
function json(path: string) {
  return JSON.parse(readFileSync(path, "utf8"));
}
/** These tracked native fixtures supply real level, mapping and physics data.
 * Small module records test file authority only; they do not prove a WASM run.
 */
function setup(version = "test.path.1") {
  const directory = mkdtempSync(resolve(tmpdir(), "cogore-path-pages-"));
  scratch.push(directory);
  const folder = resolve(directory, "path", version);
  mkdirSync(folder, { recursive: true });
  const fixture = "crates/cli/src/path_pack/fixtures/frame";
  const level = json(`${fixture}/level.json`);
  level.spec.limits.allowedParts = [];
  const extension = json(`${fixture}/extension.json`);
  const map = json(`${fixture}/map.json`);
  const physics = json(`${fixture}/physics.json`);
  const policies = json(`${fixture}/policies.json`);
  const base = {
    version: "1",
    parts: Object.fromEntries(
      readdirSync("packages/content/catalog/parts").map((file) => {
        const p = json(`packages/content/catalog/parts/${file}`);
        return [p.id, p];
      }),
    ),
  };
  const price = json("packages/content/prices/2026-10.json");
  const prices: CorePack["prices"] = { [price.version]: price };
  const core = {
    schema: 1,
    contentVersion: version,
    simVersion: "1.1.0",
    catalog: base,
    protocols: json("packages/content/catalog/protocols.json"),
    network: json("packages/content/catalog/network.json"),
    prices,
    levels: { "private-path": level },
    challenges: {},
    concepts: {},
    comparisons: {},
    dailyReserve: {},
    duelPool: [],
  };
  const english = {
    schema: 1,
    contentVersion: version,
    locale: "en",
    levels: { "private-path": json("packages/content/text/en/levels/signal/signal-01.json") },
    challenges: {},
    concepts: {},
    comparisons: {},
    dailyReserve: {},
  };
  const rawAsset = (name: string, raw: Buffer | string): PackAsset => {
    writeFileSync(resolve(folder, name), raw);
    return { path: name, sha256: sha(raw), bytes: Buffer.byteLength(raw) };
  };
  const asset = (name: string, value: unknown) => rawAsset(name, JSON.stringify(value));
  const modules = {
    coreJs: rawAsset("core.js", "export const core = true;"),
    coreWasm: rawAsset("core.wasm", Buffer.from([0, 97, 115, 109, 1, 0, 0, 0])),
    labsJs: rawAsset("labs.js", "export const labs = true;"),
    labsWasm: rawAsset("labs.wasm", Buffer.from([0, 97, 115, 109, 1, 0, 0, 0])),
  } as {
    coreJs: PackAsset;
    coreWasm: PackAsset;
    labsJs: PackAsset;
    labsWasm: PackAsset;
    grade?: { js: PackAsset; wasm: PackAsset };
  };
  const resources = {
    schema: 1,
    capability: "path-v1",
    contentVersion: version,
    simVersion: "1.1.0",
    catalogVersion: map.partCatalog.version,
    core: asset("core.json", core),
    physics: asset("physics.json", physics),
    partsExtension: asset("extension.json", extension),
    partMap: asset("map.json", map),
    boardPolicies: asset("policies.json", policies),
    modules,
  };
  const manifest = {
    schema: 1,
    contentVersion: version,
    simVersion: "1.1.0",
    core: resources.core,
    locales: { en: asset("en.json", english) },
    path: asset("path.json", resources),
  };
  const publish = () => {
    manifest.core = resources.core;
    manifest.path = asset("path.json", resources);
    const pin = asset("manifest.json", manifest);
    writeFileSync(
      resolve(folder, "path-deployment.json"),
      JSON.stringify({ schema: 1, manifest: pin, modules }),
    );
    writeFileSync(
      resolve(directory, "path-builds.json"),
      JSON.stringify({ schema: 1, packs: [{ ...pin, path: `path/${version}/manifest.json` }] }),
    );
  };
  const save = () => {
    resources.core = asset("core.json", core);
    resources.physics = asset("physics.json", physics);
    resources.partsExtension = asset("extension.json", extension);
    resources.partMap = asset("map.json", map);
    resources.boardPolicies = asset("policies.json", policies);
    manifest.locales.en = asset("en.json", english);
    publish();
  };
  save();
  const ordinary = structuredClone({ ...core, levels: {} }) as CorePack;
  return {
    directory,
    folder,
    core,
    ordinary,
    english,
    level,
    extension,
    map,
    physics,
    policies,
    resources,
    modules,
    manifest,
    asset,
    rawAsset,
    publish,
    save,
  };
}
test("missing optional index keeps ordinary content untouched", () => {
  const f = setup();
  rmSync(resolve(f.directory, "path-builds.json"));
  const before = structuredClone(f.ordinary);
  expect(readPathContent(f.ordinary, f.directory)).toEqual([]);
  expect(f.ordinary).toEqual(before);
});
test("checked Path assets make UI rows with a separate merged catalog and sealed mirrors", () => {
  const f = setup();
  const before = structuredClone(f.ordinary);
  const rows = readPathContent(f.ordinary, f.directory);
  expect(rows).toHaveLength(1);
  expect(rows[0]?.level.spec.id).toBe("private-path");
  expect(rows[0]?.catalog.map((p) => p.id)).toEqual(["part.endpoint"]);
  expect(rows[0]?.pathPolicy).toEqual({
    baseline: f.policies["private-path"].baseline,
    controlMirrors: f.policies["private-path"].controlMirrors,
  });
  expect(f.ordinary).toEqual(before);
  expect(f.ordinary.catalog.parts["part.endpoint"]).toBeUndefined();
});
test("optional grade descriptors and both exact grade files are checked", () => {
  const f = setup();
  f.modules.grade = {
    js: f.rawAsset("grade.js", "export const grade = true;"),
    wasm: f.rawAsset("grade.wasm", Buffer.from([0, 97, 115, 109, 1, 0, 0, 0])),
  };
  f.save();
  expect(readPathContent(f.ordinary, f.directory)).toHaveLength(1);
  writeFileSync(resolve(f.folder, "grade.wasm"), Buffer.from([0, 97, 115, 109, 1, 0, 0, 1]));
  expect(() => readPathContent(f.ordinary, f.directory)).toThrow(/hash/u);
});
test("every sealed asset rejects changed bytes", () => {
  for (const name of [
    "core.json",
    "en.json",
    "path.json",
    "physics.json",
    "extension.json",
    "map.json",
    "policies.json",
    "core.js",
    "core.wasm",
    "labs.js",
    "labs.wasm",
  ]) {
    const f = setup();
    const file = resolve(f.folder, name);
    const bytes = readFileSync(file);
    bytes[bytes.length - 1] = (bytes[bytes.length - 1] ?? 0) ^ 1;
    writeFileSync(file, bytes);
    expect(() => readPathContent(f.ordinary, f.directory), name).toThrow();
  }
});
test("index and asset descriptors reject size, traversal and outside symlink inputs", () => {
  for (const kind of ["index-size", "descriptor-size", "traversal", "symlink"]) {
    const f = setup();
    if (kind === "index-size")
      writeFileSync(resolve(f.directory, "path-builds.json"), " ".repeat(65537));
    if (kind === "descriptor-size") {
      const idx = json(resolve(f.directory, "path-builds.json"));
      idx.packs[0].bytes = 65537;
      writeFileSync(resolve(f.directory, "path-builds.json"), JSON.stringify(idx));
    }
    if (kind === "traversal") {
      const idx = json(resolve(f.directory, "path-builds.json"));
      idx.packs[0].path = "../manifest.json";
      writeFileSync(resolve(f.directory, "path-builds.json"), JSON.stringify(idx));
    }
    if (kind === "symlink") {
      const outside = resolve(f.directory, "outside.json");
      writeFileSync(outside, readFileSync(resolve(f.folder, "core.json")));
      rmSync(resolve(f.folder, "core.json"));
      symlinkSync(outside, resolve(f.folder, "core.json"));
    }
    expect(() => readPathContent(f.ordinary, f.directory), kind).toThrow();
  }
});
test("index duplicate raw fields and duplicate pack entries reject", () => {
  const f = setup();
  const text = readFileSync(resolve(f.directory, "path-builds.json"), "utf8");
  writeFileSync(
    resolve(f.directory, "path-builds.json"),
    text.replace('"schema":1', '"schema":1,"schem\\u0061":1'),
  );
  expect(() => readPathContent(f.ordinary, f.directory)).toThrow();
  f.save();
  const idx = json(resolve(f.directory, "path-builds.json"));
  idx.packs.push(idx.packs[0]);
  writeFileSync(resolve(f.directory, "path-builds.json"), JSON.stringify(idx));
  expect(() => readPathContent(f.ordinary, f.directory)).toThrow(/repeated/u);
});
test("resigned identity mismatches reject at each resource boundary", () => {
  for (const kind of [
    "core",
    "locale",
    "sim",
    "map",
    "source",
    "price",
    "board",
    "baseline",
    "mirror",
    "non-path",
  ]) {
    const f = setup();
    if (kind === "core") f.core.contentVersion = "other";
    if (kind === "locale") f.english.contentVersion = "other";
    if (kind === "sim") f.resources.simVersion = "other";
    if (kind === "map") f.map.partCatalog.version = "other";
    if (kind === "source") f.level.spec.lab.source.physics.sha256 = "a".repeat(64);
    if (kind === "price") {
      const price = f.core.prices["2026-10"];
      if (!price) throw new Error("Missing fixture price.");
      price.version = "other";
    }
    if (kind === "board") f.level.spec.given.catalogVersion = "other";
    if (kind === "baseline") f.policies["private-path"].baseline.parts[0].x++;
    if (kind === "mirror") f.policies["private-path"].controlMirrors[0].controlId = "missing";
    if (kind === "non-path") f.level.spec.lab = null;
    f.save();
    expect(() => readPathContent(f.ordinary, f.directory), kind).toThrow();
  }
});
test("deployment pins cannot replace the manifest or one module descriptor", () => {
  for (const kind of ["manifest", "module", "null-grade", "unknown"]) {
    const f = setup();
    const deployment = json(resolve(f.folder, "path-deployment.json"));
    if (kind === "manifest") deployment.manifest.sha256 = "a".repeat(64);
    if (kind === "module") deployment.modules.labsWasm.sha256 = "a".repeat(64);
    if (kind === "null-grade") deployment.modules.grade = null;
    if (kind === "unknown") deployment.source = {};
    writeFileSync(resolve(f.folder, "path-deployment.json"), JSON.stringify(deployment));
    expect(() => readPathContent(f.ordinary, f.directory), kind).toThrow();
  }
});
test("duplicate IDs with ordinary content and between Path packs reject", () => {
  const f = setup();
  f.ordinary.levels["private-path"] = structuredClone(f.level);
  expect(() => readPathContent(f.ordinary, f.directory)).toThrow(/repeated/u);
  const a = setup();
  const b = setup("other.1");
  cpSync(b.folder, resolve(a.directory, "path/other.1"), { recursive: true });
  const first = json(resolve(a.directory, "path-builds.json"));
  first.packs.push(json(resolve(b.directory, "path-builds.json")).packs[0]);
  writeFileSync(resolve(a.directory, "path-builds.json"), JSON.stringify(first));
  expect(() => readPathContent(a.ordinary, a.directory)).toThrow(/repeated/u);
});
test("a base collision, missing mapped part and duplicate map row reject", () => {
  for (const kind of ["collision", "missing", "duplicate"]) {
    const f = setup();
    if (kind === "collision")
      f.core.catalog.parts["part.endpoint"] = f.extension.parts["part.endpoint"];
    if (kind === "missing") f.map.parts[0].partType = "missing";
    if (kind === "duplicate") f.map.parts.push(f.map.parts[0]);
    f.save();
    expect(() => readPathContent(f.ordinary, f.directory), kind).toThrow();
  }
});

test("sealed core JSON rejects repeated escaped level keys and excessive nesting", () => {
  for (const kind of ["duplicate", "depth"]) {
    const f = setup();
    const raw = JSON.stringify(f.core);
    const changed =
      kind === "duplicate"
        ? raw.replace('"levels":{', `"levels":{"private-\\u0070ath":${JSON.stringify(f.level)},`)
        : raw.replace('"concepts":{}', `"concepts":{"nested":${"[".repeat(65)}0${"]".repeat(65)}}`);
    expect(changed).not.toBe(raw);
    f.resources.core = f.rawAsset("core.json", changed);
    f.publish();
    expect(() => readPathContent(f.ordinary, f.directory), kind).toThrow(
      kind === "duplicate" ? /Repeated JSON field/u : /depth/u,
    );
  }
});
test("closed index fields and raw fractional byte counts reject", () => {
  for (const kind of ["unknown", "fraction", "null"]) {
    const f = setup();
    const index = resolve(f.directory, "path-builds.json");
    const raw = readFileSync(index, "utf8");
    const changed =
      kind === "unknown"
        ? raw.replace('{"schema":', '{"source":{},"schema":')
        : kind === "fraction"
          ? raw.replace(/"bytes":\d+/u, '"bytes":1.0000000000000001')
          : raw.replace('"packs":[', '"packs":null,"unused":[');
    expect(changed).not.toBe(raw);
    writeFileSync(index, changed);
    expect(() => readPathContent(f.ordinary, f.directory), kind).toThrow();
  }
});
test("missing English locale and prototype-like map IDs reject", () => {
  const f = setup();
  f.manifest.locales = {} as typeof f.manifest.locales;
  f.publish();
  expect(() => readPathContent(f.ordinary, f.directory)).toThrow(/English/u);
  const g = setup();
  g.map.parts[0].partType = "constructor";
  g.save();
  expect(() => readPathContent(g.ordinary, g.directory)).toThrow(/Map part identity/u);
});

test("the static reader accepts more than 64 distinct per-level packs", () => {
  const first = setup("test.path.0");
  const packs: PackAsset[] = [];
  for (let n = 0; n < 65; n++) {
    const f = n === 0 ? first : setup(`test.path.${n}`);
    const id = `private-path-${n}`;
    f.level.spec.id = id;
    f.core.levels = { [id]: f.level } as typeof f.core.levels;
    f.policies[id] = f.policies["private-path"];
    delete f.policies["private-path"];
    f.english.levels = { [id]: f.english.levels["private-path"] } as typeof f.english.levels;
    f.save();
    if (n !== 0)
      cpSync(f.folder, resolve(first.directory, `path/test.path.${n}`), { recursive: true });
    packs.push(json(resolve(f.directory, "path-builds.json")).packs[0]);
  }
  writeFileSync(resolve(first.directory, "path-builds.json"), JSON.stringify({ schema: 1, packs }));
  const rows = readPathContent(first.ordinary, first.directory);
  expect(rows).toHaveLength(65);
  expect(new Set(rows.map((row) => row.level.spec.id)).size).toBe(65);
}, 30_000);

test("a Path level prerequisite takes its title from its Path pack in both page modes", () => {
  const f = setup();
  const english = f.english.levels["private-path"].title as string;
  expect(pathLevelTitle(f.ordinary, "private-path", "en", f.directory)).toBe(english);
  // A locale that the Path pack does not have falls back to English.
  expect(pathLevelTitle(f.ordinary, "private-path", "fr", f.directory)).toBe(english);
  expect(pathLevelTitle(f.ordinary, "absent", "en", f.directory)).toBeNull();
  expect(pathLevelTitle(f.ordinary, "private-path", "en", resolve(f.directory, "none"))).toBeNull();
  // Published pages: the title in the page locale when the Path pack has it.
  const french = structuredClone(f.english);
  french.locale = "fr";
  french.levels["private-path"].title = "Titre du niveau";
  Object.assign(f.manifest.locales, { fr: f.asset("fr.json", french) });
  f.publish();
  expect(
    publishedPrerequisites(["private-path"], { levels: {} }, f.ordinary, "fr", f.directory),
  ).toEqual([{ id: "private-path", title: "Titre du niveau", href: "/play/private-path" }]);
  expect(() =>
    publishedPrerequisites(["absent"], { levels: {} }, f.ordinary, "fr", f.directory),
  ).toThrow(/prerequisite title is missing/u);
  // Development pages (English): the content reader uses the same Path pack title.
  const before = process.env.COGORE_CONTENT_PACKS_DIR;
  process.env.COGORE_CONTENT_PACKS_DIR = f.directory;
  try {
    const current = { core: f.ordinary, text: { levels: {} } } as unknown as Parameters<
      typeof readPrerequisites
    >[1];
    expect(readPrerequisites(["private-path"], current, "")).toEqual([
      { id: "private-path", title: english, href: "/play/private-path" },
    ]);
    expect(() => readPrerequisites(["absent"], current, "")).toThrow(/missing/u);
  } finally {
    if (before === undefined) delete process.env.COGORE_CONTENT_PACKS_DIR;
    else process.env.COGORE_CONTENT_PACKS_DIR = before;
  }
});

/**
 * A challenge "pc" with one Path stage. Its stage pack and its burn-in pack (the stage with
 * the burn-in seed and events) are two levels of one checked pack here.
 */
function burnInSetup() {
  const f = setup();
  const stage = structuredClone(f.level);
  stage.spec.id = "pc-s1";
  const burnIn = {
    seed: "99",
    events: [{ kind: "cut", at: 30, connection: "edge", duration: null }],
  };
  const burned = structuredClone(stage);
  burned.spec = {
    ...burned.spec,
    id: "pc-burn-in",
    seed: burnIn.seed,
    events: [...stage.spec.events, ...burnIn.events],
  };
  const policy = f.policies["private-path"];
  (f.core as { levels: Record<string, unknown> }).levels = {
    "pc-s1": stage,
    "pc-burn-in": burned,
  };
  for (const key of Object.keys(f.policies)) delete f.policies[key];
  Object.assign(f.policies, { "pc-s1": policy, "pc-burn-in": policy });
  const words = f.english.levels["private-path"];
  (f.english as { levels: Record<string, unknown> }).levels = {
    "pc-s1": words,
    "pc-burn-in": words,
  };
  f.save();
  f.ordinary.challenges = {
    pc: {
      spec: {
        id: "pc",
        product: "",
        focus: "",
        prerequisites: [],
        stages: [{ id: "s1", level: stage.spec, carryBoard: false }],
        burnIn,
      },
      stages: { s1: stage },
    },
  } as unknown as CorePack["challenges"];
  return { f, stage, burned };
}

test("the burn-in after a final Path stage is a checked stage pack, not a level", () => {
  const { f } = burnInSetup();
  const challenge = f.ordinary.challenges.pc;
  if (!challenge) throw new Error("The test challenge is missing.");
  expect(pathBurnInId(challenge)).toBe("pc-burn-in");
  // Neither the stage nor its burn-in is a Path level page.
  expect(readPathContent(f.ordinary, f.directory)).toEqual([]);
  const stages = readChallengePathStages(f.ordinary, "pc", f.directory);
  expect(stages?.burnIn).toEqual({ levelId: "pc-burn-in" });
  expect(Object.keys(stages?.policies ?? {})).toEqual(["pc-s1"]);
});

test("a burn-in pack must hold the burn-in of its challenge", () => {
  const changed = burnInSetup();
  changed.burned.spec.seed = "100";
  changed.f.save();
  expect(() => readChallengePathStages(changed.f.ordinary, "pc", changed.f.directory)).toThrow(
    /burn-in pack differs/u,
  );
  const missing = burnInSetup();
  delete (missing.f.core.levels as Record<string, unknown>)["pc-burn-in"];
  delete missing.f.policies["pc-burn-in"];
  missing.f.save();
  expect(() => readChallengePathStages(missing.f.ordinary, "pc", missing.f.directory)).toThrow(
    /burn-in has no checked build/u,
  );
  // A challenge whose final stage is not a Path stage has no burn-in pack.
  const plain = structuredClone(missing.f.ordinary.challenges.pc);
  if (!plain) throw new Error("The test challenge is missing.");
  for (const row of plain.spec.stages) delete (row.level as { lab?: unknown }).lab;
  expect(pathBurnInId(plain)).toBeNull();
});
