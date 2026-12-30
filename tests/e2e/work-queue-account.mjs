// Real local account tests. Each batch retains the normal auth limits.
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { closeSync, openSync } from "node:fs";
import { chmod, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from "node:fs/promises";
import net from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { checkE2EOrigins, e2eOriginEnvironment } from "../../tools/e2e-origins.mjs";
import { startWorkQueueBackend, workQueueOrigin } from "./support/work-queue-backend.mjs";
import { createWorkQueueAdmin } from "./support/work-queue-services.mjs";

export const workQueueProfiles = [
  "mobile-chromium",
  "mobile-webkit",
  "desktop-chromium",
  "desktop-firefox",
];
const first =
  "Challenge-only guest work|Keep this device only blocks|lost real account reply|API outage|partial account restore|Two tabs accept|in-progress guest queue draft";
const last =
  "account change during real native|Sign-out waits|without Web Locks|Native restore rejects|cold account page waits";
export function workQueueBatches() {
  return workQueueProfiles.flatMap((project) => [
    { project, group: "first", grep: first, expected: 7, emailStarts: 8, fixture: null },
    { project, group: "last", grep: last, expected: 5, emailStarts: 7, fixture: null },
    {
      project,
      group: "failing-final",
      grep: "Trusted failing-final",
      expected: 1,
      emailStarts: 2,
      fixture: "failing-final",
    },
    {
      project,
      group: "source-history",
      grep: "Same-label source-history",
      expected: 2,
      emailStarts: 2,
      fixture: "source-history",
    },
  ]);
}
// Only print source locations and fixed error categories. Reports can contain sign-in data.
export async function reportQueueFailure(cause, reportPath) {
  const locations = new Set();
  function collect(stack) {
    for (const match of stack?.matchAll(
      /(?:support\/)?work-queue[\w.-]*\.(?:ts|mjs):\d+(?::\d+)?/g,
    ) ?? [])
      locations.add(match[0]);
  }
  collect(cause.stack);
  collect(cause.cause?.cause?.stack);
  try {
    const report = JSON.parse(await readFile(reportPath, "utf8"));
    function inspect(suite) {
      for (const spec of suite.specs ?? []) {
        for (const test of spec.tests) {
          for (const result of test.results) {
            if (["failed", "timedOut", "interrupted"].includes(result.status)) {
              collect(`${spec.file}:${spec.line}`);
              console.error("Queue case", result.status, "after", result.duration, "ms");
            }
            for (const error of result.errors ?? []) {
              const kind =
                /NS_BINDING_ABORTED|NS_ERROR_[A-Z_]+|intercepts pointer events|waiting for locator|element is not enabled|TimeoutError|Target closed|ERR_ABORTED|strict mode violation|Execution context was destroyed/u.exec(
                  error.message ?? "",
                );
              if (kind) console.error("Queue browser failure", kind[0]);
              collect(error.stack);
              collect(error.message);
              if (error.location) collect(`${error.location.file}:${error.location.line}`);
            }
          }
        }
      }
      for (const child of suite.suites ?? []) inspect(child);
    }
    inspect(report);
    for (const error of report.errors ?? []) collect(error.stack);
  } catch (error) {
    if (error.code !== "ENOENT") console.error("Cannot read the queue test report.");
  }
  try {
    const log = await readFile(path.join(path.dirname(reportPath), "playwright.log"), "utf8");
    collect(log);
  } catch (error) {
    if (error.code !== "ENOENT") console.error("Cannot read the queue test log.");
  }
  if (locations.size) console.error("Check these queue test locations", ...locations);
}

export function checkWorkQueueReport(report, expected) {
  const cases = [];
  const visit = (suite) => {
    for (const spec of suite.specs ?? []) cases.push(...(spec.tests ?? []));
    for (const child of suite.suites ?? []) visit(child);
  };
  visit(report);
  if (
    report.errors?.length ||
    cases.length !== expected ||
    cases.some(
      (item) =>
        item.expectedStatus !== "passed" ||
        item.results?.length !== 1 ||
        item.results[0].status !== "passed" ||
        item.results[0].retry !== 0,
    )
  )
    throw Error("Work queue tests did not pass the exact case count with zero skips or retries.");
  return { passed: cases.length, skipped: 0, retries: 0 };
}

async function startHistoryControl(backend, folder) {
  const socketPath = path.resolve(".local", `wq-control-${randomBytes(10).toString("hex")}.sock`);
  const sockets = new Set();
  const server = net.createServer((socket) => {
    sockets.add(socket);
    socket.once("close", () => sockets.delete(socket));
    socket.setTimeout(55000, () => socket.destroy());
    let input = "",
      handled = false;
    socket.on("error", () => {});
    socket.on("data", async (chunk) => {
      if (handled) return;
      input += chunk;
      if (input.length > 128) {
        handled = true;
        socket.destroy();
        return;
      }
      if (!input.includes("\n")) return;
      handled = true;
      try {
        const action = input.trim();
        if (action !== "reset" && action !== "switch") throw Error("Unknown history action.");
        const state = await backend[action]();
        if (state.state !== "ready") throw Error("The owned API is not ready.");
        socket.end(`${JSON.stringify({ ok: true, selection: state.selection })}\n`);
      } catch {
        socket.end(`${JSON.stringify({ ok: false, error: "The owned history switch failed." })}\n`);
      }
    });
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(socketPath, resolve);
  });
  await chmod(socketPath, 0o600);
  const script = path.join(folder, "history-control.mjs");
  await writeFile(
    script,
    `import net from "node:net";
const action = process.argv[2];
if (action !== "reset" && action !== "switch") throw Error("Unknown history action.");
const socket = net.createConnection(${JSON.stringify(socketPath)});
socket.setTimeout(55000, () => socket.destroy(Error("History control timed out.")));
socket.once("connect", () => socket.write(action + "\\n"));
let body = "";
socket.on("data", chunk => { body += chunk; if (body.length > 16384) socket.destroy(Error("History response too large.")); });
socket.once("error", () => { process.exitCode = 1; });
socket.once("end", () => { try { if (!JSON.parse(body).ok) process.exitCode = 1; } catch { process.exitCode = 1; } });
`,
    { mode: 0o600, flag: "wx" },
  );
  return {
    script,
    async close() {
      for (const socket of sockets) socket.destroy();
      await new Promise((resolve, reject) =>
        server.close((error) => (error ? reject(error) : resolve())),
      );
      await rm(socketPath, { force: true });
    },
  };
}

export function executeWorkQueueBatch({ pnpmPath, args, env, log, signal }) {
  return new Promise((resolve, reject) => {
    const output = openSync(log, "a", 0o600);
    const javascript = /\.(?:c|m)?js$/iu.test(pnpmPath);
    const child = spawn(
      javascript ? process.execPath : pnpmPath,
      [...(javascript ? [pnpmPath] : []), "exec", "playwright", "test", ...args],
      {
        env: { ...process.env, ...env },
        stdio: ["ignore", output, output],
      },
    );
    closeSync(output);
    let killTimer;
    const stop = () => {
      child.kill("SIGTERM");
      killTimer = setTimeout(() => {
        if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
      }, 8000);
      killTimer.unref();
    };
    signal.addEventListener("abort", stop, { once: true });
    child.once("error", reject);
    child.once("exit", (code) => {
      clearTimeout(killTimer);
      signal.removeEventListener("abort", stop);
      resolve(code ?? 1);
    });
    if (signal.aborted) stop();
  });
}

/** All 60 cases run against real local services. Dependencies are only for runner unit tests. */
export async function runWorkQueueAccount(options, dependencies = {}) {
  const start = dependencies.start ?? startWorkQueueBackend;
  const execute = dependencies.execute ?? executeWorkQueueBatch;
  const createAdmin = dependencies.createAdmin ?? createWorkQueueAdmin;
  const siteUrl = workQueueOrigin(options.siteUrl),
    faultSiteUrl = workQueueOrigin(options.faultSiteUrl),
    apiUrl = workQueueOrigin(options.apiUrl);
  const origins = options.origins
    ? checkE2EOrigins(options.origins, options.originEnvironment ?? {})
    : null;
  if (
    origins &&
    (siteUrl !== origins.primary || faultSiteUrl !== origins.primary || apiUrl !== origins.api)
  )
    throw Error("Queue sites and API must match the saved origins.");
  if (origins && !dependencies.startSite)
    throw Error("Saved queue origins require an owned batch site.");
  const originEnvironment = origins ? e2eOriginEnvironment(origins) : {};
  const mailpit = new URL(options.mailpitUrl);
  if (
    mailpit.protocol !== "http:" ||
    !["localhost", "127.0.0.1", "[::1]"].includes(mailpit.hostname)
  )
    throw Error("Mailpit must be a local test service.");
  if (!options.pnpmPath)
    throw Error("Run the account test runner through pnpm or supply pnpmPath.");
  const local = await realpath(".local"),
    parent = await realpath(options.outputDirectory);
  if (parent !== local && !parent.startsWith(`${local}${path.sep}`))
    throw Error("Account test output must stay in workspace .local.");
  const folder = await mkdtemp(path.join(parent, "work-queue-account-"));
  const controller = new AbortController();
  const interrupt = () => controller.abort();
  options.signal?.addEventListener("abort", interrupt, { once: true });
  if (options.signal?.aborted) controller.abort();
  process.once("SIGINT", interrupt);
  process.once("SIGTERM", interrupt);
  const all = options.batches ?? workQueueBatches();
  const plan = options.project ? all.filter((batch) => batch.project === options.project) : all;
  if (!plan.length) throw Error("No work queue tests match the selected project.");
  const batches = [];
  let failed = false;
  try {
    for (const batch of plan) {
      if (controller.signal.aborted) throw Error("The account test runner was interrupted.");
      const directory = path.join(folder, `${batch.project}-${batch.group}`);
      await mkdir(directory, { mode: 0o700 });
      const fault = batch.fixture === "failing-final";
      const activeSite = fault ? faultSiteUrl : siteUrl;
      const reportPath = path.join(directory, "results.json");
      const configuration = path.join(directory, "playwright.config.ts");
      const testFile =
        batch.testFile ??
        (batch.fixture ? "work-queue-account-fixtures.spec.ts" : "work-queue-account.spec.ts");
      await writeFile(
        configuration,
        `import { defineConfig } from "@playwright/test";
import normal from ${JSON.stringify(path.resolve("playwright.config.ts"))};
export default defineConfig({ ...normal, testDir: ${JSON.stringify(path.resolve("tests/e2e"))},
  testMatch: ${JSON.stringify(testFile)}, testIgnore: [], webServer: undefined, workers: 1, retries: 0,
  reporter: [["list"], ["json", { outputFile: ${JSON.stringify(reportPath)} }]],
  outputDir: ${JSON.stringify(path.join(directory, "output"))}, use: { ...normal.use, actionTimeout: 30000, baseURL: ${JSON.stringify(activeSite)} }
});\n`,
        { flag: "wx" },
      );
      let backend,
        site,
        siteCleanup,
        control,
        error,
        exit = 1,
        result,
        cleanup;
      try {
        if (dependencies.startSite) {
          site = await dependencies.startSite({ batch });
          if (site.url !== activeSite) throw Error("The owned queue site has a different origin.");
        }
        controller.signal.throwIfAborted();
        backend = await start({
          ...options,
          apiUrl,
          siteUrl: activeSite,
          manifest: fault ? options.faultManifest : options.manifest,
          historyManifest: batch.fixture === "source-history" ? options.historyManifest : null,
          outputDirectory: path.join(directory, "backend"),
          admin: createAdmin(options),
        });
        if (batch.fixture === "source-history")
          control = await startHistoryControl(backend, directory);
        exit = await execute({
          pnpmPath: options.pnpmPath,
          args: [
            "--config",
            configuration,
            "--workers",
            "1",
            "--max-failures",
            "1",
            "--project",
            batch.project,
            "--grep",
            batch.grep,
          ],
          env: {
            ...originEnvironment,
            COGORE_WORK_QUEUE_URL: activeSite,
            COGORE_WORK_QUEUE_CONTENT_DIR: options.contentDirectory ?? "",
            COGORE_WORK_QUEUE_API_URL: apiUrl,
            COGORE_WORK_QUEUE_DIST: path.resolve(fault ? options.faultDist : options.baselineDist),
            COGORE_WORK_QUEUE_FIXTURE: batch.fixture ?? "",
            COGORE_WORK_QUEUE_HISTORY_CONTROL: control?.script ?? "",
            TEST_MAILPIT_URL: mailpit.href,
          },
          log: path.join(directory, "playwright.log"),
          signal: controller.signal,
        });
        controller.signal.throwIfAborted();
        if (exit !== 0) throw Error("The work queue browser batch failed.");
        result = checkWorkQueueReport(
          JSON.parse(await readFile(reportPath, "utf8")),
          batch.expected,
        );
      } catch (cause) {
        error = cause.message;
        await reportQueueFailure(cause, reportPath);
        if (!backend && cause.cause?.cleanup) cleanup = cause.cause.cleanup;
      } finally {
        const cleanupErrors = [];
        if (control)
          try {
            await control.close();
          } catch (cause) {
            cleanupErrors.push(cause.message);
          }
        if (backend)
          try {
            cleanup = await backend.close();
          } catch (cause) {
            cleanupErrors.push(cause.message);
          }
        if (
          cleanupErrors.length ||
          !cleanup?.databaseAbsent ||
          !cleanup?.redisEmpty ||
          cleanup?.failures?.length
        )
          error = [error, "Private service cleanup failed.", ...cleanupErrors]
            .filter(Boolean)
            .join(" ");
        if (site)
          try {
            siteCleanup = await site.close();
            if (!siteCleanup?.closed || siteCleanup.errors?.length)
              error = [error, "Owned batch site cleanup failed."].filter(Boolean).join(" ");
          } catch (cause) {
            error = [error, "Owned batch site cleanup failed.", cause.message]
              .filter(Boolean)
              .join(" ");
          }
        const record = {
          ...batch,
          exit,
          result,
          cleanup,
          ...(siteCleanup ? { siteCleanup } : {}),
          error: error ?? null,
        };
        batches.push(record);
        await writeFile(path.join(directory, "batch.json"), `${JSON.stringify(record, null, 2)}\n`);
      }
      if (error) {
        failed = true;
        break;
      }
    }
  } catch (cause) {
    failed = true;
    batches.push({ error: cause.message });
  } finally {
    options.signal?.removeEventListener("abort", interrupt);
    process.removeListener("SIGINT", interrupt);
    process.removeListener("SIGTERM", interrupt);
  }
  if (controller.signal.aborted) failed = true;
  const summary = {
    folder,
    exit: failed ? 1 : 0,
    passed: batches.reduce((count, batch) => count + (batch.result?.passed ?? 0), 0),
    expected: plan.reduce((sum, batch) => sum + batch.expected, 0),
    batches,
  };
  if (summary.passed !== summary.expected) summary.exit = 1;
  await writeFile(path.join(folder, "result.json"), `${JSON.stringify(summary, null, 2)}\n`);
  return summary;
}

export function workQueueOptions(env = process.env) {
  const required = (key) => {
    if (!env[key]) throw Error(`Missing local account test input: ${key}`);
    return env[key];
  };
  return {
    binary: required("COGORE_WORK_QUEUE_API_BINARY"),
    manifest: required("COGORE_WORK_QUEUE_MANIFEST"),
    faultManifest: required("COGORE_WORK_QUEUE_FAULT_MANIFEST"),
    historyManifest: required("COGORE_WORK_QUEUE_HISTORY_MANIFEST"),
    baselineDist: required("COGORE_WORK_QUEUE_DIST"),
    faultDist: required("COGORE_WORK_QUEUE_FAULT_DIST"),
    siteUrl: required("COGORE_WORK_QUEUE_URL"),
    faultSiteUrl: required("COGORE_WORK_QUEUE_FAULT_URL"),
    apiUrl: required("COGORE_WORK_QUEUE_API_URL"),
    databaseUrl: required("TEST_DATABASE_URL"),
    redisUrl: required("TEST_REDIS_URL"),
    smtpHost: required("TEST_SMTP_HOST"),
    smtpPort: Number(required("TEST_SMTP_PORT")),
    mailpitUrl: required("TEST_MAILPIT_URL"),
    outputDirectory: required("COGORE_WORK_QUEUE_OUTPUT"),
    pnpmPath: required("npm_execpath"),
    postgresContainer: env.TEST_POSTGRES_CONTAINER,
    redisContainer: env.TEST_REDIS_CONTAINER,
  };
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const result = await runWorkQueueAccount(workQueueOptions());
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
