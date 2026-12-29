import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import ts from "typescript";
import { checkedImports } from "./work-queue-history.mjs";

const slots = ["coreJs", "coreWasm", "labsJs", "labsWasm"];
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

/**
 * Shared Path modules. One JS and WASM pair is stored once in `path/modules/<key>/`
 * under the content root (the folder of path-builds.json). The key is the first 16 hex
 * digits of sha256 over both file hashes, so every pack with the same module bytes refers
 * to the same files. A module path with another form is relative to its pack folder
 * (packs built before the shared layout).
 */
export const SHARED_PATH_MODULES = "path/modules/";
export function pathModuleKey(jsSha256, wasmSha256) {
  assert.match(jsSha256, /^[0-9a-f]{64}$/);
  assert.match(wasmSha256, /^[0-9a-f]{64}$/);
  return sha(`${jsSha256}\n${wasmSha256}\n`).slice(0, 16);
}
export const isSharedPathModule = (row) => row.path.startsWith(SHARED_PATH_MODULES);
/** The JS and WASM pairs of a module record: [kind, js, wasm]. */
export function pathModulePairs(modules) {
  return [
    ["core", modules.coreJs, modules.coreWasm],
    ["labs", modules.labsJs, modules.labsWasm],
    ...(modules.grade ? [["grade", modules.grade.js, modules.grade.wasm]] : []),
  ];
}
/** All rows are shared, and each pair is in the folder that its bytes select. */
export function checkedSharedPathModules(modules) {
  for (const [, js, wasm] of pathModulePairs(modules)) {
    const folder = `${SHARED_PATH_MODULES}${pathModuleKey(js.sha256, wasm.sha256)}/`;
    for (const row of [js, wasm]) {
      assert.ok(row.path.startsWith(folder), "A Path module is not in its content folder.");
      assert.match(row.path.slice(folder.length), /^[A-Za-z0-9_.-]{1,128}$/);
    }
  }
  return modules;
}
/** Only build code may use this result to create deployment module authority. */
export function checkedPathModuleAssets(modules, resources) {
  const hasGrade = Object.hasOwn(modules, "grade");
  assert.deepEqual(Object.keys(modules).sort(), [...slots, ...(hasGrade ? ["grade"] : [])].sort());
  if (hasGrade) assert.deepEqual(Object.keys(modules.grade).sort(), ["js", "wasm"]);
  const rows = slots.map((slot) => [slot, modules[slot]]);
  if (hasGrade) rows.push(["gradeJs", modules.grade.js], ["gradeWasm", modules.grade.wasm]);
  assert.equal(resources.size, rows.length);
  const paths = new Set();
  let total = 0;
  for (const [slot, asset] of rows) {
    assert.deepEqual(Object.keys(asset).sort(), ["bytes", "path", "sha256"]);
    assert.match(asset.path, /^[A-Za-z0-9_./-]{1,512}$/);
    assert.ok(asset.path.split("/").every((part) => part && part !== "." && part !== ".."));
    assert.ok(!paths.has(asset.path));
    paths.add(asset.path);
    assert.ok(
      Number.isSafeInteger(asset.bytes) && asset.bytes > 0 && asset.bytes <= 2 * 1024 * 1024,
    );
    assert.match(asset.sha256, /^[0-9a-f]{64}$/);
    const bytes = resources.get(asset.path);
    assert.ok(Buffer.isBuffer(bytes));
    assert.equal(bytes.length, asset.bytes);
    assert.equal(sha(bytes), asset.sha256);
    total += bytes.length;
    if (slot.endsWith("Wasm")) {
      assert.ok(asset.path.endsWith(".wasm"));
      assert.ok(WebAssembly.validate(bytes));
    } else {
      assert.ok(asset.path.endsWith(".js"));
      const source = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
      const parsed = ts.createSourceFile(
        asset.path,
        source,
        ts.ScriptTarget.ES2022,
        true,
        ts.ScriptKind.JS,
      );
      assert.equal(parsed.parseDiagnostics.length, 0, "Module syntax must be valid.");
    }
  }
  assert.ok(total <= 8 * 1024 * 1024);
  const imports = checkedImports(resources);
  // The pinned wasm-bindgen pair has one local WASM URL per JS entry and no
  // additional JS dependency. A changed closure needs a separate reviewed record.
  assert.deepEqual(imports[modules.coreJs.path], [modules.coreWasm.path]);
  assert.deepEqual(imports[modules.labsJs.path], [modules.labsWasm.path]);
  if (hasGrade) assert.deepEqual(imports[modules.grade.js.path], [modules.grade.wasm.path]);
  return { modules: structuredClone(modules), imports, bytes: total };
}
