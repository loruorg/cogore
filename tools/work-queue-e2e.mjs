// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This process owns local test hosts.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, openSync, writeSync } from "node:fs";
import { mkdir, mkdtemp, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  runWorkQueueAccount,
  workQueueBatches,
  workQueueProfiles,
} from "../tests/e2e/work-queue-account.mjs";

import { queueProject } from "./e2e-batches.mjs";
import { checkE2EOrigins } from "./e2e-origins.mjs";

const apiUrl = "http://localhost:8081";
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const message = (error) => (error instanceof Error ? error.message : String(error));

export function workQueueE2EOptions(env = process.env) {
  if (!env.TEST_API_BINARY) throw Error("TEST_API_BINARY must name the fixed local API binary.");
  if (!env.npm_execpath) throw Error("Run the work queue tests through pnpm.");
  return {
    originEnvironment: Object.fromEntries(
      [
        "TEST_SITE_URL",
        "TEST_PATH_PAGE_URL",
        "COGORE_PATH_CONTENT_BASE_URL",
        "PUBLIC_API_URL",
        "TEST_API_URL",
        "COGORE_WORK_QUEUE_OFFLINE_ORIGIN",
        "COGORE_WORK_QUEUE_PACKS_ORIGIN",
      ]
        .filter((key) => env[key] !== undefined)
        .map((key) => [key, env[key]]),
    ),
    includeGuests: env.WORK_QUEUE_INCLUDE_GUESTS === "true",
    metadataPath: path.resolve(env.WORK_QUEUE_E2E_METADATA ?? ".local/e2e-work-queue.json"),
    outputDirectory: path.resolve(".local"),
    binary: env.TEST_API_BINARY,
    pnpmPath: env.npm_execpath,
    databaseUrl:
      env.TEST_DATABASE_URL ?? "postgres://cogore:local-development-only@127.0.0.1:55432/cogore",
    redisUrl: env.TEST_REDIS_URL ?? "redis://127.0.0.1:56379",
    smtpHost: env.TEST_SMTP_HOST ?? env.SMTP_HOST ?? "127.0.0.1",
    smtpPort: Number(env.TEST_SMTP_PORT ?? env.SMTP_PORT ?? "51025"),
    mailpitUrl: env.TEST_MAILPIT_URL ?? "http://127.0.0.1:8025",
    postgresContainer: env.TEST_POSTGRES_CONTAINER,
    redisContainer: env.TEST_REDIS_CONTAINER,
  };
}

async function readMetadata(file, environment) {
  const metadata = JSON.parse(await readFile(file, "utf8"));
  if (!metadata || Array.isArray(metadata) || metadata.schema !== 1)
    throw Error("Work queue build metadata must have schema 1.");
  const origins = checkE2EOrigins(metadata.origins, environment);
  for (const field of ["manifest", "faultManifest", "historyManifest", "baselineDist", "faultDist"])
    if (typeof metadata[field] !== "string" || !path.isAbsolute(metadata[field]))
      throw Error(`Work queue metadata needs an absolute ${field} path.`);
  if (metadata.modelVersion === "work-queue/1") {
    if (
      typeof metadata.contentDirectory !== "string" ||
      !path.isAbsolute(metadata.contentDirectory) ||
      Object.keys(metadata.contentFiles ?? {}).length !== 26
    )
      throw Error("V1 queue metadata must pin its fixed author inputs.");
    for (const [file, expected] of Object.entries(metadata.contentFiles)) {
      if (
        path.isAbsolute(file) ||
        file.split("/").some((part) => !part || part === "." || part === "..") ||
        file.includes("\\")
      )
        throw Error("A V1 author input path is invalid.");
      if (hash(await readFile(path.join(metadata.contentDirectory, file))) !== expected)
        throw Error("A fixed V1 author input changed.");
    }
  }
  const manifests = {};
  for (const field of ["manifest", "faultManifest", "historyManifest"]) {
    const expected = metadata[`${field}Sha256`];
    if (typeof expected !== "string" || !/^[a-f0-9]{64}$/u.test(expected))
      throw Error(`Work queue metadata needs a ${field} SHA-256 hash.`);
    const bytes = await readFile(metadata[field]);
    if (hash(bytes) !== expected) throw Error(`The ${field} bytes changed after the web build.`);
    const manifest = JSON.parse(bytes.toString("utf8"));
    if (!manifest || Array.isArray(manifest) || typeof manifest !== "object")
      throw Error(`The ${field} must contain a JSON object.`);
    manifests[field] = bytes;
  }
  const pages = {};
  for (const field of ["baselineDist", "faultDist"]) {
    if (!(await stat(metadata[field])).isDirectory())
      throw Error(`The ${field} path must be a built web directory.`);
    const html = path.join(metadata[field], "c/work-queue.html");
    const target = (await stat(html).catch(() => null))?.isFile()
      ? html
      : path.join(metadata[field], "c/work-queue/index.html");
    pages[field] = await readFile(target);
    if (!pages[field].length) throw Error(`The ${field} challenge page is empty.`);
  }
  return { metadata, manifests, pages, origins };
}

function ownFrontdoor({ name, directory, folder, controller, dependencies, origins }) {
  const log = path.join(folder, `${name}-frontdoor.log`);
  const descriptor = openSync(log, "wx", 0o600);
  let child;
  try {
    child = (dependencies.spawn ?? spawn)(
      process.execPath,
      [dependencies.frontdoorScript ?? path.resolve("tests/e2e/support/share-frontdoor.mjs")],
      {
        env: {
          PATH: process.env.PATH,
          WEB_DIST_PATH: directory,
          TEST_SHARE_PORT: new URL(origins.primary).port,
          TEST_SITE_URL: origins.secondary,
          TEST_API_URL: apiUrl,
        },
        stdio: ["ignore", "pipe", descriptor],
      },
    );
  } catch (error) {
    closeSync(descriptor);
    throw error;
  }
  const owned = { name, child, log, closing: false, ended: false, url: null, error: null };
  let startupText = "";
  child.stdout.on("data", (bytes) => {
    writeSync(descriptor, bytes);
    if (owned.url || startupText.length > 65536) return;
    startupText += bytes.toString("utf8");
    const match = startupText.match(/Local share origin is ready on (\d+)\./u);
    const port = Number(match?.[1]);
    if (match) {
      if (`http://localhost:${port}` !== origins.primary) {
        owned.error = "The frontdoor announced a different origin.";
        controller.abort(Error(owned.error));
      } else owned.url = origins.primary;
    }
  });
  child.once("error", (error) => {
    owned.error = message(error);
    if (!owned.closing) controller.abort(Error(`${name} frontdoor could not start.`));
  });
  child.once("exit", (code, signal) => {
    owned.ended = true;
    owned.code = code;
    owned.signal = signal;
    if (!owned.closing) controller.abort(Error(`${name} frontdoor exited before cleanup.`));
  });
  owned.closed = new Promise((resolve) => {
    child.once("close", (code, signal) => {
      owned.ended = true;
      owned.code = code;
      owned.signal = signal;
      closeSync(descriptor);
      resolve(true);
    });
  });
  return owned;
}

async function pause(milliseconds, signal) {
  signal?.throwIfAborted();
  await new Promise((resolve, reject) => {
    const done = () => {
      signal?.removeEventListener("abort", abort);
      resolve();
    };
    const timer = setTimeout(done, milliseconds);
    const abort = () => {
      clearTimeout(timer);
      signal.removeEventListener("abort", abort);
      reject(signal.reason);
    };
    signal?.addEventListener("abort", abort, { once: true });
  });
}

async function waitForFrontdoor(owned, expected, signal, deadlineMs) {
  const deadline = Date.now() + deadlineMs;
  while (Date.now() < deadline) {
    signal.throwIfAborted();
    if (owned.url) {
      try {
        const requestSignal = AbortSignal.any([
          signal,
          AbortSignal.timeout(Math.max(1, Math.min(1000, deadline - Date.now()))),
        ]);
        for (const [route, bytes] of [
          ["/c/work-queue", expected.page],
          ["/packs/manifest.json", expected.manifest],
        ]) {
          const response = await fetch(owned.url + route, {
            signal: requestSignal,
            redirect: "error",
          });
          if (response.status !== 200)
            throw Error(`${owned.name} frontdoor did not serve ${route}.`);
          if (!Buffer.from(await response.arrayBuffer()).equals(bytes))
            throw Error(`${owned.name} frontdoor served different bytes for ${route}.`);
        }
        signal.throwIfAborted();
        return;
      } catch (error) {
        signal.throwIfAborted();
        // A ready child with a wrong page or pack must fail at once.
        if (!(error instanceof TypeError) && error.name !== "TimeoutError") throw error;
      }
    }
    await pause(Math.min(50, Math.max(1, deadline - Date.now())), signal);
  }
  throw Error(`${owned.name} frontdoor startup exceeded ${deadlineMs} ms.`);
}

async function waitForClose(owned, timeout) {
  let timer;
  try {
    return await Promise.race([
      owned.closed,
      new Promise((resolve) => {
        timer = setTimeout(() => resolve(false), timeout);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

async function closeFrontdoor(owned, timeout) {
  owned.closing = true;
  const errors = [];
  let forced = false;
  const stop = (signal) => {
    if (owned.ended) return;
    try {
      if (!owned.child.kill(signal)) errors.push(`Could not send ${signal}.`);
    } catch (error) {
      errors.push(message(error));
    }
  };
  stop("SIGTERM");
  if (!(await waitForClose(owned, timeout))) {
    forced = true;
    stop("SIGKILL");
  }
  const closed = await waitForClose(owned, timeout);
  if (!closed) errors.push("The owned frontdoor did not close.");
  if (owned.code !== null && owned.code !== undefined && owned.code !== 0)
    errors.push(`The owned frontdoor exited with code ${owned.code}.`);
  if (owned.error) errors.push(owned.error);
  return {
    name: owned.name,
    pid: owned.child.pid ?? null,
    url: owned.url,
    closed,
    forced,
    errors,
  };
}

/** Dependencies replace hosts only in process lifecycle tests, never product proof. */
export async function runWorkQueueE2E(options, dependencies = {}) {
  const controller = new AbortController();
  const signals = dependencies.signals ?? process;
  const interrupt = (signal) => controller.abort(Error(`Work queue tests received ${signal}.`));
  const onInt = () => interrupt("SIGINT");
  const onTerm = () => interrupt("SIGTERM");
  const onAbort = () => controller.abort(options.signal.reason);
  signals.on("SIGINT", onInt);
  signals.on("SIGTERM", onTerm);
  options.signal?.addEventListener("abort", onAbort, { once: true });
  if (options.signal?.aborted) onAbort();
  const children = [];
  const cleanup = [];
  let folder, account, error;
  try {
    await mkdir(options.outputDirectory, { recursive: true });
    folder = await mkdtemp(path.join(options.outputDirectory, "work-queue-e2e-"));
    const { metadata, manifests, pages, origins } = await readMetadata(
      options.metadataPath,
      options.originEnvironment ?? {},
    );
    let active = false;
    const startSite = async ({ batch }) => {
      controller.signal.throwIfAborted();
      if (active) throw Error("The previous queue site must close before another batch starts.");
      if (cleanup.some((item) => !item.closed || item.errors.length))
        throw Error("Owned frontdoor cleanup failed.");
      active = true;
      const fault = batch.fixture === "failing-final";
      const directory = fault ? "faultDist" : "baselineDist";
      const manifest = fault ? "faultManifest" : "manifest";
      let owned;
      try {
        owned = ownFrontdoor({
          name: `${children.length + 1}-${fault ? "fault" : "baseline"}`,
          directory: metadata[directory],
          folder,
          controller,
          dependencies,
          origins,
        });
        children.push(owned);
        owned.close = () => {
          owned.closeResult ??= closeFrontdoor(owned, dependencies.stopTimeoutMs ?? 5000).then(
            (result) => {
              cleanup.push(result);
              active = false;
              return result;
            },
          );
          return owned.closeResult;
        };
        await waitForFrontdoor(
          owned,
          { page: pages[directory], manifest: manifests[manifest] },
          controller.signal,
          dependencies.startupTimeoutMs ?? 30000,
        );
        return { url: owned.url, close: owned.close };
      } catch (cause) {
        if (owned) await owned.close();
        else active = false;
        throw cause;
      }
    };
    controller.signal.throwIfAborted();
    account = await (dependencies.runAccount ?? runWorkQueueAccount)(
      {
        ...options,
        contentDirectory: metadata.contentDirectory,
        ...(options.includeGuests
          ? {
              batches: workQueueProfiles.flatMap((project) => [
                {
                  project,
                  group: "v1-editor",
                  grep: ".*",
                  expected: 15,
                  emailStarts: 0,
                  fixture: null,
                  testFile: "work-queue.spec.ts",
                },
                ...workQueueBatches().filter((batch) => batch.project === project),
              ]),
            }
          : {}),
        manifest: metadata.manifest,
        faultManifest: metadata.faultManifest,
        historyManifest: metadata.historyManifest,
        baselineDist: metadata.baselineDist,
        faultDist: metadata.faultDist,
        apiUrl,
        origins,
        siteUrl: origins.primary,
        faultSiteUrl: origins.primary,
        outputDirectory: folder,
        signal: controller.signal,
      },
      { startSite },
    );
    controller.signal.throwIfAborted();
    if (account?.exit !== 0) throw Error("The work queue account tests failed.");
  } catch (cause) {
    error = message(cause);
    controller.abort(cause);
  } finally {
    for (const child of children) child.closing = true;
    for (const child of children) await child.close();
    options.signal?.removeEventListener("abort", onAbort);
    signals.removeListener("SIGINT", onInt);
    signals.removeListener("SIGTERM", onTerm);
  }
  if (controller.signal.aborted && !error) error = message(controller.signal.reason);
  if (cleanup.some((item) => !item.closed || item.errors.length))
    error = [error, "Owned frontdoor cleanup failed."].filter(Boolean).join(" ");
  const result = {
    folder: folder ?? null,
    exit: error ? 1 : 0,
    error: error ?? null,
    cleanup,
    account: account ?? null,
  };
  if (folder)
    await writeFile(path.join(folder, "result.json"), `${JSON.stringify(result, null, 2)}\n`, {
      mode: 0o600,
    });
  return result;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const result = await runWorkQueueE2E({
      ...workQueueE2EOptions(),
      project: queueProject(process.argv.slice(2)),
    });
    console.log(JSON.stringify({ folder: result.folder, exit: result.exit, error: result.error }));
    process.exitCode = result.exit;
  } catch (error) {
    console.error(message(error));
    process.exitCode = 1;
  }
}
