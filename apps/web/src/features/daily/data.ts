import { type Locale, localePath } from "@cogore/i18n";
import { type CorePack, CorePackSchema, type LocalePack, LocalePackSchema } from "@cogore/schema";
import { parse } from "valibot";
import { type ApiTypes, api, result } from "../../lib/api";

const cacheName = "cogore-daily-public-v1";
type StoredDay = Omit<ApiTypes["Daily"], "serverTime">;
type Saved = { day: StoredDay; locale: Locale };
export type DailyFiles = {
  day: ApiTypes["Daily"];
  core: CorePack;
  text: LocalePack;
  online: boolean;
  receivedAt: number;
};
const key = (n: number, locale: Locale) =>
  new URL(`/__daily-cache/${locale}/${n}`, location.origin).href;

export function remainingSeconds(
  closesAt: string,
  serverTime: string,
  started: number,
  now: number,
) {
  const close = Date.parse(closesAt),
    server = Date.parse(serverTime);
  if (!Number.isFinite(close) || !Number.isFinite(server)) return null;
  return Math.max(0, Math.ceil((close - server - Math.max(0, now - started)) / 1000));
}
// A received HTTP denial is authoritative. Only transport failure permits
// a saved public board; navigator.onLine can remain true for an unreachable origin.
export function permitsSavedDaily(error: unknown): boolean {
  return (
    error instanceof TypeError ||
    (error instanceof DOMException && ["TimeoutError", "NetworkError"].includes(error.name))
  );
}
async function checkedAsset(url: string | undefined, name: string, cached: boolean) {
  if (!url) throw Error("Daily locale is unavailable.");
  const target = new URL(url);
  if (
    !/^https?:$/.test(target.protocol) ||
    target.username ||
    target.password ||
    target.search ||
    target.hash ||
    !new RegExp(`/daily/[a-f0-9]{64}/${name}\\.json$`).test(target.pathname)
  )
    throw Error("Daily asset path is invalid.");
  const cache = await caches.open(cacheName);
  let response = await cache.match(url);
  if (!response && !cached) {
    response = await fetch(url, { credentials: "omit", signal: AbortSignal.timeout(15_000) });
    if (!response.ok) throw Error("Daily asset is unavailable.");
  }
  if (!response) throw Error("Daily asset is not saved.");
  const reader = response.body?.getReader();
  if (!reader) throw Error("Daily asset is empty.");
  const chunks: Uint8Array[] = [];
  let length = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      length += value.byteLength;
      if (length > 16_000_000) throw Error("Daily asset is too large.");
      chunks.push(value);
    }
  } finally {
    await reader.cancel();
  }
  const bytes = new Uint8Array(length);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }
  const digest = Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
  if (!target.pathname.includes(`/daily/${digest}/`)) throw Error("Daily asset hash differs.");
  const value: unknown = JSON.parse(new TextDecoder().decode(bytes));
  if (!cached)
    await cache.put(url, new Response(bytes, { headers: { "Content-Type": "application/json" } }));
  return value;
}
async function files(
  day: ApiTypes["Daily"],
  locale: Locale,
  online: boolean,
  receivedAt: number,
): Promise<DailyFiles> {
  const [rawCore, rawText] = await Promise.all([
    checkedAsset(day.packUrls.core, "core", !online),
    checkedAsset(day.packUrls[locale], locale, !online),
  ]);
  const core = parse(CorePackSchema, rawCore) as CorePack;
  const text = parse(LocalePackSchema, rawText) as LocalePack;
  if (
    text.locale !== locale ||
    core.contentVersion !== text.contentVersion ||
    Object.keys(core.levels).length !== 1 ||
    Object.keys(text.levels).length !== 1
  )
    throw Error("Daily files do not match.");
  const level = Object.values(core.levels)[0];
  if (
    !level ||
    !text.levels[level.spec.id] ||
    !core.prices[level.spec.priceTable] ||
    Object.keys(level.boards).length
  )
    throw Error("Daily level is invalid.");
  return { day, core, text, online, receivedAt };
}
async function trim(cache: Cache) {
  const entries = (await cache.keys()).filter((request) =>
    new URL(request.url).pathname.startsWith("/__daily-cache/"),
  );
  for (const entry of entries.slice(0, Math.max(0, entries.length - 8))) await cache.delete(entry);
  const kept = new Set<string>();
  for (const entry of entries.slice(-8)) {
    const saved = (await (await cache.match(entry))?.json()) as Saved | undefined;
    if (saved) {
      if (saved.day.packUrls.core) kept.add(saved.day.packUrls.core);
      const locale = saved.day.packUrls[saved.locale];
      if (locale) kept.add(locale);
    }
  }
  for (const request of await cache.keys())
    if (!new URL(request.url).pathname.startsWith("/__daily-cache/") && !kept.has(request.url))
      await cache.delete(request);
}
export async function loadDaily(n: number | null, locale: Locale): Promise<DailyFiles> {
  let day: ApiTypes["Daily"];
  try {
    day =
      n === null
        ? result(
            await api.GET("/v1/daily/today", {
              cache: "no-store",
              signal: AbortSignal.timeout(8_000),
            }),
          )
        : result(
            await api.GET("/v1/daily/{n}", {
              params: { path: { n } },
              cache: "no-store",
              signal: AbortSignal.timeout(8_000),
            }),
          );
  } catch (error) {
    // An HTTP denial cannot be replaced with a cached approval.
    if (!permitsSavedDaily(error)) throw error;
    const cache = await caches.open(cacheName);
    if (n === null) {
      const prefix = `/__daily-cache/${locale}/`;
      n =
        (await cache.keys())
          .map((request) => new URL(request.url).pathname)
          .filter((path) => path.startsWith(prefix))
          .map((path) => Number(path.slice(prefix.length)))
          .filter(Number.isSafeInteger)
          .sort((a, b) => b - a)[0] ?? null;
    }
    if (n === null) throw error;
    const saved = (await (await cache.match(key(n, locale)))?.json()) as Saved | undefined;
    if (!saved || saved.locale !== locale || saved.day.n !== n) throw error;
    return files({ ...saved.day, serverTime: "" }, locale, false, 0);
  }
  const receivedAt = performance.now();
  let loaded: DailyFiles;
  try {
    loaded = await files(day, locale, true, receivedAt);
  } catch (error) {
    await trim(await caches.open(cacheName));
    throw error;
  }
  const { serverTime: _time, ...publicDay } = day;
  const cache = await caches.open(cacheName);
  await cache.put(
    key(day.n, locale),
    new Response(JSON.stringify({ day: publicDay, locale }), {
      headers: { "Content-Type": "application/json" },
    }),
  );
  await trim(cache);
  // Cache the numbered public document too. replaceState alone does not fetch it,
  // so its first offline reload would otherwise have no navigation response.
  try {
    const url = localePath(`/daily/${day.n}`, locale);
    const html = await fetch(url, {
      credentials: "omit",
      cache: "no-store",
      signal: AbortSignal.timeout(5_000),
    });
    if (html.ok && html.headers.get("content-type")?.startsWith("text/html")) {
      const text = await html.text();
      if (
        text.length <= 512_000 &&
        text.includes('id="cogore-daily"') &&
        !text.includes('"serverTime"')
      ) {
        const pages = await caches.open("cogore-daily-pages");
        await pages.put(url, new Response(text, { headers: html.headers }));
        const entries = await pages.keys();
        for (const entry of entries.slice(0, Math.max(0, entries.length - 8)))
          await pages.delete(entry);
      }
    }
  } catch {
    /* A page cache failure does not change the checked run data. */
  }
  return loaded;
}
