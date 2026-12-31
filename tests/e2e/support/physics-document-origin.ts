import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { promisify } from "node:util";

/** Use a separate build and origin for the real board file and storage controls. */
export async function physicsDocumentOrigin() {
  await mkdir(".local", { recursive: true });
  const directory = await mkdtemp(resolve(".local/physics-document-"));
  await promisify(execFile)(
    resolve("node_modules/.bin/vite"),
    [
      "build",
      "--bypass-lock",
      "--config",
      "tests/e2e/fixtures/physics-document/vite.config.mjs",
      "--outDir",
      directory,
    ],
    { timeout: 120_000 },
  );
  const mime: Record<string, string> = {
    ".html": "text/html",
    ".js": "text/javascript",
    ".css": "text/css",
  };
  const server = createServer(async (request, response) => {
    try {
      const url = new URL(request.url ?? "/", "http://localhost");
      const file = resolve(directory, `.${url.pathname === "/" ? "/index.html" : url.pathname}`);
      if (!file.startsWith(directory + sep)) {
        response.writeHead(403).end();
        return;
      }
      const bytes = await readFile(file);
      response.writeHead(200, {
        "Content-Type": mime[extname(file)] ?? "application/octet-stream",
      });
      response.end(bytes);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  if (!address || typeof address === "string")
    throw Error("The document test origin did not start.");
  return {
    url: `http://127.0.0.1:${address.port}`,
    directory,
    close: () =>
      new Promise<void>((resolve, reject) => {
        server.close((error) => (error ? reject(error) : resolve()));
        server.closeAllConnections();
      }),
  };
}
