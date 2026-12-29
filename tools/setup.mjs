// Install the local WASM tools that `pnpm build` needs. Safe to run again.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const tools = resolve(root, ".local/tools");

function run(command, args) {
  const result = spawnSync(command, args, { cwd: root, stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

// wasm-opt (Binaryen), pinned and checked in packages/sim/toolchain.json.
run(process.execPath, [resolve(root, "packages/sim/install-tools.mjs")]);

// wasm-bindgen-cli must match the wasm-bindgen crate in Cargo.lock.
const lock = readFileSync(resolve(root, "Cargo.lock"), "utf8");
const version = lock.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/)?.[1];
if (!version) throw new Error("Cargo.lock has no wasm-bindgen version.");
const local = resolve(tools, "bin/wasm-bindgen");
const current = spawnSync(existsSync(local) ? local : "wasm-bindgen", ["--version"], {
  encoding: "utf8",
});
if (current.status === 0 && current.stdout.trim() === `wasm-bindgen ${version}`) {
  console.log(current.stdout.trim());
} else {
  console.log(`Installing wasm-bindgen-cli ${version} into .local/tools.`);
  run("cargo", ["install", "wasm-bindgen-cli", "--version", version, "--locked", "--root", tools]);
}
