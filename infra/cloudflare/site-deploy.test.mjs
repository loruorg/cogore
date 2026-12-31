import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import {
  changedPages,
  deploySettings,
  INDEXNOW_KEY,
  readRelease,
  readSitemap,
  siteDeploy,
  waitForApi,
  wranglerCommands,
} from "./site-deploy.mjs";

const REVISION = "0123456789abcdef0123456789abcdef01234567";

function siteFolder(release = {}) {
  const site = mkdtempSync(path.join(tmpdir(), "cogore-site-deploy-test-"));
  writeFileSync(
    path.join(site, "release.json"),
    JSON.stringify({
      schema: 1,
      version: "0.1.0",
      revision: REVISION,
      environment: "prod",
      apiUrl: "https://api.cogore.com",
      ...release,
    }),
  );
  return site;
}

test("a real deploy needs the Cloudflare token and account; a dry run does not", () => {
  const site = ["--site", "dist"];
  assert.throws(() => deploySettings(site, {}), /CLOUDFLARE_API_TOKEN/);
  assert.throws(() => deploySettings(site, { CLOUDFLARE_API_TOKEN: "x" }), /CLOUDFLARE_ACCOUNT_ID/);
  assert.deepEqual(deploySettings([...site, "--dry-run"], {}), {
    dryRun: true,
    site: path.resolve("dist"),
  });
  assert.throws(() => deploySettings(["--dry-run"], {}), /--site DIR/);
  assert.throws(() => deploySettings([...site, "--email", "off"], {}), /Unknown option/);
});

test("the release target selects the Wrangler environment", () => {
  const prod = siteFolder();
  const staging = siteFolder({ environment: "staging" });
  const broken = siteFolder({ revision: "abc" });
  const local = siteFolder({ apiUrl: "http://localhost:8080" });
  try {
    assert.equal(readRelease(prod).environment, "production");
    assert.equal(readRelease(prod).api, "https://api.cogore.com");
    assert.equal(readRelease(staging).environment, "staging");
    assert.throws(() => readRelease(broken), /full revision/);
    assert.throws(() => readRelease(local), /HTTPS API origin/);
  } finally {
    for (const folder of [prod, staging, broken, local]) rmSync(folder, { recursive: true, force: true });
  }
});

test("the site Worker goes first, then the email Worker", () => {
  const base = { work: "/w", site: "/site", environment: "production", revision: REVISION };
  const real = wranglerCommands({ ...base, dryRun: false });
  assert.equal(real.length, 2);
  assert.deepEqual(real[0].slice(0, 7), [
    "deploy",
    "--config",
    "/w/wrangler.jsonc",
    "--env",
    "production",
    "--assets",
    "/site",
  ]);
  assert.equal(real[1][2], "/w/email/wrangler.jsonc");
  assert.ok(!real.flat().includes("--dry-run"));
  const dry = wranglerCommands({ ...base, dryRun: true });
  assert.ok(dry.every((command) => command.includes("--dry-run")));
});

test("the deploy waits until the API reports the same revision", async () => {
  let clock = 0;
  const answers = [{ revision: "f".repeat(40) }, { revision: REVISION }];
  const fetcher = async () => ({ ok: true, status: 200, json: async () => answers.shift() });
  const sleep = async (ms) => {
    clock += ms;
  };
  assert.equal(
    await waitForApi({
      api: "https://api.cogore.com",
      revision: REVISION,
      waitSeconds: 60,
      fetcher,
      sleep,
      now: () => clock,
    }),
    true,
  );
  const never = async () => ({ ok: false, status: 503, json: async () => null });
  clock = 0;
  assert.equal(
    await waitForApi({
      api: "https://api.cogore.com",
      revision: REVISION,
      waitSeconds: 20,
      fetcher: never,
      sleep,
      now: () => clock,
    }),
    false,
  );
});

test("the first failed Wrangler call stops the deploy with a non-zero code", async () => {
  const site = siteFolder();
  const calls = [];
  const argv = ["--site", site, "--dry-run"];
  try {
    const failing = (command, args) => {
      calls.push([command, args]);
      return { status: 2 };
    };
    assert.equal(await siteDeploy({ argv, env: {}, run: failing }), 2);
    assert.equal(calls.length, 1);
    const passing = (command, args, options) => {
      calls.push([command, args]);
      assert.equal(options.env.WRANGLER_SEND_METRICS, "false");
      // The copy has each file that the Worker imports.
      const worker = path.join(path.dirname(args[args.indexOf("--config") + 1]), "worker.mjs");
      const loaded = spawnSync(process.execPath, [worker], { encoding: "utf8" });
      assert.equal(loaded.status, 0, loaded.stderr);
      return { status: 0 };
    };
    calls.length = 0;
    assert.equal(await siteDeploy({ argv, env: {}, run: passing }), 0);
    assert.equal(calls.length, 2);
    // A hanging Wrangler call stops the deploy after the time limit.
    const hanging = (_command, _args, options) => {
      assert.equal(options.timeout, 600_000);
      return { status: null, error: Object.assign(new Error("timeout"), { code: "ETIMEDOUT" }) };
    };
    assert.equal(await siteDeploy({ argv, env: {}, run: hanging }), 1);
  } finally {
    rmSync(site, { recursive: true, force: true });
  }
});

test("IndexNow gets only new pages and later dates, and its key is on the site", async () => {
  const file = new URL(`../../apps/web/public/${INDEXNOW_KEY}.txt`, import.meta.url);
  assert.equal(readFileSync(file, "utf8").trim(), INDEXNOW_KEY);
  const pages = {
    "/sitemap.xml": "<sitemap><loc>https://cogore.com/sitemap-en-site.xml</loc></sitemap>",
    "/sitemap-en-site.xml":
      "<url><loc>https://cogore.com/</loc></url><url><loc>https://cogore.com/privacy</loc><lastmod>2026-12-28</lastmod></url>",
  };
  const after = await readSitemap(async (url) => new Response(pages[new URL(url).pathname]));
  assert.deepEqual([...after], [
    ["https://cogore.com/", ""],
    ["https://cogore.com/privacy", "2026-12-28"],
  ]);
  const before = new Map([
    ["https://cogore.com/", "2026-12-27"],
    ["https://cogore.com/privacy", "2026-10-30"],
  ]);
  assert.deepEqual(changedPages(before, after), ["https://cogore.com/privacy"]);
  assert.deepEqual(changedPages(new Map(), after).length, 2);
  assert.deepEqual(changedPages(after, after), []);
});
