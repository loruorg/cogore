import assert from "node:assert/strict";
import net from "node:net";

const api = "http://localhost:8081";
const fields = ["api", "packs", "primary", "schema", "secondary"];
const environmentFields = {
  TEST_SITE_URL: "primary",
  TEST_PATH_PAGE_URL: "secondary",
  COGORE_PATH_CONTENT_BASE_URL: "packs",
  PUBLIC_API_URL: "api",
  TEST_API_URL: "api",
  COGORE_WORK_QUEUE_OFFLINE_ORIGIN: "secondary",
  COGORE_WORK_QUEUE_PACKS_ORIGIN: "primary",
};

function localOrigin(value) {
  assert.equal(typeof value, "string", "E2E origins must be strings.");
  const url = new URL(value);
  assert.ok(
    url.protocol === "http:" &&
      url.hostname === "localhost" &&
      Number(url.port) > 0 &&
      url.pathname === "/" &&
      !url.username &&
      !url.password &&
      !url.search &&
      !url.hash &&
      value === url.origin,
    "E2E origins require an explicit localhost HTTP port and no path.",
  );
  return url.origin;
}

/** Check a saved build contract before any test process can use it. */
export function checkE2EOrigins(record, env = {}) {
  assert.ok(record && typeof record === "object" && !Array.isArray(record));
  assert.deepEqual(Object.keys(record).sort(), fields, "The E2E origin record is closed.");
  assert.equal(record.schema, 1);
  const primary = localOrigin(record.primary),
    secondary = localOrigin(record.secondary);
  assert.notEqual(primary, secondary, "E2E page origins must be different.");
  assert.notEqual(primary, api, "The primary page cannot use the API origin.");
  assert.notEqual(secondary, api, "The secondary page cannot use the API origin.");
  assert.equal(record.api, api, "The E2E API origin is fixed.");
  assert.equal(record.packs, `${primary}/packs/`, "Path packs must use the saved primary origin.");
  for (const [key, field] of Object.entries(environmentFields))
    if (env[key] !== undefined)
      assert.equal(
        env[key],
        record[field],
        `The ${key} override differs from the saved E2E origin.`,
      );
  return { schema: 1, primary, secondary, packs: record.packs, api };
}

/** Resolve once, before content generation fixes absolute Path URLs. */
export function resolveE2EOrigins(env = {}) {
  const primary = env.TEST_SITE_URL ?? "http://localhost:4342";
  return checkE2EOrigins(
    {
      schema: 1,
      primary,
      secondary: env.TEST_PATH_PAGE_URL ?? "http://localhost:4347",
      packs: `${primary}/packs/`,
      api,
    },
    env,
  );
}

export function e2eOriginEnvironment(record, env = {}) {
  const origins = checkE2EOrigins(record, env);
  return {
    ...env,
    ...Object.fromEntries(
      Object.entries(environmentFields).map(([key, field]) => [key, origins[field]]),
    ),
  };
}

/** A busy requested port is a failure. Never select a replacement after a build. */
export async function probeE2EOrigins(record) {
  const origins = checkE2EOrigins(record);
  for (const origin of [origins.primary, origins.secondary])
    await new Promise((resolve, reject) => {
      const server = net.createServer();
      server.once("error", reject);
      server.listen(Number(new URL(origin).port), "127.0.0.1", () => server.close(resolve));
    });
}

/** The browser, API and worker proofs use the same local storage as the setup command. */
export function testStorage(env) {
  return {
    TEST_S3_ENDPOINT: env.TEST_S3_ENDPOINT ?? "http://127.0.0.1:59000",
    TEST_S3_ACCESS_KEY_ID: env.TEST_S3_ACCESS_KEY_ID ?? "cogore-local",
    TEST_S3_SECRET_ACCESS_KEY: env.TEST_S3_SECRET_ACCESS_KEY ?? "local-development-only",
  };
}
