// Real local API lifecycle. No worker or paid provider is configured.
import { spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { closeSync, createReadStream, openSync } from "node:fs";
import { mkdir, readFile, realpath, stat, writeFile } from "node:fs/promises";
import net from "node:net";
import path from "node:path";
import { startAuthProvider } from "./auth-provider.mjs";

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
export function workQueueOrigin(raw) {
  const value = new URL(raw);
  if (
    value.protocol !== "http:" ||
    value.hostname !== "localhost" ||
    !value.port ||
    value.pathname !== "/" ||
    value.username ||
    value.password ||
    value.search ||
    value.hash
  )
    throw Error("Work queue site and API origins require explicit localhost HTTP ports.");
  return value.origin;
}
async function digest(file) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}
async function resolvedOutput(directory) {
  try {
    return await realpath(directory);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return path.join(await resolvedOutput(path.dirname(directory)), path.basename(directory));
  }
}
async function privateDirectory(directory) {
  const local = await realpath(".local"),
    target = await resolvedOutput(path.resolve(directory));
  if (!target.startsWith(`${local}${path.sep}`))
    throw Error("Work queue private state must stay in workspace .local.");
  await mkdir(target, { recursive: true, mode: 0o700 });
  if ((await realpath(target)) !== target) throw Error("Work queue private state path changed.");
  return target;
}
export async function startWorkQueueBackend(options) {
  const apiUrl = workQueueOrigin(options.apiUrl),
    siteUrl = workQueueOrigin(options.siteUrl);
  if (
    !["localhost", "127.0.0.1", "::1"].includes(options.smtpHost) ||
    !Number.isInteger(options.smtpPort) ||
    options.smtpPort < 1 ||
    options.smtpPort > 65535
  )
    throw Error("Work queue SMTP must be a local test service.");
  const databaseUrl = new URL(options.databaseUrl),
    redisUrl = new URL(options.redisUrl);
  if (
    !["postgres:", "postgresql:"].includes(databaseUrl.protocol) ||
    redisUrl.protocol !== "redis:"
  )
    throw Error("Work queue data service protocols are invalid.");
  for (const url of [databaseUrl, redisUrl])
    if (!["localhost", "127.0.0.1", "[::1]"].includes(url.hostname))
      throw Error("Work queue data services must stay local.");
  const folder = await privateDirectory(options.outputDirectory);
  const local = await realpath(".local"),
    binary = await realpath(options.binary);
  if (!binary.startsWith(`${local}${path.sep}`) || !(await stat(binary)).isFile())
    throw Error("The fixed API binary must be inside workspace .local.");
  const binaryHash = await digest(binary),
    manifest = path.resolve(options.manifest),
    base = JSON.parse(await readFile(manifest, "utf8"));
  const history = options.historyManifest ? path.resolve(options.historyManifest) : null;
  if (history) {
    const other = JSON.parse(await readFile(history, "utf8"));
    if (other.contentVersion !== base.contentVersion || other.simVersion !== base.simVersion)
      throw Error("History pack labels must match the baseline pack.");
  }
  const manifestHashes = {
    baseline: await digest(manifest),
    history: history ? await digest(history) : null,
  };
  const port = Number(new URL(apiUrl).port);
  await new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.once("error", reject);
    probe.listen(port, "127.0.0.1", () => probe.close(resolve));
  });
  const run = randomBytes(12).toString("hex"),
    database = `cogore_wq_${run}`,
    namespace = `cogore-wq-${run}`;
  const secret = () => randomBytes(32).toString("base64url"),
    turnstileSecret = secret();
  const targetDatabase = new URL(databaseUrl);
  targetDatabase.pathname = `/${database}`;
  const childEnv = {
    PATH: process.env.PATH,
    RUST_LOG: "warn",
    APP_ENV: "dev",
    API_BIND: `127.0.0.1:${port}`,
    PUBLIC_SITE_URL: siteUrl,
    PUBLIC_API_URL: apiUrl,
    DATABASE_URL: targetDatabase.href,
    REDIS_URL: redisUrl.href,
    REDIS_NAMESPACE: namespace,
    SESSION_PEPPER: secret(),
    EMAIL_CODE_PEPPER: secret(),
    TOTP_ENC_KEY: secret(),
    DOC_TOKEN_KEY: secret(),
    EMAIL_PROVIDER: "smtp",
    SMTP_HOST: options.smtpHost,
    SMTP_PORT: String(options.smtpPort),
    SMTP_TLS: "false",
    EMAIL_FROM: "Cogore <play@cogore.local>",
    TURNSTILE_SECRET: turnstileSecret,
    WEBAUTHN_RP_ID: "localhost",
    WEBAUTHN_RP_ORIGIN: siteUrl,
  };
  let child,
    provider,
    created = false,
    reserved = false,
    closed = false,
    closing;
  let state = {
    run,
    database,
    redisNamespace: namespace,
    apiUrl,
    siteUrl,
    binarySha256: binaryHash,
    manifestSha256: manifestHashes,
    selection: "baseline",
    state: "starting",
  };
  let sequence = Promise.resolve();
  const serial = (action) => {
    const next = sequence.then(action);
    sequence = next.catch(() => {});
    return next;
  };
  const record = () =>
    writeFile(path.join(folder, "backend-state.json"), `${JSON.stringify(state, null, 2)}\n`, {
      mode: 0o600,
    });
  async function stopChild() {
    if (!child || child.exitCode !== null || child.signalCode !== null) return;
    const target = child,
      exited = new Promise((resolve) => target.once("exit", resolve));
    target.kill("SIGTERM");
    await Promise.race([exited, wait(8000)]);
    if (target.exitCode === null && target.signalCode === null) {
      target.kill("SIGKILL");
      await Promise.race([exited, wait(3000)]);
    }
    if (target.exitCode === null && target.signalCode === null)
      throw Error("The owned API did not stop.");
  }
  async function startChild(selected) {
    if (closed) throw Error("The private backend is closed.");
    if ((await digest(binary)) !== binaryHash) throw Error("The fixed API binary changed.");
    const chosen = selected === "history" ? history : manifest;
    if (!chosen) throw Error("History switching is not configured.");
    if ((await digest(chosen)) !== manifestHashes[selected])
      throw Error("The fixed API manifest changed.");
    const output = openSync(path.join(folder, `api-${Date.now()}-${selected}.log`), "a", 0o600);
    child = spawn(binary, [], {
      env: { ...childEnv, CONTENT_PACK_PATH: chosen },
      stdio: ["ignore", output, output],
    });
    closeSync(output);
    let launchError;
    child.once("error", (error) => {
      launchError = error;
    });
    const began = Date.now();
    // A debug build on a busy host can need more than a minute to load the content pack.
    while (Date.now() - began < 120_000) {
      if (launchError || child.exitCode !== null || child.signalCode !== null)
        throw Error("The private API failed during startup.");
      let ready = false;
      try {
        ready = (await fetch(`${apiUrl}/readyz`, { signal: AbortSignal.timeout(1000) })).ok;
      } catch {}
      if (ready) {
        await options.admin.setCurrentVersions(database, base);
        if (child.exitCode !== null) throw Error("The private API exited after readiness.");
        state = {
          ...state,
          selection: selected,
          state: "ready",
          apiPid: child.pid,
          manifest: chosen,
        };
        await record();
        return;
      }
      await wait(200);
    }
    throw Error("The private API readiness check timed out.");
  }
  function close() {
    closing ??= serial(async () => {
      closed = true;
      const failures = [];
      let databaseAbsent = !created,
        redisEmpty = !reserved,
        redisKeysRemoved = 0;
      try {
        await stopChild();
      } catch (error) {
        failures.push(error.message);
      }
      if (provider)
        try {
          await new Promise((resolve, reject) => {
            provider.close((error) => (error ? reject(error) : resolve()));
            provider.closeAllConnections();
          });
        } catch (error) {
          failures.push(error.message);
        }
      if (reserved)
        try {
          const result = await options.admin.clearNamespace(namespace);
          redisEmpty = result.redisEmpty;
          redisKeysRemoved = result.redisKeysRemoved;
        } catch (error) {
          failures.push(error.message);
        }
      if (created)
        try {
          databaseAbsent = (await options.admin.dropDatabase(database)).databaseAbsent;
        } catch (error) {
          failures.push(error.message);
        }
      state = {
        ...state,
        state: failures.length ? "cleanup-failed" : "stopped",
        databaseAbsent,
        redisEmpty,
        redisKeysRemoved,
        failures,
      };
      await record();
      return state;
    });
    return closing;
  }
  try {
    await options.admin.createDatabase(database);
    created = true;
    await options.admin.reserveNamespace(namespace);
    reserved = true;
    provider = await startAuthProvider({
      port: 0,
      apiOrigin: apiUrl,
      turnstileSecret,
      clientId: "queue-local",
      clientSecret: secret(),
    });
    childEnv.TURNSTILE_VERIFY_URL = `http://127.0.0.1:${provider.address().port}/turnstile`;
    await startChild("baseline");
  } catch (cause) {
    const cleanup = await close();
    throw new Error("The private work queue backend could not start.", {
      cause: { cause, cleanup },
    });
  }
  const change = (selection) =>
    serial(async () => {
      if (!history) throw Error("History switching is not configured.");
      await stopChild();
      await startChild(selection);
      return state;
    });
  return {
    apiUrl,
    get state() {
      return { ...state };
    },
    reset: () => change("baseline"),
    switch: () => change("history"),
    close,
  };
}
