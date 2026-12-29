/**
 * Release check: every level of the built content can load the simulator module that it
 * needs. Ordinary levels need the core module, levels with rarely used blocks the ext
 * module (packages/sim/src/ext-blocks.ts), lab levels the labs module, and Path levels a
 * checked Path pack with its modules. A module counts only when the simulator worker of
 * the dist can reach it: a worker chunk that imports its glue, which names its WASM file.
 *
 *   node tools/sim-module-check.mjs --dist DIR
 */
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const WASM = {
  core: /^cogore_sim_wasm_bg-[\w-]+\.wasm$/u,
  ext: /^cogore_sim_ext_wasm_bg-[\w-]+\.wasm$/u,
  labs: /^cogore_sim_labs_wasm_bg-[\w-]+\.wasm$/u,
};
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** Every level spec that a page can load, with a label for the failure text. */
export function levelSpecs(core) {
  const specs = [];
  const add = (label, spec) => {
    if (spec && typeof spec === "object" && typeof spec.id === "string")
      specs.push({ label, spec });
  };
  for (const level of Object.values(core.levels ?? {})) add(level.spec?.id, level.spec);
  for (const level of Object.values(core.dailyReserve ?? {})) add(level.spec?.id, level.spec);
  for (const [id, challenge] of Object.entries(core.challenges ?? {}))
    for (const [stage, level] of Object.entries(challenge.stages ?? {}))
      add(`${id}-${stage}`, level.spec);
  for (const [id, boss] of Object.entries(core.bosses ?? {}))
    for (const [stage, level] of Object.entries(boss.stages ?? {}))
      add(`${id}-${stage}`, level.spec);
  for (const [id, concept] of Object.entries(core.concepts ?? {}))
    add(`concept ${id}`, concept.miniBoard?.spec);
  for (const [id, comparison] of Object.entries(core.comparisons ?? {}))
    add(`comparison ${id}`, comparison.base);
  return specs;
}

/** The module kind of one spec: core, ext, labs or path. */
export function moduleKind(spec, needsExtModule) {
  if (spec.lab?.kind === "path") return "path";
  if (spec.lab) return "labs";
  return needsExtModule(spec) ? "ext" : "core";
}

/** The WASM files that a simulator worker chunk of the dist can reach, by kind. */
export function reachableWasm(dist) {
  const folder = path.join(dist, "_astro");
  const names = existsSync(folder) ? readdirSync(folder) : [];
  const known = new Set(names);
  const texts = new Map(
    names
      .filter((name) => name.endsWith(".js"))
      .map((name) => [name, readFileSync(path.join(folder, name), "utf8")]),
  );
  const references = (text) =>
    new Set(
      [...text.matchAll(/[\w.-]+\.(?:js|wasm)/gu)]
        .map(([name]) => name)
        .filter((name) => known.has(name)),
    );
  // The worker chunk imports the core glue statically, so it names the core WASM file.
  const roots = [...texts].filter(([, text]) =>
    [...references(text)].some((name) => WASM.core.test(name)),
  );
  const seen = new Set(roots.map(([name]) => name));
  const queue = [...seen];
  const wasm = new Set();
  while (queue.length) {
    const name = queue.shift();
    for (const next of references(texts.get(name) ?? "")) {
      if (next.endsWith(".wasm")) wasm.add(next);
      else if (!seen.has(next)) {
        seen.add(next);
        queue.push(next);
      }
    }
  }
  const result = {};
  for (const [kind, pattern] of Object.entries(WASM))
    result[kind] = [...wasm].filter((name) => pattern.test(name)).sort();
  return result;
}

/** The levels of the checked Path packs of the dist, with their module files checked. */
export function pathPackLevels(dist, fail) {
  const packs = path.join(dist, "packs");
  const indexFile = path.join(packs, "path-builds.json");
  const levels = new Set();
  if (!existsSync(indexFile)) return levels;
  const read = (root, row) => {
    const file = path.join(root, row.path);
    if (!existsSync(file) || !statSync(file).isFile()) {
      fail(`${path.relative(dist, file)} is missing`);
      return undefined;
    }
    const bytes = readFileSync(file);
    if (bytes.length !== row.bytes || sha(bytes) !== row.sha256) {
      fail(`${path.relative(dist, file)} differs from its descriptor`);
      return undefined;
    }
    return bytes;
  };
  for (const row of JSON.parse(readFileSync(indexFile, "utf8")).packs ?? []) {
    const root = path.join(packs, path.dirname(row.path));
    const manifestBytes = read(packs, row);
    if (!manifestBytes) continue;
    const manifest = JSON.parse(manifestBytes);
    const resources = manifest.path ? read(root, manifest.path) : undefined;
    const core = read(root, manifest.core);
    if (!resources || !core) continue;
    const modules = JSON.parse(resources).modules;
    const rows = [modules.coreJs, modules.coreWasm, modules.labsJs, modules.labsWasm];
    if (modules.grade) rows.push(modules.grade.js, modules.grade.wasm);
    // Shared module pairs are under the content root; older packs keep their own copies.
    let complete = true;
    for (const module of rows)
      if (!read(module.path.startsWith("path/modules/") ? packs : root, module)) complete = false;
    if (complete) for (const id of Object.keys(JSON.parse(core).levels ?? {})) levels.add(id);
  }
  return levels;
}

export async function checkSimulatorModules({ dist }) {
  const failures = [];
  const fail = (detail) => failures.push(`simulator module: ${detail}`);
  const manifestFile = path.join(dist, "packs/manifest.json");
  if (!existsSync(manifestFile)) return [`simulator module: ${manifestFile} is missing`];
  let needsExtModule;
  try {
    ({ needsExtModule } = await import(
      pathToFileURL(path.resolve(import.meta.dirname, "../packages/sim/src/ext-blocks.ts")).href
    ));
  } catch (error) {
    return [
      `simulator module: the ext rule cannot load (Node 22.18 or later runs it): ${error.message}`,
    ];
  }
  const manifest = JSON.parse(readFileSync(manifestFile, "utf8"));
  const core = JSON.parse(readFileSync(path.join(dist, "packs", manifest.core.path), "utf8"));
  const wasm = reachableWasm(dist);
  const paths = pathPackLevels(dist, fail);
  const missing = { core: [], ext: [], labs: [], path: [] };
  for (const { label, spec } of levelSpecs(core)) {
    const kind = moduleKind(spec, needsExtModule);
    if (kind === "path") {
      if (!paths.has(spec.id) && !paths.has(label)) missing.path.push(label);
    } else {
      // The ext module serves a level in place of core; a lab level runs core and labs.
      const needed = kind === "labs" ? ["core", "labs"] : [kind];
      if (needed.some((name) => wasm[name].length === 0)) missing[kind].push(label);
    }
  }
  for (const [kind, labels] of Object.entries(missing))
    if (labels.length)
      fail(
        `${labels.length} levels need the ${kind} module, which the simulator worker of this dist cannot load (${labels.slice(0, 4).join(", ")}${labels.length > 4 ? ", ..." : ""})`,
      );
  return failures;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const index = process.argv.indexOf("--dist");
  const dist = path.resolve(index > 0 ? process.argv[index + 1] : ".local/release-build/prod/dist");
  const failures = await checkSimulatorModules({ dist });
  for (const failure of failures) console.error(`FAIL ${failure}`);
  if (failures.length) process.exitCode = 1;
  else {
    const wasm = reachableWasm(dist);
    console.log(
      `[sim-module-check] ${dist}: ${Object.entries(wasm)
        .map(([kind, names]) => `${kind} ${names.join(" ") || "none"}`)
        .join("; ")}. Every level has its module.`,
    );
  }
}
