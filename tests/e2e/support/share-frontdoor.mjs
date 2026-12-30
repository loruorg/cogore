// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This local test process has no Turbo cache.
// Local static origin with the production public-page route split.

import { readFile, stat } from "node:fs/promises";
import http from "node:http";
import path from "node:path";
import { createHandler } from "../../../infra/cloudflare/worker.mjs";

const root = path.resolve(process.env.WEB_DIST_PATH ?? "apps/web/dist");
const port = Number(process.env.TEST_SHARE_PORT ?? 4345);
const upstream = new URL(process.env.TEST_API_URL ?? "http://localhost:8081");
if (upstream.protocol !== "http:" || upstream.hostname !== "localhost")
  throw Error("Use the local test API only.");
// A fixed build/test origin can read public packs. Request Origin is never used.
const packReader = new URL(process.env.TEST_SITE_URL ?? "https://cogore.com");
if (
  process.env.TEST_SITE_URL &&
  (packReader.protocol !== "http:" ||
    !["localhost", "127.0.0.1", "[::1]"].includes(packReader.hostname) ||
    packReader.username ||
    packReader.password ||
    packReader.pathname !== "/" ||
    packReader.search ||
    packReader.hash)
)
  throw Error("Use a fixed local test site origin.");
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css",
  ".json": "application/json",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".webmanifest": "application/manifest+json",
  ".txt": "text/plain; charset=utf-8",
  ".xml": "application/xml; charset=utf-8",
};
// Use the same public response and fallback as the site, without API response headers.
let starCache;
const site = createHandler(fetch, {
  match: () => starCache?.clone(),
  put: (_key, response) => {
    starCache = response;
  },
});
const server = http
  .createServer(async (request, response) => {
    try {
      const url = new URL(request.url, `http://localhost:${port}`);
      if (/^\/[a-zA-Z0-9_-]+(?:\/[a-zA-Z0-9_-]+)*\/+$/u.test(url.pathname)) {
        response.writeHead(308, { location: url.pathname.replace(/\/+$/, "") + url.search });
        response.end();
        return;
      }
      if (url.pathname.startsWith("/__test/share-card/")) {
        const fixture = process.env.TEST_SHARE_PROOF_PATH;
        const local = path.resolve(".local");
        const name = url.pathname.slice("/__test/share-card/".length);
        if (
          !fixture ||
          !path.resolve(fixture).startsWith(local + path.sep) ||
          !/^(?:en|de|ja|zh|ko|ru)-(?:oxblood|white-mask)\.(?:svg|png)$/.test(name)
        ) {
          response.writeHead(404);
          response.end();
          return;
        }
        const data = await readFile(path.join(fixture, name));
        response.writeHead(200, {
          "content-type": types[path.extname(name)],
          "cache-control": "no-store",
        });
        response.end(data);
        return;
      }
      if (url.pathname === "/stars.json") {
        const result = await site.fetch(new Request(url, { method: request.method }), {
          API_ORIGIN: upstream.origin,
        });
        response.writeHead(result.status, Object.fromEntries(result.headers));
        response.end(Buffer.from(await result.arrayBuffer()));
        return;
      }
      if (
        /^\/u\/[^/]+(?:\/preview\.png)?\/?$/.test(url.pathname) ||
        /^\/(?:[a-z]{2}\/)?(?:s|embed|d)\/[^/]+\/?$/.test(url.pathname) ||
        /^\/(?:en\/|fr\/|de\/|zh\/|ja\/|es\/|pt\/|ko\/|it\/|ru\/|tr\/)?daily(?:\/[1-9][0-9]{0,9})?\/?$/.test(
          url.pathname,
        )
      ) {
        const upstreamRequest = http.request(
          new URL(url.pathname + url.search, upstream),
          { method: request.method, headers: { ...request.headers, host: upstream.host } },
          (returned) => {
            response.writeHead(returned.statusCode, returned.headers);
            returned.pipe(response);
          },
        );
        upstreamRequest.on("error", () => {
          response.writeHead(502);
          response.end("Local API unavailable");
        });
        request.pipe(upstreamRequest);
        return;
      }
      if (!["GET", "HEAD"].includes(request.method)) {
        response.writeHead(405);
        response.end();
        return;
      }
      // Every room address serves the one room page, as in the Caddy and Worker front doors.
      const page = /^\/room\/[A-Za-z0-9_-]{1,64}$/.test(url.pathname) ? "/room" : url.pathname;
      const decoded = decodeURIComponent(page);
      let file = path.resolve(root, `.${decoded}`);
      if (file !== root && !file.startsWith(root + path.sep)) {
        response.writeHead(404);
        response.end();
        return;
      }
      const exact = await stat(file).catch(() => null);
      if (!exact?.isFile()) {
        const html = `${file}.html`;
        if ((await stat(html).catch(() => null))?.isFile()) file = html;
        else file = path.join(file, "index.html");
      }
      const data = await readFile(file);
      const missing = ["/404", "/404.html"].includes(url.pathname);
      response.writeHead(missing ? 404 : 200, {
        "content-type": types[path.extname(file)] ?? "application/octet-stream",
        "cache-control": "no-store",
        ...(url.pathname.startsWith("/packs/") &&
        file.startsWith(path.join(root, "packs") + path.sep)
          ? {
              "access-control-allow-origin": packReader.origin,
              "access-control-allow-methods": "GET, HEAD",
            }
          : {}),
        ...(missing ? { "x-robots-tag": "noindex, follow" } : {}),
      });
      response.end(request.method === "HEAD" ? undefined : data);
    } catch {
      const page = await readFile(path.join(root, "404.html")).catch(() => null);
      response.writeHead(404, {
        "content-type": page ? "text/html; charset=utf-8" : "text/plain; charset=utf-8",
        "cache-control": "no-store",
        "x-robots-tag": "noindex, follow",
      });
      response.end(request.method === "HEAD" ? undefined : (page ?? "Not found"));
    }
  })
  .listen(port, "127.0.0.1", () =>
    console.log(
      `Local share origin is ready on ${typeof server.address() === "object" ? server.address()?.port : port}.`,
    ),
  );
