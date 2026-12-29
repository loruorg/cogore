// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Fixed local development build inputs.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import {
  checkedPathModuleAssets,
  checkedSharedPathModules,
  pathModuleKey,
  SHARED_PATH_MODULES,
} from "./path-resource-modules.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
export const PATH_DEVELOPMENT_LEVELS = Object.freeze([
  "metal-01",
  "metal-02",
  "metal-03",
  "metal-04",
  "metal-05",
  "metal-06",
  "metal-08",
  "metal-09",
  "metal-12",
  "metal-13",
  "fabric-01",
  "fabric-02",
  "fabric-03",
  "fabric-04",
  "fabric-05",
  "fabric-06",
  "fabric-07",
  "fabric-08",
  "fabric-09",
  "fabric-10",
  "light-01",
  "light-02",
  "light-03",
  "light-04",
  "light-05",
  "light-06",
  "light-07",
  "light-08",
  "light-09",
  "light-10",
]);
// Every authored and validated base level. A world name selects every planned id of that
// world, so only complete worlds use one. Partial worlds list their authored ids.
export const BASE_DEVELOPMENT_SELECTOR = [
  "signal",
  "wire",
  "cache",
  "store",
  "queue",
  "scale-01,scale-02,scale-04,scale-06,scale-07,scale-08,scale-09,scale-10,scale-14,scale-15,scale-16,scale-18,scale-19,scale-20,scale-21,scale-24",
  "quorum-01,quorum-02,quorum-03,quorum-04,quorum-05,quorum-06,quorum-08,quorum-10,quorum-11,quorum-13,quorum-14,quorum-15,quorum-16",
  "quorum-17,quorum-18,quorum-19,quorum-20,quorum-22,quorum-24,quorum-25,quorum-26,quorum-28",
  "guard-01,guard-02,guard-04,guard-05,guard-06,guard-07,guard-08,guard-09,guard-10,guard-11",
  "guard-13,guard-14,guard-15,guard-16,guard-17,guard-19,guard-20",
  "lock-02,lock-03,lock-04,lock-05,lock-06,lock-07,lock-09,lock-10,lock-13,lock-17,lock-18",
  "lock-15,lock-16,lock-19,lock-20",
  "watch-01,watch-02,watch-03,watch-04,watch-05,watch-06,watch-10,watch-11,watch-12",
  "metal-11,metal-14,light-11,light-12",
  "pixel",
  "model-01,model-02,model-03,model-07,model-08,model-09,model-10,model-11,model-12,model-14",
  "model-15,model-18",
  "model-04,model-05,model-06,model-13,model-16,model-20",
  "agent-01,agent-03,agent-04,agent-05,agent-06,agent-08,agent-09,agent-16,agent-17,agent-18",
  "agent-19,agent-20,agent-07,agent-10,agent-14,agent-22,agent-23,agent-24",
  "agent-12,agent-13,agent-15,agent-21",
  "chain",
  "flow-01,flow-02,flow-03,flow-04,flow-05,flow-07,flow-08,flow-10,flow-11,flow-13,flow-14",
  "flow-15,flow-16",
  "guard-12,metal-07,watch-14,model-17,lock-08,metal-10,scale-05",
  "flow-06,flow-09,flow-12,lock-11,lock-12,scale-22,scale-23",
].join(",");

// Challenges in the development pack. Add a challenge here only when its native check
// passes (cogore content validate --challenge ID). The web stage flow plays every
// validated challenge: the queue lab and normal stages.
export const DEVELOPMENT_CHALLENGES = Object.freeze([
  "work-queue",
  "url-shortener",
  "rate-limiter",
  "notifications",
  "typeahead",
  "shop-flash-sale",
  "ticketmaster-drop",
  "instagram-photos",
  "x-timeline",
  "whatsapp-delivery",
  "uber-dispatch",
  "doordash-eta",
  "dropbox-sync",
  "netflix-edge",
  "youtube-upload",
  "twitch-live",
  "spotify-playback",
  "discord-giant-servers",
  "search-engine",
  "ad-clicks",
  "metrics-platform",
  "google-docs",
  "stripe-payments",
  "code-judge",
  "game-server",
  "video-meetings",
  "discord-voice",
  "spotify-wrapped",
  "stock-exchange",
  "stablecoin-processor",
  "card-fraud",
  "rag-support",
  "music-recs",
  "coding-agent",
  "ship-cogore",
  "chat-assistant",
  "voice-agent",
  "crypto-exchange",
  "trading-link",
  "training-cluster",
  "e2e-chat",
]);
// The three-stage core bosses. Each passes cogore content validate --boss before it enters the pack.
export const DEVELOPMENT_BOSSES = Object.freeze([
  "boss-shortener",
  "boss-likes",
  "boss-continents",
]);

/**
 * The Path stages of these challenges (trading-link-s1 and so on). Each gets its own
 * checked Path pack, as a Path level does, so that the stage flow can run it. When the
 * final stage is a Path stage, the burn-in (trading-link-burn-in) gets its own pack too:
 * the final stage with the burn-in seed and events, graded at the par of that stage.
 */
export function pathChallengeStages(root, challenges) {
  const ids = [];
  for (const challenge of challenges) {
    const file = path.join(root, "packages/content/challenges", `${challenge}.json`);
    const spec = JSON.parse(readFileSync(file, "utf8"));
    assert.ok(Array.isArray(spec.stages), `${challenge} needs a stage list.`);
    for (const stage of spec.stages)
      if (stage?.level?.lab?.kind === "path") ids.push(`${challenge}-${stage.id}`);
    if (spec.stages.at(-1)?.level?.lab?.kind === "path") ids.push(`${challenge}-burn-in`);
  }
  return ids;
}

/** COGORE_DEV_CHALLENGES (comma list) replaces the list for one local build. */
export function developmentChallenges(env) {
  const value = env.COGORE_DEV_CHALLENGES?.trim();
  if (!value) return [...DEVELOPMENT_CHALLENGES];
  const ids = value.split(",").map((id) => id.trim());
  assert.ok(
    ids.every((id) => /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(id)) && new Set(ids).size === ids.length,
    "COGORE_DEV_CHALLENGES needs distinct challenge IDs separated by commas.",
  );
  return ids;
}

// For another local host or port, set COGORE_PATH_CONTENT_BASE_URL to its /packs/ URL.
export function developmentPaths(root, env) {
  root = path.resolve(root);
  const publicDirectory = path.resolve(root, env.COGORE_WEB_PUBLIC_DIR ?? "apps/web/public");
  const base = new URL(env.COGORE_PATH_CONTENT_BASE_URL ?? "http://127.0.0.1:4321/packs/");
  assert.ok(
    ["http:", "https:"].includes(base.protocol) &&
      !base.username &&
      !base.password &&
      !base.search &&
      !base.hash &&
      base.pathname.endsWith("/"),
    "Use a fixed absolute packs URL with a trailing slash.",
  );
  // tools/release-build.mjs sets COGORE_RELEASE_BUILD. Path packs hold this URL, so a
  // release must not fall back to the local default or point at a local host.
  if (env.COGORE_RELEASE_BUILD === "1")
    assert.ok(
      env.COGORE_PATH_CONTENT_BASE_URL &&
        base.protocol === "https:" &&
        !/^(?:localhost|.*\.localhost|127(?:\.\d+){3}|0\.0\.0\.0|\[::1?\])$/i.test(base.hostname),
      "A release build needs a public HTTPS COGORE_PATH_CONTENT_BASE_URL.",
    );
  return {
    root,
    contentRoot: path.resolve(
      root,
      env.COGORE_CONTENT_PACKS_DIR ?? path.join(publicDirectory, "packs"),
    ),
    moduleDirectory: path.resolve(root, env.COGORE_WASM_OUTPUT ?? "packages/sim/wasm"),
    registryDirectory: path.join(root, "packages/sim/src/path-builds"),
    moduleSourceRoot: path.join(root, "packages/sim/src/path-modules"),
    cli: path.resolve(
      root,
      env.CARGO_TARGET_DIR ?? "target",
      env.COGORE_CONTENT_RELEASE === "1" ? "release" : "debug",
      process.platform === "win32" ? "cogore.exe" : "cogore",
    ),
    baseUrl: base.href,
  };
}

/**
 * The three module pairs, each in its shared content folder (path/modules/<key>/). The
 * WASM keeps its built name: the JS glue names it relative to its own URL.
 */
export function stageDevelopmentModules(source, output) {
  const pairs = [
    ["core", "cogore_sim_wasm.js", "cogore_sim_wasm_bg.wasm", "core.js"],
    ["labs", "path/cogore_sim_path_wasm.js", "path/cogore_sim_path_wasm_bg.wasm", "labs.js"],
    [
      "grade",
      "path-grade/cogore_sim_path_grade_wasm.js",
      "path-grade/cogore_sim_path_grade_wasm_bg.wasm",
      "grade.js",
    ],
  ];
  const read = (input) => {
    const file = path.join(source, input),
      size = statSync(file).size;
    assert.ok(
      size > 0 && size <= 2 * 1024 * 1024,
      "Build all three bounded Path modules before content:dev.",
    );
    const data = readFileSync(file);
    assert.equal(data.length, size, "A module changed during the local build.");
    return { data, sha256: createHash("sha256").update(data).digest("hex") };
  };
  const descriptors = {},
    bytes = new Map();
  for (const [kind, jsInput, wasmInput, jsName] of pairs) {
    const js = read(jsInput),
      wasm = read(wasmInput);
    const folder = `${SHARED_PATH_MODULES}${pathModuleKey(js.sha256, wasm.sha256)}/`;
    for (const [slot, value, name] of [
      [`${kind}Js`, js, `${folder}${jsName}`],
      [`${kind}Wasm`, wasm, `${folder}${path.posix.basename(wasmInput)}`],
    ]) {
      descriptors[slot] = { path: name, bytes: value.data.length, sha256: value.sha256 };
      bytes.set(name, value.data);
    }
  }
  const { gradeJs, gradeWasm, ...engine } = descriptors;
  const modules = { ...engine, grade: { js: gradeJs, wasm: gradeWasm } };
  checkedPathModuleAssets(modules, bytes);
  checkedSharedPathModules(modules);
  for (const [name, data] of bytes) {
    const file = path.join(output, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, data, { flag: "wx" });
  }
  writeFileSync(path.join(output, "module-assets.json"), `${JSON.stringify(modules)}\n`, {
    flag: "wx",
  });
  return modules;
}

function execute(command, args, options) {
  const result = spawnSync(command, args, { ...options, stdio: "inherit" });
  if (result.error) throw result.error;
  return result.status ?? 1;
}

/** Partial local content only. Native author proof is required for every Path level. */
export async function buildDevelopmentContent({
  root = ROOT,
  env = process.env,
  run = execute,
  publish,
} = {}) {
  const config = developmentPaths(root, env);
  const temporary = mkdtempSync(path.join(tmpdir(), "cogore-path-dev-modules-"));
  try {
    stageDevelopmentModules(config.moduleDirectory, temporary);
    const toolchain = env.COGORE_RUST_TOOLCHAIN ?? env.COGORE_TEST_TOOLCHAIN;
    const code = await run(
      "cargo",
      [
        ...(toolchain ? [`+${toolchain}`] : []),
        "run",
        "--locked",
        // COGORE_CONTENT_RELEASE=1 uses an optimized CLI: the debug simulator is slow on large packs.
        ...(env.COGORE_CONTENT_RELEASE === "1" ? ["--release"] : []),
        "-p",
        "cogore-cli",
        "--",
        "content",
        "build",
        BASE_DEVELOPMENT_SELECTOR,
        "--challenge",
        developmentChallenges(env).join(","),
        "--boss",
        DEVELOPMENT_BOSSES.join(","),
        "--partial",
        "--locale",
        "en",
        "--output",
        config.contentRoot,
      ],
      { cwd: config.root, env },
    );
    assert.equal(code, 0, "The ordinary development content build failed.");
    const publishChecked = publish ?? (await import("./path-publish.mjs")).publishPathBuild;
    const levelIds = [
      ...PATH_DEVELOPMENT_LEVELS,
      ...pathChallengeStages(config.root, developmentChallenges(env)),
    ];
    const packs = [];
    for (const id of levelIds)
      packs.push(
        await publishChecked({
          cli: config.cli,
          sourceRoot: config.root,
          id,
          moduleDirectory: temporary,
          contentRoot: config.contentRoot,
          registryDirectory: config.registryDirectory,
          moduleSourceRoot: config.moduleSourceRoot,
          baseUrl: config.baseUrl,
        }),
      );
    return { complete: false, partial: true, levelIds, packs };
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    console.log(JSON.stringify(await buildDevelopmentContent(), null, 2));
  } catch (error) {
    console.error(error);
    process.exitCode = 1;
  }
}
