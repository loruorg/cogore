// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This local test controls its own server.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout } from "node:timers/promises";
import { promisify } from "node:util";

const execute = promisify(execFile);
const docker = async (args) => (await execute("docker", args, { timeout: 60_000 })).stdout.trim();
const image = process.env.TEST_CADDY_IMAGE ?? "caddy:2.11-alpine";
const imageId = await docker(["image", "inspect", image, "--format", "{{.Id}}"]);
await mkdir(".local", { recursive: true });
const root = await mkdtemp(path.resolve(".local/caddy-routing-"));
let container;
try {
  const dist = path.join(root, "dist");
  await mkdir(path.join(dist, "play"), { recursive: true });
  for (const [file, body] of [
    ["index.html", "Home"],
    ["map.html", "Map"],
    ["play.html", "Play"],
    ["play/signal-01.html", "Level"],
    ["room.html", "Room"],
    ["app.js", "export const ok = true;"],
    ["404.html", "<h1>This trace goes nowhere.</h1>"],
  ])
    await writeFile(path.join(dist, file), body);
  const config = path.join(root, "Caddyfile");
  // The product block is used unchanged. This extra local site is only the API fixture.
  await writeFile(
    config,
    `{\n  admin off\n  auto_https off\n}\n${await readFile("infra/caddy/Caddyfile", "utf8")}\nhttp://:8082 {\n  header Cache-Control "private, no-store"\n  respond "{method} {uri}"\n}\n`,
  );
  container = await docker([
    "create",
    "--pull=never",
    "--cap-drop=ALL",
    "--cap-add=NET_BIND_SERVICE",
    "--security-opt=no-new-privileges",
    "--publish",
    "127.0.0.1::8080",
    "--env",
    "SITE_HOST=http://:8080",
    "--env",
    "API_HOST=http://:8081",
    "--env",
    "API_UPSTREAM=127.0.0.1:8082",
    imageId,
    "caddy",
    "run",
    "--config",
    "/etc/caddy/Caddyfile",
    "--adapter",
    "caddyfile",
  ]);
  // Copy into the owned local container. This also works when the Docker VM
  // cannot bind-mount the workspace volume.
  await docker(["cp", `${dist}/.`, `${container}:/srv/web`]);
  await docker(["cp", config, `${container}:/etc/caddy/Caddyfile`]);
  await docker(["start", container]);
  const port = await docker(["port", container, "8080/tcp"]);
  assert.match(port, /^127\.0\.0\.1:\d+$/);
  const base = `http://${port}`;
  const request = (route, options = {}) =>
    fetch(base + route, { redirect: "manual", signal: AbortSignal.timeout(5000), ...options });
  const deadline = Date.now() + 10_000;
  for (;;) {
    try {
      if ((await request("/")).status === 200) break;
    } catch {
      /* Wait only for this owned local server. */
    }
    if (Date.now() >= deadline)
      throw new Error(`Caddy did not start: ${await docker(["logs", container])}`);
    await setTimeout(50);
  }
  for (const [route, body] of [
    ["/", "Home"],
    ["/map", "Map"],
    ["/play", "Play"],
    ["/play/signal-01", "Level"],
    ["/room", "Room"],
    ["/room/r1AbCdEf_-9", "Room"],
  ]) {
    const response = await request(route);
    assert.equal(response.status, 200, route);
    assert.match(response.headers.get("content-type"), /text\/html/);
    assert.equal(await response.text(), body);
    assert.equal((await request(route, { method: "HEAD" })).status, 200);
  }
  for (const route of [
    "/map",
    "/play/signal-01",
    "/daily",
    "/fr/daily/12",
    "/s/abc",
    "/u/player",
    "/room/r1AbCdEf",
  ]) {
    const response = await request(`${route}/?next=%2Fmap&mode=a%2Bb`);
    assert.equal(response.status, 308, route);
    assert.equal(response.headers.get("location"), `${route}?next=%2Fmap&mode=a%2Bb`);
  }
  for (const route of [
    "/daily",
    "/fr/daily/12",
    "/s/abc",
    "/ja/embed/abc",
    "/u/player",
    "/u/player/preview.png",
  ]) {
    const response = await request(`${route}?mode=a%2Bb`);
    assert.equal(response.status, 200, route);
    assert.equal(response.headers.get("cache-control"), "private, no-store");
    assert.equal(await response.text(), `GET ${route}?mode=a%2Bb`);
  }
  for (const route of [
    "/missing",
    "/play/not-a-level",
    "/404",
    "/404.html",
    "/room/a/b",
    "/room/a.b",
    `/room/${"r".repeat(65)}`,
  ]) {
    const response = await request(route);
    assert.equal(response.status, 404, route);
    assert.match(response.headers.get("content-type"), /text\/html/);
    assert.equal(response.headers.get("x-robots-tag"), "noindex, follow");
    assert.match(await response.text(), /This trace goes nowhere/);
    const head = await request(route, { method: "HEAD" });
    assert.equal(head.status, 404, route);
    assert.equal(await head.text(), "");
  }
  assert.match((await request("/app.js")).headers.get("content-type"), /javascript/);
  console.log(`Caddy static, redirect and API routes passed on ${imageId}.`);
} catch (error) {
  if (container) {
    const logs = await execute("docker", ["logs", container], { timeout: 5000 });
    console.error(logs.stdout + logs.stderr);
  }
  throw error;
} finally {
  if (container) await docker(["rm", "--force", container]);
  await rm(root, { recursive: true, force: true });
}
