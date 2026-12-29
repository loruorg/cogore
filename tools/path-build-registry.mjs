import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import path from "node:path";
import { checkedPathModuleAssets } from "./path-resource-modules.mjs";

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const slots = ["coreJs", "coreWasm", "labsJs", "labsWasm"];
function asset(row, limit) {
  assert.deepEqual(Object.keys(row).sort(), ["bytes", "path", "sha256"]);
  assert.match(row.path, /^[A-Za-z0-9_./-]{1,512}$/);
  assert.ok(row.path.split("/").every((part) => part && part !== "." && part !== ".."));
  assert.match(row.sha256, /^[a-f0-9]{64}$/);
  assert.ok(Number.isSafeInteger(row.bytes) && row.bytes > 0 && row.bytes <= limit);
}
function importPath(value) {
  assert.equal(typeof value, "string");
  // The writer supplies a local source path. No URL or computed import is emitted.
  assert.ok(value.startsWith("./") || value.startsWith("../"));
  assert.match(value, /^(?:\.\.?\/)+[A-Za-z0-9_/-]+\.js$/);
  assert.equal(path.posix.normalize(value), value.startsWith("./") ? value.slice(2) : value);
  return JSON.stringify(value);
}

/** Emit build authority only after the writer has checked the native pack.
 * This pure function does not write files, fetch URLs or accept worker input.
 */
export function pathBuildRegistry({
  baseUrl,
  manifest,
  manifestBytes,
  modules,
  moduleBytes,
  imports,
  levelIds,
  typeImport = "./path-private-types",
}) {
  assert.ok(["./path-private-types", "../path-private-types"].includes(typeImport));
  if (levelIds !== undefined) {
    assert.ok(Array.isArray(levelIds) && levelIds.length > 0 && levelIds.length <= 1024);
    assert.equal(new Set(levelIds).size, levelIds.length);
    for (const id of levelIds) assert.match(id, /^[a-z][a-z0-9-]{0,127}$/);
  }
  const base = new URL(baseUrl);
  assert.ok(["https:", "http:"].includes(base.protocol));
  assert.ok(!base.username && !base.password && !base.search && !base.hash);
  assert.ok(base.pathname.endsWith("/"));
  asset(manifest, 64 * 1024);
  assert.ok(Buffer.isBuffer(manifestBytes));
  assert.equal(manifestBytes.length, manifest.bytes);
  assert.equal(hash(manifestBytes), manifest.sha256);
  checkedPathModuleAssets(modules, moduleBytes);
  const grade = modules.grade;
  const rows = [...slots.map((slot) => modules[slot]), ...(grade ? [grade.js, grade.wasm] : [])];
  assert.ok(rows.every((row) => row.path !== manifest.path));
  assert.deepEqual(
    Object.keys(imports).sort(),
    ["core", "labs", ...(grade ? ["grade"] : [])].sort(),
  );
  for (const [key, module] of [
    ["core", modules.coreJs],
    ["labs", modules.labsJs],
    ...(grade ? [["grade", grade.js]] : []),
  ]) {
    assert.deepEqual(Object.keys(imports[key]).sort(), ["bytes", "source"]);
    importPath(imports[key].source);
    assert.ok(Buffer.isBuffer(imports[key].bytes));
    assert.ok(imports[key].bytes.equals(moduleBytes.get(module.path)));
  }
  assert.equal(
    new Set(Object.values(imports).map((row) => row.source)).size,
    Object.keys(imports).length,
  );
  const row = (value) => `Object.freeze(${JSON.stringify(value)})`;
  const records =
    slots.map((slot) => `    ${slot}: ${row(modules[slot])},`).join("\n") +
    (grade
      ? `\n    grade: Object.freeze({ js: ${row(grade.js)}, wasm: ${row(grade.wasm)} }),`
      : "");
  return (
    `// Generated from the checked Path pack and exact module bytes.\n` +
    `import type { PathBuild } from ${JSON.stringify(typeImport)};\n\n` +
    `export const PATH_BUILD = Object.freeze({\n` +
    `  baseUrl: ${JSON.stringify(base.href)},\n` +
    `  manifest: ${row(manifest)},\n` +
    `  modules: Object.freeze({\n${records}\n  }),\n` +
    `  coreImport: () => import(${importPath(imports.core.source)}),\n` +
    `  labsImport: () => import(${importPath(imports.labs.source)}),\n` +
    (grade ? `  gradeImport: () => import(${importPath(imports.grade.source)}),\n` : "") +
    `}) satisfies PathBuild;\n` +
    (levelIds === undefined
      ? ""
      : `export const PATH_LEVEL_IDS = Object.freeze(${JSON.stringify([...levelIds].sort())});\n`)
  );
}
