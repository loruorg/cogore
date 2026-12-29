import { spawnSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { resolve } from "node:path";

export function pathRustFlags({ version, registryDirs, encoded, plain }) {
  const commit = /^commit-hash: ([a-f0-9]{40})$/m.exec(version)?.[1];
  if (!commit) throw new Error("The Rust compiler commit is missing.");
  const flags = encoded !== undefined ? encoded.split("\x1f") : (plain ?? "").split(/\s+/);
  return [
    ...flags.filter(Boolean),
    "-C",
    "target-feature=-simd128",
    `--remap-path-prefix=/rustc/${commit}/library=rust`,
    ...registryDirs.toSorted().map((directory) => `--remap-path-prefix=${directory}=dep`),
    "--remap-path-prefix=crates/sim/src=sim",
    "--remap-path-prefix=crates/sim/src/labs/path=path",
    "--remap-path-prefix=crates/content/src=content",
    "--remap-path-prefix=crates/sim-path-wasm/src=host",
    "--remap-path-prefix=crates/sim-path-grade-wasm/src=grade",
    "--remap-path-prefix=crates/sim/src/labs/path/../../../../content/src/path=content/path",
  ];
}

export function pathBuildEnvironment(root, toolchain, env = process.env) {
  const compiler = spawnSync("rustc", [...(toolchain ? [`+${toolchain}`] : []), "-vV"], {
    cwd: root,
    encoding: "utf8",
    env,
  });
  if (compiler.error) throw compiler.error;
  if (compiler.status !== 0) throw new Error("Cannot read the Rust compiler version.");
  const registry = resolve(root, env.CARGO_HOME ?? resolve(homedir(), ".cargo"), "registry/src");
  const registryDirs = existsSync(registry)
    ? readdirSync(registry, { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => resolve(registry, entry.name))
    : [];
  return {
    ...env,
    CARGO_ENCODED_RUSTFLAGS: pathRustFlags({
      version: compiler.stdout,
      registryDirs,
      encoded: env.CARGO_ENCODED_RUSTFLAGS,
      plain: env.RUSTFLAGS,
    }).join("\x1f"),
  };
}
