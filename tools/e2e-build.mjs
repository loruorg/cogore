// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This process builds local E2E fixtures.
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { copyFile, mkdir, mkdtemp, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { packBuildFlags } from "./e2e-batches.mjs";
import { e2eOriginEnvironment, probeE2EOrigins, resolveE2EOrigins } from "./e2e-origins.mjs";
import { prepareQueueInputs } from "./e2e-queue-inputs.mjs";
import { prepareV1Wasm } from "./e2e-v1-module.mjs";
import { firstStart } from "./first-start.mjs";

function execute(command, args, options) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: "inherit", ...options });
    child.once("error", reject);
    child.once("exit", (code) => resolve(code ?? 1));
  });
}

/** Active metadata is published only after all native and web builds pass. */
export async function buildEndToEnd({
  root = process.cwd(),
  env = process.env,
  run = execute,
  buildFromPacks,
  prepareInputs = prepareQueueInputs,
  prepareV1Module = prepareV1Wasm,
  probeOrigins = probeE2EOrigins,
} = {}) {
  root = path.resolve(root);
  const origins = resolveE2EOrigins(env);
  await probeOrigins(origins);
  const local = path.join(root, ".local");
  for (const name of ["e2e-work-queue", "e2e-queue-inputs"]) {
    try {
      await rename(
        path.join(local, `${name}.json`),
        path.join(local, `${name}-previous-${randomUUID()}.json`),
      );
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
  }
  const buildEnv = {
    ...e2eOriginEnvironment(origins, env),
    COGORE_CHALLENGE_MODE: "development",
    CARGO_BUILD_JOBS: "4",
    PUBLIC_API_URL: "http://localhost:8081",
    PUBLIC_AUTH_TEST_MODE: "true",
    // The browser suite covers the whole product, so the account and challenge pages ship.
    PUBLIC_ACCOUNTS: "on",
    PUBLIC_CHALLENGES: "on",
  };
  const buildSite = async () => {
    const code = await run("pnpm", buildFromPacks ?? ["build"], { cwd: root, env: buildEnv });
    if (code !== 0) throw Error("The main E2E build failed.");
  };
  // The local build creates the simulator used by the queue fixtures. In CI the
  // packs job already supplied it, so Astro can run while Cargo builds the API.
  if (!buildFromPacks) await buildSite();
  await mkdir(local, { recursive: true });
  const output = await mkdtemp(path.join(local, "e2e-work-queue-build-"));
  const native = path.join(output, "v1-native");
  const toolchain = env.COGORE_TEST_TOOLCHAIN ? [`+${env.COGORE_TEST_TOOLCHAIN}`] : [];
  const buildNative = async () => {
    const v1Code = await run(
      "cargo",
      [
        ...toolchain,
        "run",
        "--locked",
        "-p",
        "cogore-cli",
        "--example",
        "work_queue_v1_test_pack",
        "--",
        native,
      ],
      { cwd: root, env: buildEnv },
    );
    if (v1Code !== 0) throw Error("The fixed V1 native E2E build failed.");
    const v1Module = await prepareV1Module({ root, output, env: buildEnv, run });
    // Each isolated account server validates every pack at startup. Optimize the
    // validators once and keep the rest of the local API in the development profile.
    const apiCode = await run(
      "cargo",
      [
        ...toolchain,
        "build",
        "--locked",
        ...packBuildFlags,
        "-p",
        "cogore-api",
        "--bin",
        "cogore-api",
      ],
      { cwd: root, env: buildEnv },
    );
    if (apiCode !== 0) throw Error("The current E2E API build failed.");
    return v1Module;
  };
  const [v1Module] = await Promise.all([buildNative(), buildFromPacks && buildSite()]);
  const binaryName = process.platform === "win32" ? "cogore-api.exe" : "cogore-api";
  const apiBinary = path.join(output, binaryName);
  await copyFile(
    path.resolve(root, env.CARGO_TARGET_DIR ?? "target", "debug", binaryName),
    apiBinary,
  );
  await firstStart(apiBinary);
  const publicDirectory = path.resolve(root, env.COGORE_WEB_PUBLIC_DIR ?? "apps/web/public");
  const manifest = path.resolve(
    root,
    env.COGORE_CONTENT_PACKS_DIR ?? path.join(publicDirectory, "packs"),
    "manifest.json",
  );
  const result = await prepareInputs({
    root,
    env: buildEnv,
    run,
    publicDirectory,
    manifest,
    baselineDist: path.resolve(root, env.COGORE_WEB_OUT_DIR ?? "apps/web/dist"),
    output,
    v1ResultFile: path.join(native, "result.json"),
    v1WasmDirectory: v1Module.directory,
    apiBinary,
  });
  for (const [name, value] of [
    ["e2e-work-queue", result.v1Metadata],
    ["e2e-queue-inputs", result.queueInputs],
  ]) {
    const temporary = path.join(local, `${name}-${randomUUID()}.json`);
    await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
    await rename(temporary, path.join(local, `${name}.json`));
  }
  return result;
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  try {
    await buildEndToEnd();
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
