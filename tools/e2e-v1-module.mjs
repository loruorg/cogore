// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This process builds local test inputs.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { cp, mkdir, readdir, readFile, symlink, writeFile } from "node:fs/promises";
import path from "node:path";

const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const sourceDirectories = [
  "crates",
  "packages/content/catalog",
  "packages/content/prices",
  "packages/content/levels",
  "packages/content/challenges",
  "packages/content/concepts",
  "packages/content/core",
  "packages/content/text",
  "packages/i18n/messages",
  "packages/share/layouts",
  "packages/schema/generated",
  "fixtures",
  ".sqlx",
];
const sourceFiles = [
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  ".cargo/config.toml",
  "packages/ui/src/tokens.css",
  "packages/content/duel-pool.json",
  "packages/sim/build.mjs",
  "packages/sim/path-build-flags.mjs",
  "packages/sim/toolchain.json",
  "packages/sim/wasm-modules.mjs",
];

async function files(directory) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
  const result = [];
  for (const entry of entries) {
    if (["target", "node_modules", ".git", "research"].includes(entry.name)) continue;
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) result.push(...(await files(file)));
    else if (entry.isFile()) result.push(file);
    else throw Error(`A V1 build source must be a regular file: ${file}`);
  }
  return result.sort();
}

/** V1 binds the whole catalog. Its fixed test pack needs the same embedded bytes. */
export async function prepareV1Wasm({ root, output, env, run }) {
  root = path.resolve(root);
  const stage = path.join(output, "v1-module-source");
  await mkdir(stage);
  const sources = {};
  const selected = new Set();
  for (const directory of sourceDirectories)
    for (const file of await files(path.join(root, directory))) selected.add(file);
  for (const name of sourceFiles) {
    try {
      await readFile(path.join(root, name));
      selected.add(path.join(root, name));
    } catch (error) {
      if (error.code !== "ENOENT" || !name.startsWith(".cargo/")) throw error;
    }
  }
  for (const file of [...selected].sort()) {
    const name = path.relative(root, file),
      bytes = await readFile(file);
    sources[name] = digest(bytes);
    const target = path.join(stage, name);
    await mkdir(path.dirname(target), { recursive: true });
    await writeFile(target, bytes);
  }
  const fixture = path.join(root, "crates/cli/tests/fixtures/work-queue-v1");
  const pins = JSON.parse(await readFile(path.join(fixture, "resources.json"), "utf8"));
  assert.equal(pins.schema, 1);
  const resources = {};
  for (const [name, pin] of Object.entries(pins.files)) {
    assert.ok(
      name.startsWith("packages/content/") &&
        !name.split("/").includes("..") &&
        !name.includes("\\"),
      "The fixed V1 resource must stay inside the content directory.",
    );
    const bytes = await readFile(path.join(fixture, "resources", name));
    assert.equal(bytes.length, pin.bytes, `V1 resource length changed: ${name}`);
    assert.equal(digest(bytes), pin.sha256, `V1 resource hash changed: ${name}`);
    const target = path.join(stage, name);
    await mkdir(path.dirname(target), { recursive: true });
    await writeFile(target, bytes);
    resources[name] = pin.sha256;
  }
  for (const [name, sha256] of Object.entries(sources))
    assert.equal(digest(await readFile(path.join(root, name))), sha256, `Source changed: ${name}`);
  const staged = { ...sources, ...resources };
  const key = digest(JSON.stringify({ sourceRoot: stage, sources: staged }));
  const target = path.join(output, `v1-module-target-${key}`);
  const directory = path.join(output, "v1-wasm");
  await cp(path.resolve(root, env.COGORE_WASM_DIR ?? "packages/sim/wasm"), directory, {
    recursive: true,
    errorOnExist: true,
    force: false,
  });
  await mkdir(path.join(stage, ".local"));
  // This link is used only to execute the fixed tools. No install task runs here.
  await symlink(path.join(root, ".local/tools"), path.join(stage, ".local/tools"), "dir");
  const receipt = path.join(output, "v1-module-build-proof.json");
  const proof = {
    scope: "Current code with pinned V1 test resources. Not the archived history runtime.",
    sourceRoot: stage,
    publicRoot: root,
    sources,
    resources,
    key,
    target,
    directory,
    startedUtc: new Date().toISOString(),
  };
  await writeFile(receipt, `${JSON.stringify(proof, null, 2)}\n`, { flag: "wx" });
  const code = await run(process.execPath, ["packages/sim/build.mjs"], {
    cwd: stage,
    env: {
      ...env,
      CARGO_TARGET_DIR: target,
      COGORE_WASM_MODULES: "labs",
      COGORE_WASM_OUTPUT: directory,
    },
  });
  const changed = [];
  for (const [name, sha256] of Object.entries(staged))
    if (digest(await readFile(path.join(stage, name))) !== sha256) changed.push(name);
  const artifacts = {};
  if (code === 0)
    for (const file of await files(path.join(directory, "labs")))
      artifacts[path.relative(directory, file)] = digest(await readFile(file));
  Object.assign(proof, {
    completedUtc: new Date().toISOString(),
    exitCode: code,
    changed,
    artifacts,
  });
  await writeFile(receipt, `${JSON.stringify(proof, null, 2)}\n`);
  assert.equal(code, 0, "The pinned-resource V1 module build failed.");
  assert.deepEqual(changed, [], "The V1 module source changed during its build.");
  assert.equal(Object.keys(artifacts).length, 4, "The V1 labs module needs four files.");
  return { directory, receipt };
}
