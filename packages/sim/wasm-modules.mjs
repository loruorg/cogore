import { existsSync, readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";

/**
 * The simulator WASM modules of one build (packages/sim/build.mjs): kind, file stem and
 * folder under the output folder. The site needs all five: core and ext for ordinary
 * levels, labs for lab levels, path and path-grade for Path packs.
 */
export const SIM_WASM_MODULES = Object.freeze([
  ["core", "cogore_sim_wasm", ""],
  ["ext", "cogore_sim_ext_wasm", "ext"],
  ["labs", "cogore_sim_labs_wasm", "labs"],
  ["path", "cogore_sim_path_wasm", "path"],
  ["path-grade", "cogore_sim_path_grade_wasm", "path-grade"],
]);

const MAGIC = [0x00, 0x61, 0x73, 0x6d];

/**
 * Stops with the list of missing or broken files when the output folder does not have the
 * JS glue, its types and a valid WASM file for each module.
 */
export function checkSimModules(output, kinds = SIM_WASM_MODULES.map(([kind]) => kind)) {
  const problems = [];
  for (const [kind, stem, folder] of SIM_WASM_MODULES) {
    if (!kinds.includes(kind)) continue;
    for (const name of [`${stem}.js`, `${stem}.d.ts`, `${stem}_bg.wasm`]) {
      const file = resolve(output, folder, name);
      if (!existsSync(file) || !statSync(file).isFile() || statSync(file).size === 0) {
        problems.push(`${kind}: ${folder ? `${folder}/` : ""}${name} is missing`);
        continue;
      }
      if (name.endsWith(".wasm")) {
        const head = readFileSync(file).subarray(0, 4);
        if (!MAGIC.every((byte, index) => head[index] === byte))
          problems.push(`${kind}: ${name} is not a WASM file`);
      }
    }
  }
  if (problems.length)
    throw new Error(
      `The simulator WASM build in ${output} is not complete: ${problems.join("; ")}.`,
    );
  return kinds;
}
