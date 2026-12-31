// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: The smoke test reads its CI inputs.
/**
 * Post-deploy smoke tests (docs/deploy.md). They read public URLs only.
 *
 *   node tools/release-smoke.mjs api  --api URL --revision SHA [--wait SECONDS] [--down SECONDS]
 *   node tools/release-smoke.mjs site --site URL --revision SHA [--api URL] [--wait SECONDS]
 *
 * `--wait` repeats the checks until they pass or the time ends, because Dokploy and
 * Cloudflare finish a deploy some time after the deploy call returns. Dokploy starts one deploy
 * at a time, so ours can wait for another project while the old API answers. `--down` ends the
 * wait early when the API gives no healthy answer for that long.
 */
import path from "node:path";
import { pathToFileURL } from "node:url";

async function get(fetcher, url, init = {}) {
  const response = await fetcher(url, { redirect: "manual", ...init });
  const text = init.method === "HEAD" ? "" : await response.text();
  return { status: response.status, headers: response.headers, text };
}

function json(text) {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** API checks: the new revision answers, storage is ready, and SEC-24 headers are set. */
export async function checkApi({ api, revision, fetcher = fetch }) {
  const failures = [];
  const health = await get(fetcher, `${api}/healthz`);
  const body = json(health.text);
  if (health.status !== 200) failures.push(`/healthz answered ${health.status}`);
  else if (body?.revision !== revision)
    failures.push(`/healthz revision ${body?.revision} is not ${revision}`);
  const ready = await get(fetcher, `${api}/readyz`);
  if (ready.status !== 200) failures.push(`/readyz answered ${ready.status}`);
  const expected = {
    "content-security-policy": "default-src 'none'; frame-ancestors 'none'",
    "x-robots-tag": "noindex",
    "x-content-type-options": "nosniff",
  };
  for (const [name, value] of Object.entries(expected))
    if (health.headers.get(name) !== value) failures.push(`/healthz header ${name} is wrong`);
  if (!health.headers.get("strict-transport-security")?.includes("max-age=63072000"))
    failures.push("/healthz has no HSTS");
  const missing = await get(fetcher, `${api}/v1/no-such-route`);
  if (missing.status !== 404) failures.push(`an unknown API route answered ${missing.status}`);
  return failures;
}

/** Site checks: this release is live, headers and content match, missing pages give 404. */
export async function checkSite({ site, api, revision, fetcher = fetch }) {
  const failures = [];
  const releaseFile = await get(fetcher, `${site}/release.json`);
  const release = json(releaseFile.text);
  if (releaseFile.status !== 200 || release?.revision !== revision)
    return [`/release.json is not revision ${revision} (status ${releaseFile.status})`];
  const home = await get(fetcher, `${site}/`);
  if (home.status !== 200) failures.push(`/ answered ${home.status}`);
  const csp = home.headers.get("content-security-policy") ?? "";
  if (!csp.includes("'sha256-")) failures.push("/ has no CSP with script hashes");
  if (!csp.includes("frame-ancestors 'none'")) failures.push("/ CSP allows framing");
  if (!home.headers.get("strict-transport-security")) failures.push("/ has no HSTS");
  if (/localhost|127\.0\.0\.1/.test(home.text)) failures.push("/ names a local host");
  const manifest = json((await get(fetcher, `${site}/packs/manifest.json`)).text);
  if (manifest?.contentVersion !== release.contentVersion)
    failures.push("/packs/manifest.json is not the release content");
  const missing = await get(fetcher, `${site}/no-such-page-${revision.slice(0, 8)}`);
  if (missing.status !== 404) failures.push(`a missing page answered ${missing.status}`);
  const slash = await get(fetcher, `${site}/sandbox/`);
  if (![301, 307, 308].includes(slash.status)) failures.push(`/sandbox/ answered ${slash.status}`);
  const tools = await get(fetcher, `${site}/mcp`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name: "search", arguments: { query: "KV cache memory" } },
    }),
  });
  if (!json(tools.text)?.result?.structuredContent?.results?.length)
    failures.push(`/mcp found no lesson (status ${tools.status})`);
  if (release.accounts && api) {
    const daily = await get(fetcher, `${site}/daily`);
    if (daily.status !== 200) failures.push(`/daily through the Worker answered ${daily.status}`);
    if (!/script-src[^;]*'nonce-/.test(daily.headers.get("content-security-policy") ?? ""))
      failures.push("/daily is not the API page (no nonce CSP)");
  }
  return failures;
}

/** An old revision counts too: the players still have a working API. */
async function answers({ api, fetcher = fetch }) {
  try {
    return (await get(fetcher, `${api}/healthz`)).status === 200;
  } catch {
    return false;
  }
}

export async function smoke({
  mode,
  wait = 0,
  down = Number.POSITIVE_INFINITY,
  sleep = (ms) => new Promise((r) => setTimeout(r, ms)),
  now = Date.now,
  ...options
}) {
  const check = mode === "api" ? checkApi : checkSite;
  const end = now() + wait * 1000;
  let answered = now();
  for (;;) {
    let failures;
    try {
      failures = await check(options);
    } catch (error) {
      failures = [`request failed: ${error.message}`];
    }
    if (!failures.length || now() >= end) return failures;
    if (mode === "api" && (await answers(options))) answered = now();
    else if (now() - answered >= down * 1000)
      return [...failures, `the API gave no healthy answer for ${down} seconds`];
    await sleep(10_000);
  }
}

function parseArguments(argv) {
  const [mode, ...rest] = argv;
  if (mode !== "api" && mode !== "site") throw new Error("Use: release-smoke.mjs api|site ...");
  const options = { mode };
  for (let index = 0; index < rest.length; index += 1) {
    const [flag, inline] = rest[index].split("=", 2);
    const value = inline ?? rest[++index];
    if (flag === "--api") options.api = new URL(value).origin;
    else if (flag === "--site") options.site = new URL(value).origin;
    else if (flag === "--revision") options.revision = value;
    else if (flag === "--wait") options.wait = Number(value);
    else if (flag === "--down") options.down = Number(value);
    else throw new Error(`Unknown option: ${flag}`);
  }
  if (!/^[0-9a-f]{40}$/.test(options.revision ?? ""))
    throw new Error("--revision needs the full SHA.");
  if (mode === "api" && !options.api) throw new Error("--api is required.");
  if (mode === "site" && !options.site) throw new Error("--site is required.");
  return options;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    const options = parseArguments(process.argv.slice(2));
    const failures = await smoke(options);
    for (const failure of failures) console.error(`FAIL ${failure}`);
    if (failures.length) process.exitCode = 1;
    else
      console.log(`[release-smoke] ${options.mode} passed for ${options.revision.slice(0, 12)}.`);
  } catch (error) {
    console.error(`[release-smoke] ${error.message}`);
    process.exitCode = 1;
  }
}
