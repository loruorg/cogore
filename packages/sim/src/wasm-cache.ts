/**
 * The ext and labs simulator WASM load on first use, not with the service worker
 * precache. A simulator worker that started before the service worker controlled its page
 * fetches them past the service worker, so the worker keeps them in the runtime cache
 * itself: a level played once runs offline later. The file names carry a content hash, so
 * an entry never changes. The service worker removes entries of older builds.
 */
export const LAZY_WASM_CACHE = "cogore-assets";
const LAZY_WASM = /^\/_astro\/cogore_sim_(?:ext|labs)_wasm_bg-[A-Za-z0-9_-]+\.wasm$/u;

export function cachedWasmFetch(
  network: typeof fetch,
  storage: CacheStorage,
  origin: string,
): typeof fetch {
  return async (input, init) => {
    const request = new Request(input, init);
    const url = new URL(request.url);
    if (request.method !== "GET" || url.origin !== origin || !LAZY_WASM.test(url.pathname))
      return network(input, init);
    let cache: Cache | undefined;
    try {
      cache = await storage.open(LAZY_WASM_CACHE);
      const cached = await cache.match(url.href);
      if (cached) return cached;
    } catch {
      cache = undefined;
    }
    const response = await network(input, init);
    if (cache && response.ok) await cache.put(url.href, response.clone()).catch(() => undefined);
    return response;
  };
}

/** Install once at worker start, before a lazy module can fetch its WASM. */
export function installWasmCache(scope: typeof globalThis = globalThis): void {
  if (typeof scope.caches === "undefined" || typeof scope.location === "undefined") return;
  scope.fetch = cachedWasmFetch(scope.fetch.bind(scope), scope.caches, scope.location.origin);
}
