import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";
import { pathBuildEnvironment } from "./path-build-flags.mjs";
import { checkSimModules } from "./wasm-modules.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const output = resolve(root, process.env.COGORE_WASM_OUTPUT ?? "packages/sim/wasm");
const replayCompact = process.env.COGORE_WASM_REPLAY_COMPACT === "1";
const replayState = process.env.COGORE_WASM_REPLAY_STATE === "1" || replayCompact;
if (replayState && output === resolve(root, "packages/sim/wasm"))
  throw new Error("The replay-state candidate needs a separate output directory.");
mkdirSync(output, { recursive: true });
function features(kind) {
  const replay = replayState ? [replayCompact ? "replay-compact" : "replay-state"] : [];
  const list = kind === "core" ? replay : kind === "ext" ? ["ext", ...replay] : [];
  return list.length ? ["--features", list.join(",")] : [];
}
function run(command, args, env = process.env) {
  const result = spawnSync(command, args, { cwd: root, stdio: "inherit", env });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}
const toolchain = process.env.COGORE_RUST_TOOLCHAIN;
const localBindgen = resolve(root, ".local/tools/bin/wasm-bindgen");
const { binaryen } = JSON.parse(readFileSync(new URL("./toolchain.json", import.meta.url), "utf8"));
const optimizer = resolve(root, `.local/tools/binaryen-version_${binaryen.version}/bin/wasm-opt`);
if (!existsSync(optimizer))
  throw new Error("Run node packages/sim/install-tools.mjs before the WASM build.");
const version = spawnSync(optimizer, ["--version"], { encoding: "utf8" });
if (version.status !== 0 || !version.stdout.includes(`version ${binaryen.version}`))
  throw new Error("The Binaryen version does not match toolchain.json.");
const modules = process.env.COGORE_WASM_MODULES ?? "all";
if (!["all", "core", "ext", "labs", "path", "path-grade"].includes(modules))
  throw new Error("Unknown WASM module selection.");
for (const [kind, crate, stem, directory] of [
  ["core", "cogore-sim-wasm", "cogore_sim_wasm", output],
  // The same host with the rarely used level blocks. Only levels that use one load it.
  ["ext", "cogore-sim-wasm", "cogore_sim_ext_wasm", resolve(output, "ext")],
  ["labs", "cogore-sim-labs-wasm", "cogore_sim_labs_wasm", resolve(output, "labs")],
  ["path", "cogore-sim-path-wasm", "cogore_sim_path_wasm", resolve(output, "path")],
  [
    "path-grade",
    "cogore-sim-path-grade-wasm",
    "cogore_sim_path_grade_wasm",
    resolve(output, "path-grade"),
  ],
]) {
  if (modules !== "all" && modules !== kind) continue;
  const env =
    kind === "path" || kind === "path-grade" ? pathBuildEnvironment(root, toolchain) : process.env;
  // Separate commands prevent Cargo feature unification from adding labs to core.
  run(
    "cargo",
    [
      ...(toolchain ? [`+${toolchain}`] : []),
      "build",
      "--profile",
      "wasm",
      "--target",
      "wasm32-unknown-unknown",
      "-p",
      crate,
      ...features(kind),
    ],
    env,
  );
  mkdirSync(directory, { recursive: true });
  run(existsSync(localBindgen) ? localBindgen : "wasm-bindgen", [
    resolve(
      root,
      process.env.CARGO_TARGET_DIR ?? "target",
      `wasm32-unknown-unknown/wasm/${kind === "ext" ? "cogore_sim_wasm" : stem}.wasm`,
    ),
    "--target",
    "web",
    "--typescript",
    "--out-dir",
    directory,
    "--out-name",
    stem,
  ]);
  const wasm = resolve(directory, `${stem}_bg.wasm`);
  const optimize = [
    "-Oz",
    "--converge",
    // Unlimited one-caller inlining grows compressed code and slows the large tick loop.
    "--one-caller-inline-max-function-size=1",
    "--flexible-inline-max-function-size=1",
    "--always-inline-max-function-size=1",
    "--partial-inlining-ifs=0",
    "--strip-producers",
    "--strip-target-features",
    "--enable-bulk-memory",
    "--enable-nontrapping-float-to-int",
    "--enable-sign-ext",
    "--enable-reference-types",
    "--enable-multivalue",
  ];
  run(optimizer, [wasm, ...optimize, "-o", wasm]);
  if (kind === "core" || kind === "ext") {
    // Restructure the optimized control flow, then remove the temporary form.
    // This pass has native report/hash and actual worker-path coverage.
    run(optimizer, [wasm, "--flatten", "--rereloop", ...optimize, "-o", wasm]);
  }
  if (kind === "path" || kind === "path-grade") {
    // Keep the exact four-pass recipe from the checked private Path build.
    const compact = optimize.filter(
      (flag) => !flag.includes("inline") && !flag.includes("inlining"),
    );
    run(optimizer, [wasm, ...compact, "-o", wasm]);
    run(optimizer, [wasm, "--flatten", "--rereloop", ...compact, "-o", wasm]);
    run(optimizer, [
      wasm,
      "--gufa",
      "--merge-similar-functions",
      "--code-folding",
      "--merge-locals",
      ...compact,
      "--optimize-stack-ir",
      "-o",
      wasm,
    ]);
    // Small function indexes reduce call bytes without changing function bodies.
    run(optimizer, [
      wasm,
      "--reorder-functions",
      ...optimize.filter((flag) => flag.startsWith("--enable-")),
      "-o",
      wasm,
    ]);
    for (const asset of [wasm, resolve(directory, `${stem}.js`)])
      if (statSync(asset).size > 2 * 1024 * 1024)
        throw new Error("A Path module asset exceeds its 2 MiB bound.");
  }
  const bytes = readFileSync(wasm);
  const gzip = gzipSync(bytes, { level: 9 }).length;
  const brotli = brotliCompressSync(bytes, {
    params: { [constants.BROTLI_PARAM_QUALITY]: 11 },
  }).length;
  console.log(
    `${kind} WASM: ${statSync(wasm).size} bytes; ${gzip} bytes gzip; ${brotli} bytes Brotli.`,
  );
  // The goal is 350 KB gzip and 280 KB Brotli. The core module is above it, so
  // these limits hold its size: new engine code for rare level blocks belongs in ext.
  if (
    kind === "core" &&
    process.env.COGORE_ENFORCE_WASM_SIZE === "1" &&
    (gzip > 395_000 || brotli > 315_000)
  )
    throw new Error("Core WASM grew above its limit of 395 KB gzip or 315 KB Brotli.");
}
// Stop here, not in a later site build, when a module of this selection did not build.
checkSimModules(output, modules === "all" ? undefined : [modules]);
