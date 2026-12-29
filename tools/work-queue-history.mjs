import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstat, mkdir, readdir, readFile, realpath, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import ts from "typescript";

export const ARCHIVE_ID = "6f3fc8da0450f4870d3a0e82215156de2750ac07d2b1db7506f643519061f7d3";
const BUNDLE_SHA = "0cd49160d75580e3620f8e4c39f5b1ce979287e0105a08ba279f7cc3312c6913";
const VALIBOT_SHA = "cc7a8f7551082a19178f8e553e34fd23bea774113e3bcc4b914abc91f19a5cd0";
const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"];
const moduleFiles = [
  "wasm/cogore_sim_wasm.js",
  "wasm/cogore_sim_wasm_bg.wasm",
  "wasm/labs/cogore_sim_labs_wasm.js",
  "wasm/labs/cogore_sim_labs_wasm_bg.wasm",
];
const sha = (value) => createHash("sha256").update(value).digest("hex");
const canonical = (value) =>
  JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : item,
  );
const descriptor = (value) => ({ bytes: value.byteLength, sha256: sha(value) });
const mime = (file) =>
  file.endsWith(".wasm")
    ? "application/wasm"
    : file.endsWith(".json")
      ? "application/json"
      : "text/javascript";

export async function resolvedDestination(target) {
  let parent = path.resolve(target);
  const suffix = [];
  for (;;) {
    try {
      return path.join(await realpath(parent), ...suffix.reverse());
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      const next = path.dirname(parent);
      assert.notEqual(next, parent);
      suffix.push(path.basename(parent));
      parent = next;
    }
  }
}
export function checkedImports(resources) {
  const imports = {};
  for (const [file, data] of resources) {
    if (!/\.m?js$/.test(file)) continue;
    const syntax = ts.createSourceFile(
      file,
      data.toString("utf8"),
      ts.ScriptTarget.ES2022,
      true,
      ts.ScriptKind.JS,
    );
    const targets = [];
    const check = (specifier) => {
      assert.ok(
        ts.isStringLiteral(specifier),
        "History module imports must be static string paths.",
      );
      const value = specifier.text;
      assert.ok(
        value.startsWith("./") || value.startsWith("../"),
        "History modules cannot import outside URLs or packages.",
      );
      const target = path.posix.normalize(path.posix.join(path.posix.dirname(file), value));
      assert.ok(
        !target.startsWith("../") && resources.has(target),
        `Missing history import: ${file} -> ${value}`,
      );
      targets.push(target);
    };
    const visit = (node) => {
      if ((ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) && node.moduleSpecifier)
        check(node.moduleSpecifier);
      if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) {
        assert.equal(node.arguments.length, 1);
        check(node.arguments[0]);
      }
      if (
        (ts.isCallExpression(node) || ts.isNewExpression(node)) &&
        ts.isIdentifier(node.expression)
      )
        assert.ok(
          !["eval", "Function"].includes(node.expression.text),
          "History cannot evaluate runtime code.",
        );
      if (
        ts.isNewExpression(node) &&
        ts.isIdentifier(node.expression) &&
        node.expression.text === "URL" &&
        node.arguments?.length === 2 &&
        ts.isStringLiteral(node.arguments[0])
      ) {
        const value = node.arguments[0].text;
        if (value.endsWith(".wasm")) {
          const target = path.posix.normalize(path.posix.join(path.posix.dirname(file), value));
          assert.ok(
            !target.startsWith("../") && resources.has(target),
            "Missing checked WASM import",
          );
          targets.push(target);
        }
      }
      ts.forEachChild(node, visit);
    };
    visit(syntax);
    imports[file] = targets;
  }
  return imports;
}

export async function prepareWorkQueueHistory({
  archiveDirectory,
  outputDirectory,
  registryFile,
  sourceDirectory = fileURLToPath(new URL("../packages/sim/history-v1/", import.meta.url)),
  projectDirectory = process.cwd(),
}) {
  const archiveRoot = await realpath(archiveDirectory),
    output = await resolvedDestination(outputDirectory),
    registryTarget = await resolvedDestination(registryFile);
  for (const target of [output, registryTarget])
    assert.ok(
      target !== archiveRoot && !target.startsWith(archiveRoot + path.sep),
      "Build output cannot enter the immutable archive.",
    );
  assert.ok((await lstat(path.join(archiveRoot, "bundle.json"))).size <= 64 * 1024);
  const raw = await readFile(path.join(archiveRoot, "bundle.json"));
  assert.equal(sha(raw), BUNDLE_SHA, "Only the reviewed archive descriptor is allowed.");
  const bundle = JSON.parse(raw);
  assert.equal(bundle.bundleId, ARCHIVE_ID);
  assert.equal(
    sha(canonical({ schema: 1, identity: bundle.identity, resources: bundle.resources })),
    ARCHIVE_ID,
  );
  assert.equal(Object.keys(bundle.resources).length, 198);
  let total = 0;
  const bytes = new Map();
  for (const [file, expected] of Object.entries(bundle.resources)) {
    assert.ok(!file.startsWith("/") && !file.split("/").includes("..") && !file.includes("\\"));
    assert.ok(
      Number.isSafeInteger(expected.bytes) &&
        expected.bytes > 0 &&
        expected.bytes <= 2 * 1024 * 1024,
    );
    total += expected.bytes;
    assert.ok(total <= 8 * 1024 * 1024);
    const target = path.join(archiveRoot, file);
    const stat = await lstat(target);
    assert.ok(stat.isFile());
    assert.equal(stat.size, expected.bytes);
    assert.ok((await realpath(target)).startsWith(archiveRoot + path.sep));
    const data = await readFile(target);
    assert.deepEqual(descriptor(data), expected, file);
    bytes.set(file, data);
  }
  const core = `packs/${bundle.identity.contentVersion}/core.json`;
  const resources = new Map();
  for (const file of [
    ...moduleFiles,
    core,
    ...locales.map((locale) => `packs/${bundle.identity.contentVersion}/${locale}.json`),
  ]) {
    assert.ok(bytes.has(file));
    resources.set(file, bytes.get(file));
  }
  const require = createRequire(path.join(projectDirectory, "apps/web/package.json"));
  const dependency = await readFile(
    path.join(path.dirname(require.resolve("valibot")), "index.mjs"),
  );
  assert.equal(sha(dependency), VALIBOT_SHA, "The archived validator dependency changed.");
  assert.equal(ts.version, "6.0.3", "The archive validator compiler changed.");
  const validatorSource = bytes.get("packages/schema/generated/validators.ts").toString("utf8");
  assert.equal((validatorSource.match(/from 'valibot'/g) ?? []).length, 1);
  const validators = ts.transpileModule(
    validatorSource.replace("from 'valibot'", "from './valibot.mjs'"),
    {
      compilerOptions: {
        target: ts.ScriptTarget.ES2022,
        module: ts.ModuleKind.ESNext,
        removeComments: false,
      },
      reportDiagnostics: true,
    },
  );
  assert.ok(!validators.diagnostics?.some((d) => d.category === ts.DiagnosticCategory.Error));
  resources.set("schema/valibot.mjs", dependency);
  resources.set("schema/validators.mjs", Buffer.from(validators.outputText));
  for (const file of ["engine.mjs", "worker.mjs"])
    resources.set(file, await readFile(path.join(sourceDirectory, file)));
  const authority = {
    archiveKey: ARCHIVE_ID,
    identity: bundle.identity,
    core,
    resources: Object.fromEntries(
      [...resources]
        .filter(([file]) => file.endsWith(".wasm") || file === core)
        .map(([file, data]) => [file, descriptor(data)]),
    ),
  };
  resources.set("authority.mjs", Buffer.from(`export const archive = ${canonical(authority)};\n`));
  const imports = checkedImports(resources);
  const descriptors = Object.fromEntries(
    [...resources]
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([file, data]) => [file, { ...descriptor(data), mime: mime(file) }]),
  );
  assert.ok(
    resources.size <= 32 &&
      [...resources.values()].reduce((n, b) => n + b.length, 0) <= 8 * 1024 * 1024,
  );
  const inputs = {
    archiveId: ARCHIVE_ID,
    validatorSourceSha256: sha(validatorSource),
    valibotSha256: VALIBOT_SHA,
    typescriptVersion: ts.version,
    resources: descriptors,
  };
  const runtimeId = sha(canonical(inputs));
  const prefix = `/history/work-queue-v1/${runtimeId}/`;
  const entry = {
    key: ARCHIVE_ID,
    runtimeId,
    prefix,
    identity: bundle.identity,
    resources: descriptors,
    worker: "worker.mjs",
    core,
    locales: Object.fromEntries(
      locales.map((locale) => [locale, `packs/${bundle.identity.contentVersion}/${locale}.json`]),
    ),
  };
  // All resources are known before the ID is computed. No resource embeds its own runtime ID.
  const registry = { schema: 1, version: sha(canonical([entry])), entries: [entry] };
  const out = path.join(output, "history/work-queue-v1", runtimeId);
  assert.equal(
    await resolvedDestination(out),
    out,
    "Output parents cannot redirect the immutable runtime.",
  );
  const old = await readdir(out).catch((error) => {
    if (error.code === "ENOENT") return [];
    throw error;
  });
  assert.equal(old.length, 0, "Never replace an immutable runtime directory.");
  await mkdir(out, { recursive: true });
  for (const [file, data] of resources) {
    const dest = path.join(out, file);
    await mkdir(path.dirname(dest), { recursive: true });
    await writeFile(dest, data, { flag: "wx" });
  }
  await mkdir(path.dirname(registryFile), { recursive: true });
  await writeFile(
    registryFile,
    `// Generated from the reviewed immutable V1 archive.\nexport const historyRegistry = ${JSON.stringify(registry, null, 2)} as const;\n`,
    { flag: "wx" },
  );
  const proof = {
    schema: 1,
    archiveId: ARCHIVE_ID,
    archiveDescriptorSha256: BUNDLE_SHA,
    checkedPrivateResources: 198,
    publicFiles: resources.size,
    runtimeId,
    registryVersion: registry.version,
    inputs,
    imports,
    publicIncludesEvidence: false,
    publicIncludesNativeFixtures: false,
  };
  return { registry, outputDirectory: out, registryFile, proof };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const [archiveDirectory, outputDirectory, registryFile] = process.argv.slice(2);
  assert.ok(
    archiveDirectory && outputDirectory && registryFile,
    "Pass the archive, empty public output and new registry file.",
  );
  const result = await prepareWorkQueueHistory({ archiveDirectory, outputDirectory, registryFile });
  console.log(JSON.stringify(result.proof, null, 2));
}
