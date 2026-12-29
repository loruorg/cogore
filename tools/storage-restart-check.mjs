// Restart check (docs/deploy.md, "Postgres and Redis restarts"). The API and the worker must
// continue after Postgres or Redis restarts, with no restart of their own processes.
// The check starts its own Postgres 18 and Redis 8 containers on free local ports, then the
// API and the worker programs. It stops and starts each container (and both together), and
// freezes Redis. Each time, /readyz must give 503 and `cogore-worker health` must fail, then
// both must be good again in 30 seconds after the storage is back.
// --exit also checks the last guard: with Redis away for 5 minutes, both programs stop with
// an error (about 6 more minutes).
// Usage: node tools/storage-restart-check.mjs [--bin <folder>] [--exit]
// The folder has the debug or release programs cogore-api and cogore-worker
// (default: $CARGO_TARGET_DIR/debug or target/debug).
import { spawn, spawnSync } from "node:child_process";
import { createWriteStream, mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const args = process.argv.slice(2);
const at = args.indexOf("--bin");
const bin = at >= 0 ? args[at + 1] : join(process.env.CARGO_TARGET_DIR ?? "target", "debug");
const checkExit = args.includes("--exit");
/** Readiness must come back in this time after the storage is back. */
const RECOVER_MS = 30_000;
/** Storage stays away this long: longer than one series of reconnect attempts. */
const AWAY_MS = 25_000;
const id = `cogore-restart-check-${process.pid}`;
const postgres = `${id}-postgres`;
const redis = `${id}-redis`;
const work = mkdtempSync(join(tmpdir(), "cogore-restart-"));
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

function docker(...command) {
  const result = spawnSync("docker", command, { encoding: "utf8" });
  if (result.status !== 0) throw Error(`docker ${command[0]} failed: ${result.stderr.trim()}`);
  return result.stdout.trim();
}

const answers = {
  [postgres]: () =>
    spawnSync("docker", ["exec", postgres, "pg_isready", "-q", "-U", "cogore", "-d", "cogore"])
      .status === 0,
  [redis]: () =>
    spawnSync("docker", ["exec", redis, "redis-cli", "ping"], {
      encoding: "utf8",
    }).stdout?.trim() === "PONG",
};

const time = (ms) => (ms === undefined ? "never" : `${ms} ms`);

/** Calls `test` until it is true. Gives the time in ms from `start`, or undefined. */
async function until(test, limit, start = Date.now()) {
  while (Date.now() - start < limit) {
    if (await test()) return Date.now() - start;
    await sleep(250);
  }
  return undefined;
}

const [apiPort, postgresPort, redisPort] = [await freePort(), await freePort(), await freePort()];
const env = {
  PATH: process.env.PATH,
  HOME: process.env.HOME,
  APP_ENV: "dev",
  API_BIND: `127.0.0.1:${apiPort}`,
  PUBLIC_SITE_URL: "http://localhost:4321",
  PUBLIC_API_URL: `http://127.0.0.1:${apiPort}`,
  DATABASE_URL: `postgres://cogore:local-development-only@127.0.0.1:${postgresPort}/cogore`,
  REDIS_URL: `redis://127.0.0.1:${redisPort}`,
  REDIS_NAMESPACE: id,
  EMAIL_PROVIDER: "smtp",
  SMTP_HOST: "127.0.0.1",
  SMTP_PORT: "2525",
  SESSION_PEPPER: "development-only-session-pepper-change-me",
  EMAIL_CODE_PEPPER: "development-only-email-pepper-change-me",
  DOC_TOKEN_KEY: "development-only-document-key-change-me",
  TOTP_ENC_KEY: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
  WORKER_HEARTBEAT_FILE: join(work, "worker.alive"),
  RUST_LOG: "info",
};

async function readiness() {
  try {
    const response = await fetch(`http://127.0.0.1:${apiPort}/readyz`, {
      signal: AbortSignal.timeout(3_000),
    });
    return response.status;
  } catch {
    return 0;
  }
}
const healthy = () =>
  spawnSync(join(bin, "cogore-worker"), ["health"], { env, stdio: "ignore" }).status === 0;

const programs = [];
function start(name, command) {
  const log = createWriteStream(join(work, `${name}.log`));
  const child = spawn(join(bin, command), [], { env, stdio: ["ignore", "pipe", "pipe"] });
  child.stdout.pipe(log);
  child.stderr.pipe(log);
  child.ended = new Promise((resolve) =>
    child.on("exit", (code) => resolve({ code, at: Date.now() })),
  );
  programs.push(child);
  return child;
}

const results = [];
let failed = false;
function record(name, ok, detail) {
  results.push({ check: name, ok, detail });
  if (!ok) failed = true;
}

async function scenario(name, away, back, names, api, worker) {
  const awayAt = Date.now();
  away();
  const apiAway = await until(async () => (await readiness()) === 503, RECOVER_MS);
  const workerAway = await until(() => !healthy(), RECOVER_MS);
  await sleep(Math.max(0, AWAY_MS - (Date.now() - awayAt)));
  back();
  const storage = await until(() => names.every((container) => answers[container]()), 60_000);
  const backAt = Date.now();
  const apiBack = await until(async () => (await readiness()) === 200, RECOVER_MS, backAt);
  const workerBack = await until(healthy, RECOVER_MS, backAt);
  const running = [api, worker].every((child) => child.exitCode === null && !child.signalCode);
  record(
    name,
    apiAway !== undefined &&
      workerAway !== undefined &&
      storage !== undefined &&
      apiBack !== undefined &&
      workerBack !== undefined &&
      running,
    `503 after ${time(apiAway)}, worker unhealthy after ${time(workerAway)}; ` +
      `good again: API after ${time(apiBack)}, worker after ${time(workerBack)}; ` +
      `same processes: ${running}`,
  );
}

async function cleanup() {
  for (const child of programs)
    if (child.exitCode === null && !child.signalCode) child.kill("SIGTERM");
  await Promise.race([Promise.all(programs.map((child) => child.ended)), sleep(30_000)]);
  for (const child of programs)
    if (child.exitCode === null && !child.signalCode) child.kill("SIGKILL");
  spawnSync("docker", ["rm", "-f", postgres, redis], { stdio: "ignore" });
}

process.on("SIGINT", () => {
  cleanup().finally(() => process.exit(130));
});

try {
  docker(
    "run",
    "-d",
    "--name",
    postgres,
    "-e",
    "POSTGRES_USER=cogore",
    "-e",
    "POSTGRES_PASSWORD=local-development-only",
    "-e",
    "POSTGRES_DB=cogore",
    "-p",
    `127.0.0.1:${postgresPort}:5432`,
    "postgres:18",
  );
  docker(
    "run",
    "-d",
    "--name",
    redis,
    "-p",
    `127.0.0.1:${redisPort}:6379`,
    "redis:8",
    "redis-server",
    "--appendonly",
    "yes",
  );
  if ((await until(() => answers[postgres]() && answers[redis](), 60_000)) === undefined)
    throw Error("The test containers did not start.");
  // The first start of the official image restarts Postgres once after its setup.
  await sleep(3_000);
  await until(() => answers[postgres](), 30_000);

  const api = start("api", "cogore-api");
  if ((await until(async () => (await readiness()) === 200, 120_000)) === undefined)
    throw Error(`The API did not become ready. Log: ${join(work, "api.log")}`);
  const worker = start("worker", "cogore-worker");
  if ((await until(healthy, 60_000)) === undefined)
    throw Error(`The worker did not become healthy. Log: ${join(work, "worker.log")}`);

  const stop =
    (...names) =>
    () =>
      docker("stop", "-t", "5", ...names);
  const resume =
    (...names) =>
    () =>
      docker("start", ...names);
  await scenario("Redis restart", stop(redis), resume(redis), [redis], api, worker);
  await scenario("Postgres restart", stop(postgres), resume(postgres), [postgres], api, worker);
  await scenario(
    "Postgres and Redis restart",
    stop(postgres, redis),
    resume(postgres, redis),
    [postgres, redis],
    api,
    worker,
  );
  await scenario(
    "Redis frozen (no reply, socket open)",
    () => docker("pause", redis),
    () => docker("unpause", redis),
    [redis],
    api,
    worker,
  );

  if (checkExit) {
    const awayAt = Date.now();
    docker("stop", "-t", "5", redis);
    const limit = sleep(7 * 60_000).then(() => ({ code: "running", at: Date.now() }));
    const [apiEnd, workerEnd] = await Promise.all([
      Promise.race([api.ended, limit]),
      Promise.race([worker.ended, limit]),
    ]);
    docker("start", redis);
    for (const [name, end] of [
      ["API exit after 5 minutes not ready", apiEnd],
      ["Worker exit after 5 minutes not healthy", workerEnd],
    ]) {
      const seconds = Math.round((end.at - awayAt) / 1000);
      record(
        name,
        typeof end.code === "number" && end.code !== 0 && seconds >= 300 && seconds <= 400,
        `exit code ${end.code} after ${seconds} s`,
      );
    }
  }
} catch (error) {
  record("setup", false, error.message);
} finally {
  await cleanup();
}

for (const { check, ok, detail } of results)
  console.log(`${ok ? "PASS" : "FAIL"}  ${check}: ${detail}`);
if (failed) {
  console.log(`Logs: ${work}`);
  process.exit(1);
}
rmSync(work, { recursive: true, force: true });
