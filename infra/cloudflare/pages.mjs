/** Markdown copies and the answers for an address with no page. worker.mjs uses them. */
import { namedPage, similarPages } from "./similar.mjs";

/** The Markdown copy of a page (apps/web/markdown-pages.mjs writes it). */
export const copyPath = (page) => (page === "/" ? "/index.md" : `${page}.md`);

/**
 * Addresses that people and AI agents try, and the page that they mean. Only an address with no
 * page of its own gets here. An address with the words of one real page needs no row
 * (similar.mjs finds it).
 */
export const ALIASES = new Map([
  ...["/docs", "/documentation", "/help", "/support"].map((from) => [from, "/guides"]),
  ["/about-us", "/about"],
  ...["/price", "/prices", "/plans", "/free", "/billing"].map((from) => [from, "/pricing"]),
  ...["/faq", "/faqs", "/questions"].map((from) => [from, "/#faq"]),
  ...["/levels", "/level", "/play", "/game", "/l"].map((from) => [from, "/map"]),
  ...["/concepts", "/concept"].map((from) => [from, "/learn"]),
  ...["/leaderboard", "/leaderboards", "/ranking"].map((from) => [from, "/ranks"]),
  ...["/login", "/signin", "/sign-in", "/signup", "/sign-up", "/register"].map((from) => [from, "/settings"]),
  ...["/privacy-policy", "/gdpr"].map((from) => [from, "/privacy"]),
  ...["/terms-of-service", "/terms-of-use", "/tos", "/legal"].map((from) => [from, "/terms"]),
  ...["/llm.txt", "/llms-full.txt", "/llms.md", "/ai.txt", "/agents.md", "/agents", "/skill.md"].map(
    (from) => [from, "/llms.txt"],
  ),
  ...["/.well-known/llms.txt", "/docs/llms.txt"].map((from) => [from, "/llms.txt"]),
  // llms.txt says which of these exist.
  ...["/api", "/docs/api", "/openapi.json", "/cli", "/sdk"].map((from) => [from, "/llms.txt"]),
  ...["/docs/mcp", "/integrations/mcp", "/mcp-server"].map((from) => [
    from,
    "/guides/cogore-in-your-ai-assistant",
  ]),
  ...["/sitemap-index.xml", "/sitemap_index.xml", "/sitemap-0.xml"].map((from) => [
    from,
    "/sitemap.xml",
  ]),
]);

/** True when the client names Markdown and does not prefer HTML, as coding agents do. */
export function wantsMarkdown(accept) {
  const quality = (name) => {
    const part = (accept ?? "")
      .toLowerCase()
      .split(",")
      .find((value) => value.split(";")[0].trim() === name);
    return part ? Number(/;\s*q=([\d.]+)/.exec(part)?.[1] ?? 1) : 0;
  };
  return quality("text/markdown") > 0 && quality("text/markdown") >= quality("text/html");
}

let index;
/** The index of the pages (page-index.json of the build), read once. A failed read is not kept. */
export function lookup(env) {
  index ??= env.ASSETS.fetch(new Request("https://cogore.com/page-index.json"))
    .then((response) => (response.ok ? response.json() : Promise.reject(new Error("no index"))))
    .catch(() => {
      index = undefined;
      return undefined;
    });
  return index;
}

const escape = (text) =>
  text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

/** Fills the hidden list of 404.html (apps/web/src/pages/404.astro). */
export const withSimilar = (html, pages) =>
  html
    .replace(/(<section[^>]*\sdata-similar)\s+hidden(?:="")?/, "$1")
    .replace(
      /(<ul[^>]*\sdata-similar-list[^>]*>)/,
      (list) =>
        list +
        pages
          .map(
            ({ path, title, line }) =>
              `<li><a href="${escape(path)}">${escape(title)}</a><p>${escape(line)}</p></li>`,
          )
          .join(""),
    );

function asMarkdown(url, pages) {
  const rows = pages.map(
    ({ path, title, line, copy }) =>
      `- [${title}](${new URL(copy ? copyPath(path) : path, url).href}): ${line}`,
  );
  return [
    "# Page not found",
    `There is no page at ${url.origin}${url.pathname} (status 404).`,
    ...(rows.length ? ["The closest pages:", rows.join("\n")] : []),
    `The main pages are in ${url.origin}/llms.txt. Add .md to the address of a page to get it as Markdown.`,
    "",
  ].join("\n\n");
}

/**
 * The answer for an address with no page: a redirect when the address names one page in other
 * words, else status 404 with the closest pages. A client that does not ask for HTML (curl, an
 * agent) gets the list as Markdown.
 *
 * @param {Response} response the 404 answer of the static files
 * @param {() => Promise<object | undefined>} readIndex
 */
export async function missingPage(request, url, response, readIndex) {
  let address;
  try {
    address = decodeURIComponent(url.pathname).replace(/\/+$/, "").toLowerCase();
  } catch {
    return response;
  }
  // Not for ever: a page with this address can come later.
  const redirect = (path) =>
    new Response(null, {
      status: 301,
      headers: {
        location: new URL(path, url).href,
        "cache-control": "public, max-age=86400",
      },
    });
  const bare = address.replace(/\.(?:html?|mdx?)$/, "");
  const alias = ALIASES.get(address) ?? ALIASES.get(bare);
  if (alias) return redirect(alias);
  // A missing file has no similar page.
  if (/\.(?!(?:html?|mdx?|txt)$)[^./]+$/.test(address)) return response;
  const pages = await readIndex();
  if (!pages) return response;
  const markdown = /\.(?:mdx?|txt)$/.test(address);
  const named = namedPage(pages, address);
  if (named) return redirect(markdown && named.copy ? copyPath(named.path) : named.path + url.search);
  const similar = similarPages(pages, address);
  const accept = request.headers.get("accept") ?? "";
  if (markdown || !accept.includes("text/html") || wantsMarkdown(accept))
    return new Response(request.method === "HEAD" ? null : asMarkdown(url, similar), {
      status: 404,
      headers: {
        "content-type": "text/markdown; charset=utf-8",
        "cache-control": "no-store",
        "x-content-type-options": "nosniff",
      },
    });
  if (!similar.length || request.method === "HEAD") return response;
  const headers = new Headers(response.headers);
  headers.delete("etag");
  headers.delete("content-length");
  return new Response(withSimilar(await response.text(), similar), { status: 404, headers });
}
