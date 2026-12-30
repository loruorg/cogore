import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { cp, lstat, mkdir, readdir, readFile, realpath, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { Script } from "node:vm";
import ts from "typescript";
import { workQueueOrigin } from "../tests/e2e/support/work-queue-history-backend.mjs";
import { snapshotHistoryShell } from "../tests/e2e/support/work-queue-history-controller.mjs";
import { prepareWorkQueueTestPacks } from "../tests/e2e/support/work-queue-test-packs.mjs";
import { workQueueV2ContentFiles } from "../tests/e2e/work-queue-v2-account.mjs";
import { checkE2EOrigins, e2eOriginEnvironment, resolveE2EOrigins } from "./e2e-origins.mjs";
import { copyQueuePathAssets } from "./e2e-queue-path-assets.mjs";
import { readHistoryRegistry, verifyPublishedHistory } from "./work-queue-history-verify.mjs";

// Tool scripts support plain Node 22.12, which does not strip TypeScript by default.
// Compile only the trusted generated schema with the pinned local compiler.
const schemaFile = new URL("../packages/schema/generated/validators.ts", import.meta.url);
const schemaRequire = createRequire(schemaFile);
assert.equal(ts.version, "6.0.3");
const compiledSchema = ts.transpileModule(await readFile(schemaFile, "utf8"), {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS },
  reportDiagnostics: true,
});
assert.ok(
  !compiledSchema.diagnostics?.some(({ category }) => category === ts.DiagnosticCategory.Error),
);
const schemaExports = {};
new Script(`(function(exports, require) {${compiledSchema.outputText}\n})`, {
  filename: schemaFile.pathname,
}).runInThisContext()(schemaExports, (name) => {
  assert.equal(name, "valibot");
  return schemaRequire(name);
});
const { BoardSnapshotSchema } = schemaExports;
const { parse } = schemaRequire("valibot");

export const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const localServices = {
  TEST_DATABASE_URL: "postgres://cogore:local-development-only@127.0.0.1:55432/cogore",
  TEST_REDIS_URL: "redis://127.0.0.1:56379",
  TEST_SMTP_HOST: "127.0.0.1",
  TEST_SMTP_PORT: "51025",
  TEST_MAILPIT_URL: "http://127.0.0.1:8025",
};
const json = async (file) => JSON.parse(await readFile(file, "utf8"));
const info = async (file) => ({ path: file, sha256: digest(await readFile(file)) });
const canonical = (value) =>
  JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : item,
  );
const relativePath = (name) =>
  typeof name === "string" &&
  !path.isAbsolute(name) &&
  !name.includes("\\") &&
  name.split("/").every((part) => part && part !== "." && part !== "..");
async function save(file, bytes) {
  await mkdir(path.dirname(file), { recursive: true });
  await writeFile(file, bytes, { flag: "wx" });
  return file;
}
async function saveJson(file, value) {
  return save(file, `${JSON.stringify(value, null, 2)}\n`);
}

export async function checkedPack(manifestFile, schema) {
  const manifest = await json(manifestFile),
    root = await realpath(path.dirname(manifestFile));
  assert.equal(manifest.schema, 1);
  const values = {},
    assets = new Map();
  for (const [name, asset] of [["core", manifest.core], ...Object.entries(manifest.locales)]) {
    assert.ok(relativePath(asset.path));
    const file = await realpath(path.join(root, asset.path));
    assert.ok(file.startsWith(root + path.sep));
    const bytes = await readFile(file);
    assert.equal(bytes.length, asset.bytes);
    assert.equal(digest(bytes), asset.sha256);
    const value = JSON.parse(bytes);
    assert.equal(value.contentVersion, manifest.contentVersion);
    if (name !== "core") assert.equal(value.locale, name);
    values[name] = value;
    assets.set(asset.path, bytes);
  }
  const core = values.core,
    stages = core.challenges?.["work-queue"]?.spec?.stages;
  assert.equal(stages?.length, 6);
  assert.ok(
    stages.every(
      ({ level }) => level.lab?.kind === "workQueue" && level.lab.source.schema === schema,
    ),
  );
  assert.equal(core.catalog.version, "1");
  if (schema === 1) assert.equal(core.workQueueV2Catalog, undefined);
  else {
    assert.equal(core.workQueueV2Catalog?.version, "work-queue-v2");
    assert.equal(Object.keys(core.workQueueV2Catalog.parts).length, 6);
  }
  return { manifest, core, values, assets };
}

/** Copy only regular assets; the selected checked pack replaces public packs. */
export async function publicCopy(source, output, manifestFile) {
  await mkdir(output);
  async function copy(directory, target, top = false) {
    for (const entry of await readdir(directory, { withFileTypes: true })) {
      if (top && entry.name === "packs") continue;
      assert.ok(!entry.isSymbolicLink(), "Public assets cannot redirect a test build.");
      const dest = path.join(target, entry.name),
        file = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        await mkdir(dest);
        await copy(file, dest);
      } else {
        assert.ok(entry.isFile());
        await cp(file, dest, { errorOnExist: true, force: false });
      }
    }
  }
  await copy(source, output, true);
  const manifest = await json(manifestFile);
  for (const asset of [manifest.core, ...Object.values(manifest.locales)]) {
    assert.ok(relativePath(asset.path));
    const bytes = await readFile(path.join(path.dirname(manifestFile), asset.path));
    assert.equal(digest(bytes), asset.sha256);
    assert.equal(bytes.length, asset.bytes);
    await save(path.join(output, "packs", asset.path), bytes);
  }
  await save(path.join(output, "packs/manifest.json"), await readFile(manifestFile));
  return output;
}

export async function preparePublishedV1({ root, output, registry }) {
  const sourceDirectory = path.join(root, "packages/sim/history/work-queue-v1");
  await verifyPublishedHistory({ registry, sourceDirectory });
  const entry = registry.entries[0],
    runtime = path.join(sourceDirectory, entry.runtimeId);
  const fixture = path.join(root, "crates/cli/tests/fixtures/work-queue-v1");
  const author = await json(path.join(fixture, "manifest.json"));
  assert.equal(Object.keys(author.files).length, 26);
  for (const [name, expected] of Object.entries(author.files)) {
    assert.ok(relativePath(name));
    const bytes = await readFile(path.join(fixture, name));
    assert.equal(bytes.length, expected.bytes);
    assert.equal(digest(bytes), expected.sha256);
  }
  const manifest = {
    schema: 1,
    contentVersion: entry.identity.contentVersion,
    simVersion: entry.identity.simVersion,
    core: null,
    locales: {},
  };
  const descriptorResources = {};
  for (const [locale, file] of [["core", entry.core], ...Object.entries(entry.locales)]) {
    assert.equal(file, `packs/${entry.identity.contentVersion}/${locale}.json`);
    const bytes = await readFile(path.join(runtime, file));
    const asset = { path: file.slice("packs/".length), bytes: bytes.length, sha256: digest(bytes) };
    assert.equal(asset.sha256, entry.resources[file].sha256);
    await save(path.join(output, file), bytes);
    descriptorResources[file] = { bytes: bytes.length, sha256: asset.sha256 };
    if (locale === "core") manifest.core = asset;
    else manifest.locales[locale] = asset;
  }
  const reference = "packages/content/challenges/work-queue.ref.json";
  const board = await readFile(path.join(fixture, "challenges/work-queue.ref.json"));
  await save(path.join(output, reference), board);
  descriptorResources[reference] = { bytes: board.length, sha256: digest(board) };
  const manifestFile = await saveJson(path.join(output, "packs/manifest.json"), manifest);
  await checkedPack(manifestFile, 1);
  await saveJson(path.join(output, "bundle.json"), {
    schema: 1,
    kind: "published-history-test-inputs",
    bundleId: entry.key,
    runtimeId: entry.runtimeId,
    identity: entry.identity,
    resources: descriptorResources,
  });
  return { manifest: manifestFile, archiveDirectory: output, wasm: path.join(runtime, "wasm") };
}

/**
 * The archived V1 runtime has the core and labs modules only. The current worker names the
 * extended module in a plain import, so the site build needs that file too. V1 levels never
 * load it; the archived core and labs bytes stay as they are.
 */
async function historyWasm(archived, target, current) {
  await cp(archived, target, { recursive: true, errorOnExist: true, force: false });
  for (const folder of ["ext", "labs"]) {
    const present = await lstat(path.join(target, folder)).catch(() => null);
    if (!present)
      await cp(path.join(current, folder), path.join(target, folder), { recursive: true });
  }
  return target;
}

/** Compare the complete board after the generated Rust schema applies its defaults. */
export function validateQueueAuthor(author, current) {
  const challenge = current.core.challenges["work-queue"];
  assert.equal(author.stages.length, 6);
  assert.deepEqual(
    author.stages.map(({ id }) => id),
    challenge.spec.stages.map(({ id }) => id),
    "The authored and built stage order must match.",
  );
  assert.deepEqual(
    Object.keys(challenge.stages).sort(),
    author.stages.map(({ id }) => id).sort(),
    "The built stage set must match the author.",
  );
  for (const stage of author.stages) {
    const built = challenge.stages[stage.id].spec;
    assert.equal(canonical(stage.level.lab), canonical(built.lab));
    assert.equal(
      canonical(parse(BoardSnapshotSchema, stage.level.given)),
      canonical(parse(BoardSnapshotSchema, built.given)),
      `The authored and built board must match for ${stage.id}.`,
    );
    assert.equal(stage.level.priceTable, built.priceTable);
  }
}

async function readQueueContent(root, current) {
  const content = new Map();
  for (const name of workQueueV2ContentFiles)
    content.set(name, await readFile(path.join(root, "packages/content", name)));
  validateQueueAuthor(JSON.parse(content.get("challenges/work-queue.json")), current);
  return content;
}

function buildApiOrigin(env) {
  const origin = workQueueOrigin(env?.PUBLIC_API_URL);
  assert.ok(Number(new URL(origin).port) > 0, "The build API port must be positive.");
  return origin;
}

/** All build inputs are tracked data or outputs of the current native builders. */
export async function prepareQueueInputs(
  {
    root,
    env,
    run,
    publicDirectory,
    manifest,
    baselineDist,
    output,
    v1ResultFile,
    v1WasmDirectory,
    apiBinary,
    pathRegistryDirectory = path.join(root, "packages/sim/src/path-builds"),
  },
  dependencies = {},
) {
  assert.ok(
    typeof v1WasmDirectory === "string" && path.isAbsolute(v1WasmDirectory),
    "The V1 shell needs its pinned-resource module directory.",
  );
  const current = await checkedPack(manifest, 2);
  const content = await readQueueContent(root, current);
  // The served shells and their real API must use the same explicit origin.
  buildApiOrigin(env);
  env = e2eOriginEnvironment(resolveE2EOrigins(env), env);
  const v1 = await json(v1ResultFile);
  assert.equal(v1.kind, "work-queue-v1-test-pack");
  assert.equal(v1.modelVersion, "work-queue/1");
  assert.equal(digest(await readFile(v1.manifest)), v1.manifestSha256);
  await checkedPack(v1.manifest, 1);
  const registry = await readHistoryRegistry(
    path.join(root, "apps/web/src/features/challenges/history/registry.generated.ts"),
  );
  assert.deepEqual(
    Object.keys(current.manifest.locales).sort(),
    Object.keys(registry.entries[0].locales).sort(),
  );
  const history = await preparePublishedV1({
    root,
    output: path.join(output, "history-source"),
    registry,
  });
  const registryFile = await saveJson(path.join(output, "registry.json"), registry);
  const emptyRegistry = { schema: 1, version: digest("[]"), entries: [] };
  const emptyRegistryFile = await saveJson(path.join(output, "empty-registry.json"), emptyRegistry);
  const emptyModule = await save(
    path.join(output, "empty-registry.ts"),
    `export const historyRegistry = ${JSON.stringify(emptyRegistry)} as const;\n`,
  );
  // Vite passes resolve.alias to its separate service-worker build too.
  const queueConfig = path.join(root, "apps/web/test/queue/astro.config.mjs");
  const emptyConfig = await save(
    path.join(output, "empty-astro.config.mjs"),
    `import normal from ${JSON.stringify(pathToFileURL(queueConfig).href)};\nconst prior=normal.vite.resolve?.alias??[];\nexport default {...normal,vite:{...normal.vite,resolve:{...normal.vite.resolve,alias:[{find:"./registry.generated",replacement:${JSON.stringify(emptyModule)}},...(Array.isArray(prior)?prior:Object.entries(prior).map(([find,replacement])=>({find,replacement})))]}}};\n`,
  );
  async function web(
    label,
    selectedManifest,
    assets,
    wasm = env.COGORE_WASM_DIR,
    config = queueConfig,
  ) {
    const copiedManifest = path.join(assets, "packs/manifest.json");
    assert.deepEqual(await readFile(copiedManifest), await readFile(selectedManifest));
    await copyQueuePathAssets({
      registryDirectory: pathRegistryDirectory,
      packsDirectory: path.dirname(manifest),
      publicDirectory,
      outputPacksDirectory: path.join(assets, "packs"),
      ordinaryManifestFile: copiedManifest,
    });
    const dist = path.join(output, `${label}-web`),
      buildEnv = {
        ...env,
        COGORE_CHALLENGE_MODE: "development",
        COGORE_CONTENT_PACKS_DIR: path.join(assets, "packs"),
        COGORE_WEB_PUBLIC_DIR: assets,
        COGORE_WEB_OUT_DIR: dist,
        COGORE_BUNDLE_SIZE_RECORD: path.join(output, `${label}-bundle-sizes.json`),
        COGORE_WASM_DIR: wasm,
      };
    delete buildEnv.COGORE_PREREQUISITE_PACKS_DIR;
    // publicCopy already includes the checked images when the pack has not changed.
    if (selectedManifest !== manifest) {
      const images = await run(process.execPath, ["tools/seo-images.mjs"], {
        cwd: root,
        env: buildEnv,
      });
      if (images !== 0) throw Error(`The ${label} E2E image build failed.`);
    }
    const code = await run(
      "pnpm",
      [
        "--filter",
        "@cogore/web",
        "exec",
        "astro",
        "build",
        "--config",
        path.relative(path.join(root, "apps/web"), config),
      ],
      { cwd: root, env: buildEnv },
    );
    if (code !== 0) throw Error(`The ${label} E2E web build failed.`);
    return dist;
  }
  const v1Public = await publicCopy(publicDirectory, path.join(output, "v1-public"), v1.manifest);
  const v1Dist = await web("v1", v1.manifest, v1Public, v1WasmDirectory);
  const variants = await (dependencies.preparePacks ?? prepareWorkQueueTestPacks)({
    manifest: v1.manifest,
    publicDirectory: v1Public,
    outputDirectory: path.join(output, "v1-variants"),
  });
  const faultDist = await web(
    "v1-fault",
    variants.faultManifest,
    variants.faultPublicDirectory,
    v1WasmDirectory,
  );
  const historyPublic = await publicCopy(
    publicDirectory,
    path.join(output, "history-v1-public"),
    history.manifest,
  );
  const historyDist = await web(
    "history-v1",
    history.manifest,
    historyPublic,
    await historyWasm(
      history.wasm,
      path.join(output, "history-v1-wasm"),
      path.resolve(root, env.COGORE_WASM_DIR ?? "packages/sim/wasm"),
    ),
  );
  const emptyPublic = await publicCopy(
    publicDirectory,
    path.join(output, "empty-public"),
    manifest,
  );
  const emptyDist = await web(
    "history-empty",
    manifest,
    emptyPublic,
    env.COGORE_WASM_DIR,
    emptyConfig,
  );
  const replacementPublic = await publicCopy(
    publicDirectory,
    path.join(output, "replacement-public"),
    manifest,
  );
  // The service worker lists only its precache and the build files under _astro/ and packs/
  // (apps/web/pwa-precache.mjs). A marker there changes the service worker of this build.
  await saveJson(path.join(replacementPublic, "packs/e2e-sw-replacement.json"), {
    schema: 1,
    generation: 2,
  });
  const replacementDist = await web("history-replacement", manifest, replacementPublic);
  assert.notEqual(
    digest(await readFile(path.join(baselineDist, "sw.js"))),
    digest(await readFile(path.join(replacementDist, "sw.js"))),
    "The explicit replacement build must change the service worker.",
  );
  const contentDirectory = path.join(output, "v2-content"),
    contentFiles = {};
  for (const [name, bytes] of content) {
    await save(path.join(contentDirectory, name), bytes);
    contentFiles[name] = digest(bytes);
  }
  return writeQueueInputMetadata(
    {
      root,
      env,
      current,
      manifest,
      baselineDist,
      output,
      v1,
      history,
      registryFile,
      emptyRegistryFile,
      apiBinary,
      contentDirectory,
      contentFiles,
      v1Dist,
      faultDist,
      variants,
      historyDist,
      emptyDist,
      replacementDist,
    },
    dependencies,
  );
}

/** Write metadata for checked build outputs. This function does not run a build. */
export async function writeQueueInputMetadata({
  root,
  env,
  current,
  manifest,
  baselineDist,
  output,
  v1,
  history,
  registryFile,
  emptyRegistryFile,
  apiBinary,
  contentDirectory,
  contentFiles,
  v1Dist,
  faultDist,
  variants,
  historyDist,
  emptyDist,
  replacementDist,
}) {
  assert.deepEqual(Object.keys(contentFiles).sort(), [...workQueueV2ContentFiles].sort());
  for (const [name, expected] of Object.entries(contentFiles))
    assert.equal(digest(await readFile(path.join(contentDirectory, name))), expected);
  validateQueueAuthor(
    await json(path.join(contentDirectory, "challenges/work-queue.json")),
    current,
  );
  const apiUrl = buildApiOrigin(env);
  const origins = resolveE2EOrigins(env);
  const shared = {
    schema: 1,
    origins,
    manifest,
    manifestSha256: digest(await readFile(manifest)),
    faultManifest: manifest,
    faultManifestSha256: digest(await readFile(manifest)),
    historyManifest: manifest,
    historyManifestSha256: digest(await readFile(manifest)),
    baselineDist,
    faultDist: baselineDist,
  };
  const v2File = await saveJson(path.join(output, "v2-inputs.json"), {
    ...shared,
    contentDirectory,
    contentFiles,
  });
  const authorManifest = await json(path.join(v1.contentDirectory, "manifest.json"));
  const v1Metadata = {
    schema: 1,
    origins,
    modelVersion: "work-queue/1",
    manifest: v1.manifest,
    manifestSha256: v1.manifestSha256,
    baselineDist: v1Dist,
    faultDist,
    faultManifest: variants.faultManifest,
    historyManifest: variants.historyManifest,
    faultManifestSha256: digest(await readFile(variants.faultManifest)),
    historyManifestSha256: digest(await readFile(variants.historyManifest)),
    contentDirectory: v1.contentDirectory,
    contentFiles: Object.fromEntries(
      Object.entries(authorManifest.files).map(([name, row]) => [name, row.sha256]),
    ),
  };
  const v1File = await saveJson(path.join(output, "v1-inputs.json"), v1Metadata);
  const modes = {};
  for (const [name, shell] of [
    ["v1", historyDist],
    ["v2", baselineDist],
    ["empty", emptyDist],
    ["replacement", replacementDist],
  ]) {
    const reg = name === "empty" ? emptyRegistryFile : registryFile;
    modes[name] = {
      shell,
      shellSha256: (await snapshotHistoryShell(shell)).sha256,
      registryFile: reg,
      registrySha256: digest(await readFile(reg)),
      ...(["v1", "v2"].includes(name)
        ? {
            binary: apiBinary,
            binarySha256: digest(await readFile(apiBinary)),
            manifest: name === "v1" ? history.manifest : manifest,
            manifestSha256: digest(await readFile(name === "v1" ? history.manifest : manifest)),
          }
        : {}),
    };
  }
  const messages = path.join(root, "packages/i18n/messages"),
    messageHashes = {};
  for (const locale of Object.keys(current.manifest.locales))
    messageHashes[locale] = digest(await readFile(path.join(messages, `${locale}.json`)));
  const historyFile = await saveJson(path.join(output, "history-inputs.json"), {
    schema: 1,
    origins,
    archiveDirectory: history.archiveDirectory,
    archiveDescriptorSha256: digest(
      await readFile(path.join(history.archiveDirectory, "bundle.json")),
    ),
    registryFile,
    registrySha256: digest(await readFile(registryFile)),
    v1MessagesFile: path.join(messages, "en.json"),
    v1MessagesSha256: messageHashes.en,
    historyMessagesDirectory: messages,
    historyMessagesSha256: messageHashes,
    siteUrl: origins.primary,
    apiUrl,
    modes,
  });
  return {
    v1Metadata,
    queueInputs: {
      schema: 1,
      origins,
      services: Object.fromEntries(
        Object.entries(localServices).map(([key, value]) => [key, env[key] ?? value]),
      ),
      v1: await info(v1File),
      v2: await info(v2File),
      history: await info(historyFile),
      api: await info(apiBinary),
    },
  };
}

export async function queueRunEnvironment(
  env,
  root = process.cwd(),
  selection = { v1: true, v2: true, history: true },
) {
  const required = [
    ...(selection.v1 || selection.focused === false ? [["v1", "WORK_QUEUE_E2E_METADATA"]] : []),
    ...(selection.v2 ? [["v2", "WORK_QUEUE_V2_RUN_INPUTS"]] : []),
    ...(selection.history ? [["history", "WORK_QUEUE_HISTORY_RUN_INPUTS"]] : []),
  ];
  let record;
  try {
    record = await json(path.join(root, ".local/e2e-queue-inputs.json"));
  } catch (error) {
    if (error.code === "ENOENT")
      throw Error("Missing saved E2E build inputs. Run the complete E2E build first.");
    throw error;
  }
  assert.equal(record.schema, 1);
  const origins = checkE2EOrigins(record.origins, env);
  const result = e2eOriginEnvironment(origins, env);
  for (const key of Object.keys(localServices)) if (!env[key]) result[key] = record.services?.[key];
  for (const [field, key] of [...required, ["api", "TEST_API_BINARY"]]) {
    const entry = record[field];
    assert.ok(entry && /^[a-f0-9]{64}$/.test(entry.sha256), `Missing fixed queue input: ${field}`);
    assert.ok(path.isAbsolute(entry.path));
    const selected = env[key] ?? entry.path;
    assert.ok(path.isAbsolute(selected));
    assert.ok((await lstat(selected)).isFile());
    const bytes = await readFile(selected);
    assert.equal(digest(bytes), entry.sha256, "The fixed queue build input changed.");
    if (field !== "api") {
      const input = JSON.parse(bytes);
      assert.deepEqual(checkE2EOrigins(input.origins, result), origins);
      if (field === "history") {
        assert.equal(input.siteUrl, origins.primary);
        assert.equal(input.apiUrl, origins.api);
      }
    }
    result[key] = selected;
  }
  return result;
}
