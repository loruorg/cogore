import { serveMcp } from "../../packages/study/src/mcp/index.ts";
import { siteLibrary } from "./library.mjs";
import { copyPath, lookup, missingPage, wantsMarkdown } from "./pages.mjs";

/**
 * Cogore site Worker. Cloudflare serves the built site as static assets.
 * - The API fills a few HTML pages (shares, embeds, daily, profiles, daily numbers), so
 *   this Worker forwards those paths and caches the star count. Every /room/{id} address
 *   serves the one room page file.
 * - A client that asks for Markdown gets the .md copy of a page. An address with no page gets
 *   the closest real pages (pages.mjs).
 * - /mcp is the MCP server for AI assistants (packages/study/src/mcp).
 * - A request of a crawler or an AI agent is counted.
 * `run_worker_first` in wrangler.jsonc sends every address here, except the files that pages load.
 *
 * With no API_ORIGIN, or "off" (a static-only release, PUBLIC_ACCOUNTS=off), every path is an asset.
 */

export const LOCALES = Object.freeze(["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"]);

/** The files that pages load. They never run the Worker. */
const FILES = [
  "/_astro/*",
  "/packs/*",
  "/history/*",
  "/icons/*",
  "/og/*",
  "/licenses/*",
  "/icon.svg",
  "/manifest.webmanifest",
  "/sw.js",
];

/** The `run_worker_first` patterns. worker.test.mjs keeps wrangler.jsonc equal to this list. */
export const workerFirstPatterns = () => ["/*", ...FILES.map((file) => `!${file}`)];

const LOCALE = `(?:/(?:${LOCALES.join("|")}))?`;
const SEGMENT = "[^/]+";
const API_PAGE = new RegExp(
  `^(?:/u/${SEGMENT}(?:/preview\\.png)?|${LOCALE}/daily(?:/${SEGMENT})?|${LOCALE}/(?:s|embed|d)/${SEGMENT})$`,
);

/** True for the exact page routes of crates/api/src/routing.rs that serve HTML or images. */
export function isApiPage(pathname) {
  return API_PAGE.test(pathname);
}

const ROOM_PAGE = /^\/room\/[A-Za-z0-9_-]{1,64}$/;

/** True for a room address. The room page (room.html) reads the id from the path. */
export function isRoomPage(pathname) {
  return ROOM_PAGE.test(pathname);
}

function unavailable() {
  return new Response("Cogore cannot load this page now. Try again in a minute.\n", {
    status: 503,
    headers: {
      "content-type": "text/plain; charset=utf-8",
      "cache-control": "no-store",
      "retry-after": "30",
      "x-content-type-options": "nosniff",
    },
  });
}

async function forward(request, url, apiOrigin, fetcher) {
  if (request.method !== "GET" && request.method !== "HEAD")
    return new Response(null, { status: 405, headers: { allow: "GET, HEAD" } });
  const target = new URL(`${url.pathname}${url.search}`, apiOrigin);
  const headers = new Headers(request.headers);
  headers.delete("host");
  headers.set("x-forwarded-host", url.host);
  headers.set("x-forwarded-proto", "https");
  try {
    // The API sets its own CSP with a nonce on these pages. Pass the response through.
    // Do not add Cache-Control no-transform: the CDN then stops compressing the page.
    return await fetcher(target, { method: request.method, headers, redirect: "manual" });
  } catch {
    return unavailable();
  }
}

const VISITS_URL = "https://api.micaforge.com/api/log/edge";
const VISITS_SITE = 58;
// Names that only programs send. "Cubot" is a phone brand, so it does not count as a bot.
const AGENT =
  /(?<!cu)bot\b|bot\/|crawl|spider|slurp|-user\/|chatgpt|openai|claude|anthropic|perplexity|facebookexternalhit|meta-external/i;

/** True for a crawler or an AI agent. A person's request never leaves this Worker. */
export function isAgent(userAgent) {
  return AGENT.test(userAgent ?? "");
}

/** The address with ids and handles removed, as in the browser statistics (Root.astro). */
export function visitPath(pathname) {
  return pathname.replace(/^((?:\/[a-z]{2})?\/(?:u|s|d|embed|room))\/.+$/, "$1/*");
}

/**
 * Reports one crawler or AI agent request to Micaforge, our own statistics service
 * (docs/privacy/analytics.md). The body is signed with the Worker secret
 * MICAFORGE_INGEST_KEY. A failure never changes the page.
 */
async function reportAgent(request, response, started, key, fetcher) {
  const url = new URL(request.url);
  const now = Date.now();
  const body = JSON.stringify({
    site_id: VISITS_SITE,
    agent_events: [
      {
        timestamp: new Date(now).toISOString(),
        user_agent: request.headers.get("user-agent"),
        method: request.method,
        hostname: url.hostname,
        pathname: visitPath(url.pathname),
        querystring: "",
        status: response.status,
        duration_ms: now - started,
        content_type: response.headers.get("content-type") ?? "",
        ip: request.headers.get("cf-connecting-ip") ?? "",
      },
    ],
    events: [],
  });
  const time = Math.floor(now / 1000);
  const encode = (text) => new TextEncoder().encode(text);
  const secret = await crypto.subtle.importKey(
    "raw",
    encode(key),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const signature = await crypto.subtle.sign("HMAC", secret, encode(`${time}.${body}`));
  const hex = [...new Uint8Array(signature)].map((x) => x.toString(16).padStart(2, "0")).join("");
  await fetcher(VISITS_URL, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-micaforge-signature": `t=${time},v1=${hex}`,
    },
    body,
  });
}

// Keep a stale copy past the refresh time so a timeout cannot erase the last count.
async function repositoryStars(request, origin, fetcher, cache) {
  if (request.method !== "GET" && request.method !== "HEAD")
    return new Response(null, { status: 405, headers: { allow: "GET, HEAD" } });

  const key = new Request(new URL("/stars.json", request.url));
  const now = Date.now();
  let stored;
  try {
    stored = await (await cache.match(key))?.json();
  } catch {
    // A cache miss and an unreadable entry both need a fresh count.
  }
  let stars = stored?.stars ?? null;
  if (!stored || now >= stored.refreshAt) {
    try {
      const response = await fetcher(new URL("/v1/github/stars", origin), {
        redirect: "error",
        signal: AbortSignal.timeout(1500),
      });
      if (response.ok) {
        const value = (await response.json())?.stars;
        if (Number.isSafeInteger(value) && value >= 0) stars = value;
      }
    } catch {
      // Keep the cached value if the API is unavailable or its reply is invalid.
    }
    const entry = Response.json(
      { stars, refreshAt: now + 3_600_000 },
      { headers: { "cache-control": "public, max-age=604800" } },
    );
    try {
      await cache.put(key, entry);
    } catch {
      // The browser can still cache this reply.
    }
  }
  const headers = { "cache-control": "public, max-age=3600", "content-type": "application/json" };
  return new Response(request.method === "HEAD" ? null : JSON.stringify({ stars }), { headers });
}

function withHeaders(response, headers) {
  const next = new Response(response.body, response);
  for (const [name, value] of Object.entries(headers)) next.headers.set(name, value);
  return next;
}

const found = (response) => response.ok || response.status === 304;

/** A file of the site, the Markdown copy of a page, or the closest pages for a wrong address. */
async function sitePage(request, url, env) {
  if (request.method !== "GET" && request.method !== "HEAD") return env.ASSETS.fetch(request);
  const markdown = (response, page) =>
    withHeaders(response, {
      "content-type": "text/markdown; charset=utf-8",
      link: `<${new URL(page, url).href}>; rel="canonical"`,
      vary: "accept",
    });
  const page = url.pathname.replace(/\/+$/, "") || "/";
  if (!page.includes(".") && wantsMarkdown(request.headers.get("accept"))) {
    const copy = await env.ASSETS.fetch(new Request(new URL(copyPath(page), url), request));
    if (found(copy)) return markdown(copy, page);
  }
  const response = await env.ASSETS.fetch(request);
  if (response.status === 404) return missingPage(request, url, response, () => lookup(env));
  // The asset layer moves /map/ and /map.html to /map with a 307. The move is permanent.
  if (response.status === 307) return new Response(null, { status: 308, headers: response.headers });
  if (found(response) && page.endsWith(".md"))
    return markdown(response, page.replace(/(?:^\/index)?\.md$/, "") || "/");
  // A page gets no `Vary: accept`: the caches of the service worker obey it and would lose the
  // offline pages. Each cache asks again for a page (max-age=0), and the copy has its own ETag.
  return response;
}

export function createHandler(fetcher = (...args) => fetch(...args), cache) {
  const pages = {
    async fetch(request, env) {
      const url = new URL(request.url);
      const trimmed = url.pathname.replace(/\/+$/, "");
      if (trimmed !== url.pathname && isRoomPage(trimmed)) {
        url.pathname = trimmed;
        return Response.redirect(url.toString(), 308);
      }
      if (trimmed === "/mcp") return serveMcp(request, siteLibrary(env));
      if (isRoomPage(url.pathname))
        return env.ASSETS.fetch(new Request(new URL("/room", url), request));
      // "off" or empty: a static-only release (release.yml passes --var API_ORIGIN:off).
      const origin =
        env.API_ORIGIN && env.API_ORIGIN !== "off" ? new URL(env.API_ORIGIN) : undefined;
      if (origin && origin.protocol !== "https:" && origin.hostname !== "localhost")
        return unavailable();
      if (origin) {
        if (url.pathname === "/stars.json")
          return repositoryStars(request, origin, fetcher, cache ?? globalThis.caches?.default);
        if (trimmed !== url.pathname && trimmed && isApiPage(trimmed)) {
          url.pathname = trimmed;
          return Response.redirect(url.toString(), 308);
        }
        if (isApiPage(url.pathname)) return forward(request, url, origin, fetcher);
      }
      return sitePage(request, url, env);
    },
  };
  return {
    async fetch(request, env, context) {
      const started = Date.now();
      const response = await pages.fetch(request, env);
      if (env.MICAFORGE_INGEST_KEY && !new URL(request.url).pathname.startsWith("/embed/labs/") && isAgent(request.headers.get("user-agent")))
        context.waitUntil(
          reportAgent(request, response, started, env.MICAFORGE_INGEST_KEY, fetcher).catch(() => {}),
        );
      return response;
    },
  };
}

export default createHandler();
