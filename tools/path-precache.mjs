import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, lstatSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import path from "node:path";
import ts from "typescript";
import { pathBuildRegistry } from "./path-build-registry.mjs";
import { checkedPathModuleAssets, isSharedPathModule } from "./path-resource-modules.mjs";

const META = 64 * 1024;
const RESOURCE = 2 * 1024 * 1024;
const CORE = 32 * 1024 * 1024;
const POLICIES = 8 * 1024 * 1024;
const sha = (value) => createHash("sha256").update(value).digest("hex");
const decode = (value) => new TextDecoder("utf-8", { fatal: true }).decode(value);
function keys(value, expected) {
  assert.ok(value && typeof value === "object" && !Array.isArray(value));
  assert.deepEqual(Object.keys(value).sort(), [...expected].sort());
}
function relative(name) {
  assert.equal(typeof name, "string");
  assert.match(name, /^[A-Za-z0-9_./-]{1,512}$/u);
  assert.ok(name.split("/").every((part) => part && part !== "." && part !== ".."));
  return name;
}
function descriptor(row, limit) {
  keys(row, ["path", "bytes", "sha256"]);
  relative(row.path);
  assert.ok(Number.isSafeInteger(row.bytes) && row.bytes > 0 && row.bytes <= limit);
  assert.match(row.sha256, /^[a-f0-9]{64}$/u);
  return row;
}
function boundedFile(root, file, limit) {
  const resolved = realpathSync(file);
  assert.ok(resolved.startsWith(root + path.sep), "Asset must stay in its fixed local root.");
  const stat = lstatSync(resolved);
  assert.ok(stat.isFile() && stat.size > 0 && stat.size <= limit);
  const bytes = readFileSync(resolved);
  assert.equal(bytes.length, stat.size);
  return bytes;
}
function literal(node, depth = 0) {
  assert.ok(depth <= 16, "Generated data exceeds its depth bound.");
  if (ts.isSatisfiesExpression(node) || ts.isParenthesizedExpression(node))
    return literal(node.expression, depth + 1);
  if (ts.isCallExpression(node)) {
    assert.ok(ts.isPropertyAccessExpression(node.expression));
    assert.equal(node.expression.expression.getText(), "Object");
    assert.equal(node.expression.name.text, "freeze");
    assert.equal(node.arguments.length, 1);
    return literal(node.arguments[0], depth + 1);
  }
  if (ts.isStringLiteral(node)) return node.text;
  if (ts.isNumericLiteral(node)) return Number(node.text);
  if (ts.isArrayLiteralExpression(node)) {
    assert.ok(node.elements.length <= 1024);
    return node.elements.map((value) => literal(value, depth + 1));
  }
  assert.ok(ts.isObjectLiteralExpression(node), "Only generated literal data is accepted.");
  assert.ok(node.properties.length <= 1024);
  const result = Object.create(null);
  for (const property of node.properties) {
    assert.ok(ts.isPropertyAssignment(property));
    assert.ok(ts.isIdentifier(property.name) || ts.isStringLiteral(property.name));
    const name = property.name.text;
    assert.ok(!Object.hasOwn(result, name), "Duplicate data field.");
    result[name] = literal(property.initializer, depth + 1);
  }
  return result;
}
function json(bytes) {
  const text = decode(bytes);
  JSON.parse(text);
  const parsed = ts.parseJsonText("data.json", text);
  assert.equal(parsed.parseDiagnostics.length, 0);
  return literal(parsed.statements[0].expression);
}
function registry(bytes, filename) {
  const source = decode(bytes);
  const ast = ts.createSourceFile(filename, source, ts.ScriptTarget.ES2022, true, ts.ScriptKind.TS);
  assert.equal(ast.parseDiagnostics.length, 0);
  assert.equal(ast.statements.length, 3);
  assert.ok(ts.isImportDeclaration(ast.statements[0]));
  const declarations = ast.statements.slice(1).map((statement) => {
    assert.ok(ts.isVariableStatement(statement));
    assert.equal(statement.declarationList.declarations.length, 1);
    return statement.declarationList.declarations[0];
  });
  assert.equal(declarations[0].name.getText(), "PATH_BUILD");
  assert.equal(declarations[1].name.getText(), "PATH_LEVEL_IDS");
  const fixed = declarations[0].initializer;
  assert.ok(ts.isSatisfiesExpression(fixed));
  assert.ok(ts.isCallExpression(fixed.expression));
  assert.equal(fixed.expression.expression.getText(), "Object.freeze");
  assert.equal(fixed.expression.arguments.length, 1);
  const object = fixed.expression.arguments[0];
  assert.ok(ts.isObjectLiteralExpression(object));
  const build = {},
    imports = {};
  for (const property of object.properties) {
    assert.ok(ts.isPropertyAssignment(property) && ts.isIdentifier(property.name));
    const name = property.name.text;
    assert.ok(!Object.hasOwn(build, name) && !Object.hasOwn(imports, name));
    if (name.endsWith("Import")) {
      const fn = property.initializer;
      assert.ok(ts.isArrowFunction(fn) && fn.parameters.length === 0);
      assert.ok(ts.isCallExpression(fn.body));
      assert.equal(fn.body.expression.kind, ts.SyntaxKind.ImportKeyword);
      assert.equal(fn.body.arguments.length, 1);
      assert.ok(ts.isStringLiteral(fn.body.arguments[0]));
      imports[name] = fn.body.arguments[0].text;
    } else build[name] = literal(property.initializer);
  }
  keys(build, ["baseUrl", "manifest", "modules"]);
  keys(imports, ["coreImport", "labsImport", ...(build.modules.grade ? ["gradeImport"] : [])]);
  return { ...build, imports, levelIds: literal(declarations[1].initializer), source };
}
function moduleRows(modules) {
  return [
    modules.coreJs,
    modules.coreWasm,
    modules.labsJs,
    modules.labsWasm,
    ...(modules.grade ? [modules.grade.js, modules.grade.wasm] : []),
  ];
}

/**
 * Build-only check of the Path registries and packs. It reads exact generated literals and
 * never executes their imports. The service worker does not precache Path files: a pack
 * loads on first play into the runtime Path cache (packages/sim/src/path-assets.ts).
 * `entries` lists each checked Path file URL once. A shared module that many packs use
 * (path/modules/<key>/) is one entry.
 */
export function readPathPrecache({ registryDirectory, packsDirectory, publicDirectory }) {
  const names = existsSync(registryDirectory)
    ? readdirSync(registryDirectory)
        .filter((name) => name.endsWith(".ts"))
        .sort()
    : [];
  assert.ok(names.length <= 1024);
  const indexPath = path.resolve(packsDirectory, "path-builds.json");
  if (!existsSync(indexPath)) {
    assert.equal(names.length, 0, "Path registries require their checked pack index.");
    return precache(
      [],
      [],
      {
        builds: 0,
        sources: 0,
        entries: 0,
        transferredBytes: 0,
        uniqueContentBytes: 0,
      },
      [],
    );
  }
  const packs = realpathSync(packsDirectory);
  const index = json(boundedFile(packs, indexPath, META));
  keys(index, ["schema", "packs"]);
  assert.equal(index.schema, 1);
  assert.ok(Array.isArray(index.packs) && index.packs.length <= 1024);
  assert.equal(index.packs.length, names.length);
  if (index.packs.length === 0)
    return precache(
      [],
      [],
      {
        builds: 0,
        sources: 1,
        entries: 0,
        transferredBytes: 0,
        uniqueContentBytes: 0,
      },
      [],
    );
  const registryRoot = realpathSync(registryDirectory);
  const sourceRoot = realpathSync(path.dirname(registryRoot));
  const publicRoot = realpathSync(publicDirectory);
  const manifests = new Map();
  for (const row of index.packs) {
    descriptor(row, META);
    assert.match(row.path, /^path\/[A-Za-z0-9][A-Za-z0-9._-]{0,127}\/manifest\.json$/u);
    const version = row.path.split("/")[1];
    assert.ok(!manifests.has(version));
    manifests.set(version, row);
  }
  const entries = new Map(),
    localCopies = [],
    uniqueContent = new Map(),
    seenIds = new Set();
  let sourceCount = 1;
  for (const name of names) {
    const version = name.slice(0, -3);
    const manifest = manifests.get(version);
    assert.ok(manifest, "Registry version differs from the selected pack index.");
    const rawRegistry = boundedFile(registryRoot, path.join(registryRoot, name), META);
    sourceCount++;
    const build = registry(rawRegistry, name);
    const base = new URL(build.baseUrl);
    assert.ok(["http:", "https:"].includes(base.protocol));
    assert.ok(!base.username && !base.password && !base.search && !base.hash);
    assert.ok(base.pathname.endsWith(`/path/${version}/`));
    assert.deepEqual({ ...descriptor(build.manifest, META), path: manifest.path }, { ...manifest });
    assert.equal(build.manifest.path, "manifest.json");
    const packRoot = realpathSync(path.join(packs, "path", version));
    assert.ok(packRoot.startsWith(packs + path.sep));
    // Shared modules are relative to the content root: base is <root>/path/<version>/.
    const contentBase = new URL("../../", base);
    const checked = new Map();
    const read = (row, limit, shared = false) => {
      descriptor(row, limit);
      const prior = checked.get(row.path);
      if (prior) {
        assert.deepEqual(prior.row, row);
        return prior.bytes;
      }
      const root = shared ? packs : packRoot;
      const file = path.join(root, row.path);
      const bytes = boundedFile(root, file, limit);
      assert.equal(bytes.length, row.bytes);
      assert.equal(sha(bytes), row.sha256);
      checked.set(row.path, { row, bytes });
      sourceCount++;
      // Same-origin path: the browser reads packs from the site that serves it.
      const url = new URL(row.path, shared ? contentBase : base).pathname;
      const known = entries.get(url);
      if (known) {
        assert.ok(shared, "Duplicate fixed asset URL.");
        assert.equal(known.revision, row.sha256, "A shared Path module URL has two contents.");
        return bytes;
      }
      entries.set(url, {
        url,
        revision: row.sha256,
        integrity: `sha256-${Buffer.from(row.sha256, "hex").toString("base64")}`,
      });
      uniqueContent.set(row.sha256, row.bytes);
      const local = path.relative(publicRoot, file).split(path.sep).join("/");
      if (!local.startsWith("../") && !path.isAbsolute(local)) localCopies.push({ local, ...row });
      return bytes;
    };
    const manifestBytes = read(build.manifest, META),
      spec = json(manifestBytes);
    keys(spec, ["schema", "contentVersion", "simVersion", "core", "locales", "path"]);
    assert.equal(spec.schema, 1);
    assert.equal(spec.contentVersion, version);
    assert.equal(typeof spec.simVersion, "string");
    const resources = json(read(spec.path, META));
    keys(resources, [
      "schema",
      "capability",
      "contentVersion",
      "simVersion",
      "core",
      "catalogVersion",
      "physics",
      "partsExtension",
      "partMap",
      "boardPolicies",
      "modules",
    ]);
    assert.equal(resources.schema, 1);
    assert.equal(resources.capability, "path-v1");
    assert.equal(resources.contentVersion, version);
    assert.equal(resources.simVersion, spec.simVersion);
    assert.deepEqual(resources.core, spec.core);
    assert.deepEqual(resources.modules, build.modules);
    assert.equal(typeof resources.catalogVersion, "string");
    read(spec.core, CORE);
    read(resources.physics, RESOURCE);
    read(resources.partsExtension, RESOURCE);
    read(resources.partMap, RESOURCE);
    read(resources.boardPolicies, POLICIES);
    assert.ok(spec.locales && typeof spec.locales === "object" && !Array.isArray(spec.locales));
    assert.ok(Object.keys(spec.locales).length > 0 && Object.keys(spec.locales).length <= 32);
    for (const [locale, row] of Object.entries(spec.locales)) {
      assert.match(locale, /^[a-z]{2}(?:-[A-Z]{2})?$/u);
      read(row, CORE);
    }
    const moduleBytes = new Map(
      moduleRows(build.modules).map((row) => [
        row.path,
        read(row, RESOURCE, isSharedPathModule(row)),
      ]),
    );
    checkedPathModuleAssets(build.modules, moduleBytes);
    const imports = {};
    for (const [kind, row] of [
      ["core", build.modules.coreJs],
      ["labs", build.modules.labsJs],
      ...(build.modules.grade ? [["grade", build.modules.grade.js]] : []),
    ]) {
      const source = build.imports[`${kind}Import`];
      const bytes = boundedFile(sourceRoot, path.resolve(registryRoot, source), RESOURCE);
      sourceCount++;
      assert.ok(bytes.equals(moduleBytes.get(row.path)));
      imports[kind] = { source, bytes };
    }
    const regenerated = pathBuildRegistry({
      baseUrl: build.baseUrl,
      manifest: build.manifest,
      manifestBytes,
      modules: build.modules,
      moduleBytes,
      imports,
      levelIds: build.levelIds,
      typeImport: "../path-private-types",
    });
    assert.equal(regenerated, build.source, "Registry must be exact generated data.");
    for (const id of build.levelIds) {
      assert.ok(!seenIds.has(id));
      seenIds.add(id);
    }
  }
  const values = [...entries.values()].sort((a, b) => a.url.localeCompare(b.url));
  const stats = {
    builds: names.length,
    sources: sourceCount,
    entries: values.length,
    transferredBytes: localCopies.reduce((sum, row) => sum + row.bytes, 0),
    uniqueContentBytes: [...uniqueContent.values()].reduce((sum, n) => sum + n, 0),
  };
  // Keep bytes accurate even when the checked content root is outside publicDir.
  stats.transferredBytes = [...entries.values()].reduce(
    (sum, row) => sum + (uniqueContent.get(row.revision) ?? 0),
    0,
  );
  return precache(values, localCopies, stats, [...seenIds].sort());
}
function precache(entries, localCopies, stats, levelIds) {
  const local = new Set(localCopies.map((row) => `/${row.local}`));
  return {
    entries,
    stats,
    /** The Path level IDs. Their play pages load on first use, as their packs do. */
    levelIds,
    /**
     * Workbox manifest transform. Path packs and shared modules load on first use, so no
     * Path file may enter the precache. The glob ignores them; this check stops the build
     * when a changed glob adds one.
     */
    rejectPathFiles(manifest) {
      const found = manifest.filter((entry) => {
        const url = entry.url.startsWith("/") ? entry.url : `/${entry.url}`;
        return (
          local.has(url) || url.startsWith("/packs/path/") || url === "/packs/path-builds.json"
        );
      });
      assert.equal(found.length, 0, `Path files must not be precached: ${found[0]?.url}`);
      return { manifest, warnings: [] };
    },
  };
}
