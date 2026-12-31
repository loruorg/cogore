// Real product target. Fixed inputs and each test's private service batch have one owner.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createWriteStream } from "node:fs";
import { mkdtemp, readFile, realpath, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { queueProject } from "../../tools/e2e-batches.mjs";
import { startHistoryController } from "./support/work-queue-history-controller.mjs";
import { createWorkQueueAdmin } from "./support/work-queue-services.mjs";
import { checkWorkQueueReport, reportQueueFailure } from "./work-queue-account.mjs";

const message = (error) => (error instanceof Error ? error.message : String(error));
const delay = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/** Stop only the group created by this spawn, including leaves after the parent exits. */
export async function executeHistoryTests({ file, args, env, log, signal, stopTimeout = 5000 }) {
  if (signal?.aborted) throw Error("History tests were interrupted.");
  const output = createWriteStream(log, { flags: "wx", mode: 0o600 });
  let child,
    failure,
    ended = false,
    timer;
  const group = process.platform !== "win32";
  const closed = new Promise((resolve) => output.once("close", resolve));
  function kill(kind) {
    if (!child?.pid || (!group && ended)) return;
    try {
      if (group) process.kill(-child.pid, kind);
      else child.kill(kind);
    } catch (error) {
      if (error.code !== "ESRCH") failure ??= error;
    }
  }
  function stop(error) {
    failure ??= error;
    kill("SIGTERM");
    if (child && !timer) timer = setTimeout(() => kill("SIGKILL"), stopTimeout);
  }
  const abort = () => stop(Error("History tests were interrupted."));
  signal?.addEventListener("abort", abort, { once: true });
  function alive() {
    if (!group || !child?.pid) return false;
    try {
      process.kill(-child.pid, 0);
      return true;
    } catch (error) {
      if (error.code === "ESRCH") return false;
      if (error.code === "EPERM") return true;
      throw error;
    }
  }
  let status;
  try {
    await new Promise((resolve, reject) => {
      output.once("open", resolve);
      output.on("error", (error) => {
        reject(error);
        stop(error);
      });
    });
    if (signal?.aborted) throw Error("History tests were interrupted.");
    child = spawn(file, args, { env, detached: group, stdio: ["ignore", "pipe", "pipe"] });
    child.once("error", (error) => {
      failure ??= error;
    });
    child.stdout.pipe(output, { end: false });
    child.stderr.pipe(output, { end: false });
    status = await new Promise((resolve) =>
      child.once("close", (code) => {
        ended = true;
        resolve(code);
      }),
    );
  } finally {
    try {
      if (alive()) {
        stop(failure ?? Error("History test child left a live owned process."));
        const end = Date.now() + stopTimeout + 5000;
        while (alive()) {
          if (Date.now() > end) {
            failure = Error("The owned history process group did not stop.");
            break;
          }
          await delay(10);
        }
      }
    } catch (error) {
      failure = failure
        ? new AggregateError([failure, error], `${message(failure)}; ${message(error)}`)
        : error;
    }
    clearTimeout(timer);
    signal?.removeEventListener("abort", abort);
    output.end();
    await closed;
  }
  if (failure) throw failure;
  if (status !== 0) throw Error(`History tests exited ${status}; see ${log}`);
}
export function historyCommand(pnpmPath, args) {
  if (!pnpmPath) throw Error("A local pnpm executable is required.");
  return /\.(?:mjs|cjs|js)$/u.test(pnpmPath)
    ? { file: process.execPath, args: [pnpmPath, ...args] }
    : { file: pnpmPath, args };
}

async function snapshotSources(testFile) {
  const here = path.dirname(fileURLToPath(import.meta.url));
  const paths = [
    fileURLToPath(import.meta.url),
    path.join(here, "support/work-queue-history-controller.mjs"),
    path.join(here, "support/work-queue-history-backend.mjs"),
    path.resolve("tests/e2e/support/work-queue-services.mjs"),
    path.resolve("tests/e2e/support/auth-provider.mjs"),
    path.resolve("tests/e2e/work-queue-account.mjs"),
    path.resolve("tests/e2e/support/auth.ts"),
    path.resolve("playwright.config.ts"),
    path.resolve("package.json"),
    path.resolve("pnpm-lock.yaml"),
    testFile,
    path.join(path.dirname(testFile), "support/work-queue-history.ts"),
  ];
  const result = {};
  for (const file of paths) {
    if ((await stat(file)).size > 16 * 1024 * 1024)
      throw Error("History test source is too large.");
    result[path.relative(process.cwd(), file)] = createHash("sha256")
      .update(await readFile(file))
      .digest("hex");
  }
  return result;
}

export async function runWorkQueueHistory(options, dependencies = {}) {
  const start = dependencies.start ?? startHistoryController,
    execute = dependencies.execute ?? executeHistoryTests,
    admin = dependencies.createAdmin ?? createWorkQueueAdmin;
  const local = await realpath(".local"),
    parent = await realpath(options.outputDirectory ?? local);
  if (parent !== local && !parent.startsWith(local + path.sep))
    throw Error("History runner output must stay in workspace .local.");
  const mailpit = new URL(options.mailpitUrl);
  if (
    mailpit.protocol !== "http:" ||
    !["localhost", "127.0.0.1", "[::1]"].includes(mailpit.hostname) ||
    mailpit.username ||
    mailpit.password
  )
    throw Error("History email tests require local Mailpit.");
  const command = historyCommand(options.pnpmPath, []),
    folder = await mkdtemp(path.join(parent, "work-queue-history-"));
  const abort = new AbortController(),
    interrupt = () => abort.abort();
  options.signal?.addEventListener("abort", interrupt, { once: true });
  if (options.signal?.aborted) interrupt();
  process.on("SIGINT", interrupt);
  process.on("SIGTERM", interrupt);
  const expected = options.project ? 10 : 40;
  let controller, result, cleanup, error, sourceSha256;
  const testFile = path.resolve(options.testFile ?? "tests/e2e/work-queue-history.spec.ts");
  try {
    if (abort.signal.aborted) throw Error("History runner was interrupted.");
    sourceSha256 = await snapshotSources(testFile);
    controller = await start({ ...options, admin: admin(options), outputDirectory: folder });
    if (abort.signal.aborted) throw Error("History runner was interrupted.");
    const report = path.join(folder, "results.json"),
      config = path.join(folder, "playwright.config.ts");
    await writeFile(
      config,
      `import { defineConfig } from '@playwright/test';\nimport normal from ${JSON.stringify(path.resolve("playwright.config.ts"))};\nexport default defineConfig({...normal,testDir:${JSON.stringify(path.dirname(testFile))},testMatch:${JSON.stringify(path.basename(testFile))},testIgnore:[],webServer:undefined,fullyParallel:false,workers:1,retries:0,reporter:[['list'],['json',{outputFile:${JSON.stringify(report)}}]],outputDir:${JSON.stringify(path.join(folder, "output"))},use:{...normal.use,baseURL:${JSON.stringify(options.siteUrl)}}});\n`,
      { flag: "wx", mode: 0o600 },
    );
    const args = [
      "exec",
      "playwright",
      "test",
      "--config",
      config,
      ...(options.project ? ["--project", options.project] : []),
      "--workers",
      "1",
      "--max-failures",
      "1",
    ];
    await execute({
      ...command,
      args: [...command.args, ...args],
      env: {
        ...process.env,
        WORK_QUEUE_HISTORY_METADATA: controller.metadataFile,
        WORK_QUEUE_HISTORY_CONTROL_TOKEN: controller.token,
        TEST_MAILPIT_URL: options.mailpitUrl,
      },
      log: path.join(folder, "playwright.log"),
      signal: abort.signal,
    });
    if (abort.signal.aborted) throw Error("History runner was interrupted.");
    result = checkWorkQueueReport(JSON.parse(await readFile(report, "utf8")), expected);
    await controller.verify();
    if (JSON.stringify(sourceSha256) !== JSON.stringify(await snapshotSources(testFile)))
      throw Error("History test source changed during the run.");
  } catch (cause) {
    error = message(cause);
    await reportQueueFailure(cause, path.join(folder, "results.json"));
  } finally {
    try {
      if (controller) cleanup = await controller.close();
    } catch (cause) {
      cleanup = { closed: false, failures: [message(cause)] };
    }
    process.removeListener("SIGINT", interrupt);
    process.removeListener("SIGTERM", interrupt);
    options.signal?.removeEventListener("abort", interrupt);
  }
  const exit = error || !cleanup?.closed || cleanup.failures?.length ? 1 : 0;
  const proof = {
    schema: 1,
    scope: `${expected} real product history cases. The controller resets private services before each case.`,
    folder,
    sourceSha256,
    expected,
    passed: result?.passed ?? 0,
    exit,
    error,
    cleanup,
  };
  await writeFile(path.join(folder, "runner-proof.json"), `${JSON.stringify(proof, null, 2)}\n`, {
    mode: 0o600,
  });
  return proof;
}
export async function historyOptions(env = process.env) {
  const required = (key) => {
    if (!env[key]) throw Error(`Missing local history test input: ${key}`);
    return env[key];
  };
  const file = required("WORK_QUEUE_HISTORY_RUN_INPUTS");
  if ((await stat(file)).size > 65536) throw Error("History runner input is too large.");
  const inputs = JSON.parse(await readFile(file, "utf8"));
  if (inputs.schema !== 1) throw Error("Unknown history runner input schema.");
  return {
    ...inputs,
    databaseUrl: required("TEST_DATABASE_URL"),
    redisUrl: required("TEST_REDIS_URL"),
    smtpHost: required("TEST_SMTP_HOST"),
    smtpPort: Number(required("TEST_SMTP_PORT")),
    mailpitUrl: required("TEST_MAILPIT_URL"),
    pnpmPath: required("npm_execpath"),
    postgresContainer: env.TEST_POSTGRES_CONTAINER,
    redisContainer: env.TEST_REDIS_CONTAINER,
  };
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const result = await runWorkQueueHistory({
    ...(await historyOptions()),
    project: queueProject(process.argv.slice(2)),
  });
  console.log(
    JSON.stringify({
      folder: result.folder,
      exit: result.exit,
      passed: result.passed,
      expected: result.expected,
    }),
  );
  process.exitCode = result.exit;
}
