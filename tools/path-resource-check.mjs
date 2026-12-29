import assert from "node:assert/strict";
import { readFileSync, realpathSync, statSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { checkedPathModuleAssets } from "./path-resource-modules.mjs";

export function readCheckedPathModules(directory) {
  const root = realpathSync(directory);
  const read = (name, limit) => {
    assert.match(name, /^[A-Za-z0-9_./-]{1,512}$/);
    assert.ok(name.split("/").every((part) => part && part !== "." && part !== ".."));
    const file = realpathSync(path.join(root, name));
    assert.ok(file.startsWith(`${root}${path.sep}`));
    assert.ok(statSync(file).size <= limit);
    const bytes = readFileSync(file);
    assert.ok(bytes.length <= limit);
    return bytes;
  };
  const modules = JSON.parse(read("module-assets.json", 64 * 1024));
  const rows = [modules.coreJs, modules.coreWasm, modules.labsJs, modules.labsWasm];
  if (modules.grade) rows.push(modules.grade.js, modules.grade.wasm);
  const files = new Map(rows.map((row) => [row.path, read(row.path, 2 * 1024 * 1024)]));
  const checked = checkedPathModuleAssets(modules, files);
  return { ...checked, files };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  assert.equal(process.argv.length, 3, "Use path-resource-check.mjs MODULE_DIRECTORY");
  const result = readCheckedPathModules(process.argv[2]);
  console.log(JSON.stringify({ checked: true, files: result.files.size, bytes: result.bytes }));
}
