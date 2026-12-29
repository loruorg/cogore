import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  constants,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { pathBuildRegistry } from "./path-build-registry.mjs";
import { pathModuleDeclaration } from "./path-module-declarations.mjs";
import {
  checkedPathModuleAssets,
  checkedSharedPathModules,
  isSharedPathModule,
  SHARED_PATH_MODULES,
} from "./path-resource-modules.mjs";

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
function read(root, asset, limit) {
  assert.deepEqual(Object.keys(asset).sort(), ["bytes", "path", "sha256"]);
  assert.match(asset.path, /^[A-Za-z0-9_./-]{1,512}$/);
  assert.ok(asset.path.split("/").every((s) => s && s !== "." && s !== ".."));
  assert.match(asset.sha256, /^[a-f0-9]{64}$/);
  assert.ok(Number.isSafeInteger(asset.bytes) && asset.bytes > 0 && asset.bytes <= limit);
  const file = realpathSync(path.join(root, asset.path));
  assert.ok(file.startsWith(`${realpathSync(root)}${path.sep}`));
  assert.equal(statSync(file).size, asset.bytes);
  const bytes = readFileSync(file);
  assert.equal(bytes.length, asset.bytes);
  assert.equal(sha(bytes), asset.sha256);
  return bytes;
}
function json(file, limit = 64 * 1024) {
  assert.ok(statSync(file).size <= limit);
  return JSON.parse(readFileSync(file, "utf8"));
}
/** A pack folder. Shared modules (path/modules/<key>/) are read from the content root. */
function pack(root, contentRoot) {
  const deployment = json(path.join(root, "path-deployment.json"));
  assert.deepEqual(Object.keys(deployment).sort(), ["manifest", "modules", "schema"]);
  assert.equal(deployment.schema, 1);
  assert.equal(deployment.manifest.path, "manifest.json");
  const manifestBytes = read(root, deployment.manifest, 64 * 1024);
  const manifest = JSON.parse(manifestBytes);
  const core = JSON.parse(read(root, manifest.core, 32 * 1024 * 1024));
  const resources = JSON.parse(read(root, manifest.path, 64 * 1024));
  assert.equal(core.contentVersion, manifest.contentVersion);
  assert.equal(resources.contentVersion, manifest.contentVersion);
  assert.deepEqual(resources.core, manifest.core);
  assert.deepEqual(resources.modules, deployment.modules);
  const modules = deployment.modules;
  const rows = [modules.coreJs, modules.coreWasm, modules.labsJs, modules.labsWasm];
  if (modules.grade) rows.push(modules.grade.js, modules.grade.wasm);
  const moduleBytes = new Map(
    rows.map((row) => [
      row.path,
      read(isSharedPathModule(row) ? contentRoot : root, row, 2 * 1024 * 1024),
    ]),
  );
  checkedPathModuleAssets(modules, moduleBytes);
  for (const row of [resources.physics, resources.partsExtension, resources.partMap])
    read(root, row, 2 * 1024 * 1024);
  read(root, resources.boardPolicies, 8 * 1024 * 1024);
  for (const row of Object.values(manifest.locales)) read(root, row, 2 * 1024 * 1024);
  const levelIds = Object.keys(core.levels).sort();
  assert.ok(levelIds.length > 0);
  assert.ok(Object.values(core.levels).every((level) => level.spec.lab?.kind === "path"));
  const proof = json(path.join(root, "path-author-proof.json"), 2 * 1024 * 1024);
  assert.equal(proof.schema, 1);
  assert.equal(proof.complete, false);
  assert.deepEqual(proof.manifest, deployment.manifest);
  assert.deepEqual(proof.levelIds, levelIds);
  assert.equal(proof.reference.pass, true);
  // A challenge burn-in grades at the par of its final stage: the faults can cost a star.
  if (proof.burnIn !== undefined) {
    assert.deepEqual(Object.keys(proof.burnIn).sort(), ["challenge", "par", "stage"]);
    assert.deepEqual(levelIds, [`${proof.burnIn.challenge}-burn-in`]);
    assert.ok(proof.burnIn.stage.startsWith(`${proof.burnIn.challenge}-s`));
  } else assert.equal(proof.reference.stars, 3);
  assert.equal(proof.naive.pass, false);
  assert.equal(proof.blank.pass, false);
  assert.ok(Array.isArray(proof.alternatives) && proof.alternatives.every((r) => r.pass));
  if (Object.values(core.levels).some((level) => !["order", "choose"].includes(level.spec.type)))
    assert.ok(proof.alternatives.length > 0);
  return { deployment, manifest, manifestBytes, modules, moduleBytes, levelIds };
}
function files(root) {
  return readdirSync(root, { withFileTypes: true }).flatMap((entry) => {
    assert.ok(!entry.isSymbolicLink());
    const file = path.join(root, entry.name);
    return entry.isDirectory() ? files(file) : [file];
  });
}
/** Copy the pack folder without the shared module files (names in `skip`). */
function copyExact(source, target, skip) {
  const expected = files(source)
    .map((file) => path.relative(source, file).split(path.sep).join("/"))
    .filter((name) => !skip.has(name))
    .sort();
  if (existsSync(target)) {
    const actual = files(target)
      .map((file) => path.relative(target, file).split(path.sep).join("/"))
      .sort();
    assert.deepEqual(actual, expected, "An existing version has another file set.");
    for (const name of expected)
      assert.ok(
        readFileSync(path.join(source, name)).equals(readFileSync(path.join(target, name))),
      );
  } else {
    mkdirSync(path.dirname(target), { recursive: true });
    const staged = mkdtempSync(path.join(path.dirname(target), ".path-pack-"));
    try {
      for (const name of expected) {
        const file = path.join(staged, name);
        mkdirSync(path.dirname(file), { recursive: true });
        copyFileSync(path.join(source, name), file, constants.COPYFILE_EXCL);
      }
      renameSync(staged, target);
    } finally {
      rmSync(staged, { recursive: true, force: true });
    }
  }
}
/** Write one immutable shared file, or check that the existing copy has the same bytes. */
function writeShared(file, bytes) {
  if (existsSync(file)) {
    assert.ok(lstatSync(file).isFile(), "A shared Path module must be a regular file.");
    assert.ok(readFileSync(file).equals(bytes), "A shared Path module has other bytes.");
    return;
  }
  mkdirSync(path.dirname(file), { recursive: true });
  const temporary = `${file}.${process.pid}.tmp`;
  writeFileSync(temporary, bytes, { flag: "wx" });
  renameSync(temporary, file);
}
// Save each active file on its own filesystem. A thrown publication error
// restores the old index and registry bytes. Immutable pack assets stay valid.
function publishActiveFiles(changes) {
  assert.equal(new Set(changes.map(([file]) => file)).size, changes.length);
  const saved = [];
  let finished = false;
  try {
    for (const [file, bytes] of changes) {
      mkdirSync(path.dirname(file), { recursive: true });
      const directory = mkdtempSync(path.join(path.dirname(file), ".path-write-"));
      const row = {
        file,
        directory,
        prior: path.join(directory, "prior"),
        original: false,
        removed: false,
        installed: false,
      };
      saved.push(row);
      const temporary = path.join(directory, "value");
      if (bytes !== undefined) writeFileSync(temporary, bytes, { flag: "wx" });
      if (existsSync(file)) {
        assert.ok(lstatSync(file).isFile(), "An active publication file must be regular.");
        row.original = true;
        if (bytes === undefined) {
          renameSync(file, row.prior);
          row.removed = true;
        } else copyFileSync(file, row.prior);
      }
      if (bytes !== undefined) {
        renameSync(temporary, file);
        row.installed = true;
      }
    }
    finished = true;
  } catch (error) {
    const failures = [];
    for (const row of saved.toReversed()) {
      try {
        if (row.removed || (row.installed && row.original)) renameSync(row.prior, row.file);
        else if (row.installed) rmSync(row.file);
      } catch (rollback) {
        failures.push(
          new Error(`Cannot restore ${row.file}; saved files: ${row.directory}`, {
            cause: rollback,
          }),
        );
      }
    }
    if (failures.length)
      throw new AggregateError(
        [error, ...failures],
        "Local Path publication restore failed. Keep the saved files.",
      );
    finished = true;
    throw error;
  } finally {
    if (finished)
      for (const row of saved) {
        // Cleanup cannot turn an accepted index update into a reported failure.
        try {
          rmSync(row.directory, { recursive: true, force: true });
        } catch {
          /* Keep harmless saved files. */
        }
      }
  }
}

/** Native author checks and actual module checks must finish before local output is exposed. */
export function publishPathBuild({
  cli,
  sourceRoot,
  id,
  moduleDirectory,
  contentRoot,
  registryDirectory,
  moduleSourceRoot,
  baseUrl,
}) {
  assert.match(id, /^[a-z][a-z0-9-]{0,127}$/);
  const scratch = mkdtempSync(path.join(tmpdir(), "cogore-path-publish-"));
  const prepared = path.join(scratch, "prepared");
  let complete = false;
  try {
    const result = spawnSync(
      cli,
      [
        "content",
        "path-build",
        "--level",
        id,
        "--root",
        sourceRoot,
        "--modules",
        moduleDirectory,
        "--partial",
        "--locale",
        "en",
        "--output",
        prepared,
      ],
      { encoding: "utf8", maxBuffer: 4 * 1024 * 1024 },
    );
    if (result.status !== 0)
      throw new Error(
        `Native Path author build failed: ${result.stderr || result.error || result.status}`,
      );
    const built = pack(prepared, prepared);
    assert.deepEqual(built.levelIds, [id]);
    // New packs share each module pair with every pack that has the same module bytes.
    checkedSharedPathModules(built.modules);
    const version = built.manifest.contentVersion;
    assert.match(version, /^dev-path-[a-f0-9]{16}$/);
    const relative = `path/${version}/manifest.json`;
    const descriptor = { ...built.deployment.manifest, path: relative };
    const indexFile = path.join(contentRoot, "path-builds.json");
    const index = existsSync(indexFile) ? json(indexFile) : { schema: 1, packs: [] };
    assert.deepEqual(Object.keys(index).sort(), ["packs", "schema"]);
    assert.equal(index.schema, 1);
    assert.ok(Array.isArray(index.packs) && index.packs.length <= 1024);
    const retained = [],
      retired = [],
      seen = new Set();
    for (const row of index.packs) {
      const bytes = read(contentRoot, row, 64 * 1024);
      const old = pack(path.dirname(path.join(contentRoot, row.path)), contentRoot);
      assert.ok(bytes.equals(old.manifestBytes));
      for (const level of old.levelIds) {
        assert.ok(!seen.has(level));
        seen.add(level);
      }
      if (old.levelIds.includes(id)) {
        assert.deepEqual(old.levelIds, [id], "Replace only one complete per-level pack.");
        if (old.manifest.contentVersion !== version) retired.push(old.manifest.contentVersion);
      } else retained.push(row);
    }
    const publicDirectory = path.join(contentRoot, "path", version);
    // The bundler source of a shared module: path-modules/<key>/<file>.
    const moduleSource = (name) =>
      path.join(moduleSourceRoot, name.slice(SHARED_PATH_MODULES.length));
    const registryFile = path.join(registryDirectory, `${version}.ts`);
    const imports = {};
    for (const [key, row] of [
      ["core", built.modules.coreJs],
      ["labs", built.modules.labsJs],
      ...(built.modules.grade ? [["grade", built.modules.grade.js]] : []),
    ]) {
      let relativeImport = path
        .relative(registryDirectory, moduleSource(row.path))
        .split(path.sep)
        .join("/");
      if (!relativeImport.startsWith(".")) relativeImport = `./${relativeImport}`;
      imports[key] = { source: relativeImport, bytes: built.moduleBytes.get(row.path) };
    }
    const registry = pathBuildRegistry({
      baseUrl: new URL(`path/${version}/`, baseUrl).href,
      manifest: built.deployment.manifest,
      manifestBytes: built.manifestBytes,
      modules: built.modules,
      moduleBytes: built.moduleBytes,
      imports,
      levelIds: built.levelIds,
      typeImport: "../path-private-types",
    });
    // Shared module files first: a published pack must never name a missing module.
    for (const [name, bytes] of built.moduleBytes) {
      writeShared(path.join(contentRoot, name), bytes);
      writeShared(moduleSource(name), bytes);
    }
    copyExact(prepared, publicDirectory, new Set(built.moduleBytes.keys()));
    for (const [kind, row] of [
      ["core", built.modules.coreJs],
      ["labs", built.modules.labsJs],
      ...(built.modules.grade ? [["grade", built.modules.grade.js]] : []),
    ]) {
      const target = moduleSource(row.path);
      let typeImport = path
        .relative(path.dirname(target), path.resolve(moduleSourceRoot, "../path-private-types"))
        .split(path.sep)
        .join("/");
      if (!typeImport.startsWith(".")) typeImport = `./${typeImport}`;
      const declaration = target.replace(/\.js$/, ".d.ts");
      const bytes = Buffer.from(pathModuleDeclaration(kind, typeImport));
      if (existsSync(declaration)) assert.ok(readFileSync(declaration).equals(bytes));
      else writeFileSync(declaration, bytes, { flag: "wx" });
    }
    const changes = [
      [registryFile, registry],
      [path.join(registryDirectory, `${version}.ids.json`), `${JSON.stringify(built.levelIds)}\n`],
    ];
    for (const old of retired) {
      assert.match(old, /^dev-path-[a-f0-9]{16}$/);
      changes.push([path.join(registryDirectory, `${old}.ts`), undefined]);
      changes.push([path.join(registryDirectory, `${old}.ids.json`), undefined]);
    }
    changes.push([
      indexFile,
      `${JSON.stringify({ schema: 1, packs: [...retained, descriptor].sort((a, b) => a.path.localeCompare(b.path)) }, null, 2)}\n`,
    ]);
    publishActiveFiles(changes);
    complete = true;
    return {
      levelIds: built.levelIds,
      contentVersion: version,
      manifest: descriptor,
      registry: registryFile,
    };
  } catch (error) {
    writeFileSync(path.join(scratch, "failure.txt"), String(error));
    throw new Error(`${error} (Local build records: ${scratch})`);
  } finally {
    if (complete) rmSync(scratch, { recursive: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  assert.equal(process.argv.length, 3, "Use path-publish.mjs CONFIG_JSON");
  console.log(JSON.stringify(publishPathBuild(json(process.argv[2])), null, 2));
}
