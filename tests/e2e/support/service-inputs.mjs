import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, realpath } from "node:fs/promises";
import path from "node:path";

export function localServiceSite(value = "http://localhost:4346") {
  const url = new URL(value);
  assert.ok(
    url.protocol === "http:" &&
      ["localhost", "127.0.0.1"].includes(url.hostname) &&
      Number(url.port) > 0 &&
      !url.username &&
      !url.password &&
      url.pathname === "/" &&
      !url.search &&
      !url.hash,
    "The service test site must be a local HTTP origin with an explicit port.",
  );
  return url.origin;
}

/** Reuse only a saved local host whose bytes match its build record. */
export async function fixedServiceHost(env, prefix, local = ".local") {
  const selected = env[`${prefix}_HOST_BINARY`],
    expected = env[`${prefix}_HOST_SHA256`];
  if (!selected && !expected) return null;
  assert.ok(
    selected && /^[a-f0-9]{64}$/.test(expected ?? ""),
    "A fixed service host needs its exact hash.",
  );
  const binary = await realpath(selected);
  assert.ok(
    binary.startsWith((await realpath(local)) + path.sep),
    "A fixed service host must stay in .local.",
  );
  assert.equal(
    createHash("sha256")
      .update(await readFile(binary))
      .digest("hex"),
    expected,
    "The fixed service host hash changed.",
  );
  return binary;
}
