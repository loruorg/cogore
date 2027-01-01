import { createHash } from "node:crypto";
import { readdir, readFile, stat } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { openFirstLevel, solveFirstLevel } from "./support/first-level";

// SEC-08: serve the built site with the production `_headers` file and fail on any CSP
// violation. The server below follows the static host rules: `/x` serves `x.html`, a
// final slash redirects, a missing page answers 404 with `404.html`.
const dist = path.resolve(
  process.env.WEB_DIST_PATH ?? process.env.COGORE_WEB_OUT_DIR ?? "apps/web/dist",
);

interface Rule {
  source: string;
  pattern: RegExp;
  set: [string, string][];
  unset: string[];
}

/** Parse `_headers`: a path line, then indented `Name: value` or `! Name` lines. */
function parseHeaders(text: string): Rule[] {
  const rules: Rule[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trimEnd();
    if (!line.trim() || line.trim().startsWith("#")) continue;
    if (!/^\s/.test(line)) {
      const source = line.trim();
      const pattern = new RegExp(
        `^${source
          .split("*")
          .map((part) =>
            part.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/:[a-zA-Z]\w*/g, "[^/]+"),
          )
          .join(".*")}$`,
      );
      rules.push({ source, pattern, set: [], unset: [] });
      continue;
    }
    const rule = rules.at(-1);
    if (!rule) throw new Error(`A header line comes before any path: ${line}`);
    const body = line.trim();
    if (body.startsWith("!")) rule.unset.push(body.slice(1).trim().toLowerCase());
    else {
      const index = body.indexOf(":");
      if (index < 1) throw new Error(`Invalid header line: ${line}`);
      rule.set.push([body.slice(0, index).trim().toLowerCase(), body.slice(index + 1).trim()]);
    }
  }
  return rules;
}

/** Rules apply in file order. `! Name` removes earlier values; a repeated name joins. */
function headersFor(rules: Rule[], pathname: string): Map<string, string> {
  const headers = new Map<string, string>();
  for (const rule of rules) {
    if (!rule.pattern.test(pathname)) continue;
    for (const name of rule.unset) headers.delete(name);
    for (const [name, value] of rule.set) {
      const current = headers.get(name);
      headers.set(name, current === undefined ? value : `${current}, ${value}`);
    }
  }
  return headers;
}

const types: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".webp": "image/webp",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
  ".xml": "application/xml; charset=utf-8",
};

async function file(name: string) {
  const full = path.resolve(dist, `.${name}`);
  if (full !== dist && !full.startsWith(dist + path.sep)) return undefined;
  try {
    return (await stat(full)).isFile() ? full : undefined;
  } catch {
    return undefined;
  }
}

async function startSite(): Promise<{ server: Server; origin: string; rules: Rule[] }> {
  const rules = parseHeaders(await readFile(path.join(dist, "_headers"), "utf8"));
  const server = createServer(async (request, response) => {
    const url = new URL(request.url ?? "/", "http://site.test");
    const pathname = decodeURIComponent(url.pathname);
    if (pathname !== "/" && pathname.endsWith("/")) {
      response.writeHead(308, { location: pathname.replace(/\/+$/, "") + url.search });
      response.end();
      return;
    }
    const found = ["/404", "/404.html"].includes(pathname)
      ? undefined
      : ((pathname === "/" ? await file("/index.html") : await file(pathname)) ??
        (await file(`${pathname}.html`)));
    const target = found ?? (await file("/404.html"));
    const headers = Object.fromEntries(headersFor(rules, pathname));
    // A plain HTTP test origin cannot upgrade requests to HTTPS. The header test below
    // checks that the served policy keeps `upgrade-insecure-requests`.
    for (const name of ["content-security-policy"])
      if (headers[name])
        headers[name] = headers[name].replace(/;\s*upgrade-insecure-requests\b/, "");
    if (!target) {
      response.writeHead(404, headers);
      response.end();
      return;
    }
    response.writeHead(found ? 200 : 404, {
      ...headers,
      "content-type": types[path.extname(target)] ?? "application/octet-stream",
    });
    response.end(await readFile(target));
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return { server, origin: `http://127.0.0.1:${port}`, rules };
}

async function inlineScriptHashes() {
  const hashes = new Set<string>();
  async function visit(folder: string) {
    for (const entry of await readdir(folder, { withFileTypes: true })) {
      const full = path.join(folder, entry.name);
      if (entry.isDirectory()) await visit(full);
      else if (entry.name.endsWith(".html"))
        for (const [, attributes = "", body = ""] of (await readFile(full, "utf8")).matchAll(
          /<script\b([^>]*)>([\s\S]*?)<\/script\b[^>]*>/gi,
        )) {
          if (/\ssrc\s*=/i.test(attributes)) continue;
          const type = attributes.match(/\stype\s*=\s*["']?([^"'\s>]+)/i)?.[1]?.toLowerCase();
          if (
            !type ||
            ["module", "importmap", "text/javascript", "application/javascript"].includes(type)
          )
            hashes.add(`'sha256-${createHash("sha256").update(body).digest("base64")}'`);
        }
    }
  }
  await visit(dist);
  return [...hashes].sort();
}

const directives = (policy: string) =>
  Object.fromEntries(
    policy
      .split(";")
      .map((part) => part.trim())
      .filter(Boolean)
      .map((part) => {
        const [name = "", ...values] = part.split(/\s+/);
        return [name, values];
      }),
  );

let site: Awaited<ReturnType<typeof startSite>>;
test.beforeAll(async () => {
  site = await startSite();
});
test.afterAll(async () => {
  await new Promise((resolve) => site?.server.close(resolve));
});

test("the built headers are strict and hash every inline script", async () => {
  // It reads every built page, so its time grows with the page count.
  test.setTimeout(120_000);
  const policy = headersFor(site.rules, "/").get("content-security-policy") ?? "";
  const hashes = await inlineScriptHashes();
  expect(hashes.length).toBeGreaterThan(0);
  const page = directives(policy);
  const scripts = page["script-src"] ?? [];
  expect(scripts.filter((value: string) => value.startsWith("'sha256-")).sort()).toEqual(hashes);
  expect(scripts).not.toContain("'unsafe-eval'");
  expect(scripts).not.toContain("'unsafe-inline'");
  // Header snapshot. Hashes change with the build, so they are checked above.
  const snapshot = (pathname: string) => {
    const headers = Object.fromEntries(headersFor(site.rules, pathname));
    const csp = headers["content-security-policy"];
    if (csp)
      headers["content-security-policy"] = csp
        .replace(/( 'sha256-[^']+')+/, " <hashes>")
        .replace(/connect-src 'self' (\S+) (\S+) /, (whole, api: string, socket: string) => {
          // The API origin follows PUBLIC_API_URL; its WebSocket origin is the same host.
          const origin = new URL(api);
          if (new URL(socket).host !== origin.host || origin.origin !== api) return whole;
          return "connect-src 'self' <api> <api-socket> ";
        });
    return headers;
  };
  const security = {
    "content-security-policy":
      "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' https://api.micaforge.com https://challenges.cloudflare.com <hashes>; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https://cdn.cogore.com https://avatars.githubusercontent.com; media-src 'self' blob: https://cdn.cogore.com; connect-src 'self' <api> <api-socket> https://cdn.cogore.com https://api.micaforge.com; worker-src 'self' blob:; frame-src https://challenges.cloudflare.com; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'; upgrade-insecure-requests",
    "strict-transport-security": "max-age=63072000; includeSubDomains; preload",
    "cross-origin-opener-policy": "same-origin-allow-popups",
    "cross-origin-resource-policy": "same-site",
    "referrer-policy": "strict-origin-when-cross-origin",
    "permissions-policy":
      "camera=(), microphone=(), geolocation=(), payment=(), usb=(), publickey-credentials-get=(self), publickey-credentials-create=(self)",
    "x-content-type-options": "nosniff",
  };
  expect(snapshot("/")).toEqual(security);
  expect(snapshot("/privacy")).toEqual(security);
  expect(snapshot("/_astro/app.js")).toEqual({
    ...security,
    "access-control-allow-origin": "*",
    "cross-origin-resource-policy": "cross-origin",
    "cache-control": "public, max-age=31536000, immutable",
  });
  expect(snapshot("/packs/core.json")).toEqual({
    ...security,
    "access-control-allow-origin": "https://cogore.com",
    "access-control-allow-methods": "GET, HEAD",
  });
  expect(snapshot("/og/board/a.png")["cross-origin-resource-policy"]).toBe("cross-origin");
  // The static site serves lab embeds. The API checks the frame policy of shared boards.
  const embed = snapshot("/embed/labs/next-token-loss");
  expect(embed["cross-origin-resource-policy"]).toBe("cross-origin");
  expect(embed["content-security-policy"]).not.toContain("frame-ancestors");
  expect(embed["content-security-policy"]).not.toContain("'unsafe-eval'");
  expect(embed["content-security-policy"]?.split("default-src")).toHaveLength(2);
  // The test server answers with these headers too.
  const served = await fetch(`${site.origin}/`);
  expect(served.status).toBe(200);
  expect(served.headers.get("x-content-type-options")).toBe("nosniff");
  expect(served.headers.get("content-security-policy")).toContain("frame-ancestors 'none'");
});

/**
 * A console line that reports a blocked script, style, frame, connection or WASM
 * compile. This test server has no API, so a refused API request (the account check of
 * an account build) is a network error, not a policy problem, and does not count.
 */
const policyText = /Content Security Policy|Refused to|unsafe-eval|wasm-unsafe-eval/i;

/**
 * WebKit reports a refused cross-origin API answer as a page error. When an API runs at
 * PUBLIC_API_URL (the full E2E run starts one), it allows the site origin only, not this
 * test origin. WebKit cannot route the requests that pass through the service worker. A CSP
 * block has other text ("Refused to connect"), so it still counts.
 */
const corsRefusal = /\/v1\/\S* due to access control checks\.$/;

/** Record CSP violation events, policy console errors (also in workers) and page errors. */
async function watch(page: Page) {
  const problems: string[] = [];
  await page.exposeFunction("__cogoreViolation", (text: string) => problems.push(text));
  await page.addInitScript(() => {
    document.addEventListener("securitypolicyviolation", (event) => {
      (window as unknown as { __cogoreViolation: (text: string) => void }).__cogoreViolation(
        `CSP ${event.violatedDirective} blocked ${event.blockedURI || "inline"} at ${event.sourceFile}:${event.lineNumber}`,
      );
    });
  });
  page.on("console", (message) => {
    if (message.type() === "error" && policyText.test(message.text()))
      problems.push(`console: ${message.text()}`);
  });
  page.on("pageerror", (error) => {
    if (!corsRefusal.test(error.message)) problems.push(`page error: ${error.message}`);
  });
  page.on("worker", (worker) =>
    worker.on("console", (message) => {
      if (message.type() === "error" && policyText.test(message.text()))
        problems.push(`worker console: ${message.text()}`);
    }),
  );
  return problems;
}

test("pages load and the board runs with no CSP violation", async ({ page }) => {
  test.setTimeout(120_000);
  const problems = await watch(page);
  for (const route of [
    "/",
    "/map",
    "/about",
    "/privacy",
    "/terms",
    "/press",
    "/open-source",
    "/pricing",
    "/integrations",
  ]) {
    // Closing a document during a lazy import can report its rejection on the next route.
    const current = await page.context().newPage();
    const routeProblems = await watch(current);
    const response = await current.goto(site.origin + route);
    expect(response?.status(), route).toBe(200);
    expect(response?.headers()["content-security-policy"], route).toContain("script-src");
    await expect(current.locator("main")).toBeVisible();
    await current.waitForLoadState("networkidle");
    await current.close();
    expect(routeProblems, route).toEqual([]);
  }
  // The first level: the board renders, the simulator (WASM in a worker) runs and passes.
  await openFirstLevel(page, `${site.origin}/play/signal-01`);
  await solveFirstLevel(page);
  expect(problems, "/play/signal-01").toEqual([]);
  await page.goto(`${site.origin}/sandbox`);
  await expect(page.locator(".board-surface canvas")).toBeVisible({ timeout: 30_000 });
  await page.waitForLoadState("networkidle");
  expect(problems, "/sandbox").toEqual([]);
});
