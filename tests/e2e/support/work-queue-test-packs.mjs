import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstat, mkdir, readdir, readFile, realpath, rm, writeFile } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const object = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const inside = (parent, child) => {
  const path = relative(parent, child);
  return !path || (!isAbsolute(path) && path !== ".." && !path.startsWith(`..${sep}`));
};
const version = (value) =>
  typeof value === "string" && /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(value);

async function exists(path) {
  try {
    return await lstat(path);
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
}

async function outputPath(path) {
  const found = await exists(path);
  if (found) return realpath(path);
  return join(await outputPath(dirname(path)), basename(path));
}

async function checkedAsset(root, asset) {
  if (
    !object(asset) ||
    typeof asset.path !== "string" ||
    isAbsolute(asset.path) ||
    asset.path.includes("\\") ||
    asset.path.split("/").some((part) => !part || part === "." || part === "..") ||
    !Number.isSafeInteger(asset.bytes) ||
    asset.bytes < 0 ||
    asset.bytes > 32 * 1024 * 1024 ||
    !/^[a-f0-9]{64}$/.test(asset.sha256)
  )
    throw Error("The pack asset record is invalid.");
  const path = await realpath(resolve(root, asset.path));
  if (!inside(root, path)) throw Error("The pack asset leaves its source directory.");
  const stat = await lstat(path);
  if (!stat.isFile() || stat.size !== asset.bytes)
    throw Error("The pack asset size does not match.");
  const bytes = await readFile(path);
  if (bytes.length !== asset.bytes || digest(bytes) !== asset.sha256)
    throw Error("The pack asset digest does not match.");
  return { value: JSON.parse(bytes.toString("utf8")), path, sha256: digest(bytes) };
}

async function publicAssets(root, path = root, files = []) {
  for (const entry of await readdir(path, { withFileTypes: true })) {
    if (path === root && entry.name === "packs") continue;
    const file = join(path, entry.name);
    if (entry.isSymbolicLink()) throw Error("Public test assets cannot contain symbolic links.");
    if (entry.isDirectory()) await publicAssets(root, file, files);
    else if (entry.isFile())
      files.push({ path: relative(root, file), bytes: await readFile(file) });
    else throw Error("A public test asset is not a file or directory.");
  }
  return files.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
}

/** Build explicit local test packs. This never changes the source pack or starts services. */
export async function prepareWorkQueueTestPacks({ manifest, outputDirectory, publicDirectory }) {
  for (const path of [manifest, outputDirectory, publicDirectory])
    if (typeof path !== "string" || !path) throw Error("A local test pack path is missing.");
  const manifestPath = await realpath(resolve(manifest));
  const sourceRoot = dirname(manifestPath);
  const publicRoot = await realpath(resolve(publicDirectory));
  const output = await outputPath(resolve(outputDirectory));
  if ([sourceRoot, publicRoot].some((source) => inside(source, output) || inside(output, source)))
    throw Error("Test output must be separate from source packs and public assets.");
  const existing = await exists(output);
  if (existing && (!existing.isDirectory() || (await readdir(output)).length))
    throw Error("The test pack output directory must be empty.");
  const manifestBytes = await readFile(manifestPath);
  const base = JSON.parse(manifestBytes.toString("utf8"));
  if (
    !object(base) ||
    base.schema !== 1 ||
    !version(base.contentVersion) ||
    !version(base.simVersion) ||
    !object(base.locales) ||
    !Object.hasOwn(base.locales, "en")
  )
    throw Error("The source pack manifest is invalid.");
  const inputHashes = { [manifestPath]: digest(manifestBytes) };
  const checkedCore = await checkedAsset(sourceRoot, base.core);
  inputHashes[checkedCore.path] = checkedCore.sha256;
  const core = checkedCore.value;
  if (
    !object(core) ||
    core.schema !== 1 ||
    core.contentVersion !== base.contentVersion ||
    core.simVersion !== base.simVersion
  )
    throw Error("The core pack labels do not match the manifest.");
  const locales = {};
  for (const [locale, asset] of Object.entries(base.locales)) {
    if (!/^[a-z]{2}(?:-[A-Za-z0-9]+)*$/.test(locale)) throw Error("The locale name is invalid.");
    const checked = await checkedAsset(sourceRoot, asset);
    if (
      !object(checked.value) ||
      checked.value.schema !== 1 ||
      checked.value.contentVersion !== base.contentVersion ||
      checked.value.locale !== locale
    )
      throw Error("A locale pack label does not match the manifest.");
    inputHashes[checked.path] = checked.sha256;
    locales[locale] = checked.value;
  }
  const queue = core.challenges?.["work-queue"]?.spec;
  if (
    core.catalog?.version !== "1" ||
    core.workQueueV2Catalog != null ||
    !Array.isArray(queue?.stages) ||
    queue.stages.length !== 6 ||
    queue.stages.some(
      ({ level }) => level?.lab?.kind !== "workQueue" || level.lab.source?.schema !== 1,
    )
  )
    throw Error("Test variants require the fixed V1 queue pack.");
  const last = queue.stages.at(-1).level.lab;
  const workers = last?.source?.bindings?.workerIds;
  if (
    !Array.isArray(queue?.stages) ||
    queue.stages.length !== 6 ||
    last?.kind !== "workQueue" ||
    !Array.isArray(workers) ||
    workers.length !== 4 ||
    workers.some((worker) => typeof worker !== "string" || !worker) ||
    new Set(workers).size !== 4 ||
    !Array.isArray(queue.burnIn?.events)
  )
    throw Error("The final work queue source must bind four distinct workers.");
  const faultVersion = `test-work-queue-fault-${base.contentVersion.replace(/^dev-/, "")}`;
  if (!version(faultVersion)) throw Error("The derived test version is invalid.");
  const faults = workers.map((part) => ({ kind: "fail", at: 0, part, zone: null, duration: 0.6 }));
  const fault = structuredClone(core);
  fault.contentVersion = faultVersion;
  fault.challenges["work-queue"].spec.burnIn.events.push(...faults);
  const restoredFault = structuredClone(fault);
  restoredFault.contentVersion = core.contentVersion;
  restoredFault.challenges["work-queue"].spec.burnIn.events.splice(-faults.length);
  assert.deepEqual(restoredFault, core, "The fault pack changed another source field.");
  const before = core.network?.sameHostMs;
  const after = before + 0.01;
  if (
    typeof before !== "number" ||
    !Number.isFinite(before) ||
    before < 0 ||
    !Number.isFinite(after) ||
    after <= before
  )
    throw Error("The history source needs a finite same-host network delay.");
  const history = structuredClone(core);
  history.network.sameHostMs = after;
  const restoredHistory = structuredClone(history);
  restoredHistory.network.sameHostMs = before;
  assert.deepEqual(restoredHistory, core, "The history pack changed another source field.");
  const assets = await publicAssets(publicRoot);
  const faultPublicDirectory = join(output, "fault-public");
  const historyDirectory = join(output, "history-packs");
  const outputHashes = {};
  async function save(path, bytes) {
    await mkdir(dirname(path), { recursive: true });
    await writeFile(path, bytes, { flag: "wx" });
    outputHashes[path] = digest(bytes);
  }
  async function writePack(directory, value, contentVersion) {
    const next = structuredClone(base);
    next.contentVersion = contentVersion;
    async function asset(name, value) {
      const bytes = Buffer.from(JSON.stringify(value));
      const path = `${contentVersion}/${name}.json`;
      await save(join(directory, path), bytes);
      return { path, bytes: bytes.length, sha256: digest(bytes) };
    }
    next.core = await asset("core", value);
    next.locales = {};
    for (const [locale, original] of Object.entries(locales)) {
      const translated = structuredClone(original);
      translated.contentVersion = contentVersion;
      next.locales[locale] = await asset(locale, translated);
    }
    const path = join(directory, "manifest.json");
    await save(path, `${JSON.stringify(next, null, 2)}\n`);
    return path;
  }
  await mkdir(output, { recursive: true });
  // Exclusive child directories make a competing call fail before it writes files.
  await mkdir(faultPublicDirectory);
  let historyCreated = false;
  try {
    await mkdir(historyDirectory);
    historyCreated = true;
    for (const asset of assets) await save(join(faultPublicDirectory, asset.path), asset.bytes);
    const faultManifest = await writePack(join(faultPublicDirectory, "packs"), fault, faultVersion);
    const historyManifest = await writePack(historyDirectory, history, base.contentVersion);
    const proof = {
      baseManifest: manifestPath,
      baseContentVersion: base.contentVersion,
      faultManifest,
      faultContentVersion: faultVersion,
      faultExtraEvents: faults,
      faultPublicDirectory,
      historyManifest,
      historyOnlySemanticChange: { path: "network.sameHostMs", before, after },
      locales: Object.keys(locales),
      publicAssets: assets.map(({ path, bytes }) => ({
        path,
        bytes: bytes.length,
        sha256: digest(bytes),
      })),
      inputSha256: inputHashes,
      outputSha256: outputHashes,
      limits: [
        "The final faults are explicit test input. They do not prove production final failure.",
        "The history pack keeps all version labels and changes only network.sameHostMs.",
        "No service or browser was started.",
      ],
    };
    const proofFile = join(output, "proof.json");
    await writeFile(proofFile, `${JSON.stringify(proof, null, 2)}\n`, { flag: "wx" });
    return { faultManifest, historyManifest, faultPublicDirectory, proof, proofFile };
  } catch (error) {
    await rm(faultPublicDirectory, { recursive: true, force: true });
    if (historyCreated) await rm(historyDirectory, { recursive: true, force: true });
    throw error;
  }
}
