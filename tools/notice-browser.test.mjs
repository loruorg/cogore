import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import net from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { noticeBrowserSelection, runNotices, startNoticeOrigin } from "../tests/e2e/notices.mjs";
import { resolveE2EOrigins } from "./e2e-origins.mjs";

const names = ["mobile-chromium", "mobile-webkit", "desktop-chromium", "desktop-firefox"];
test("the default notice gate includes all 56 browser groups", () => {
  const { profiles, groups, layoutLocales } = noticeBrowserSelection();
  assert.deepEqual(layoutLocales, ["de", "ru", "en-XA"]);
  assert.deepEqual(
    profiles.map(([name]) => name),
    names,
  );
  assert.equal(groups.length, 14);
  assert.equal(new Set(groups).size, 14);
  assert.equal(profiles.length * groups.length, 56);
  for (const group of [
    "consent",
    "chain-read",
    "pending",
    "current-tie",
    "peer-privacy",
    "friendship",
    "digest-only",
    "app-only",
    "owner-list",
    "owner-read",
    "idle-resume",
    "two-peer-daily",
    "weekly-smtp",
    "localized-layouts",
  ])
    assert.ok(groups.includes(group));
});
test("pause/resume, two-peer and weekly SMTP tests remain selectable in every real browser profile", () => {
  for (const name of names)
    for (const group of ["idle-resume", "two-peer-daily", "weekly-smtp", "localized-layouts"]) {
      const selected = noticeBrowserSelection({ NOTICES_PROFILE: name, NOTICES_GROUP: group });
      assert.deepEqual(
        selected.profiles.map(([profile]) => profile),
        [name],
      );
      assert.equal(typeof selected.profiles[0][1].launch, "function");
      assert.deepEqual(selected.groups, [group]);
    }
});
test("invalid notice selection fails before build, output or service work", async () => {
  for (const env of [{ NOTICES_PROFILE: "unknown" }, { NOTICES_GROUP: "unknown" }])
    await assert.rejects(
      runNotices({ ...env, NOTICES_OUTPUT: "/invalid-preflight-path" }),
      /Select known notice profiles and groups/u,
    );
});

test("a focused locale cannot reduce the normal Notice gate", async () => {
  for (const locale of ["de", "ru", "en-XA"])
    assert.deepEqual(
      noticeBrowserSelection({ NOTICES_GROUP: "localized-layouts", NOTICES_LAYOUT_LOCALE: locale })
        .layoutLocales,
      [locale],
    );
  for (const env of [
    { NOTICES_LAYOUT_LOCALE: "en-XA" },
    { NOTICES_GROUP: "consent", NOTICES_LAYOUT_LOCALE: "en-XA" },
    { NOTICES_GROUP: "localized-layouts", NOTICES_LAYOUT_LOCALE: "unknown" },
  ])
    await assert.rejects(
      runNotices({ ...env, NOTICES_OUTPUT: "/invalid-preflight-path" }),
      /focused locale/u,
    );
});

async function originFixture(t) {
  const directory = await mkdtemp(path.join(tmpdir(), "cogore-notice-origin-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const dist = path.join(directory, "dist");
  await mkdir(dist);
  const probe = net.createServer();
  await new Promise((resolve) => probe.listen(0, "127.0.0.1", resolve));
  const port = probe.address().port;
  await new Promise((resolve) => probe.close(resolve));
  const origins = resolveE2EOrigins({ TEST_SITE_URL: `http://localhost:${port}` });
  return { directory, dist, origins, port };
}

test("notice pages use the fixed build origin and close that listener", async (t) => {
  const f = await originFixture(t);
  await writeFile(path.join(f.dist, "settings.html"), "fixed notice settings");
  const front = await startNoticeOrigin(f.dist, f.directory, f.origins);
  try {
    assert.equal(front.url, f.origins.primary);
    const count = await fetch(new URL("/stars.json", front.url));
    assert.equal(count.status, 200);
    assert.equal(count.headers.get("cache-control"), "public, max-age=3600");
    assert.equal(count.headers.get("content-type"), "application/json");
    assert.deepEqual(await count.json(), { stars: null });
    const head = await fetch(new URL("/stars.json", front.url), { method: "HEAD" });
    assert.equal(head.status, 200);
    assert.equal(await head.text(), "");
    assert.equal(await (await fetch(`${front.url}/settings`)).text(), "fixed notice settings");
  } finally {
    await front.close();
  }
  const probe = net.createServer();
  await new Promise((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(f.port, "127.0.0.1", resolve);
  });
  await new Promise((resolve) => probe.close(resolve));
  assert.match(
    await readFile(path.join(f.directory, "frontdoor.log"), "utf8"),
    new RegExp(`ready on ${f.port}`),
  );
});

test("notice readiness failure releases its exact port", async (t) => {
  const f = await originFixture(t);
  await assert.rejects(startNoticeOrigin(f.dist, f.directory, f.origins));
  const probe = net.createServer();
  await new Promise((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(f.port, "127.0.0.1", resolve);
  });
  await new Promise((resolve) => probe.close(resolve));
});

test("notice startup does not replace an existing listener", async (t) => {
  const f = await originFixture(t),
    existing = net.createServer((socket) => socket.end("existing owner"));
  await new Promise((resolve, reject) => {
    existing.once("error", reject);
    existing.listen(f.port, "127.0.0.1", resolve);
  });
  t.after(() => new Promise((resolve) => existing.close(resolve)));
  await assert.rejects(startNoticeOrigin(f.dist, f.directory, f.origins));
  const value = await new Promise((resolve, reject) => {
    const socket = net.connect(f.port, "127.0.0.1");
    let data = "";
    socket.on("data", (chunk) => (data += chunk));
    socket.on("end", () => resolve(data));
    socket.on("error", reject);
  });
  assert.equal(value, "existing owner");
});

test("invalid notice origins fail before native or output work", async () => {
  await assert.rejects(
    runNotices({
      TEST_SITE_URL: "http://localhost:8081",
      NOTICES_OUTPUT: "/invalid-preflight-path",
    }),
    /primary page cannot use the API/,
  );
});
