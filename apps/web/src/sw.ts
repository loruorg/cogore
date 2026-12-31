/// <reference lib="webworker" />
import { clientsClaim, setCacheNameDetails } from "workbox-core";
import { cleanupOutdatedCaches, precacheAndRoute } from "workbox-precaching";
import { registerRoute, setCatchHandler } from "workbox-routing";
import { CacheFirst, NetworkFirst, NetworkOnly } from "workbox-strategies";
import {
  historyRegistry,
  historyResponse,
  installHistoryMessages,
} from "./features/challenges/history/sw";
import {
  checkSavedPages,
  newestPage,
  savedPage,
  saveOpenPage,
  savePage,
} from "./features/pwa/keep";
import { flushOutbox } from "./state/outbox-upload";
import {
  isBuildAsset,
  isContentFile,
  isPathFile,
  isStudyFile,
  LEGACY_PATH_CACHE,
  LEGACY_READ_CACHE,
  OFFLINE_PAGE,
  oldEntries,
  PAGE_LIMIT,
  pageCache,
  pageKey,
  READ_PAGE_LIMIT,
  RUNTIME_CACHE,
  SHELL_PAGES,
  staleEntries,
} from "./sw-routes";

declare const self: ServiceWorkerGlobalScope & {
  __WB_MANIFEST: Array<{ url: string; revision: string | null }>;
};
/** The immutable files of this build (astro.config.mjs, apps/web/pwa-precache.mjs). */
declare const __COGORE_RUNTIME_ASSETS__: readonly string[];
setCacheNameDetails({ prefix: "cogore" });
installHistoryMessages(self);
registerRoute(
  ({ url }) =>
    url.origin === self.location.origin && url.pathname.startsWith("/history/work-queue-v1/"),
  ({ request }) => historyResponse(request, historyRegistry, self.location.origin),
);
// Keep the page URL canonical even when the origin is offline. Register this
// before precache lookup, which can otherwise serve a final-slash alias.
registerRoute(
  ({ request, url }) =>
    request.mode === "navigate" &&
    url.origin === self.location.origin &&
    /^\/[a-zA-Z0-9_-]+(?:\/[a-zA-Z0-9_-]+)*\/+$/u.test(url.pathname),
  async ({ url }) => {
    const canonical = new URL(url);
    canonical.pathname = canonical.pathname.replace(/\/+$/, "");
    return Response.redirect(canonical.href, 308);
  },
);
// The icons and the app manifest. Pages are saved with the files that they name (keep.ts).
precacheAndRoute(self.__WB_MANIFEST);
cleanupOutdatedCaches();
clientsClaim();
self.addEventListener("sync", ((event: ExtendableEvent & { tag: string }) => {
  if (event.tag === "cogore-runs")
    event.waitUntil(
      flushOutbox().then((done) => {
        if (!done) throw new Error("Runs are waiting for a connection.");
      }),
    );
}) as EventListener);

// New workers wait. A user navigation or an update button can activate them.
self.addEventListener("message", (event) => {
  if (event.data?.type === "ACTIVATE_UPDATE") void self.skipWaiting();
});

// Profile privacy is live. Remove any old profile document, API or image entry.
self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      for (const name of await caches.keys()) {
        if (!name.startsWith("cogore")) continue;
        const cache = await caches.open(name);
        for (const request of await cache.keys()) {
          const path = new URL(request.url).pathname;
          if (/^\/(?:[a-z]{2}\/)?u(?:\/|$)/.test(path) || /\/v1\/profiles\//.test(path))
            await cache.delete(request);
        }
      }
    })(),
  );
});
registerRoute(
  ({ url }) =>
    /^\/(?:[a-z]{2}\/)?u(?:\/|$)/.test(url.pathname) || /\/v1\/profiles\//.test(url.pathname),
  new NetworkOnly(),
);

// Old API caches must not retain a live Daily clock or private result.
self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const cache = await caches.open("cogore-public-api");
      for (const request of await cache.keys()) {
        if (
          /\/v1\/(?:daily(?:\/|$)|me\/daily\/|leaderboards\/)/.test(new URL(request.url).pathname)
        )
          await cache.delete(request);
      }
    })(),
  );
});

// Path packs and shared Path modules load on first play. The Path loader checks each file
// against its build digest and keeps it in its own cache (RUNTIME_CACHE.path).
registerRoute(
  ({ url }) => url.origin === self.location.origin && isPathFile(url.pathname),
  new NetworkOnly(),
);
// Content files that are not precached (other locales). Their folder names are versions.
registerRoute(
  ({ url }) => url.origin === self.location.origin && isContentFile(url.pathname),
  new CacheFirst({ cacheName: RUNTIME_CACHE.content }),
);
// New questions and lessons show on the next load. The saved copy answers with no connection.
registerRoute(
  ({ url }) => url.origin === self.location.origin && isStudyFile(url.pathname),
  new NetworkFirst({ cacheName: RUNTIME_CACHE.study, networkTimeoutSeconds: 3 }),
);
// Hashed build files that are not precached: the ext and labs WASM and other locale
// messages load on first use.
registerRoute(
  ({ url, request }) =>
    request.method === "GET" && url.origin === self.location.origin && isBuildAsset(url.pathname),
  new CacheFirst({ cacheName: RUNTIME_CACHE.assets }),
);
registerRoute(
  ({ url, request }) =>
    request.method === "GET" && /\/v1\/levels\/[^/]+\/histograms$/.test(url.pathname),
  new NetworkFirst({
    cacheName: "cogore-public-api",
    networkTimeoutSeconds: 3,
    // Histograms are optional. With no network and no saved copy, answer 504: the report
    // then hides them. A rejected answer shows as a page error in some browsers.
    plugins: [{ handlerDidError: async () => new Response(null, { status: 504 }) }],
  }),
);
registerRoute(
  ({ request, url }) =>
    request.mode === "navigate" &&
    url.origin === self.location.origin &&
    /^\/(?:en\/|fr\/|de\/|zh\/|ja\/|es\/|pt\/|ko\/|it\/|ru\/|tr\/)?daily(?:\/[1-9][0-9]{0,9})?\/?$/.test(
      url.pathname,
    ),
  new NetworkFirst({
    cacheName: "cogore-daily-pages",
    networkTimeoutSeconds: 3,
    plugins: [
      {
        async cacheDidUpdate({ cacheName }) {
          const cache = await caches.open(cacheName),
            keys = await cache.keys();
          await Promise.all(
            keys.slice(0, Math.max(0, keys.length - 8)).map((key) => cache.delete(key)),
          );
        },
      },
    ],
  }),
);
// Only immutable public Daily cards. API metadata and private results never enter this cache.
registerRoute(
  ({ request, url }) =>
    request.destination === "image" &&
    /\/daily\/[a-f0-9]{64}\/(?:preview(?:-(?:en|fr|de|zh|ja|es|pt|ko|it|ru|tr))?\.svg|og(?:-(?:en|fr|de|zh|ja|es|pt|ko|it|ru|tr))?\.png)$/.test(
      url.pathname,
    ),
  new CacheFirst({
    cacheName: "cogore-daily-images",
    plugins: [
      {
        async cacheDidUpdate({ cacheName }) {
          const cache = await caches.open(cacheName),
            keys = await cache.keys();
          await Promise.all(
            keys.slice(0, Math.max(0, keys.length - 16)).map((key) => cache.delete(key)),
          );
        },
      },
    ],
  }),
);
registerRoute(
  ({ request, url }) => request.destination === "image" && url.origin === self.location.origin,
  new NetworkFirst({ cacheName: "cogore-images", networkTimeoutSeconds: 3 }),
);
/**
 * The install saves the open page and the home page with their code, and nothing else. The
 * page fetches more later, on a line that allows it (features/pwa/background.ts).
 */
async function saveOpenPages(): Promise<void> {
  const open = new Set<string>();
  for (const client of await self.clients.matchAll({ type: "window", includeUncontrolled: true })) {
    const url = new URL(client.url);
    const path = pageKey(url.pathname);
    if (url.origin === self.location.origin && pageCache(path)) open.add(path);
  }
  // The home page can also be the open page. Save it once. Each shell page
  // reuses scripts saved by the previous one instead of racing its cache writes.
  for (const path of SHELL_PAGES) {
    open.delete(path);
    await savePage(path, { kept: true });
  }
  // A page that cannot be saved must not stop the install. Its next visit saves it.
  await Promise.allSettled([...open].map((path) => saveOpenPage(path)));
}
self.addEventListener("install", (event) => {
  event.waitUntil(
    (async () => {
      // An older worker shows saved pages before new ones. Do not wait for its tabs to close.
      if (await caches.has(LEGACY_READ_CACHE)) await self.skipWaiting();
      await saveOpenPages();
    })(),
  );
});

const limits: Readonly<Record<string, number>> = {
  [RUNTIME_CACHE.pages]: PAGE_LIMIT,
  [RUNTIME_CACHE.read]: READ_PAGE_LIMIT,
};
async function trim(name: string) {
  const limit = limits[name];
  if (!limit) return;
  const cache = await caches.open(name);
  await Promise.all(oldEntries(await cache.keys(), limit).map((key) => cache.delete(key)));
}
const isPage = (response: Response) =>
  response.ok &&
  response.type === "basic" &&
  response.headers.get("content-type")?.startsWith("text/html") === true;

/** A page with no saved copy, opened with no connection. */
const offlinePage = async () => (await savedPage(OFFLINE_PAGE)) ?? Response.error();

registerRoute(
  ({ request, url }) =>
    request.mode === "navigate" &&
    url.origin === self.location.origin &&
    pageCache(pageKey(url.pathname)) !== undefined,
  async ({ event, request, url }) => {
    const path = pageKey(url.pathname);
    const name = pageCache(path) ?? RUNTIME_CACHE.read;
    const network = fetch(request);
    // Copy the answer before the browser reads it.
    const copy = network.then((response) => (isPage(response) ? response.clone() : undefined));
    (event as ExtendableEvent).waitUntil(
      copy
        .then(async (response) => {
          // Chromium waits for the old worker's pending events before it activates an update.
          if (!response || self.registration.waiting) return;
          await saveOpenPage(path, response);
          await trim(name);
        })
        // Offline, or a file failed: the copy that is saved stays.
        .catch(() => undefined),
    );
    const saved = await savedPage(path);
    if (!saved) return network.catch(offlinePage);
    return newestPage(network, saved, request.cache !== "default");
  },
);

// Every other page of the site is live: it needs the network, or shows the offline page.
registerRoute(
  ({ request, url }) => request.mode === "navigate" && url.origin === self.location.origin,
  new NetworkOnly(),
);
setCatchHandler(async ({ request, url }) =>
  request.mode === "navigate" && url.origin === self.location.origin
    ? offlinePage()
    : Response.error(),
);

/**
 * Remove files that no build and no saved page uses, saved pages that lost their code, and
 * the per-build Path caches of old workers.
 */
async function pruneRuntimeCaches() {
  if (typeof __COGORE_RUNTIME_ASSETS__ === "undefined" || self.registration.waiting) return;
  for (const name of await caches.keys())
    if (name === LEGACY_READ_CACHE || name.startsWith(LEGACY_PATH_CACHE)) await caches.delete(name);
  // A page that an older worker saved can miss its code. The offline page is better.
  const checked = await checkSavedPages(self.registration);
  if (!checked || self.registration.waiting) return;
  const { needed, broken } = checked;
  for (const name of [RUNTIME_CACHE.read, RUNTIME_CACHE.pages]) {
    const cache = await caches.open(name);
    await Promise.all(broken.map((url) => cache.delete(url, { ignoreVary: true })));
  }
  const used = new Set([...__COGORE_RUNTIME_ASSETS__, ...needed]);
  for (const name of [RUNTIME_CACHE.assets, RUNTIME_CACHE.content, RUNTIME_CACHE.path]) {
    if (!(await caches.has(name))) continue;
    const cache = await caches.open(name);
    const keys = await cache.keys();
    const stale = new Set(
      staleEntries(
        keys.map((key) => key.url),
        used,
        self.location.origin,
      ),
    );
    // Older workers also kept Path files here. The Path loader cache holds them now.
    if (name === RUNTIME_CACHE.content)
      for (const key of keys) if (isPathFile(new URL(key.url).pathname)) stale.add(key.url);
    await Promise.all(keys.filter((key) => stale.has(key.url)).map((key) => cache.delete(key)));
  }
}
// The page asks for this after it loads. In the activate event it would hold every request.
self.addEventListener("message", (event) => {
  if (event.data?.type === "PRUNE") event.waitUntil(pruneRuntimeCaches());
});
