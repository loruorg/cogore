import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { stageDevelopmentModules } from "../../../../tools/path-content-dev.mjs";
import {
  checkedSharedPathModules,
  pathModuleKey,
} from "../../../../tools/path-resource-modules.mjs";

const folders: string[] = [];
afterEach(() => {
  for (const folder of folders.splice(0)) rmSync(folder, { recursive: true, force: true });
});
const WASM = [0, 97, 115, 109, 1, 0, 0, 0];
/** A built module folder with the three JS and WASM pairs of packages/sim/wasm. */
function builtModules(extra = 0) {
  const root = mkdtempSync(join(tmpdir(), "cogore-path-modules-"));
  folders.push(root);
  for (const [folder, stem] of [
    ["", "cogore_sim_wasm"],
    ["path", "cogore_sim_path_wasm"],
    ["path-grade", "cogore_sim_path_grade_wasm"],
  ] as const) {
    mkdirSync(join(root, folder), { recursive: true });
    writeFileSync(
      join(root, folder, `${stem}.js`),
      `export const url = new URL('${stem}_bg.wasm', import.meta.url);\n`,
    );
    // A custom section changes the bytes of the core WASM only.
    const custom = stem === "cogore_sim_wasm" && extra ? [0, 2, 1, 120 + extra] : [];
    writeFileSync(join(root, folder, `${stem}_bg.wasm`), Uint8Array.from([...WASM, ...custom]));
  }
  return root;
}
interface Asset {
  path: string;
  bytes: number;
  sha256: string;
}
interface Modules {
  coreJs: Asset;
  coreWasm: Asset;
  labsJs: Asset;
  labsWasm: Asset;
  grade?: { js: Asset; wasm: Asset };
}
function stage(source: string) {
  const output = mkdtempSync(join(tmpdir(), "cogore-path-staged-"));
  folders.push(output);
  return { output, modules: stageDevelopmentModules(source, output) as unknown as Modules };
}

describe("shared Path module layout", () => {
  it("stores each JS and WASM pair in the folder that its bytes select", () => {
    const { output, modules } = stage(builtModules());
    expect(checkedSharedPathModules(modules)).toBe(modules);
    const key = pathModuleKey(modules.coreJs.sha256, modules.coreWasm.sha256);
    expect(modules.coreJs.path).toBe(`path/modules/${key}/core.js`);
    expect(modules.coreWasm.path).toBe(`path/modules/${key}/cogore_sim_wasm_bg.wasm`);
    expect(modules.labsWasm.path).toMatch(
      /^path\/modules\/[a-f0-9]{16}\/cogore_sim_path_wasm_bg\.wasm$/,
    );
    expect(modules.grade?.js.path).toMatch(/^path\/modules\/[a-f0-9]{16}\/grade\.js$/);
    // The glue names its WASM relative to its own URL, so both stay in one folder.
    expect(readFileSync(join(output, modules.coreJs.path), "utf8")).toContain(
      "cogore_sim_wasm_bg.wasm",
    );
    const record = JSON.parse(readFileSync(join(output, "module-assets.json"), "utf8"));
    expect(record).toEqual(modules);
  });
  it("gives equal bytes one folder and changed bytes a new folder", () => {
    const first = stage(builtModules()).modules;
    const same = stage(builtModules()).modules;
    const changed = stage(builtModules(1)).modules;
    expect(same).toEqual(first);
    expect(changed.coreWasm.path).not.toBe(first.coreWasm.path);
    expect(changed.labsWasm.path).toBe(first.labsWasm.path);
  });
  it("rejects a module outside its content folder", () => {
    const { modules } = stage(builtModules());
    const moved = structuredClone(modules);
    moved.labsJs.path = moved.labsJs.path.replace(
      /modules\/[a-f0-9]{16}/,
      "modules/0000000000000000",
    );
    expect(() => checkedSharedPathModules(moved)).toThrow("content folder");
    expect(() => pathModuleKey("x", modules.coreWasm.sha256)).toThrow();
  });
});
