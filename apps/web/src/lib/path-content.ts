import { createHash } from "node:crypto";
import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { dirname, resolve, sep } from "node:path";
import { validatePackVersions } from "@cogore/content";
import {
  type BoardSnapshot,
  BoardSnapshotSchema,
  type BuiltChallenge,
  type BuiltLevel,
  type Connection,
  ConnectionSchema,
  type CorePack,
  CorePackSchema,
  type LevelText,
  type LocalePack,
  LocalePackSchema,
  type PackAsset,
  PackAssetSchema,
  type PackManifest,
  PackManifestSchema,
  type PartCatalog,
  PartCatalogSchema,
  type PartSpec,
  type PriceTable,
  parseLabIntegerJson,
} from "@cogore/schema";
import * as v from "valibot";
import { burnInLevel } from "../features/challenges/stage-flow";
import { isLargeBoard, rackRailLayout, withLayout } from "../features/play/path-build";
import { assetBytes } from "./content";

const META_BYTES = 64 * 1024;
const RESOURCE_BYTES = 2 * 1024 * 1024;
const POLICY_BYTES = 8 * 1024 * 1024;
const CORE_BYTES = 32 * 1024 * 1024;
const VERSION = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/u;
/** Module paths with this prefix are relative to the content root (tools/path-resource-modules.mjs). */
const SHARED_MODULES = "path/modules/";
const ID = /^[a-z0-9]+(?:-[a-z0-9]+)*$/u;
const hash = v.pipe(v.string(), v.regex(/^[a-f0-9]{64}$/u));
const assetSchema = PackAssetSchema as v.GenericSchema<PackAsset>;
const boardSchema = BoardSnapshotSchema as v.GenericSchema<BoardSnapshot>;
const moduleSchema = v.strictObject({
  coreJs: assetSchema,
  coreWasm: assetSchema,
  labsJs: assetSchema,
  labsWasm: assetSchema,
  grade: v.exactOptional(v.strictObject({ js: assetSchema, wasm: assetSchema })),
});
const resourcesSchema = v.strictObject({
  schema: v.literal(1),
  capability: v.literal("path-v1"),
  contentVersion: v.string(),
  simVersion: v.string(),
  core: assetSchema,
  catalogVersion: v.string(),
  physics: assetSchema,
  partsExtension: assetSchema,
  partMap: assetSchema,
  boardPolicies: assetSchema,
  modules: moduleSchema,
});
const mirrorSchema = v.variant("kind", [
  v.strictObject({
    kind: v.literal("length"),
    controlId: v.string(),
    connectionIds: v.array(v.string()),
  }),
  v.strictObject({
    kind: v.literal("configuration"),
    controlId: v.string(),
    partIds: v.array(v.string()),
  }),
]);
const ids = (maximum: number) => v.pipe(v.array(v.string()), v.maxLength(maximum));
/**
 * Build choices (round C1, bounds of round D1). The UI reads them; the native grader
 * checks them again.
 */
const buildSchema = v.object({
  optionalParts: v.exactOptional(ids(256)),
  optionalConnections: v.exactOptional(ids(1024)),
  candidateConnections: v.exactOptional(
    v.pipe(
      v.array(
        v.object({
          connection: ConnectionSchema as v.GenericSchema<Connection>,
          segmentId: v.string(),
          length: v.string(),
        }),
      ),
      v.maxLength(1024),
    ),
  ),
  routes: v.exactOptional(
    v.pipe(v.array(v.object({ slot: v.string(), routeIds: ids(16) })), v.maxLength(512)),
  ),
  knobs: v.exactOptional(
    v.pipe(
      v.array(
        v.object({
          owner: v.string(),
          prop: v.string(),
          values: v.record(
            v.string(),
            v.object({
              routes: v.exactOptional(v.array(v.object({ slot: v.string(), routeId: v.string() }))),
              workload: v.exactOptional(v.unknown()),
              detectPs: v.exactOptional(v.string()),
              layout: v.exactOptional(v.string()),
              checkpointIntervalSteps: v.exactOptional(v.number()),
              checkpointMode: v.exactOptional(v.picklist(["sync", "async"])),
              writeBytesPerSecond: v.exactOptional(v.number()),
            }),
          ),
        }),
      ),
      v.maxLength(16),
    ),
  ),
  prices: v.exactOptional(
    v.pipe(
      v.array(
        v.object({
          partType: v.string(),
          prop: v.exactOptional(v.string()),
          value: v.string(),
          usdPerMonth: v.number(),
        }),
      ),
      v.maxLength(256),
    ),
  ),
});
const policySchema = v.strictObject({
  schema: v.literal(1),
  kind: v.literal("fixedTopology"),
  baseline: boardSchema,
  delayOwners: v.array(v.unknown()),
  connections: v.array(v.unknown()),
  controlMirrors: v.pipe(v.array(mirrorSchema), v.maxLength(16)),
  answerMeasure: v.exactOptional(v.unknown()),
  choiceSources: v.exactOptional(v.unknown()),
  build: v.exactOptional(buildSchema),
});
export type PathUiPolicy = Pick<
  v.InferOutput<typeof policySchema>,
  "baseline" | "controlMirrors" | "build"
>;
export interface PathPageData {
  level: BuiltLevel;
  words: LevelText;
  prices: PriceTable;
  catalog: PartSpec[];
  pathPolicy: PathUiPolicy;
}
function fail(message: string): never {
  throw new Error(`Path content: ${message}`);
}
function same(a: PackAsset, b: PackAsset): boolean {
  return a.path === b.path && a.bytes === b.bytes && a.sha256 === b.sha256;
}
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value !== null && typeof value === "object")
    return `{${Object.entries(value)
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`)
      .join(",")}}`;
  return JSON.stringify(value);
}
function boundedFile(root: string, path: string, maximum: number): Buffer {
  const file = realpathSync(resolve(root, path));
  const stat = statSync(file);
  if (!file.startsWith(root + sep) || !stat.isFile() || stat.size < 1 || stat.size > maximum)
    fail("File path or byte bound differs.");
  const bytes = readFileSync(file);
  if (bytes.length !== stat.size || bytes.length > maximum) fail("File changed while reading.");
  return bytes;
}
function checkedAsset(root: string, asset: PackAsset, maximum: number): Buffer {
  if (asset.bytes > maximum) fail("Asset exceeds its byte bound.");
  return assetBytes(root, asset);
}
function text(bytes: Buffer): string {
  return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
}
/** Reject repeated keys before JSON.parse can hide a duplicate level or asset. */
function uniqueJson(bytes: Buffer): unknown {
  const input = text(bytes);
  let at = 0;
  const space = () => {
    while (/\s/u.test(input[at] ?? "") && at < input.length) at++;
  };
  const take = (c: string) => {
    space();
    if (input[at++] !== c) fail("Invalid JSON syntax.");
  };
  const string = (): string => {
    space();
    const start = at;
    take('"');
    while (at < input.length) {
      const c = input[at++];
      if (c === '"') return JSON.parse(input.slice(start, at));
      if (c === "\\") at++;
    }
    return fail("Unclosed JSON string.");
  };
  const value = (depth: number): void => {
    space();
    const c = input[at];
    if (c === "{" || c === "[") {
      if (depth >= 64) fail("JSON depth exceeds its bound.");
      at++;
      space();
      const end = c === "{" ? "}" : "]";
      if (input[at] === end) {
        at++;
        return;
      }
      const keys = new Set<string>();
      let n = 0;
      for (;;) {
        if (++n > 16384) fail("JSON collection exceeds its bound.");
        if (c === "{") {
          const k = string();
          if (keys.has(k)) fail("Repeated JSON field.");
          keys.add(k);
          take(":");
        }
        value(depth + 1);
        space();
        if (input[at] === end) {
          at++;
          return;
        }
        take(",");
      }
    }
    if (c === '"') {
      string();
      return;
    }
    const start = at;
    while (at < input.length && !",]} \t\r\n".includes(input[at] ?? "")) at++;
    if (start === at) fail("Invalid JSON value.");
  };
  value(0);
  space();
  if (at !== input.length) fail("Trailing JSON data.");
  return JSON.parse(input);
}
function metadata(bytes: Buffer): unknown {
  return parseLabIntegerJson(text(bytes), 4096);
}
function uiPolicy(raw: unknown, level: BuiltLevel): PathUiPolicy {
  const policy = v.parse(policySchema, raw);
  if (canonical(policy.baseline) !== canonical(level.spec.given))
    fail("Policy baseline differs from the level.");
  if (level.spec.lab?.kind !== "path") fail("The selected level is not Path.");
  const controls = new Map(level.spec.lab.source.controls.map((row) => [row.id, row]));
  const used = new Set<string>();
  for (const mirror of policy.controlMirrors) {
    const control = controls.get(mirror.controlId);
    if (!control || used.has(mirror.controlId)) fail("Control mirror identity differs.");
    used.add(mirror.controlId);
    const ids = mirror.kind === "length" ? mirror.connectionIds : mirror.partIds;
    if (!ids.length || ids.length > 256 || new Set(ids).size !== ids.length)
      fail("Control mirror entries are invalid.");
    if (mirror.kind === "length") {
      if (
        !["distance", "routeFactor"].includes(control.kind) ||
        ids.some((id) => !policy.baseline.connections.some((c) => c.id === id))
      )
        fail("Length mirror differs.");
    } else if (
      control.kind !== "profile" ||
      ids.some((id) => !policy.baseline.parts.some((p) => p.id === id))
    )
      fail("Configuration mirror differs.");
  }
  return {
    baseline: policy.baseline,
    controlMirrors: policy.controlMirrors,
    ...(policy.build ? { build: policy.build } : {}),
  };
}
/**
 * A large board (fabric-08: 84 parts, 384 links) gets the rack and rail layout on every
 * board of the level, so that the given board, the policy baseline and the level boards
 * keep the same positions. The engine ignores positions; smaller boards keep their own.
 */
function displayLayout(
  level: BuiltLevel,
  pathPolicy: PathUiPolicy,
): { level: BuiltLevel; pathPolicy: PathUiPolicy } {
  if (!isLargeBoard(level.spec.given)) return { level, pathPolicy };
  const boxes = rackRailLayout(level.spec.given);
  if (!boxes) return { level, pathPolicy };
  return {
    level: {
      ...level,
      spec: { ...level.spec, given: withLayout(level.spec.given, boxes) },
      boards: Object.fromEntries(
        Object.entries(level.boards).map(([key, board]) => [key, withLayout(board, boxes)]),
      ),
    },
    pathPolicy: { ...pathPolicy, baseline: withLayout(pathPolicy.baseline, boxes) },
  };
}
/** Build-only UI data. The native loader and fixed worker registry retain authority. */
export function readPathContent(
  ordinary: CorePack,
  directory = process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs",
): PathPageData[] {
  const root = realpathSync(resolve(directory));
  if (!existsSync(resolve(root, "path-builds.json"))) return [];
  // The play pages read every pack again: each read checks every byte.
  return readPathPacksAt(ordinary, root).levels;
}

/** Build choices of one Path challenge stage. The baseline is the given board of the stage. */
export type PathStagePolicy = Omit<PathUiPolicy, "baseline">;
/** What the Path stages of one challenge add to its page. */
export interface ChallengePathStages {
  /** Build choices by stage level ID. */
  policies: Record<string, PathStagePolicy>;
  /** The Path parts and price tables of the stages: the main pack does not have them. */
  parts: PartSpec[];
  prices: Record<string, PriceTable>;
  /**
   * The burn-in after a final Path stage runs from its own checked Path pack: the final
   * stage with the burn-in seed and events, graded at the par of that stage.
   */
  burnIn: { levelId: string } | null;
}

/** The level ID of the burn-in pack when the final stage of the challenge is a Path stage. */
export function pathBurnInId(challenge: BuiltChallenge): string | null {
  return challenge.spec.stages.at(-1)?.level.lab?.kind === "path"
    ? `${challenge.spec.id}-burn-in`
    : null;
}
/**
 * The Path build data of the Path stages of a challenge, from their checked stage packs.
 * Null when the challenge has no Path stage, so other challenge pages carry nothing more.
 */
export function readChallengePathStages(
  ordinary: CorePack,
  challengeId: string,
  directory = process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs",
): ChallengePathStages | null {
  const challenge = ordinary.challenges[challengeId];
  if (!challenge) fail("The challenge is not in the pack.");
  const levels = Object.values(challenge.stages).filter((level) => level.spec.lab?.kind === "path");
  if (!levels.length) return null;
  const { stages } = readPathPacks(ordinary, directory);
  const policies: Record<string, PathStagePolicy> = {};
  const parts = new Map<string, PartSpec>();
  const prices: Record<string, PriceTable> = {};
  for (const level of levels) {
    const row = stages.get(level.spec.id);
    if (!row) fail(`A Path stage has no checked build: ${level.spec.id}.`);
    if (
      canonical(row.level.spec.given) !== canonical(level.spec.given) ||
      canonical(row.level.spec.lab) !== canonical(level.spec.lab)
    )
      fail("A Path stage pack differs from its challenge.");
    const { baseline: _baseline, ...policy } = row.pathPolicy;
    policies[level.spec.id] = policy;
    for (const part of row.catalog) {
      const known = parts.get(part.id);
      if (known && canonical(known) !== canonical(part)) fail("Path stage parts differ.");
      parts.set(part.id, part);
    }
    const known = prices[row.prices.version];
    if (known && canonical(known) !== canonical(row.prices)) fail("Path stage prices differ.");
    prices[row.prices.version] = row.prices;
  }
  const burnInId = pathBurnInId(challenge);
  const last = challenge.spec.stages.at(-1);
  const final = last ? challenge.stages[last.id] : undefined;
  if (burnInId && final) {
    const row = stages.get(burnInId);
    if (!row) fail(`The Path burn-in has no checked build: ${burnInId}.`);
    // The pack must hold the same run as the stage flow: the final stage with the burn-in.
    const expected = { ...burnInLevel(final.spec, challenge.spec.burnIn), id: burnInId };
    if (
      canonical(row.level.spec) !== canonical(expected) ||
      canonical(row.prices) !== canonical(prices[row.prices.version])
    )
      fail("The Path burn-in pack differs from its challenge.");
  }
  return {
    policies,
    parts: [...parts.values()],
    prices,
    burnIn: burnInId ? { levelId: burnInId } : null,
  };
}

/**
 * The title of a Path level for a link to it (a challenge prerequisite), in the page
 * locale when its Path pack has that locale, else in English. Null when no Path pack has it.
 */
export function pathLevelTitle(
  ordinary: CorePack,
  id: string,
  locale = "en",
  directory: string = process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs",
): string | null {
  if (!existsSync(resolve(directory))) return null;
  const packs = readPathPacks(ordinary, directory);
  const row = packs.levels.find((item) => item.level.spec.id === id);
  if (!row) return null;
  const source = packs.locales.get(id);
  const asset =
    locale === "en" ? undefined : source?.locales[locale as keyof PackManifest["locales"]];
  if (source && asset) {
    const words = v.parse(
      LocalePackSchema,
      uniqueJson(checkedAsset(source.root, asset, POLICY_BYTES)),
    ) as LocalePack;
    const title = words.levels[id]?.title;
    if (words.locale === locale && title?.trim()) return title;
  }
  return row.words.title;
}

type PathPacks = {
  levels: PathPageData[];
  stages: Map<string, PathPageData>;
  /** The pack folder and locale assets of each level, for its titles in other locales. */
  locales: Map<string, { root: string; locales: PackManifest["locales"] }>;
};
// Challenge pages need a few rows of many packs. A new index (a pack rebuild) reads
// them again; the play pages always read the packs again.
const packCache = new Map<string, PathPacks>();

function readPathPacks(ordinary: CorePack, directory: string): PathPacks {
  const root = realpathSync(resolve(directory));
  if (!existsSync(resolve(root, "path-builds.json")))
    return { levels: [], stages: new Map(), locales: new Map() };
  const key = `${root}\u0000${ordinary.contentVersion}\u0000${createHash("sha256")
    .update(boundedFile(root, "path-builds.json", META_BYTES))
    .digest("hex")}`;
  const cached = packCache.get(key);
  if (cached) return cached;
  const result = readPathPacksAt(ordinary, root);
  packCache.set(key, result);
  return result;
}

function readPathPacksAt(ordinary: CorePack, root: string): PathPacks {
  const stages = new Map<string, PathPageData>();
  const locales = new Map<string, { root: string; locales: PackManifest["locales"] }>();
  const index = v.parse(
    v.strictObject({
      schema: v.literal(1),
      packs: v.pipe(v.array(assetSchema), v.maxLength(1024)),
    }),
    metadata(boundedFile(root, "path-builds.json", META_BYTES)),
  );
  const ids = new Set(
    [...Object.values(ordinary.levels), ...Object.values(ordinary.dailyReserve)].map(
      (l) => l.spec.id,
    ),
  );
  // A Path stage of a challenge has its own pack; it feeds the challenge page only.
  // So does the burn-in after a final Path stage.
  const stageIds = new Set(
    Object.values(ordinary.challenges).flatMap((c) => {
      const burnIn = pathBurnInId(c);
      return [...Object.values(c.stages).map((l) => l.spec.id), ...(burnIn ? [burnIn] : [])];
    }),
  );
  const versions = new Set<string>();
  const paths = new Set<string>();
  const output: PathPageData[] = [];
  for (const asset of index.packs) {
    const match = /^path\/([A-Za-z0-9][A-Za-z0-9._-]{0,127})\/manifest\.json$/u.exec(asset.path);
    if (!match || paths.has(asset.path)) fail("Subpack manifest path is invalid or repeated.");
    paths.add(asset.path);
    const manifest = v.parse(
      PackManifestSchema,
      metadata(checkedAsset(root, asset, META_BYTES)),
    ) as PackManifest;
    if (
      manifest.schema !== 1 ||
      manifest.contentVersion !== match[1] ||
      !VERSION.test(manifest.contentVersion) ||
      versions.has(manifest.contentVersion) ||
      manifest.simVersion !== ordinary.simVersion ||
      !manifest.path
    )
      fail("Subpack identity differs.");
    versions.add(manifest.contentVersion);
    const packRoot = realpathSync(dirname(resolve(root, asset.path)));
    const deployment = v.parse(
      v.strictObject({ schema: v.literal(1), manifest: assetSchema, modules: moduleSchema }),
      metadata(boundedFile(packRoot, "path-deployment.json", META_BYTES)),
    );
    if (!same(deployment.manifest, { ...asset, path: "manifest.json" }))
      fail("Deployment manifest pin differs.");
    const resources = v.parse(
      resourcesSchema,
      metadata(checkedAsset(packRoot, manifest.path, META_BYTES)),
    );
    if (
      resources.contentVersion !== manifest.contentVersion ||
      resources.simVersion !== manifest.simVersion ||
      !same(resources.core, manifest.core) ||
      canonical(resources.modules) !== canonical(deployment.modules)
    )
      fail("Sealed resource identity differs.");
    const modules = [
      resources.modules.coreJs,
      resources.modules.coreWasm,
      resources.modules.labsJs,
      resources.modules.labsWasm,
      ...(resources.modules.grade
        ? [resources.modules.grade.js, resources.modules.grade.wasm]
        : []),
    ];
    const descriptors = [
      manifest.core,
      manifest.path,
      resources.physics,
      resources.partsExtension,
      resources.partMap,
      resources.boardPolicies,
      ...modules,
      ...Object.values(manifest.locales),
    ];
    if (new Set(descriptors.map((a) => a.path)).size !== descriptors.length)
      fail("Asset paths are repeated.");
    if (modules.reduce((sum, a) => sum + a.bytes, 0) > 8 * 1024 * 1024)
      fail("Module total exceeds its byte bound.");
    // A shared module pair (path/modules/<key>/) is stored once under the content root.
    for (const module of modules)
      checkedAsset(
        module.path.startsWith(SHARED_MODULES) ? root : packRoot,
        module,
        RESOURCE_BYTES,
      );
    const core = v.parse(
      CorePackSchema,
      uniqueJson(checkedAsset(packRoot, manifest.core, CORE_BYTES)),
    ) as CorePack;
    const english = manifest.locales.en;
    if (!english) fail("English locale is missing.");
    const words = v.parse(
      LocalePackSchema,
      uniqueJson(checkedAsset(packRoot, english, POLICY_BYTES)),
    ) as LocalePack;
    validatePackVersions(manifest, core, words);
    if (
      words.locale !== "en" ||
      core.workQueueV2Catalog ||
      Object.keys(core.challenges).length ||
      Object.keys(core.dailyReserve).length
    )
      fail("Path subpack scope differs.");
    const extension = v.parse(
      PartCatalogSchema,
      uniqueJson(checkedAsset(packRoot, resources.partsExtension, RESOURCE_BYTES)),
    ) as PartCatalog;
    for (const [id, part] of Object.entries(extension.parts))
      if (id !== part.id || Object.hasOwn(core.catalog.parts, id))
        fail("Extension part identity or scope differs.");
    for (const [id, part] of Object.entries(core.catalog.parts))
      if (id !== part.id) fail("Base catalog identity differs.");
    const map = v.parse(
      v.object({
        schema: v.literal(1),
        version: v.string(),
        partCatalog: v.strictObject({ version: v.string(), sha256: hash }),
        physics: v.strictObject({ version: v.string(), sha256: hash }),
        parts: v.array(v.object({ partType: v.string() })),
      }),
      uniqueJson(checkedAsset(packRoot, resources.partMap, RESOURCE_BYTES)),
    );
    const physics = v.parse(
      v.object({ schema: v.literal(1), version: v.string() }),
      uniqueJson(checkedAsset(packRoot, resources.physics, RESOURCE_BYTES)),
    );
    if (
      !VERSION.test(resources.catalogVersion) ||
      map.partCatalog.version !== resources.catalogVersion ||
      map.physics.version !== physics.version
    )
      fail("Map or physics version differs.");
    const catalog = {
      version: resources.catalogVersion,
      parts: { ...core.catalog.parts, ...extension.parts },
    };
    const mapped = new Set(map.parts.map((row) => row.partType));
    if (
      mapped.size !== map.parts.length ||
      [...mapped].some((id) => !Object.hasOwn(catalog.parts, id))
    )
      fail("Map part identity differs.");
    const policies = v.parse(
      v.record(v.string(), v.unknown()),
      uniqueJson(checkedAsset(packRoot, resources.boardPolicies, POLICY_BYTES)),
    );
    const levels = Object.entries(core.levels);
    if (
      !levels.length ||
      levels.length > 1024 ||
      output.length + levels.length > 1024 ||
      canonical(Object.keys(policies).sort()) !== canonical(levels.map(([id]) => id).sort())
    )
      fail("Level or policy coverage differs.");
    for (const [id, level] of levels) {
      if (
        !ID.test(id) ||
        id !== level.spec.id ||
        ids.has(id) ||
        stages.has(id) ||
        level.spec.lab?.kind !== "path" ||
        level.spec.simVersion !== core.simVersion
      )
        fail("Level identity is invalid or repeated.");
      if (!stageIds.has(id)) ids.add(id);
      if (
        level.spec.lab.source.physics.version !== physics.version ||
        level.spec.lab.source.physics.sha256 !== map.physics.sha256
      )
        fail("Level physics identity differs.");
      const prices = core.prices[level.spec.priceTable];
      const local = words.levels[id];
      if (!prices || prices.version !== level.spec.priceTable || !local)
        fail("Level text or prices are missing.");
      const types = new Set(level.spec.limits.allowedParts);
      for (const board of [level.spec.given, ...Object.values(level.boards)]) {
        if (board.catalogVersion !== catalog.version || board.priceTable !== prices.version)
          fail("Board resource identity differs.");
        for (const part of board.parts) {
          if (!mapped.has(part.type)) fail("A displayed part has no trusted Path map.");
          types.add(part.type);
        }
      }
      if ([...types].some((id) => !Object.hasOwn(catalog.parts, id) || !mapped.has(id)))
        fail("A displayed part is missing.");
      const pathPolicy = uiPolicy(policies[id], level);
      const row = {
        words: local,
        prices,
        catalog: [...types].map((id) => catalog.parts[id] as PartSpec),
      };
      if (stageIds.has(id)) stages.set(id, { ...row, level, pathPolicy });
      else output.push({ ...displayLayout(level, pathPolicy), ...row });
      locales.set(id, { root: packRoot, locales: manifest.locales });
    }
  }
  return { levels: output, stages, locales };
}
