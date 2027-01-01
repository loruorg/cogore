// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: The check reads one explicit release switch.
/**
 * Release check of a built site folder. It fails when the build can only work on a
 * developer machine or leaks build details.
 *
 *   node tools/release-check.mjs [--dist DIR] [--allow-partial-content]
 *
 * Default folder: .local/release-build/prod/dist (from `pnpm build:release`).
 * `--allow-partial-content` (or COGORE_RELEASE_ALLOW_PARTIAL=1) accepts the "dev-"
 * packs of the partial content build. Use it only for previews and staging.
 * It also fails when a level needs a simulator module that the dist cannot load.
 */
import { lstatSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { checkSimulatorModules } from "./sim-module-check.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const TEXT = /\.(?:html|js|mjs|css|json|txt|xml|svg|webmanifest|map)$|(?:^|\/)_headers$/;
// A URL to a local host breaks on every visitor device. Code may compare a host name with
// the word "localhost", and a page may tell developers how to run the game locally, so
// only the URL form fails. `_headers` must not name a local host in any form.
const LOCAL_URL = /\b(?:https?|wss?):\/\/(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?![\w.-])/i;
const LOCAL_WORD = /\b(?:localhost|127\.0\.0\.1|0\.0\.0\.0)\b|\[::1\]/;
// The review page sends cards to the Anki program on the device of the visitor. Only a script
// and the headers of that page may name this address.
const ANKI = /http:\/\/127\.0\.0\.1:8765(?!\d)/g;
const withoutAnki = (name, text) => {
  if (name.startsWith("_astro/")) return text.replaceAll(ANKI, "");
  if (name !== "_headers") return text;
  const rules = text.split(/^(?=\/)/m);
  return rules.map((rule) => (/^\/review\n/.test(rule) ? rule.replace(ANKI, "") : rule)).join("");
};
const DEV_PACK = /\bdev-(?:path-)?[0-9a-f]{16}\b/g;
// Workers static assets limits (docs/deploy.md).
const MAX_FILES = 20_000;
const MAX_FILE_BYTES = 25 * 1024 * 1024;
const MAX_HEADER_RULES = 100;
const MAX_HEADER_LINE = 2_000;

function walk(directory, base = directory, files = []) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isSymbolicLink())
      throw new Error(`A link is not allowed: ${path.relative(base, file)}`);
    if (entry.isDirectory()) walk(file, base, files);
    else if (entry.isFile()) files.push(path.relative(base, file).split(path.sep).join("/"));
  }
  return files;
}

/** Attribute values and inline scripts of a page. Visible text can show a local URL as an example. */
function htmlCode(html) {
  const parts = [];
  for (const [, body] of html.matchAll(/<script\b[^>]*>([\s\S]*?)<\/script\b[^>]*>/gi))
    parts.push(body);
  for (const [, value] of html.matchAll(/\s[\w:-]+\s*=\s*("[^"]*"|'[^']*')/g)) parts.push(value);
  return parts.join("\n");
}

function snippet(text, index) {
  return text
    .slice(Math.max(0, index - 40), index + 60)
    .replace(/\s+/g, " ")
    .trim();
}

/** Returns a list of failures. An empty list means the folder can ship. */
export function checkRelease({ dist, allowPartialContent = false }) {
  const failures = [];
  const fail = (rule, detail) => failures.push(`${rule}: ${detail}`);
  let files;
  try {
    if (!lstatSync(dist).isDirectory()) throw new Error("not a folder");
    files = walk(dist);
  } catch (error) {
    return [`site: ${dist} cannot be read (${error.message}). Run pnpm build:release first.`];
  }
  const has = (name) => files.includes(name);
  const read = (name) => readFileSync(path.join(dist, name), "utf8");

  let release = {};
  if (!has("release.json")) fail("release.json", "missing. Build with pnpm build:release.");
  else {
    release = JSON.parse(read("release.json"));
    if (release.schema !== 1) fail("release.json", "unknown schema");
    if (!/^[0-9a-f]{40}$/.test(release.revision ?? "")) fail("release.json", "no full revision");
    if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(release.version ?? ""))
      fail("release.json", "no version");
    for (const key of ["siteUrl", "apiUrl", "cdnUrl"])
      if (!/^https:\/\/[^/]+$/.test(release[key] ?? ""))
        fail("release.json", `${key} is not HTTPS`);
    if (!["prod", "staging"].includes(release.environment))
      fail("release.json", "unknown environment");
  }

  if (!has("index.html")) fail("site", "index.html is missing");
  if (!has("404.html")) fail("site", "404.html is missing");
  if (files.length > MAX_FILES)
    fail("site", `${files.length} files, the host limit is ${MAX_FILES}`);

  const devPacks = new Set();
  for (const name of files) {
    const base = name.split("/").at(-1);
    const size = lstatSync(path.join(dist, name)).size;
    if (size > MAX_FILE_BYTES) fail("size", `${name} is ${size} bytes, the host limit is 25 MiB`);
    if (name.endsWith(".map")) fail("source map", name);
    if (/^(?:\.env.*|\.DS_Store|HANDOFF\.md|.*\.(?:epub|mobi|pem|key))$/.test(base))
      fail("private file", name);
    for (const [pack] of name.matchAll(DEV_PACK)) devPacks.add(pack);
    if (!TEXT.test(name)) continue;
    const text = withoutAnki(name, read(name));
    const local = (name === "_headers" ? LOCAL_WORD : LOCAL_URL).exec(
      name.endsWith(".html") ? htmlCode(text) : text,
    );
    if (local) fail("local host", `${name}: ${snippet(text, local.index)}`);
    const map = /sourceMappingURL=/.exec(text);
    if (map) fail("source map", `${name}: ${snippet(text, map.index)}`);
    if (text.includes("local-browser-test-proof"))
      fail("auth test mode", `${name} contains the test sign-in (PUBLIC_AUTH_TEST_MODE)`);
    if (!name.startsWith("packs/"))
      for (const [pack] of text.matchAll(DEV_PACK)) devPacks.add(pack);
  }
  if (has("packs/manifest.json")) {
    const manifest = JSON.parse(read("packs/manifest.json"));
    if (release.contentVersion && manifest.contentVersion !== release.contentVersion)
      fail("content", "packs/manifest.json and release.json have other content versions");
    for (const [pack] of String(manifest.contentVersion ?? "").matchAll(DEV_PACK))
      devPacks.add(pack);
  } else fail("content", "packs/manifest.json is missing");
  if (!allowPartialContent && devPacks.size)
    fail(
      "dev pack",
      `${devPacks.size} partial development packs (${[...devPacks].slice(0, 3).join(", ")}...). Production needs a complete release pack.`,
    );

  if (!has("_headers")) fail("headers", "_headers is missing");
  else {
    const headers = read("_headers");
    const lines = headers.split("\n");
    const rules = lines.filter((line) => /^\//.test(line)).length;
    if (rules > MAX_HEADER_RULES) fail("headers", `${rules} rules, the host limit is 100`);
    lines.forEach((line, index) => {
      if (line.length > MAX_HEADER_LINE)
        fail("headers", `line ${index + 1} has ${line.length} characters, the limit is 2000`);
    });
    for (const marker of ["COGORE_SCRIPT_HASHES", "COGORE_API_ORIGINS"])
      if (headers.includes(marker)) fail("headers", `${marker} was not filled`);
    if (!/Content-Security-Policy:[^\n]*'sha256-/.test(headers))
      fail("headers", "the CSP has no inline script hashes");
    if (release.apiUrl && !headers.includes(release.apiUrl))
      fail("headers", `connect-src does not allow ${release.apiUrl}`);
    if (!/^\s*Strict-Transport-Security:/m.test(headers)) fail("headers", "no HSTS");
  }
  return failures;
}

function parseArguments(argv, env) {
  const options = {
    dist: path.join(ROOT, ".local/release-build/prod/dist"),
    allowPartialContent: env.COGORE_RELEASE_ALLOW_PARTIAL === "1",
  };
  for (let index = 0; index < argv.length; index += 1) {
    const [flag, inline] = argv[index].split("=", 2);
    if (flag === "--dist") options.dist = path.resolve(inline ?? argv[++index]);
    else if (flag === "--allow-partial-content") options.allowPartialContent = true;
    else throw new Error(`Unknown option: ${argv[index]}`);
  }
  return options;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    const options = parseArguments(process.argv.slice(2), process.env);
    // Each level must be able to load its simulator module (tools/sim-module-check.mjs).
    const failures = [...checkRelease(options), ...(await checkSimulatorModules(options))];
    const limit = 40;
    for (const failure of failures.slice(0, limit)) console.error(`FAIL ${failure}`);
    if (failures.length > limit) console.error(`... and ${failures.length - limit} more`);
    if (failures.length) {
      console.error(`[release-check] ${failures.length} failures in ${options.dist}`);
      process.exitCode = 1;
    } else {
      console.log(
        `[release-check] ${options.dist} can ship${options.allowPartialContent ? " (partial content allowed)" : ""}.`,
      );
    }
  } catch (error) {
    console.error(`[release-check] ${error.message}`);
    process.exitCode = 1;
  }
}
