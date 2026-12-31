import assert from "node:assert/strict";
import test from "node:test";
import { copyPath } from "./pages.mjs";
import { pageIndex, searchPages, textIndex } from "./similar.mjs";
import { createHandler } from "./worker.mjs";

const page = (path, title, text = "", line = `About ${title}.`, copy = true) => ({
  path,
  title,
  line,
  copy,
  text: copy ? `# ${title}\n\n${text}\n` : "",
});
const pages = [
  page("/", "Learn to pretrain language models"),
  page("/lessons/kv-cache-memory", "KV cache memory", "## When the cache is full\n\nPreempt it."),
  page("/lessons/job-scheduling", "Job scheduling", "preemption ".repeat(3)),
  page("/lessons/near-duplicates", "Near duplicates", "## Deduplicate the text"),
  page("/lessons/tokenizer-design", "Design a tokenizer", "It names preemption once."),
  page("/lessons/mixture-of-experts", "Mixture of experts"),
  page("/labs/kv-sharing", "Grouped-query attention and KV cache"),
  page("/learn/caching", "Caching"),
  page("/pricing", "Pricing"),
  page("/sandbox", "Sandbox", "", "Build a board.", false),
];
const index = pageIndex(pages);
const texts = textIndex(pages);
const find = (query, wanted) => searchPages(index, texts, query, 5, wanted).map(({ path }) => path);

test("the search puts a title before a text and knows the forms of a word", () => {
  assert.equal(find("How large is the KV cache?")[0], "/lessons/kv-cache-memory");
  assert.deepEqual(find("KV cache", (path) => path.startsWith("/labs/")), ["/labs/kv-sharing"]);
  // The text repeats the word. One mention in a text is not enough.
  assert.deepEqual(find("preemption"), ["/lessons/job-scheduling"]);
  assert.deepEqual(find("deduplicated"), ["/lessons/near-duplicates"]);
  // Another name of the subject. A short word is never taken for a misspelled one.
  assert.deepEqual(find("MoE"), ["/lessons/mixture-of-experts"]);
  assert.deepEqual(find("jab"), []);
  assert.deepEqual(find("tokenizr"), ["/lessons/tokenizer-design"]);
  // A page with no Markdown copy cannot be read, so the search leaves it out.
  assert.deepEqual(find("sandbox"), []);
  assert.deepEqual(find("zzzz"), []);
  assert.deepEqual(find("constructor toString"), []);
});

function site(files = new Map()) {
  files.set("/page-index.json", JSON.stringify(index));
  files.set("/search-index.json", JSON.stringify(texts));
  for (const { path, copy, text } of pages) if (copy) files.set(copyPath(path), text);
  const handler = createHandler(() => assert.fail("Unexpected request to the API"));
  const env = {
    API_ORIGIN: "https://api.cogore.com",
    ASSETS: {
      fetch: async (request) => {
        const file = files.get(new URL(request.url).pathname);
        return new Response(file ?? "", { status: file === undefined ? 404 : 200 });
      },
    },
  };
  const send = (address, init) => handler.fetch(new Request(address, init), env, {});
  return {
    send,
    async call(name, args) {
      const response = await send("https://cogore.com/mcp", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 1,
          method: "tools/call",
          params: { name, arguments: args },
        }),
      });
      assert.equal(response.status, 200);
      return (await response.json()).result;
    },
  };
}

test("the MCP server at /mcp searches and reads the pages of the site", async () => {
  const { call } = site();
  const { structuredContent } = await call("search", { query: "kv cache", kind: "lesson" });
  assert.deepEqual(
    structuredContent.results.map(({ url }) => url),
    ["https://cogore.com/lessons/kv-cache-memory"],
  );
  for (const address of [
    "kv-cache-memory",
    "/lessons/kv-cache-memory",
    "lessons/kv-cache-memory.md",
    "https://cogore.com/lessons/kv-cache-memory/?x=1#quiz",
    "/fr/lessons/kv-cache-memory",
  ]) {
    const { content, isError } = await call("read_page", { page: address });
    assert.equal(isError, false, address);
    assert.match(content[0].text, /^# KV cache memory\n/, address);
  }
  for (const address of ["/", "https://cogore.com/index.md"])
    assert.match((await call("read_page", { page: address })).content[0].text, /^# Learn to pretrain/);
  assert.match((await call("read_page", { page: "/plans" })).content[0].text, /^# Pricing/);
  assert.match((await call("read_page", { page: "/sandbox" })).content[0].text, /only in a browser/);
  // Only pages of the index are read, never another file.
  for (const address of ["/page-index.json", "/../search-index.json", "https://example.com/%E0%A4%A"])
    assert.equal((await call("read_page", { page: address })).isError, true, address);
});

test("a person who opens /mcp gets the setup page", async () => {
  const { send } = site();
  for (const address of ["https://cogore.com/mcp", "https://cogore.com/mcp/"]) {
    const response = await send(address, { headers: { accept: "text/html" } });
    assert.equal(response.status, 302);
    assert.equal(
      response.headers.get("location"),
      "https://cogore.com/guides/cogore-in-your-ai-assistant",
    );
  }
});
