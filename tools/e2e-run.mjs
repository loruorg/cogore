// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This process runs the local test tools.
import { spawn } from "node:child_process";
import { mkdir, readdir, rm } from "node:fs/promises";
import path from "node:path";
import { queueRunEnvironment } from "./e2e-queue-inputs.mjs";
import {
  queueGatePreflight,
  queueGateSelection,
  specializedQueueSpecs,
} from "./e2e-specialized.mjs";

// These files use the real account service. Each file and browser has its own
// API process and Redis namespace, so separate users do not share an IP quota.
// The normal send, verify, and abuse limits remain active within each batch.
const accountSpecs = [
  "auth.spec.ts",
  "share.spec.ts",
  "share-auth.spec.ts",
  "b2-security.spec.ts",
  "signin-returns.spec.ts",
  "signin-tabs.spec.ts",
  "identity.spec.ts",
  "passkeys.spec.ts",
  "recovery.spec.ts",
  "play-auth.spec.ts",
  "quorum-board-auth.spec.ts",
  "scale-tail-auth.spec.ts",
  "path-core-auth.spec.ts",
  "boards-auth.spec.ts",
  "boards-closed.spec.ts",
];
const workQueueAccountSpecs = ["work-queue-account.spec.ts", "work-queue-account-fixtures.spec.ts"];
const projects = ["mobile-chromium", "mobile-webkit", "desktop-chromium", "desktop-firefox"];
const proofs = [
  { name: "reminders", label: "reminder", profile: "REMINDER_PROFILE", output: "REMINDER_OUTPUT" },
  { name: "daily", label: "Daily", profile: "DAILY_PROFILE", output: "DAILY_OUTPUT" },
  { name: "reports", label: "report", profile: "REPORT_PROFILE", output: "REPORT_OUTPUT" },
  { name: "profiles", label: "profile", profile: "PROFILE_PROFILE", output: "PROFILE_OUTPUT" },
  { name: "friends", label: "friend", profile: "FRIEND_PROFILE", output: "FRIEND_OUTPUT" },
  {
    name: "duel-rewards",
    label: "duel reward",
    profile: "DUEL_REWARD_PROFILE",
    output: "DUEL_REWARD_OUTPUT",
  },
  { name: "notices", label: "notice", profile: "NOTICES_PROFILE", output: "NOTICES_OUTPUT" },
];
const options = process.argv.slice(2);
const group = options.find((option) => option.startsWith("--batch="))?.slice(8);
const shard = options.find((option) => option.startsWith("--shard="));
const groups = new Set([
  "pages",
  "offline",
  "routing",
  "queue",
  ...projects,
  ...proofs.map(({ name }) => name),
]);
if (
  group !== undefined &&
  (!groups.has(group) ||
    options.some((option) => !option.startsWith("--batch=") && option !== shard))
)
  throw Error("Use a known E2E batch on its own.");
if (shard && group !== "pages") throw Error("Only the pages batch can share servers.");
for (const option of options) {
  if (
    !["--accounts-only", "--work-queue-v2", "--work-queue-history"].includes(option) &&
    !option.startsWith("--config=") &&
    option !== shard &&
    option !== `--batch=${group}`
  )
    throw new Error(`Unknown E2E runner option: ${option}`);
}
const config = options.find((option) => option.startsWith("--config="));
const pnpm = process.env.npm_execpath;
if (!pnpm) throw new Error("Run this task through pnpm test:e2e.");
const queueSelection = queueGateSelection(group ? ["--accounts-only"] : options);
Object.assign(process.env, await queueRunEnvironment(process.env, process.cwd(), queueSelection));
await queueGatePreflight(queueSelection, process.env);
const files = (await readdir("tests/e2e")).filter((file) => file.endsWith(".spec.ts"));
const fixedOriginSpecs = ["path-core-offline.spec.ts", "ordinary-offline.spec.ts"];
for (const file of fixedOriginSpecs)
  if (!files.includes(file)) throw new Error(`Missing offline test: ${file}`);
for (const file of [...accountSpecs, ...workQueueAccountSpecs, ...specializedQueueSpecs])
  if (!files.includes(file)) throw new Error(`Missing account test: ${file}`);
const batches = [
  {
    id: "board-and-offline",
    files: files.filter(
      (file) =>
        !accountSpecs.includes(file) &&
        !workQueueAccountSpecs.includes(file) &&
        file !== "work-queue.spec.ts" &&
        !specializedQueueSpecs.includes(file) &&
        !fixedOriginSpecs.includes(file),
    ),
    project: undefined,
  },
  ...accountSpecs.flatMap((file) =>
    projects.map((project) => ({
      id: `${file.replace(".spec.ts", "")}-${project}`,
      files: [file],
      project,
    })),
  ),
];
const reports = path.resolve(".local/e2e-blob");
await rm(reports, { recursive: true, force: true });
await mkdir(reports, { recursive: true });
function execute(command, args, env = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      stdio: "inherit",
      env: { ...process.env, ...env },
    });
    child.once("error", reject);
    child.once("exit", (code) => resolve(code ?? 1));
  });
}
function run(args, env = {}) {
  return execute(pnpm, ["exec", "playwright", ...args], env);
}
async function runSelectedQueueGates(binary) {
  for (const [selected, file, label] of [
    [queueSelection.v2, "tools/work-queue-v2-e2e.mjs", "V2 queue"],
    [queueSelection.history, "tests/e2e/work-queue-history.mjs", "queue history"],
  ]) {
    if (!selected) continue;
    const code = await execute(process.execPath, [file], binary ? { TEST_API_BINARY: binary } : {});
    if (code !== 0) {
      console.error(`The ${label} browser gate failed.`);
      return false;
    }
  }
  return true;
}
if (queueSelection.focused) {
  const passed = await runSelectedQueueGates(process.env.TEST_API_BINARY);
  process.exit(passed ? 0 : 1);
}
if (group === "routing" || (!group && !options.includes("--accounts-only"))) {
  const routing = await execute(process.execPath, ["tests/e2e/caddy.mjs"]);
  if (routing !== 0) throw new Error("The Caddy page routing gate failed.");
}
// queueRunEnvironment checked the binary against the build receipt.
const apiBinary = process.env.TEST_API_BINARY;
if (!group) {
  const cardProof = await execute(
    "cargo",
    [
      ...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []),
      "run",
      "-p",
      "cogore-render",
      "--bin",
      "share-proof",
      "--",
      ".local/share-preview-proof",
    ],
    { CARGO_BUILD_JOBS: "4" },
  );
  if (cardProof !== 0) throw new Error("The card pixel fixtures could not be built.");
}
let failed = false;
for (const batch of batches) {
  if (group && group !== (batch.project ?? "pages")) continue;
  if (!batch.files.length) continue;
  if (options.includes("--accounts-only") && !batch.project) continue;
  console.log(`Browser batch: ${batch.id}`);
  const code = await run(
    [
      "test",
      ...(config ? [config] : []),
      ...(shard ? [shard] : []),
      ...batch.files.map((file) => `tests/e2e/${file}`),
      ...(batch.project ? [`--project=${batch.project}`] : ["--grep-invert=@fixed-origin"]),
      group ? "--reporter=list" : "--reporter=list,blob",
      `--output=test-results/${batch.id}`,
    ],
    {
      PLAYWRIGHT_BLOB_OUTPUT_FILE: path.join(reports, `${batch.id}.zip`),
      TEST_API_BINARY: apiBinary,
    },
  );
  if (code !== 0) {
    failed = true;
    break;
  }
}
// Offline cases own their exact page and pack origins in serial batches.
if (!failed && (!group || group === "offline") && !options.includes("--accounts-only")) {
  for (const name of ["ordinary-offline", "path-offline", "path-cdn"]) {
    const code = await run(
      [
        "test",
        `--config=tests/e2e/${name}.config.ts`,
        group ? "--reporter=list" : "--reporter=list,blob",
        `--output=test-results/${name}`,
      ],
      {
        PLAYWRIGHT_BLOB_OUTPUT_FILE: path.join(reports, `${name}.zip`),
        TEST_API_BINARY: apiBinary,
        TEST_PATH_PACK_ORIGIN: name === "path-cdn" ? process.env.TEST_SITE_URL : undefined,
      },
    );
    if (code !== 0) {
      failed = true;
      break;
    }
  }
}
// The queue cases need matching fault/source fixtures and quota-safe batches.
if (!failed && (!group || group === "queue")) {
  const code = await execute(process.execPath, ["tools/work-queue-e2e.mjs"], {
    TEST_API_BINARY: apiBinary,
    WORK_QUEUE_INCLUDE_GUESTS: options.includes("--accounts-only") ? "false" : "true",
  });
  if (code !== 0) {
    console.error("The work queue account browser gate failed.");
    failed = true;
  }
}
if (!failed) failed = !(await runSelectedQueueGates(apiBinary));
// These proofs own real API, worker, clock and SMTP hosts. Run them in order
// after Playwright has closed the account servers that use the same API port.
for (const batch of proofs) {
  if (group && group !== batch.name) continue;
  if (failed) break;
  console.log(`Browser batch: ${batch.name}`);
  const code = await execute(process.execPath, [`tests/e2e/${batch.name}.mjs`], {
    TEST_SITE_URL: process.env.TEST_SITE_URL,
    TEST_CONTENT_MANIFEST: path.resolve(
      process.env.TEST_CONTENT_MANIFEST ??
        process.env.CONTENT_PACK_PATH ??
        "apps/web/public/packs/manifest.json",
    ),
    [batch.profile]: "",
    [batch.output]: path.resolve(`test-results/${batch.name}`),
    ...(batch.name === "duel-rewards" ? { DUEL_REWARD_BINARY: undefined } : {}),
    ...(batch.name === "notices" ? { NOTICES_BINARY: undefined, NOTICES_GROUP: "" } : {}),
  });
  if (code !== 0) {
    console.error(`The ${batch.label} browser gate failed.`);
    failed = true;
  }
}
if (!group && (await readdir(reports)).some((file) => file.endsWith(".zip"))) {
  const code = await run(["merge-reports", "--reporter=html", reports], {
    PLAYWRIGHT_HTML_OPEN: "never",
  });
  failed ||= code !== 0;
}
process.exitCode = failed ? 1 : 0;
