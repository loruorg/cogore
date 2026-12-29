// A small static server for the smoke tests: it serves apps/web/dist like a static host
// (/map -> map.html, missing pages -> 404.html with status 404).
import { createReadStream, existsSync, statSync } from "node:fs";
import { createServer } from "node:http";
import path from "node:path";

const root = path.resolve(process.env.SMOKE_DIST ?? "apps/web/dist");
const port = Number(process.env.SMOKE_PORT ?? 4500);
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".webmanifest": "application/manifest+json",
  ".xml": "application/xml",
  ".txt": "text/plain; charset=utf-8",
};
const file = (name) => {
  const target = path.join(root, name);
  return target.startsWith(root) && existsSync(target) && statSync(target).isFile() ? target : null;
};
createServer((request, response) => {
  const pathname = decodeURIComponent(new URL(request.url ?? "/", "http://local").pathname);
  const found =
    file(pathname) ??
    file(`${pathname.replace(/\/$/, "")}.html`) ??
    file(path.join(pathname, "index.html"));
  const target = found ?? file("404.html");
  response.writeHead(found ? 200 : 404, {
    "Content-Type": types[path.extname(target ?? "")] ?? "application/octet-stream",
  });
  if (target) createReadStream(target).pipe(response);
  else response.end("Not found");
}).listen(port, "127.0.0.1");
