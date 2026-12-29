import { type HistoryEntry, HistoryError, type HistoryRegistry, type Resource } from "./types";

export const HISTORY_CACHE = "cogore-queue-history-v1";
const maxBytes = 8 * 1024 * 1024;
const digest = async (value: Uint8Array<ArrayBuffer>) =>
  [...new Uint8Array(await crypto.subtle.digest("SHA-256", value))]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("");
export function checkRegistry(registry: HistoryRegistry): void {
  if (
    registry.schema !== 1 ||
    !/^[a-f0-9]{64}$/.test(registry.version) ||
    registry.entries.length > 8
  )
    throw new HistoryError("invalid");
  const identities = new Set<string>(),
    keys = new Set<string>();
  for (const entry of registry.entries) {
    const identity = JSON.stringify([
      entry.identity.modelVersion,
      entry.identity.simVersion,
      entry.identity.contentVersion,
      entry.identity.catalogVersion,
      [...entry.identity.priceVersions].sort(),
    ]);
    if (
      identities.has(identity) ||
      keys.has(entry.key) ||
      !/^[a-f0-9]{64}$/.test(entry.key) ||
      !/^[a-f0-9]{64}$/.test(entry.runtimeId) ||
      entry.prefix !== `/history/work-queue-v1/${entry.runtimeId}/` ||
      entry.identity.modelVersion !== "work-queue/1"
    )
      throw new HistoryError("invalid");
    identities.add(identity);
    keys.add(entry.key);
    const resources = Object.entries(entry.resources);
    if (resources.length < 4 || resources.length > 32) throw new HistoryError("invalid");
    let total = 0;
    for (const [file, resource] of resources) {
      if (
        !/^[a-zA-Z0-9_./-]+$/.test(file) ||
        file.startsWith("/") ||
        file.split("/").some((x) => !x || x === "." || x === "..") ||
        !Number.isSafeInteger(resource.bytes) ||
        resource.bytes < 1 ||
        resource.bytes > 2 * 1024 * 1024 ||
        !/^[a-f0-9]{64}$/.test(resource.sha256) ||
        !["application/wasm", "application/json", "text/javascript"].includes(resource.mime)
      )
        throw new HistoryError("invalid");
      total += resource.bytes;
    }
    if (total > maxBytes || !entry.resources[entry.worker] || !entry.resources[entry.core])
      throw new HistoryError("invalid");
  }
}
export async function checkedBytes(
  response: Response,
  descriptor: Resource,
): Promise<Uint8Array<ArrayBuffer>> {
  if (
    !Number.isSafeInteger(descriptor.bytes) ||
    descriptor.bytes < 1 ||
    descriptor.bytes > 2 * 1024 * 1024
  )
    throw new HistoryError("invalid");
  if (!response.ok || response.status !== 200 || !response.body || response.redirected)
    throw new HistoryError("unavailable");
  const reader = response.body.getReader(),
    bytes = new Uint8Array(descriptor.bytes);
  let length = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      if (value.byteLength > descriptor.bytes - length) throw new HistoryError("invalid");
      bytes.set(value, length);
      length += value.byteLength;
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
  if (length !== descriptor.bytes) throw new HistoryError("invalid");
  if ((await digest(bytes)) !== descriptor.sha256) throw new HistoryError("invalid");
  return bytes;
}
const readyUrl = (entry: HistoryEntry, origin: string) =>
  new URL(`${entry.prefix}.ready`, origin).href;
const resourceUrl = (entry: HistoryEntry, file: string, origin: string) =>
  new URL(entry.prefix + file, origin).href;
async function markerReady(cache: Cache, entry: HistoryEntry, origin: string): Promise<boolean> {
  const response = await cache.match(readyUrl(entry, origin));
  if (!response) return false;
  const expected = new TextEncoder().encode(entry.runtimeId);
  try {
    await checkedBytes(response, { bytes: 64, sha256: await digest(expected), mime: "text/plain" });
    return true;
  } catch {
    await cache.delete(readyUrl(entry, origin));
    return false;
  }
}

export async function cachedBundle(entry: HistoryEntry, origin: string): Promise<boolean> {
  const cache = await caches.open(HISTORY_CACHE);
  if (!(await markerReady(cache, entry, origin))) return false;
  try {
    for (const [file, resource] of Object.entries(entry.resources)) {
      const saved = await cache.match(resourceUrl(entry, file, origin));
      if (!saved) throw new HistoryError("unavailable");
      await checkedBytes(saved, resource);
    }
    return true;
  } catch {
    await cache.delete(readyUrl(entry, origin));
    return false;
  }
}

/** Called inside the controlled service worker. Its fetch bypasses its own route. */
export async function cacheBundle(entry: HistoryEntry, origin: string): Promise<void> {
  if (await cachedBundle(entry, origin)) return;
  const signal = AbortSignal.timeout(30_000),
    resources = Object.entries(entry.resources),
    fetched = new Map<string, Uint8Array<ArrayBuffer>>();
  let cursor = 0;
  const read = async () => {
    while (cursor < resources.length) {
      const row = resources[cursor++];
      if (!row) throw new HistoryError("invalid");
      const [file, resource] = row;
      signal.throwIfAborted();
      const url = resourceUrl(entry, file, origin);
      const response = await fetch(url, {
        credentials: "omit",
        redirect: "error",
        cache: "no-store",
        signal,
      });
      fetched.set(file, await checkedBytes(response, resource));
    }
  };
  await Promise.all([read(), read()]);
  signal.throwIfAborted();
  const cache = await caches.open(HISTORY_CACHE);
  await cache.delete(readyUrl(entry, origin));
  for (const [file, bytes] of fetched) {
    signal.throwIfAborted();
    const resource = entry.resources[file];
    if (!resource) throw new HistoryError("invalid");
    await cache.put(
      resourceUrl(entry, file, origin),
      new Response(bytes, { headers: { "Content-Type": resource.mime } }),
    );
  }
  await cache.put(readyUrl(entry, origin), new Response(entry.runtimeId));
  if (!(await cachedBundle(entry, origin))) throw new HistoryError("invalid");
}

/** Module requests have no network fallback. Every byte served to the worker is checked. */
export async function historyResponse(
  request: Request,
  registry: HistoryRegistry,
  origin: string,
): Promise<Response> {
  const url = new URL(request.url);
  if (url.origin !== origin || request.method !== "GET" || url.search)
    return new Response(null, { status: 404 });
  const entry = registry.entries.find((item) => url.pathname.startsWith(item.prefix));
  const file = entry && url.pathname.slice(entry.prefix.length),
    resource = entry && file && entry.resources[file];
  if (!entry || !file || !resource) return new Response(null, { status: 404 });
  const cache = await caches.open(HISTORY_CACHE);
  try {
    if (!(await markerReady(cache, entry, origin))) throw new HistoryError("unavailable");
    const saved = await cache.match(request.url);
    if (!saved) throw new HistoryError("unavailable");
    const bytes = await checkedBytes(saved, resource);
    return new Response(bytes, {
      headers: {
        "Content-Type": resource.mime,
        "Cache-Control": "no-store",
        "X-Content-Type-Options": "nosniff",
      },
    });
  } catch {
    await cache.delete(readyUrl(entry, origin));
    return new Response(null, { status: 503 });
  }
}
