import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import path from "node:path";

// Read the exact emitted API module before a browser or local service starts.
export async function assertLocalApiBuild({ dist, manifest, api }) {
  const endpoint = new URL(api);
  assert.ok(
    endpoint.protocol === "http:" &&
      ["localhost", "127.0.0.1", "[::1]"].includes(endpoint.hostname),
    "The fixture API must use local HTTP.",
  );
  const bundle = JSON.parse(await readFile(manifest, "utf8"));
  const chunks = bundle.files.filter((file) =>
    file.source?.modules.includes("apps/web/src/lib/api.ts"),
  );
  assert.equal(chunks.length, 1, "The app must have one checked API client chunk.");
  const chunk = chunks[0];
  const file = path.resolve(dist, chunk.name);
  assert.ok(file.startsWith(path.resolve(dist) + path.sep), "The API chunk must stay in dist.");
  const bytes = await readFile(file);
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  assert.equal(sha256, chunk.sha256, "The build source record must match.");
  const code = bytes.toString("utf8");
  assert.ok(
    code.includes(api) && !code.includes("https://api.cogore.com"),
    "Build this local fixture with PUBLIC_API_URL=http://localhost:8081 and PUBLIC_AUTH_TEST_MODE=true.",
  );
  return { name: chunk.name, sha256, api };
}
