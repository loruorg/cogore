import { readFile, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";

import { expect, type Page } from "@playwright/test";

export async function waitForControl(page: Page) {
  await expect
    .poll(
      () =>
        page.evaluate(async () => {
          const registration = await navigator.serviceWorker.getRegistration();
          return (
            registration?.active?.state === "activated" &&
            Boolean(navigator.serviceWorker.controller)
          );
        }),
      { timeout: 30_000, message: "The active service worker must control the open page." },
    )
    .toBe(true);
}

/** The worker marks a page complete only after it saves the code and the HTML. */
export async function waitForSavedPage(page: Page) {
  await expect
    .poll(
      () =>
        page.evaluate(async () => {
          const saved = await caches.match(location.pathname, { ignoreVary: true });
          return saved?.headers.has("x-cogore-complete") ?? false;
        }),
      { timeout: 15_000 },
    )
    .toBe(true);
}

/** A separate real origin can be stopped without affecting parallel browser tests. */
export async function offlineOrigin(origin = process.env.TEST_OFFLINE_SITE_URL) {
  const requested = origin ? new URL(origin) : undefined;
  if (
    requested &&
    (requested.protocol !== "http:" ||
      !["localhost", "127.0.0.1"].includes(requested.hostname) ||
      requested.pathname !== "/" ||
      requested.search ||
      requested.hash ||
      requested.username ||
      requested.password ||
      !requested.port)
  ) {
    throw new Error("The fixed offline origin must be a local HTTP origin with an explicit port.");
  }
  const root = resolve("apps/web/dist");
  let swRevision = 0;
  const mime: Record<string, string> = {
    ".html": "text/html",
    ".js": "text/javascript",
    ".css": "text/css",
    ".wasm": "application/wasm",
    ".json": "application/json",
    ".webmanifest": "application/manifest+json",
    ".svg": "image/svg+xml",
    ".woff2": "font/woff2",
  };
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url ?? "/", "http://localhost");
      if (/^\/[a-zA-Z0-9_-]+(?:\/[a-zA-Z0-9_-]+)*\/+$/u.test(url.pathname)) {
        res.writeHead(308, { Location: url.pathname.replace(/\/+$/, "") + url.search }).end();
        return;
      }
      let file = resolve(root, `.${decodeURIComponent(url.pathname)}`);
      if (file !== root && !file.startsWith(root + sep)) {
        res.writeHead(403).end();
        return;
      }
      const exact = await stat(file).catch(() => null);
      if (!exact?.isFile()) {
        const html = `${file}.html`;
        if ((await stat(html).catch(() => null))?.isFile()) file = html;
        else file = resolve(file, "index.html");
      }
      const source = await readFile(file);
      const body =
        file === resolve(root, "sw.js")
          ? Buffer.concat([source, Buffer.from(`\n// Local test release ${swRevision}\n`)])
          : source;
      res.writeHead(200, {
        "Content-Type": mime[extname(file)] ?? "application/octet-stream",
        "Cache-Control": "no-store",
      });
      res.end(body);
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(requested ? Number(requested.port) : 0, "127.0.0.1", resolve);
  });
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("Test origin did not start");
  return {
    url: requested?.origin ?? `http://127.0.0.1:${address.port}`,
    updateServiceWorker: () => {
      swRevision++;
    },
    stop: () =>
      new Promise<void>((resolve, reject) => {
        if (!server.listening) {
          resolve();
          return;
        }
        server.close((error) => (error ? reject(error) : resolve()));
        server.closeAllConnections();
      }),
  };
}
