import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstat, mkdir, opendir, readFile, realpath, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { ARCHIVE_ID, checkedImports, resolvedDestination } from "./work-queue-history.mjs";

const sha = (value) => createHash("sha256").update(value).digest("hex");
const canonical = (value) =>
  JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : item,
  );
const validatorSourceSha256 = "1f7c207871e1cbdac33a6bb9143eac1ebea94ff057cd43e5b1f635426aee1572";
const valibotSha256 = "cc7a8f7551082a19178f8e553e34fd23bea774113e3bcc4b914abc91f19a5cd0";
export async function readHistoryRegistry(file) {
  assert.ok((await lstat(file)).size <= 64 * 1024);
  const text = await readFile(file, "utf8");
  assert.ok(Buffer.byteLength(text) <= 64 * 1024);
  const match =
    /^\/\/ Generated from the reviewed immutable V1 archive\.\nexport const historyRegistry = ([\s\S]+) as const;\n$/.exec(
      text,
    );
  assert.ok(match, "Registry must be generated data, without executable input.");
  return JSON.parse(match[1]);
}
async function filesUnder(root) {
  const files = [];
  let count = 0;
  const walk = async (directory, depth = 0) => {
    assert.ok(depth <= 8);
    const iterator = await opendir(directory);
    for await (const entry of iterator) {
      assert.ok(++count <= 256);
      assert.ok(!entry.isSymbolicLink(), "History assets cannot be symlinks.");
      const file = path.join(directory, entry.name);
      if (entry.isDirectory()) await walk(file, depth + 1);
      else {
        assert.ok(entry.isFile());
        files.push(path.relative(root, file).split(path.sep).join("/"));
      }
    }
  };
  await walk(root);
  return files.sort();
}
/** Normal CI uses the fixed public closure, without the private preparation archive. */
export async function verifyPublishedHistory({ registry, sourceDirectory, outputDirectory }) {
  assert.equal(registry.schema, 1);
  assert.ok(
    Array.isArray(registry.entries) && registry.entries.length === 1,
    "Only the reviewed V1 archive is compiled.",
  );
  assert.equal(registry.version, sha(canonical(registry.entries)));
  const source = await realpath(sourceDirectory),
    all = new Map(),
    imports = {},
    expected = [];
  let totalBytes = 0;
  for (const entry of registry.entries) {
    assert.equal(entry.key, ARCHIVE_ID);
    assert.match(entry.runtimeId, /^[a-f0-9]{64}$/);
    assert.equal(entry.prefix, `/history/work-queue-v1/${entry.runtimeId}/`);
    assert.equal(entry.worker, "worker.mjs");
    assert.equal(entry.identity.modelVersion, "work-queue/1");
    assert.equal(
      entry.runtimeId,
      sha(
        canonical({
          archiveId: ARCHIVE_ID,
          validatorSourceSha256,
          valibotSha256,
          typescriptVersion: "6.0.3",
          resources: entry.resources,
        }),
      ),
    );
    const rows = Object.entries(entry.resources);
    assert.ok(rows.length >= 4 && rows.length <= 32);
    let entryBytes = 0;
    const resources = new Map();
    for (const [file, descriptor] of rows) {
      assert.match(file, /^[A-Za-z0-9_./-]+$/);
      assert.ok(
        !file.startsWith("/") &&
          !file.split("/").some((value) => !value || value === "." || value === ".."),
      );
      assert.ok(
        Number.isSafeInteger(descriptor.bytes) &&
          descriptor.bytes > 0 &&
          descriptor.bytes <= 2 * 1024 * 1024,
      );
      assert.match(descriptor.sha256, /^[a-f0-9]{64}$/);
      const mime = file.endsWith(".wasm")
        ? "application/wasm"
        : file.endsWith(".json")
          ? "application/json"
          : "text/javascript";
      assert.equal(descriptor.mime, mime);
      entryBytes += descriptor.bytes;
      assert.ok(entryBytes <= 8 * 1024 * 1024);
      const relative = `${entry.runtimeId}/${file}`,
        target = path.join(source, relative);
      const stat = await lstat(target);
      assert.ok(stat.isFile());
      assert.equal(stat.size, descriptor.bytes);
      assert.ok((await realpath(target)).startsWith(source + path.sep));
      const data = await readFile(target);
      assert.equal(data.byteLength, descriptor.bytes, relative);
      assert.equal(sha(data), descriptor.sha256, relative);
      expected.push(relative);
      all.set(relative, data);
      resources.set(file, data);
    }
    assert.equal(entry.resources[entry.core]?.sha256, entry.identity.coreSha256);
    assert.equal(entry.resources["schema/valibot.mjs"]?.sha256, valibotSha256);
    for (const [file, hash] of Object.entries(entry.identity.moduleHashes))
      assert.equal(entry.resources[`wasm/${file}`]?.sha256, hash);
    imports[entry.runtimeId] = checkedImports(resources);
    totalBytes += entryBytes;
  }
  assert.deepEqual(
    await filesUnder(source),
    expected.sort(),
    "The fixed asset tree has missing or extra files.",
  );
  if (outputDirectory) {
    const output = await resolvedDestination(outputDirectory);
    assert.ok(
      output !== source && !output.startsWith(source + path.sep),
      "Output cannot enter the fixed source asset tree.",
    );
    const target = path.join(output, "history/work-queue-v1");
    assert.equal(
      await resolvedDestination(target),
      target,
      "Output parents cannot redirect the fixed assets.",
    );
    const existing = await filesUnder(target).catch((error) => {
      if (error.code === "ENOENT") return null;
      throw error;
    });
    if (existing) {
      assert.deepEqual(existing, expected);
      for (const [file, data] of all)
        assert.deepEqual(
          await readFile(path.join(target, file)),
          data,
          "Never replace different immutable output bytes.",
        );
    } else {
      for (const [file, data] of all) {
        const dest = path.join(target, file);
        await mkdir(path.dirname(dest), { recursive: true });
        await writeFile(dest, data, { flag: "wx" });
      }
    }
  }
  return {
    schema: 1,
    registryVersion: registry.version,
    runtimeIds: registry.entries.map((entry) => entry.runtimeId),
    files: all.size,
    totalBytes,
    imports,
    privateArchiveRequired: false,
  };
}
if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const [
    registryFile = "apps/web/src/features/challenges/history/registry.generated.ts",
    sourceDirectory = "packages/sim/history/work-queue-v1",
    outputDirectory,
  ] = process.argv.slice(2);
  console.log(
    JSON.stringify(
      await verifyPublishedHistory({
        registry: await readHistoryRegistry(registryFile),
        sourceDirectory,
        outputDirectory,
      }),
      null,
      2,
    ),
  );
}
