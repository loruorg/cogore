import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { ALIASES, copyPath, wantsMarkdown } from "./pages.mjs";
import { namedPage, pageIndex, similarPages, wordsOf } from "./similar.mjs";
import { createHandler } from "./worker.mjs";

const page = (path, title, line = `About ${title}.`, copy = true) => ({ path, title, line, copy });
const pages = [
  page("/", "Learn to pretrain language models"),
  page("/lessons", "Lessons on training and serving"),
  page("/lessons/kv-cache-memory", "KV cache memory"),
  page("/lessons/continuous-batching", "Continuous batching"),
  page("/lessons/caching", "Prefix caching"),
  page("/learn/caching", "Caching & hit ratio"),
  page("/learn/cache-aside", "Cache-aside"),
  page("/l/signal-01", "Overloaded database"),
  page("/courses/ml-math", "ML math"),
  page("/courses/cases", "Test cases"),
  page("/sandbox", "Sandbox", "Build a board.", false),
];
const index = pageIndex(pages);
const HTML = "text/html,application/xhtml+xml,*/*;q=0.8";
const notFound = `<main><h1>No page</h1><section class="similar" data-similar hidden><h2>Pages</h2><ul data-similar-list></ul></section></main>`;

/** The static files: every page, its copy, and 404.html for the rest. */
function site({ agents = [] } = {}) {
  const files = new Map([["/page-index.json", JSON.stringify(index)]]);
  for (const { path, title, copy } of pages) {
    files.set(path, `<h1>${title}</h1>`);
    if (copy) files.set(copyPath(path), `# ${title}\n`);
  }
  files.set("/robots.txt", "User-agent: *\n");
  const handler = createHandler(async (url, init) => {
    if (String(url).includes("micaforge")) agents.push(JSON.parse(init.body).agent_events[0]);
    return new Response("api");
  });
  const env = {
    API_ORIGIN: "https://api.cogore.com",
    MICAFORGE_INGEST_KEY: "test-key",
    ASSETS: {
      fetch: async (request) => {
        const { pathname } = new URL(request.url);
        return files.has(pathname)
          ? new Response(files.get(pathname), { headers: { etag: '"1"', "x-from": "assets" } })
          : new Response(notFound, { status: 404, headers: { "content-type": "text/html" } });
      },
    },
  };
  const waits = [];
  return async (path, headers = {}, method = "GET") => {
    const response = await handler.fetch(
      new Request(`https://cogore.com${path}`, { method, headers }),
      env,
      { waitUntil: (promise) => waits.push(promise) },
    );
    await Promise.all(waits);
    return response;
  };
}

test("an address gives the words of its subject", () => {
  assert.deepEqual(wordsOf("/Lessons/GPU_Costs.html"), ["lesson", "gpu", "cost"]);
  assert.deepEqual(wordsOf("/caches/batches/queries"), wordsOf("/cache/batch/query"));
  assert.deepEqual(wordsOf("/about.html.md"), ["about"]);
  assert.deepEqual(wordsOf("/what-is/the-cache-aside.md"), wordsOf("/cache-aside"));
  assert.deepEqual(wordsOf("/loss/status-analysis"), ["loss", "status", "analysis"]);
});

test("an address with the words of one page names this page", () => {
  const named = (path) => namedPage(index, path)?.path;
  assert.equal(named("/lesson/kv-cache-memory"), "/lessons/kv-cache-memory");
  assert.equal(named("/fr/lessons/continuous-batching"), "/lessons/continuous-batching");
  assert.equal(named("/batching-continuous"), "/lessons/continuous-batching");
  assert.equal(named("/play/signal-01"), "/l/signal-01");
  assert.equal(named("/overloaded-database"), "/l/signal-01");
  // The page above, but never a list of pages.
  assert.equal(named("/lessons/kv-cache-memory/quiz.md"), "/lessons/kv-cache-memory");
  assert.equal(named("/lessons/unknown/quiz"), undefined);
  // Two pages end with this word, so neither is the one.
  assert.equal(named("/caching"), undefined);
  assert.equal(named("/lessons/unknown"), undefined);
  assert.equal(named("/constructor"), undefined);
});

test("similar pages share words with the address, also with a small mistake", () => {
  const paths = (path) => similarPages(index, path).map((found) => found.path);
  assert.equal(paths("/lessons/kv-cahe")[0], "/lessons/kv-cache-memory");
  assert.equal(paths("/caching")[0], "/learn/caching");
  assert.ok(paths("/caching").includes("/lessons/caching"));
  assert.deepEqual(paths("/wp-login"), []);
  assert.deepEqual(paths("/__proto__/constructor"), []);
  const many = pageIndex(Array.from({ length: 30 }, (_, i) => page(`/learn/queue-${i}`, `Queue ${i}`)));
  assert.equal(similarPages(many, "/queue").length, 10);
});

test("only a client that asks for Markdown gets Markdown", () => {
  for (const accept of ["text/markdown", "text/markdown, */*", "text/markdown, text/html;q=0.9"])
    assert.ok(wantsMarkdown(accept), accept);
  for (const accept of [HTML, "text/html, text/markdown;q=0.5", "*/*", "text/markdown;q=0", null])
    assert.ok(!wantsMarkdown(accept), String(accept));
});

test("a page answers with its copy when the client asks for Markdown", async () => {
  const get = site();
  const html = await get("/lessons/kv-cache-memory", { accept: HTML });
  assert.equal(await html.text(), "<h1>KV cache memory</h1>");
  // The service worker could not find a saved page with another Accept header.
  assert.equal(html.headers.get("vary"), null);
  assert.equal(html.headers.get("etag"), '"1"');
  for (const [path, headers] of [
    ["/lessons/kv-cache-memory", { accept: "text/markdown" }],
    ["/lessons/kv-cache-memory.md", {}],
  ]) {
    const copy = await get(path, headers);
    assert.equal(await copy.text(), "# KV cache memory\n");
    assert.equal(copy.headers.get("content-type"), "text/markdown; charset=utf-8");
    assert.equal(
      copy.headers.get("link"),
      '<https://cogore.com/lessons/kv-cache-memory>; rel="canonical"',
    );
  }
  assert.equal(await (await get("/", { accept: "text/markdown" })).text(), "# Learn to pretrain language models\n");
  assert.equal((await get("/index.md")).headers.get("link"), '<https://cogore.com/>; rel="canonical"');
  // A page with no copy stays HTML.
  assert.equal(await (await get("/sandbox", { accept: "text/markdown" })).text(), "<h1>Sandbox</h1>");
  assert.equal((await get("/robots.txt")).headers.get("vary"), null);
});

test("a wrong address redirects when it names one page", async () => {
  const get = site();
  const target = async (path, headers = { accept: HTML }) => {
    const response = await get(path, headers);
    assert.equal(response.status, 301, path);
    assert.equal(response.headers.get("cache-control"), "public, max-age=86400");
    return response.headers.get("location").replace("https://cogore.com", "");
  };
  assert.equal(await target("/lesson/kv-cache-memory?x=1"), "/lessons/kv-cache-memory?x=1");
  assert.equal(await target("/play/signal-01.md"), "/l/signal-01.md");
  assert.equal(await target("/lessons/kv-cache-memory.html.md"), "/lessons/kv-cache-memory.md");
  // No copy: the page itself, never an address that redirects to itself.
  assert.equal(await target("/sandbox.md"), "/sandbox");
  assert.equal(await target("/Pricing-Plans/../plans/"), "/pricing");
  assert.equal(await target("/llms-full.txt", {}), "/llms.txt");
  assert.equal(await target("/AGENTS.md", {}), "/llms.txt");
});

test("an address with no page lists the closest pages with status 404", async () => {
  const get = site();
  const html = await get("/lessons/kv-cahe", { accept: HTML });
  assert.equal(html.status, 404);
  const body = await html.text();
  assert.match(body, /<section class="similar" data-similar><h2>/);
  assert.match(body, /<li><a href="\/lessons\/kv-cache-memory">KV cache memory<\/a>/);
  const markdown = await get("/lessons/kv-cahe", { accept: "*/*" });
  assert.equal(markdown.status, 404);
  assert.equal(markdown.headers.get("content-type"), "text/markdown; charset=utf-8");
  assert.match(
    await markdown.text(),
    /- \[KV cache memory\]\(https:\/\/cogore\.com\/lessons\/kv-cache-memory\.md\): About KV cache memory\./,
  );
  // Titles are text, not HTML.
  assert.match(await (await get("/caching", { accept: HTML })).text(), /Caching &amp; hit ratio/);
  // No similar page: the list stays hidden. A missing file is only missing.
  assert.equal(await (await get("/wp-login", { accept: HTML })).text(), notFound);
  assert.equal(await (await get("/wp-login.php")).text(), notFound);
  assert.equal((await get("/%E0%A4%A", { accept: HTML })).status, 404);
  assert.equal(await (await get("/lessons/kv-cahe", {}, "HEAD")).text(), "");
});

test("every page request of an agent is counted, with its status", async () => {
  const agents = [];
  const get = site({ agents });
  await get("/lessons/kv-cache-memory.md", { "user-agent": "Claude-User/1.0" });
  await get("/lessons/unknown-thing", { "user-agent": "GPTBot/1.2" });
  await get("/lessons", { "user-agent": "Mozilla/5.0 Chrome/140.0", accept: HTML });
  assert.deepEqual(
    agents.map(({ pathname, status }) => [pathname, status]),
    [
      ["/lessons/kv-cache-memory.md", 200],
      ["/lessons/unknown-thing", 404],
    ],
  );
});

test("an alias goes to a page of the site", () => {
  const list = JSON.parse(
    readFileSync(new URL("../../apps/web/src/lib/site-pages.json", import.meta.url), "utf8"),
  );
  const known = new Set([
    ...Object.values(list).map(({ path }) => path),
    ...["/learn", "/guides", "/ranks", "/settings", "/llms.txt", "/sitemap.xml"],
  ]);
  for (const [from, to] of ALIASES) {
    const guide = new URL(`../../apps/web/src/content${to}.md`, import.meta.url);
    assert.ok(known.has(to.split("#")[0]) || existsSync(guide), `${from} to ${to}`);
    assert.ok(!known.has(from), from);
    assert.equal(from, from.toLowerCase());
  }
});

test("a moved address answers 308 with the same location", async () => {
  const moved = () => new Response(null, { status: 307, headers: { location: "/map" } });
  const handler = createHandler(async () => new Response("api"));
  const env = { API_ORIGIN: "https://api.cogore.com", ASSETS: { fetch: async () => moved() } };
  for (const path of ["/map/", "/map.html"]) {
    const response = await handler.fetch(new Request(`https://cogore.com${path}`), env, {});
    assert.equal(response.status, 308);
    assert.equal(response.headers.get("location"), "/map");
  }
});
