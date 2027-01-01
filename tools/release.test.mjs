import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import {
  challengeDatedSource,
  checkChallengeDates,
  releaseDate,
  releaseOrigin,
  releasePlan,
  staleChallengeFields,
} from "./release-build.mjs";
import { checkRelease } from "./release-check.mjs";

const sha = "a".repeat(40);
const plan = (env = {}, target = "prod") =>
  releasePlan({ env, target, revision: () => sha, now: new Date("2026-10-11T12:00:00Z") });

test("the release plan uses public HTTPS hosts and no development switch", () => {
  const { buildEnv, release, folders } = plan({ PATH: "/bin" });
  assert.equal(buildEnv.PUBLIC_API_URL, "https://api.cogore.com");
  assert.equal(buildEnv.COGORE_PATH_CONTENT_BASE_URL, "https://cogore.com/packs/");
  assert.equal(buildEnv.COGORE_RELEASE_DATE, "2026-10-11");
  assert.equal(buildEnv.COGORE_GIT_SHA, sha);
  assert.equal(buildEnv.PUBLIC_ACCOUNTS, "off");
  assert.equal(buildEnv.COGORE_CHALLENGE_MODE, undefined);
  assert.equal(buildEnv.PUBLIC_AUTH_TEST_MODE, undefined);
  assert.ok(
    buildEnv.COGORE_WEB_OUT_DIR.endsWith(path.join(".local", "release-build", "prod", "dist")),
  );
  assert.equal(buildEnv.COGORE_CONTENT_PACKS_DIR, folders.packs);
  assert.deepEqual(
    [release.siteUrl, release.apiUrl, release.cdnUrl, release.environment],
    ["https://cogore.com", "https://api.cogore.com", "https://cdn.cogore.com", "prod"],
  );
  const staging = plan({}, "staging").release;
  assert.equal(staging.siteUrl, "https://staging.cogore.com");
  assert.equal(staging.apiUrl, "https://staging-api.cogore.com");
});

test("the release plan refuses development and test settings", () => {
  for (const env of [
    { PUBLIC_AUTH_TEST_MODE: "true" },
    { PUBLIC_AUTH_TEST_MODE: "" },
    { COGORE_CHALLENGE_MODE: "development" },
    { PUBLIC_API_URL: "http://api.cogore.com" },
    { PUBLIC_API_URL: "https://localhost:8080" },
    { PUBLIC_API_URL: "https://127.0.0.1" },
    { PUBLIC_SITE_URL: "https://cogore.com/app" },
    { PUBLIC_ACCOUNTS: "yes" },
    { PUBLIC_ACCOUNTS: "on" },
    { PUBLIC_ACCOUNTS: "on", PUBLIC_TURNSTILE_SITE_KEY: "1x00000000000000000000AA" },
    { COGORE_RELEASE_DATE: "2026-02-30" },
    { COGORE_GIT_SHA: "abc1234" },
  ])
    assert.throws(() => plan(env), JSON.stringify(env));
  assert.throws(() => plan({}, "dev"), /Unknown release target/);
  assert.equal(
    plan({ PUBLIC_ACCOUNTS: "on", PUBLIC_TURNSTILE_SITE_KEY: "0x4AAAAAAAexample" }).buildEnv
      .PUBLIC_ACCOUNTS,
    "on",
  );
  assert.equal(releaseOrigin("X", "https://cogore.com/"), "https://cogore.com");
  assert.equal(releaseDate(undefined, new Date("2026-01-02T23:00:00Z")), "2026-01-02");
});

function challengeFixture() {
  const root = mkdtempSync(path.join(tmpdir(), "cogore-challenge-dates-"));
  const files = {
    "packs/manifest.json": JSON.stringify({
      contentVersion: "dev-1",
      core: { path: "dev-1/core.json", sha256: "c".repeat(64), bytes: 1 },
      locales: {
        fr: { path: "dev-1/fr.json", sha256: "f".repeat(64), bytes: 1 },
        en: { path: "dev-1/en.json", sha256: "e".repeat(64), bytes: 1 },
      },
    }),
    "packs/dev-1/core.json": JSON.stringify({ challenges: { b: {}, a: {}, c: {} } }),
    "packs/dev-1/en.json": JSON.stringify({ challenges: { a: {}, b: {} } }),
    "packs/dev-1/fr.json": JSON.stringify({ challenges: { a: {}, b: {} } }),
    "packages/i18n/messages/en.json": "{}",
    "packages/i18n/messages/fr.json": "{}",
    "apps/web/src/lib/challenge-pages.json": "{}",
  };
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  return { root, packs: path.join(root, "packs") };
}

test("the dated challenge record keeps the date until the content changes", () => {
  const { root, packs } = challengeFixture();
  const now = new Date("2026-10-15T08:00:00Z");
  try {
    const first = challengeDatedSource({ root, packs, now });
    assert.equal(first.lastModified, "2026-10-15");
    assert.equal(first.contentVersion, "dev-1");
    assert.equal(first.coreSha256, "c".repeat(64));
    // English lists the challenges with English text. French has no page QA proof.
    assert.deepEqual(Object.keys(first.locales), ["en"]);
    assert.deepEqual(first.locales.en.challenges, ["a", "b"]);
    assert.equal(first.locales.en.localeSha256, "e".repeat(64));
    const later = new Date("2026-10-20T08:00:00Z");
    const same = challengeDatedSource({ root, packs, previous: first, now: later });
    assert.equal(same.lastModified, "2026-10-15");
    assert.deepEqual(staleChallengeFields(first, same), []);
    writeFileSync(path.join(root, "packages/i18n/messages/en.json"), '{"a":"b"}');
    const changed = challengeDatedSource({ root, packs, previous: first, now: later });
    assert.equal(changed.lastModified, "2026-10-20");
    assert.deepEqual(staleChallengeFields(first, changed), ["locales.en"]);
    assert.deepEqual(staleChallengeFields(undefined, changed).slice(0, 2), [
      "schema",
      "contentVersion",
    ]);
    const record = path.join(root, "packages/content/challenge-versions.json");
    mkdirSync(path.dirname(record), { recursive: true });
    assert.deepEqual(checkChallengeDates({ root, packs }).slice(0, 1), ["schema"]);
    writeFileSync(record, JSON.stringify(changed));
    assert.deepEqual(checkChallengeDates({ root, packs }), []);
    writeFileSync(path.join(root, "apps/web/src/lib/challenge-pages.json"), '{"a":1}');
    assert.deepEqual(checkChallengeDates({ root, packs }), ["metadataSha256"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("another locale enters the dated record only with its page QA proofs", () => {
  const { root, packs } = challengeFixture();
  const proofs = path.join(root, "packages/content/text/fr/_qa.json");
  mkdirSync(path.dirname(proofs), { recursive: true });
  try {
    writeFileSync(proofs, JSON.stringify({ "challenge:a": {} }));
    assert.deepEqual(Object.keys(challengeDatedSource({ root, packs }).locales), ["en"]);
    writeFileSync(proofs, JSON.stringify({ "challenge-index": {}, "challenge:a": {} }));
    const record = challengeDatedSource({ root, packs });
    assert.deepEqual(Object.keys(record.locales), ["en", "fr"]);
    assert.deepEqual(record.locales.fr.challenges, ["a"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

function site(files) {
  const dist = mkdtempSync(path.join(tmpdir(), "cogore-release-check-"));
  for (const [name, text] of Object.entries(files)) {
    const file = path.join(dist, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  return dist;
}

const page = "<!doctype html><html><body><main>Cogore</main></body></html>";
const good = {
  "index.html": page,
  "404.html": page,
  "open-source.html": page.replace("Cogore", "Then open http://127.0.0.1:4321 in a browser."),
  "_astro/app.js":
    'fetch("https://api.cogore.com/v1/me");["localhost"].includes(location.hostname)',
  "packs/manifest.json": JSON.stringify({ contentVersion: "release-2026-10" }),
  "packs/release-2026-10/core.json": '{"text":"A client calls localhost."}',
  "release.json": JSON.stringify({
    schema: 1,
    version: "0.1.0",
    revision: sha,
    contentVersion: "release-2026-10",
    siteUrl: "https://cogore.com",
    apiUrl: "https://api.cogore.com",
    cdnUrl: "https://cdn.cogore.com",
    environment: "prod",
  }),
  _headers:
    "/*\n  Content-Security-Policy: default-src 'self'; script-src 'self' 'sha256-abc='; connect-src 'self' https://api.cogore.com\n  Strict-Transport-Security: max-age=63072000\n",
};

test("a clean release folder passes", () => {
  const dist = site(good);
  try {
    assert.deepEqual(checkRelease({ dist }), []);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("only the review page may name the Anki program of the visitor", () => {
  const review = "/review\n  Content-Security-Policy: connect-src 'self' http://127.0.0.1:8765\n";
  const files = { ...good, "_astro/anki.js": "fetch(`http://127.0.0.1:8765`)" };
  const allowed = site({ ...files, _headers: `${good._headers}\n${review}` });
  const refused = site({
    ...files,
    "map.html": page.replace("<main>", '<main><a href="http://127.0.0.1:8765">'),
    _headers: `${good._headers}\n${review.replace("/review", "/map")}`,
  });
  try {
    assert.deepEqual(checkRelease({ dist: allowed }), []);
    const failures = checkRelease({ dist: refused }).join("\n");
    for (const rule of [/local host: map\.html/, /local host: _headers/])
      assert.match(failures, rule);
    assert.doesNotMatch(failures, /anki\.js/);
  } finally {
    rmSync(allowed, { recursive: true, force: true });
    rmSync(refused, { recursive: true, force: true });
  }
});

test("the release check finds local hosts, maps, test sign-in, and dev packs", () => {
  const dist = site({
    ...good,
    "map.html": page.replace("<main>", '<main><a href="http://localhost:4321/map">'),
    "_astro/app.js": 'const base="http://127.0.0.1:4321/packs/";\n//# sourceMappingURL=app.js.map',
    "_astro/app.js.map": "{}",
    "_astro/auth.js": 'cb("local-browser-test-proof")',
    "packs/manifest.json": JSON.stringify({ contentVersion: "dev-2b3b15d494347488" }),
    "packs/path/dev-path-08cb58f0bbf03b59/pack.json": '{"url":"http://localhost:4321/packs/"}',
    "sw.js": '["/packs/dev-2b3b15d494347488/core.json"]',
    _headers: "/*\n  Content-Security-Policy: script-src COGORE_SCRIPT_HASHES\n",
  });
  try {
    const failures = checkRelease({ dist }).join("\n");
    for (const rule of [
      /local host: _astro\/app\.js/,
      /local host: map\.html/,
      /local host: packs\/path\/dev-path-08cb58f0bbf03b59\/pack\.json/,
      /source map: _astro\/app\.js\.map/,
      /source map: _astro\/app\.js:/,
      /auth test mode/,
      /dev pack: 2 partial development packs/,
      /content: packs\/manifest\.json and release\.json/,
      /headers: COGORE_SCRIPT_HASHES was not filled/,
      /headers: no HSTS/,
    ])
      assert.match(failures, rule);
    const partial = checkRelease({ dist, allowPartialContent: true }).join("\n");
    assert.doesNotMatch(partial, /dev pack/);
    assert.match(partial, /local host/);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("the release check reads a script up to each end tag that a browser accepts", () => {
  const script = '<script>fetch("http://localhost:4321/")</script\n x>';
  const dist = site({ ...good, "map.html": page.replace("<main>", `${script}<main>`) });
  try {
    assert.match(checkRelease({ dist }).join("\n"), /local host: map\.html/);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("a missing folder fails with the next step", () => {
  assert.match(checkRelease({ dist: "/nonexistent/cogore" })[0], /pnpm build:release/);
});

test("the deploy step changes only the image lines and never sends them elsewhere", async () => {
  const { setEnvironmentLines, deploy } = await import("./release-deploy.mjs");
  const before = "SECRET_KEY=keep-me\nCOGORE_IMAGE_SHA256=old\n# note\n";
  const { text, changed } = setEnvironmentLines(before, {
    COGORE_IMAGE_SHA256: "b".repeat(64),
    COGORE_IMAGE_REPOSITORY: "ghcr.io/owner/cogore",
  });
  assert.equal(
    text,
    `SECRET_KEY=keep-me\nCOGORE_IMAGE_SHA256=${"b".repeat(64)}\n# note\nCOGORE_IMAGE_REPOSITORY=ghcr.io/owner/cogore\n`,
  );
  assert.deepEqual(changed, ["COGORE_IMAGE_SHA256", "COGORE_IMAGE_REPOSITORY"]);
  assert.throws(() => setEnvironmentLines("", { A: "x\nB=y" }));

  const calls = [];
  const logs = [];
  const env = {
    DOKPLOY_URL: "https://dokploy.example.test",
    DOKPLOY_COMPOSE_ID: "compose-1",
    DOKPLOY_API_KEY: "test-key",
    COGORE_IMAGE_REPOSITORY: "ghcr.io/owner/cogore",
    COGORE_IMAGE_SHA256: "c".repeat(64),
  };
  const fetcher = async (url, init) => {
    calls.push({
      url: String(url),
      method: init.method,
      key: init.headers["x-api-key"],
      body: init.body,
    });
    const body = String(url).includes("compose.one") ? { env: before } : {};
    return new Response(JSON.stringify(body), { headers: { "content-type": "application/json" } });
  };
  await deploy({ env, fetcher, log: (line) => logs.push(line) });
  assert.deepEqual(
    calls.map(({ url, method }) => `${method} ${url}`),
    [
      "GET https://dokploy.example.test/api/compose.one?composeId=compose-1",
      "POST https://dokploy.example.test/api/compose.update",
      "POST https://dokploy.example.test/api/compose.deploy",
    ],
  );
  assert.ok(calls.every((call) => call.key === "test-key"));
  assert.match(JSON.parse(calls[1].body).env, /SECRET_KEY=keep-me/);
  assert.doesNotMatch(logs.join("\n"), /keep-me|test-key/);
  await assert.rejects(
    deploy({ env: { ...env, DOKPLOY_URL: "http://dokploy.example.test" }, fetcher }),
  );
  await assert.rejects(deploy({ env: { ...env, COGORE_IMAGE_SHA256: "sha256:abc" }, fetcher }));
  // The Git-built Dokploy service (docker-compose.dokploy.yml) never takes an image digest.
  const gitBuilt = async (url) => {
    const body = String(url).includes("compose.one")
      ? { env: "SECRET_KEY=keep-me\n", composePath: "infra/compose/docker-compose.dokploy.yml" }
      : {};
    return new Response(JSON.stringify(body), { headers: { "content-type": "application/json" } });
  };
  await assert.rejects(deploy({ env, fetcher: gitBuilt, log: () => {} }), /Git-built/);
});

test("the smoke tests accept a good deploy and name each failure", async () => {
  const { checkApi, checkSite } = await import("./release-smoke.mjs");
  const revision = sha;
  const apiHeaders = {
    "content-security-policy": "default-src 'none'; frame-ancestors 'none'",
    "x-robots-tag": "noindex",
    "x-content-type-options": "nosniff",
    "strict-transport-security": "max-age=63072000; includeSubDomains; preload",
  };
  const siteHeaders = {
    "content-security-policy": "script-src 'self' 'sha256-x='; frame-ancestors 'none'",
    "strict-transport-security": "max-age=63072000",
  };
  const routes = {
    "https://api.cogore.com/healthz": [
      200,
      JSON.stringify({ status: "alive", revision }),
      apiHeaders,
    ],
    "https://api.cogore.com/readyz": [200, "{}", apiHeaders],
    "https://api.cogore.com/v1/no-such-route": [404, "{}", apiHeaders],
    "https://cogore.com/release.json": [
      200,
      JSON.stringify({ revision, contentVersion: "c1" }),
      {},
    ],
    "https://cogore.com/": [200, page, siteHeaders],
    "https://cogore.com/packs/manifest.json": [200, JSON.stringify({ contentVersion: "c1" }), {}],
    "https://cogore.com/sandbox/": [308, "", {}],
    "https://cogore.com/mcp": [
      200,
      JSON.stringify({
        result: { structuredContent: { results: [{ title: "KV cache memory" }] } },
      }),
      {},
    ],
  };
  const fetcher = async (url) => {
    const [status, body, headers] = routes[String(url)] ?? [404, "missing", {}];
    return new Response(status === 308 ? null : body, { status, headers });
  };
  const api = "https://api.cogore.com";
  const site = "https://cogore.com";
  assert.deepEqual(await checkApi({ api, revision, fetcher }), []);
  assert.deepEqual(await checkSite({ site, api, revision, fetcher }), []);
  const other = "d".repeat(40);
  assert.match((await checkApi({ api, revision: other, fetcher })).join(), /revision/);
  assert.match((await checkSite({ site, api, revision: other, fetcher })).join(), /release\.json/);
});

test("the API wait outlasts a busy deploy queue and ends early in an outage", async () => {
  const { smoke } = await import("./release-smoke.mjs");
  const run = async (answer) => {
    let time = 0;
    const failures = await smoke({
      mode: "api",
      api: "https://api.cogore.com",
      revision: sha,
      wait: 1800,
      down: 180,
      now: () => time,
      sleep: async (ms) => {
        time += ms;
      },
      fetcher: async (url) => answer(String(url), time / 1000),
    });
    return { failures, seconds: time / 1000 };
  };
  const headers = {
    "content-security-policy": "default-src 'none'; frame-ancestors 'none'",
    "x-robots-tag": "noindex",
    "x-content-type-options": "nosniff",
    "strict-transport-security": "max-age=63072000",
  };
  const reply = (url, revision) =>
    url.includes("no-such-route")
      ? new Response("{}", { status: 404, headers })
      : new Response(JSON.stringify({ revision }), { headers });
  // The queue is busy for 12 minutes, then the API restarts for 40 seconds.
  const late = await run((url, second) => {
    if (second >= 720 && second < 760) throw new Error("connect refused");
    return reply(url, second < 720 ? "d".repeat(40) : sha);
  });
  assert.deepEqual(late.failures, []);
  assert.equal(late.seconds, 760);
  const outage = await run((url, second) => {
    if (second >= 60) return new Response("", { status: 502 });
    return reply(url, "d".repeat(40));
  });
  assert.match(outage.failures.join(), /no healthy answer for 180 seconds/);
  assert.ok(outage.seconds <= 250);
  const never = await run((url) => reply(url, "d".repeat(40)));
  assert.match(never.failures.join(), /revision/);
  assert.equal(never.seconds, 1800);
});

test("workflows pin actions and refuse pull_request_target", async () => {
  const { checkWorkflow, checkWorkflows } = await import("./workflow-check.mjs");
  assert.deepEqual(checkWorkflows(), []);
  const bad =
    "on:\n  pull_request_target:\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n";
  const failures = checkWorkflow("bad.yml", bad).join("\n");
  assert.match(failures, /not pinned/);
  assert.match(failures, /pull_request_target/);
  assert.match(failures, /no top-level permissions/);
});

test("the simulator module check finds levels whose module the dist cannot load", async () => {
  const { checkSimulatorModules, reachableWasm } = await import("./sim-module-check.mjs");
  const dist = mkdtempSync(path.join(tmpdir(), "cogore-sim-modules-"));
  try {
    const put = (name, text) => {
      mkdirSync(path.dirname(path.join(dist, name)), { recursive: true });
      writeFileSync(path.join(dist, name), text);
    };
    const traffic = (extra = {}) => ({ classes: [{ id: "a", ...extra }] });
    const core = {
      levels: {
        "signal-01": { spec: { id: "signal-01", traffic: traffic() } },
        "chain-01": { spec: { id: "chain-01", traffic: traffic({ chain: {} }) } },
        "quorum-04": { spec: { id: "quorum-04", traffic: traffic(), lab: { kind: "raft" } } },
      },
      challenges: {
        "trading-link": {
          stages: { s1: { spec: { id: "trading-link-s1", lab: { kind: "path" } } } },
        },
      },
    };
    put("packs/manifest.json", JSON.stringify({ core: { path: "v1/core.json" } }));
    put("packs/v1/core.json", JSON.stringify(core));
    // A worker that names the core WASM and imports only the labs glue. The ext glue is
    // in the folder but the worker cannot reach it, as in a build whose search found none.
    put("_astro/worker-a.js", 'new URL("cogore_sim_wasm_bg-c1.wasm");import("./labs-g.js")');
    put("_astro/labs-g.js", 'new URL("cogore_sim_labs_wasm_bg-l1.wasm")');
    put("_astro/ext-g.js", 'new URL("cogore_sim_ext_wasm_bg-e1.wasm")');
    for (const name of [
      "cogore_sim_wasm_bg-c1",
      "cogore_sim_labs_wasm_bg-l1",
      "cogore_sim_ext_wasm_bg-e1",
    ])
      put(`_astro/${name}.wasm`, "\0asm");
    assert.deepEqual(reachableWasm(dist), {
      core: ["cogore_sim_wasm_bg-c1.wasm"],
      ext: [],
      labs: ["cogore_sim_labs_wasm_bg-l1.wasm"],
    });
    const failures = await checkSimulatorModules({ dist });
    assert.equal(failures.length, 2);
    assert.match(failures[0], /1 levels need the ext module.*chain-01/);
    assert.match(failures[1], /1 levels need the path module.*trading-link-s1/);
    put(
      "_astro/worker-a.js",
      'new URL("cogore_sim_wasm_bg-c1.wasm");import("./labs-g.js");import("./ext-g.js")',
    );
    const left = await checkSimulatorModules({ dist });
    assert.deepEqual(left.length, 1);
    assert.match(left[0], /path module/);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("the simulator build check names each missing module file", async () => {
  const { checkSimModules } = await import("../packages/sim/wasm-modules.mjs");
  const output = mkdtempSync(path.join(tmpdir(), "cogore-sim-build-"));
  try {
    for (const [folder, stem] of [
      ["", "cogore_sim_wasm"],
      ["ext", "cogore_sim_ext_wasm"],
      ["path", "cogore_sim_path_wasm"],
      ["path-grade", "cogore_sim_path_grade_wasm"],
    ]) {
      mkdirSync(path.join(output, folder), { recursive: true });
      writeFileSync(path.join(output, folder, `${stem}.js`), "export {}");
      writeFileSync(path.join(output, folder, `${stem}.d.ts`), "export {}");
      writeFileSync(
        path.join(output, folder, `${stem}_bg.wasm`),
        Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]),
      );
    }
    assert.throws(() => checkSimModules(output), /labs: labs\/cogore_sim_labs_wasm\.js is missing/);
    assert.deepEqual(checkSimModules(output, ["core", "ext"]), ["core", "ext"]);
    writeFileSync(path.join(output, "ext", "cogore_sim_ext_wasm_bg.wasm"), "not wasm");
    assert.throws(() => checkSimModules(output, ["ext"]), /is not a WASM file/);
  } finally {
    rmSync(output, { recursive: true, force: true });
  }
});
