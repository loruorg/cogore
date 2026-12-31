/**
 * Site deploy of one release (.github/workflows/deploy.yml, job live):
 *   1. It waits until the API reports the revision of the site files, so the site and the API
 *      are from the same build.
 *   2. wrangler deploy of the site files to the site Worker (wrangler.jsonc).
 *   3. wrangler deploy of the email Worker (email/wrangler.jsonc).
 *   4. IndexNow gets the pages that are new or have a newer lastmod. A failure there only logs.
 * It stops with a non-zero exit code at the first failure.
 *
 *   node infra/cloudflare/site-deploy.mjs --site DIR [--dry-run]
 *
 * A real deploy needs CLOUDFLARE_API_TOKEN, CLOUDFLARE_ACCOUNT_ID and `wrangler` on the PATH.
 * --dry-run runs `wrangler deploy --dry-run` at once and needs no token.
 */
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, "../..");
/** What the Workers are made of. The site Worker imports the MCP server and its drills. */
const SOURCES = ["infra/cloudflare", "packages/study/src/mcp", "packages/study/src/drill"];
const ENVIRONMENTS = Object.freeze({ prod: "production", staging: "staging" });
/** Dokploy pulls the images, makes a dump and migrates before the new API answers. */
const API_WAIT_SECONDS = 900;
/** One Wrangler call may not hang the deploy. */
const WRANGLER_SECONDS = 600;

/** The checked settings. It never returns or prints the token. */
export function deploySettings(argv, env = process.env) {
  const settings = { site: undefined, dryRun: false };
  for (let index = 0; index < argv.length; index += 1) {
    if (argv[index] === "--dry-run") settings.dryRun = true;
    else if (argv[index] === "--site") settings.site = argv[++index];
    else throw new Error(`Unknown option: ${argv[index]}`);
  }
  if (!settings.site) throw new Error("--site DIR is required: the folder of the built site.");
  settings.site = path.resolve(settings.site);
  if (!settings.dryRun)
    for (const name of ["CLOUDFLARE_API_TOKEN", "CLOUDFLARE_ACCOUNT_ID"])
      if (!env[name]) throw new Error(`${name} is required.`);
  return settings;
}

/** The release record of the site files (tools/release-build.mjs). */
export function readRelease(site) {
  const release = JSON.parse(readFileSync(path.join(site, "release.json"), "utf8"));
  if (!/^[0-9a-f]{40}$/.test(release.revision ?? ""))
    throw new Error("release.json has no full revision.");
  const environment = ENVIRONMENTS[release.environment];
  if (!environment)
    throw new Error(`release.json has an unknown environment: ${release.environment}`);
  const api = new URL(release.apiUrl);
  if (api.protocol !== "https:" || api.pathname !== "/")
    throw new Error("release.json has no HTTPS API origin.");
  return { revision: release.revision, version: release.version, api: api.origin, environment };
}

/** The Wrangler commands, in order: the site Worker, then the email Worker. */
export function wranglerCommands({ work, site, environment, dryRun }) {
  const dry = (name) => (dryRun ? ["--dry-run", "--outdir", path.join(work, "out", name)] : []);
  return [
    [
      "deploy",
      "--config",
      path.join(work, "wrangler.jsonc"),
      "--env",
      environment,
      "--assets",
      site,
      ...dry("site"),
    ],
    [
      "deploy",
      "--config",
      path.join(work, "email/wrangler.jsonc"),
      "--env",
      environment,
      ...dry("email"),
    ],
  ];
}

/** Waits until GET /healthz reports the revision. Returns false after the time limit. */
export async function waitForApi({
  api,
  revision,
  waitSeconds,
  fetcher = fetch,
  sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
  now = Date.now,
}) {
  const end = now() + waitSeconds * 1000;
  let last = "no answer";
  for (;;) {
    try {
      const response = await fetcher(new URL("/healthz", api), {
        signal: AbortSignal.timeout(5000),
      });
      const body = response.ok ? await response.json() : null;
      if (body?.revision === revision) return true;
      last = response.ok
        ? `revision ${String(body?.revision).slice(0, 12)}`
        : `status ${response.status}`;
    } catch (error) {
      last = error.name === "TimeoutError" ? "timeout" : "no answer";
    }
    if (now() >= end) {
      console.error(
        `[site-deploy] The API does not report revision ${revision.slice(0, 12)}: ${last}.`,
      );
      return false;
    }
    await sleep(5000);
  }
}

/** The public IndexNow key. The site serves it at /<key>.txt (apps/web/public). */
export const INDEXNOW_KEY = "6260ef128ccab75f0cc051c8e33a474f";
const SITE = "https://cogore.com";

/** Every page of the live sitemaps with its lastmod ("" when it has none). */
export async function readSitemap(fetcher = fetch) {
  const read = async (url) => {
    const response = await fetcher(url, { signal: AbortSignal.timeout(15_000) });
    if (!response.ok) throw new Error(`${url} gives status ${response.status}`);
    return response.text();
  };
  const index = await read(`${SITE}/sitemap.xml?t=${Date.now()}`);
  const maps = [...index.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1]);
  const texts = await Promise.all(maps.map((url) => read(`${url}?t=${Date.now()}`)));
  return new Map(
    texts.flatMap((text) =>
      [...text.matchAll(/<url><loc>([^<]+)<\/loc>(?:<lastmod>([^<]+)<\/lastmod>)?/g)].map(
        (match) => [match[1], match[2] ?? ""],
      ),
    ),
  );
}

/** The pages that are new, or whose lastmod is later than before. */
export function changedPages(before, after) {
  return [...after]
    .filter(([url, date]) => !before.has(url) || (before.get(url) && date > before.get(url)))
    .map(([url]) => url);
}

async function submitChanges(before, fetcher) {
  const urlList = changedPages(before, await readSitemap(fetcher)).slice(0, 10_000);
  if (!urlList.length) return console.log("[site-deploy] IndexNow: no changed page");
  const response = await fetcher("https://api.indexnow.org/indexnow", {
    method: "POST",
    headers: { "content-type": "application/json; charset=utf-8" },
    body: JSON.stringify({ host: new URL(SITE).host, key: INDEXNOW_KEY, urlList }),
    signal: AbortSignal.timeout(15_000),
  });
  console.log(`[site-deploy] IndexNow: ${urlList.length} pages, status ${response.status}`);
}

/** IndexNow helps search engines only, so its failure never fails the deploy. */
async function optional(step) {
  try {
    return await step();
  } catch (error) {
    console.error(`[site-deploy] IndexNow: ${error.message}`);
    return undefined;
  }
}

export async function siteDeploy({
  argv = process.argv.slice(2),
  env = process.env,
  run = spawnSync,
  fetcher = fetch,
} = {}) {
  const settings = deploySettings(argv, env);
  const release = readRelease(settings.site);
  console.log(
    `[site-deploy] ${release.environment} ${release.version} ${release.revision.slice(0, 12)}${settings.dryRun ? " (dry run)" : ""}`,
  );
  if (
    !settings.dryRun &&
    !(await waitForApi({ ...release, waitSeconds: API_WAIT_SECONDS, fetcher }))
  )
    return 1;
  const announce = !settings.dryRun && release.environment === "production";
  const before = announce ? await optional(() => readSitemap(fetcher)) : undefined;
  // Wrangler writes build files next to its config, so it works on a copy in a temporary folder.
  const copy = mkdtempSync(path.join(tmpdir(), "cogore-site-deploy-"));
  const work = path.join(copy, "infra/cloudflare");
  try {
    for (const folder of SOURCES)
      cpSync(path.join(ROOT, folder), path.join(copy, folder), {
        recursive: true,
        filter: (source) => !/\.test\.(?:mjs|ts)$|site-deploy\.mjs$/.test(source),
      });
    const childEnv = { ...env, WRANGLER_SEND_METRICS: "false" };
    for (const args of wranglerCommands({ ...settings, ...release, work })) {
      console.log(`[site-deploy] wrangler ${args[0]} ${path.relative(work, args[2])}`);
      const result = run("wrangler", args, {
        stdio: "inherit",
        env: childEnv,
        timeout: WRANGLER_SECONDS * 1000,
        killSignal: "SIGKILL",
      });
      if (result.error?.code === "ETIMEDOUT") {
        console.error(`[site-deploy] wrangler did not finish in ${WRANGLER_SECONDS} s.`);
        return 1;
      }
      if (result.error) throw result.error;
      if (result.status !== 0) {
        console.error(`[site-deploy] wrangler failed with exit code ${result.status}.`);
        return result.status || 1;
      }
    }
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
  if (before) await optional(() => submitChanges(before, fetcher));
  console.log(`[site-deploy] done: ${release.revision.slice(0, 12)}`);
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    process.exitCode = await siteDeploy();
  } catch (error) {
    console.error(`[site-deploy] ${error.message}`);
    process.exitCode = 1;
  }
}
