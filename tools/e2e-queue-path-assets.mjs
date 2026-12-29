import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstat, mkdir, readFile, realpath, writeFile } from "node:fs/promises";
import path from "node:path";
import { readPathPrecache } from "./path-precache.mjs";
import { isSharedPathModule } from "./path-resource-modules.mjs";

const META = 64 * 1024;
const CORE = 32 * 1024 * 1024;
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const json = (bytes) => JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
function relative(name) {
  assert.equal(typeof name, "string");
  assert.match(name, /^[A-Za-z0-9_./-]{1,512}$/u);
  assert.ok(name.split("/").every((part) => part && part !== "." && part !== ".."));
  return name;
}
async function bounded(root, name, limit) {
  relative(name);
  let file = root;
  const parts = name.split("/");
  for (const [index, part] of parts.entries()) {
    file = path.join(file, part);
    const stat = await lstat(file);
    assert.ok(!stat.isSymbolicLink(), "Path build assets cannot use symbolic links.");
    if (index < parts.length - 1) assert.ok(stat.isDirectory());
    else assert.ok(stat.isFile() && stat.size <= limit, "Path build asset exceeds its bound.");
  }
  const bytes = await readFile(file);
  assert.ok(bytes.length <= limit);
  return bytes;
}
async function checked(root, row, limit = CORE) {
  assert.ok(Number.isSafeInteger(row.bytes) && row.bytes >= 0 && row.bytes <= limit);
  assert.match(row.sha256, /^[a-f0-9]{64}$/u);
  const bytes = await bounded(root, row.path, limit);
  assert.equal(bytes.length, row.bytes);
  assert.equal(sha(bytes), row.sha256);
  return bytes;
}
/** The ordinary pack also lists Path challenge stages; their own Path packs run them. */
function levelIds(core, { pathStages = true } = {}) {
  return [
    ...Object.values(core.levels ?? {}),
    ...Object.values(core.dailyReserve ?? {}),
    ...Object.values(core.challenges ?? {}).flatMap((entry) =>
      Object.values(entry.stages ?? {}).filter(
        (stage) => pathStages || stage.spec?.lab?.kind !== "path",
      ),
    ),
  ].map((entry) => {
    assert.equal(typeof entry.spec?.id, "string");
    return entry.spec.id;
  });
}
async function save(root, name, bytes) {
  relative(name);
  let directory = root;
  for (const part of name.split("/").slice(0, -1)) {
    directory = path.join(directory, part);
    await mkdir(directory, { recursive: true });
    const stat = await lstat(directory);
    assert.ok(stat.isDirectory() && !stat.isSymbolicLink());
  }
  await writeFile(path.join(root, name), bytes, { flag: "wx" });
}

/** Copy fixed Path assets into a queue build. This does not rerun author grading. */
export async function copyQueuePathAssets({
  registryDirectory,
  packsDirectory,
  publicDirectory,
  outputPacksDirectory,
  ordinaryManifestFile,
}) {
  const source = await realpath(packsDirectory);
  const sourceCheck = readPathPrecache({
    registryDirectory,
    packsDirectory: source,
    publicDirectory,
  });
  const indexFile = path.join(source, "path-builds.json");
  try {
    await lstat(indexFile);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    assert.equal(sourceCheck.stats.builds, 0);
    return { copiedFiles: [], stats: sourceCheck.stats };
  }
  const indexBytes = await bounded(source, "path-builds.json", META);
  const index = json(indexBytes);
  const ordinaryRoot = await realpath(path.dirname(ordinaryManifestFile));
  const ordinary = json(await bounded(ordinaryRoot, path.basename(ordinaryManifestFile), META));
  const ordinaryCore = json(await checked(ordinaryRoot, ordinary.core));
  assert.equal(ordinary.simVersion, ordinaryCore.simVersion);
  const ids = new Set(levelIds(ordinaryCore, { pathStages: false }));
  const rows = [{ path: "path-builds.json", bytes: indexBytes.length, sha256: sha(indexBytes) }];
  const shared = new Map();
  for (const entry of index.packs) {
    const prefix = path.posix.dirname(entry.path);
    const manifestBytes = await checked(source, entry, META);
    const manifest = json(manifestBytes);
    assert.equal(manifest.simVersion, ordinary.simVersion, "Path simulator version differs.");
    const packRoot = path.join(source, prefix);
    const resources = json(await checked(packRoot, manifest.path, META));
    const core = json(await checked(packRoot, manifest.core));
    assert.equal(core.simVersion, manifest.simVersion);
    assert.equal(core.contentVersion, manifest.contentVersion);
    const currentIds = levelIds(core);
    assert.ok(currentIds.length > 0);
    for (const id of currentIds) {
      assert.ok(!ids.has(id), "Path level ID repeats an ordinary or Path level.");
      ids.add(id);
    }
    const deploymentBytes = await bounded(packRoot, "path-deployment.json", META);
    const deployment = json(deploymentBytes);
    assert.deepEqual(Object.keys(deployment).sort(), ["manifest", "modules", "schema"]);
    assert.equal(deployment.schema, 1);
    assert.deepEqual(deployment.manifest, { ...entry, path: "manifest.json" });
    assert.deepEqual(deployment.modules, resources.modules);
    const authorBytes = await bounded(packRoot, "path-author-proof.json", CORE);
    const author = json(authorBytes);
    assert.equal(author.schema, 1);
    assert.deepEqual(author.manifest, deployment.manifest);
    assert.deepEqual([...author.levelIds].sort(), [...currentIds].sort());
    const modules = resources.modules;
    const moduleRows = [
      modules.coreJs,
      modules.coreWasm,
      modules.labsJs,
      modules.labsWasm,
      ...(modules.grade ? [modules.grade.js, modules.grade.wasm] : []),
    ];
    const assets = [
      { ...entry, path: "manifest.json" },
      manifest.path,
      manifest.core,
      ...Object.values(manifest.locales),
      resources.physics,
      resources.partsExtension,
      resources.partMap,
      resources.boardPolicies,
      ...moduleRows,
    ];
    assert.equal(new Set(assets.map((row) => row.path)).size, assets.length);
    for (const row of assets) {
      // A shared module pair (path/modules/<key>/) is stored once under the content root.
      if (moduleRows.includes(row) && isSharedPathModule(row)) {
        await checked(source, row);
        const prior = shared.get(row.path);
        if (prior) assert.equal(prior.sha256, row.sha256);
        else {
          shared.set(row.path, row);
          rows.push({ ...row });
        }
        continue;
      }
      await checked(packRoot, row);
      rows.push({ ...row, path: `${prefix}/${row.path}` });
    }
    for (const [name, bytes] of [
      ["path-deployment.json", deploymentBytes],
      ["path-author-proof.json", authorBytes],
    ])
      rows.push({ path: `${prefix}/${name}`, bytes: bytes.length, sha256: sha(bytes) });
  }
  await mkdir(outputPacksDirectory, { recursive: true });
  const outputStat = await lstat(outputPacksDirectory);
  assert.ok(outputStat.isDirectory() && !outputStat.isSymbolicLink());
  const output = await realpath(outputPacksDirectory);
  assert.ok(
    output !== source &&
      !output.startsWith(source + path.sep) &&
      !source.startsWith(output + path.sep),
  );
  assert.equal(new Set(rows.map((row) => row.path)).size, rows.length);
  for (const row of rows) {
    let file = output;
    for (const [index, part] of row.path.split("/").entries()) {
      file = path.join(file, part);
      try {
        const stat = await lstat(file);
        assert.ok(!stat.isSymbolicLink());
        assert.ok(
          index < row.path.split("/").length - 1 && stat.isDirectory(),
          "Path asset destination already exists.",
        );
      } catch (error) {
        if (error.code !== "ENOENT") throw error;
      }
    }
  }
  for (const row of rows) {
    const bytes = await checked(source, row);
    await save(output, row.path, bytes);
    assert.equal(sha(await bounded(output, row.path, row.bytes)), row.sha256);
  }
  const result = readPathPrecache({
    registryDirectory,
    packsDirectory: output,
    publicDirectory: path.dirname(output),
  });
  assert.deepEqual(result.entries, sourceCheck.entries);
  return { copiedFiles: rows, stats: result.stats };
}
