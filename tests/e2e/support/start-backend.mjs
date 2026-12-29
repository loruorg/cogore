// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This standalone local process is not a cached Turbo task.
// Local E2E process supervisor. Credentials stay in the child environment.
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { constants } from "node:fs";
import { access, readFile, realpath, stat } from "node:fs/promises";
import net from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { startAuthProvider } from "./auth-provider.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
if (process.env.APP_ENV && process.env.APP_ENV !== "dev")
  throw Error("The E2E launcher only permits APP_ENV=dev.");
const site = process.env.TEST_SITE_URL ?? "http://localhost:4342";
const api = process.env.TEST_API_URL ?? "http://localhost:8081";
for (const value of [site, api]) {
  const url = new URL(value);
  if (url.protocol !== "http:" || url.hostname !== "localhost")
    throw Error("E2E site and API URLs must use local HTTP localhost.");
}
const providerPort = Number(process.env.TEST_PROVIDER_PORT ?? "8099");
const database =
  process.env.TEST_DATABASE_URL ??
  "postgres://cogore:local-development-only@127.0.0.1:55432/cogore";
const redis = process.env.TEST_REDIS_URL ?? "redis://127.0.0.1:56379";
const smtpHost = process.env.SMTP_HOST ?? "127.0.0.1";
const smtpPort = Number(process.env.SMTP_PORT ?? "51025");
const manifest = path.resolve(
  process.env.CONTENT_PACK_PATH ?? path.join(root, "apps/web/public/packs/manifest.json"),
);
await readFile(manifest); // A missing pack is a startup error. The API checks the contents.
async function probe(name, host, port) {
  await new Promise((resolve, reject) => {
    const socket = net.connect({ host, port });
    socket.setTimeout(2000);
    socket.once("connect", () => {
      socket.destroy();
      resolve();
    });
    socket.once("error", () => reject(Error(`${name} is unavailable.`)));
    socket.once("timeout", () => {
      socket.destroy();
      reject(Error(`${name} is unavailable.`));
    });
  });
}
const dbUrl = new URL(database);
const redisUrl = new URL(redis);
await Promise.all([
  probe("Postgres", dbUrl.hostname, Number(dbUrl.port || 5432)),
  probe("Redis", redisUrl.hostname, Number(redisUrl.port || 6379)),
  probe("SMTP", smtpHost, smtpPort),
]);
const secret = () => randomBytes(32).toString("base64url");
const turnstileSecret = process.env.TURNSTILE_SECRET ?? secret();
const clientSecret = process.env.GITHUB_CLIENT_SECRET ?? secret();
const clientId = "local-provider-client";
const provider = await startAuthProvider({
  port: providerPort,
  apiOrigin: api,
  turnstileSecret,
  clientId,
  clientSecret,
});
const childEnv = {
  ...process.env,
  APP_ENV: "dev",
  API_BIND: `127.0.0.1:${new URL(api).port || 80}`,
  PUBLIC_SITE_URL: site,
  PUBLIC_API_URL: api,
  DATABASE_URL: database,
  REDIS_URL: redis,
  REDIS_NAMESPACE:
    process.env.TEST_REDIS_NAMESPACE ??
    `cogore-e2e-${process.pid}-${randomBytes(8).toString("hex")}`,
  SESSION_PEPPER: process.env.SESSION_PEPPER ?? secret(),
  EMAIL_CODE_PEPPER: process.env.EMAIL_CODE_PEPPER ?? secret(),
  TOTP_ENC_KEY: process.env.TOTP_ENC_KEY ?? secret(),
  DOC_TOKEN_KEY: process.env.DOC_TOKEN_KEY ?? secret(),
  EMAIL_PROVIDER: "smtp",
  SMTP_HOST: smtpHost,
  SMTP_PORT: String(smtpPort),
  SMTP_TLS: "false",
  EMAIL_FROM: "Cogore <play@cogore.local>",
  TURNSTILE_SECRET: turnstileSecret,
  TURNSTILE_VERIFY_URL: `http://127.0.0.1:${providerPort}/turnstile`,
  GITHUB_CLIENT_ID: clientId,
  GITHUB_CLIENT_SECRET: clientSecret,
  GITHUB_AUTHORIZE_URL: `http://localhost:${providerPort}/authorize`,
  GITHUB_TOKEN_URL: `http://127.0.0.1:${providerPort}/token`,
  GITHUB_API_URL: `http://127.0.0.1:${providerPort}`,
  WEBAUTHN_RP_ID: "localhost",
  WEBAUTHN_RP_ORIGIN: site,
  CONTENT_PACK_PATH: manifest,
  CARGO_BUILD_JOBS: "4",
};
if (process.env.TEST_S3_ENDPOINT) {
  childEnv.R2_ENDPOINT = process.env.TEST_S3_ENDPOINT;
  childEnv.R2_ACCESS_KEY_ID = process.env.TEST_S3_ACCESS_KEY_ID;
  childEnv.R2_SECRET_ACCESS_KEY = process.env.TEST_S3_SECRET_ACCESS_KEY;
}
let binary;
if (process.env.TEST_API_BINARY) {
  const requested = process.env.TEST_API_BINARY;
  if (!path.isAbsolute(requested)) throw Error("TEST_API_BINARY must be an absolute path.");
  const localRoot = await realpath(path.join(root, ".local"));
  binary = await realpath(requested);
  const relative = path.relative(localRoot, binary);
  if (relative.startsWith("..") || path.isAbsolute(relative) || !(await stat(binary)).isFile())
    throw Error("TEST_API_BINARY must be a file inside workspace .local.");
  await access(binary, constants.X_OK);
} else {
  const args = [
    ...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []),
    "build",
    "-p",
    "cogore-api",
    "--bin",
    "cogore-api",
  ];
  const builder = spawn("cargo", args, {
    cwd: root,
    env: childEnv,
    stdio: ["ignore", "inherit", "inherit"],
  });
  const built = await new Promise((resolve) => {
    builder.once("error", () => resolve(false));
    builder.once("exit", (code) => resolve(code === 0));
  });
  if (!built) {
    provider.close();
    throw Error("The E2E API build failed.");
  }
  binary = path.resolve(
    root,
    process.env.CARGO_TARGET_DIR ?? "target",
    "debug",
    process.platform === "win32" ? "cogore-api.exe" : "cogore-api",
  );
}
// Start the API directly so shutdown leaves no cargo child on the port.
const child = spawn(binary, [], {
  cwd: root,
  env: childEnv,
  stdio: ["ignore", "inherit", "inherit"],
});
let stopped = false;
function stop(signal = "SIGTERM") {
  if (stopped) return;
  stopped = true;
  child.kill(signal);
  provider.close();
}
process.on("SIGINT", () => stop("SIGINT"));
process.on("SIGTERM", () => stop());
child.once("error", () => {
  stop();
  process.exitCode = 1;
});
child.once("exit", (code, signal) => {
  provider.close();
  if (!stopped) process.exitCode = code ?? (signal ? 1 : 0);
});
