import { describe, expect, it } from "vitest";
import { drills } from "../drill/index.ts";
import { serveMcp } from "./index.ts";
import type { Library } from "./tools.ts";

const URL_OF = "https://cogore.com/mcp";
const VERSION = "2026-07-28";
const kvCache = {
  path: "/lessons/kv-cache-memory",
  title: "KV cache memory",
  line: "Size the KV cache.",
};
const library: Library = {
  search: async (query, limit, prefix) =>
    query.includes("cache") && kvCache.path.startsWith(prefix) ? [kvCache].slice(0, limit) : [],
  read: async (address) => {
    if (address.includes("kv-cache-memory"))
      return {
        path: kvCache.path,
        text: "# KV cache memory\n\nSee [attention](https://cogore.com/lessons/attention-math.md#size), [home](https://cogore.com/index.md) and `notes.md`.\n",
      };
    if (address === "/sandbox")
      return { live: { path: "/sandbox", title: "Sandbox", line: "Build a board." } };
    if (address === "broken") throw new Error("page-index.json: 500");
    return { similar: address === "kv" ? [kvCache] : [] };
  },
};

interface Reply {
  id?: unknown;
  // biome-ignore lint/suspicious/noExplicitAny: each test reads another result.
  result?: any;
  error?: { code: number; message: string; data?: Record<string, unknown> };
}
const post = (body: unknown, headers: Record<string, string> = {}) =>
  serveMcp(
    new Request(URL_OF, {
      method: "POST",
      headers: { "content-type": "application/json", ...headers },
      body: typeof body === "string" ? body : JSON.stringify(body),
    }),
    library,
  );
async function ask(method: string, params?: unknown, headers?: Record<string, string>) {
  const response = await post({ jsonrpc: "2.0", id: 1, method, params }, headers);
  return { status: response.status, body: (await response.json()) as Reply };
}
async function call(name: string, args: Record<string, unknown> = {}) {
  const { status, body } = await ask("tools/call", { name, arguments: args });
  expect(status).toBe(200);
  return body.result;
}
const data = async (name: string, args?: Record<string, unknown>) => {
  const result = await call(name, args);
  expect(result.isError, result.content[0].text).toBe(false);
  expect(JSON.parse(result.content[0].text)).toEqual(result.structuredContent);
  return result.structuredContent;
};
const refusal = async (name: string, args?: Record<string, unknown>): Promise<string> => {
  const result = await call(name, args);
  expect(result.isError).toBe(true);
  return result.content[0].text;
};
/** The headers and `_meta` of a client that sends its version with each request. */
const modern = (method: string, name?: string, version = VERSION) => ({
  headers: {
    "mcp-protocol-version": version,
    "mcp-method": method,
    ...(name ? { "mcp-name": name } : {}),
  },
  meta: {
    "io.modelcontextprotocol/protocolVersion": version,
    "io.modelcontextprotocol/clientCapabilities": {},
  },
});

describe("the MCP protocol", () => {
  it("opens with a handshake for older clients", async () => {
    const { body } = await ask("initialize", { protocolVersion: "2025-06-18" });
    expect(body.result.protocolVersion).toBe("2025-06-18");
    expect(body.result.serverInfo.name).toBe("cogore");
    expect(body.result.instructions).toContain("check_answer");
    const unknown = await ask("initialize", { protocolVersion: "1999-01-01" });
    expect(unknown.body.result.protocolVersion).toBe("2025-11-25");
    const note = await post({ jsonrpc: "2.0", method: "notifications/initialized" });
    expect([note.status, await note.text()]).toEqual([202, ""]);
    expect((await ask("ping")).body.result).toEqual({});
  });
  it("lists read-only tools with a description for each argument", async () => {
    const { tools } = (await ask("tools/list")).body.result;
    expect(tools.map(({ name }: { name: string }) => name)).toEqual([
      "search",
      "read_page",
      "get_drill",
      "check_answer",
    ]);
    for (const { title, annotations, inputSchema } of tools) {
      expect(title).toBeTruthy();
      expect(annotations.readOnlyHint).toBe(true);
      for (const field of Object.values<{ description?: string }>(inputSchema.properties))
        expect(field.description).toBeTruthy();
    }
  });
  it("serves a client that sends its version with each request", async () => {
    const list = modern("tools/list");
    const { body } = await ask("tools/list", { _meta: list.meta }, list.headers);
    expect(body.result).toMatchObject({ resultType: "complete", cacheScope: "public" });
    expect(body.result._meta["io.modelcontextprotocol/serverInfo"].name).toBe("cogore");
    const discover = modern("server/discover");
    const found = await ask("server/discover", { _meta: discover.meta }, discover.headers);
    expect(found.body.result.supportedVersions).toContain(VERSION);
    const encoded = `=?base64?${btoa("search")}?=`;
    for (const name of ["search", encoded]) {
      const { headers, meta } = modern("tools/call", name);
      const params = { name: "search", arguments: { query: "cache" }, _meta: meta };
      expect((await ask("tools/call", params, headers)).body.result.isError).toBe(false);
    }
  });
  it("refuses a request whose headers and body differ, and an unknown version", async () => {
    const other = modern("tools/call", "read_page");
    const params = { name: "search", arguments: { query: "cache" }, _meta: other.meta };
    const wrong = await ask("tools/call", params, other.headers);
    expect([wrong.status, wrong.body.error?.code]).toEqual([400, -32020]);
    const bare = await ask("tools/list", {}, { "mcp-protocol-version": VERSION });
    expect([bare.status, bare.body.error?.code]).toEqual([400, -32602]);
    const later = modern("tools/list", undefined, "2031-01-01");
    for (const headers of [later.headers, {}]) {
      const { status, body } = await ask("tools/list", { _meta: later.meta }, headers);
      expect([status, body.error?.code]).toEqual([400, -32022]);
      expect(body.error?.data?.supported).toContain(VERSION);
    }
    const missing = modern("resources/list");
    const gone = await ask("resources/list", { _meta: missing.meta }, missing.headers);
    expect([gone.status, gone.body.error?.code]).toEqual([404, -32601]);
    expect((await ask("resources/list")).status).toBe(200);
  });
  it("answers a batch and refuses what is not a message", async () => {
    const batch = await post([
      { jsonrpc: "2.0", id: 1, method: "ping" },
      { jsonrpc: "2.0", method: "notifications/initialized" },
    ]);
    expect(await batch.json()).toEqual([{ jsonrpc: "2.0", id: 1, result: {} }]);
    expect((await post([])).status).toBe(400);
    expect((await post("{")).status).toBe(400);
    expect((await post("7")).status).toBe(400);
    expect((await post(JSON.stringify("x".repeat(70_000)))).status).toBe(413);
    const { body } = await ask("tools/call", { name: "get_lesson" });
    expect(body.error?.message).toContain("search, read_page, get_drill, check_answer");
  });
  it("sends a person to the setup page and tells a program to use POST", async () => {
    const get = (accept: string, method = "GET") =>
      serveMcp(new Request(URL_OF, { method, headers: { accept } }), library);
    const page = await get("text/html,*/*");
    expect(page.status).toBe(302);
    expect(page.headers.get("location")).toMatch(/^https:\/\/cogore\.com\/guides\//);
    const stream = await get("text/event-stream");
    expect([stream.status, stream.headers.get("allow")]).toEqual([405, "POST, OPTIONS"]);
    expect((await get("*/*", "DELETE")).status).toBe(405);
    const cors = await get("*/*", "OPTIONS");
    expect([cors.status, cors.headers.get("access-control-allow-origin")]).toEqual([204, "*"]);
  });
});

describe("the tools", () => {
  it("search gives addresses for people", async () => {
    expect((await data("search", { query: "KV cache" })).results).toEqual([
      {
        title: "KV cache memory",
        kind: "lesson",
        url: "https://cogore.com/lessons/kv-cache-memory",
        summary: "Size the KV cache.",
      },
    ]);
    const none = await data("search", { query: "cache", kind: "lab" });
    expect(none.results).toEqual([]);
    expect(none.next).toContain("leave out kind");
    expect(await refusal("search", { query: "cache", kind: "video" })).toContain("lesson, lab");
    expect(await refusal("search", { query: "cache", limit: 99 })).toContain("from 1 to 20");
    expect(await refusal("search", {})).toBe("search needs query.");
    expect(await refusal("search", { query: "x", language: "fr" })).toContain(
      "It takes: query, kind, limit",
    );
  });
  it("read_page links to pages for people and names the drills of a lesson", async () => {
    const { content, isError } = await call("read_page", { page: "kv-cache-memory" });
    expect(isError).toBe(false);
    const [{ text }] = content;
    expect(text).toContain("(https://cogore.com/lessons/attention-math#size)");
    expect(text).toContain("[home](https://cogore.com/)");
    expect(text).toContain("`notes.md`");
    expect(text).toContain("- kv-cache-size: KV cache of one sequence");
    expect(await refusal("read_page", { page: "/sandbox" })).toContain(
      "Send the learner to https://cogore.com/sandbox",
    );
    expect(await refusal("read_page", { page: "kv" })).toContain(
      "- KV cache memory: https://cogore.com/lessons/kv-cache-memory",
    );
    expect(await refusal("read_page", { page: "zzz" })).toContain("Find the page with search.");
    const broken = await refusal("read_page", { page: "broken" });
    expect(broken).toContain("Try again in a minute");
    expect(broken).not.toContain("page-index");
  });
  it("get_drill draws new numbers and does not give the answer away", async () => {
    const draws = await Promise.all(
      Array.from({ length: 8 }, () => data("get_drill", { drill: "kv-cache-size" })),
    );
    expect(new Set(draws.map(({ question }) => question)).size).toBe(8);
    for (const draw of draws) {
      expect(draw.url).toBe("https://cogore.com/drills?drill=kv-cache-size");
      expect(draw.answerUnit).toBe("GB");
      expect(Object.keys(draw).join()).not.toMatch(/exact|solution/i);
    }
    for (const lesson of ["kv-cache-memory", "https://cogore.com/lessons/kv-cache-memory.md#quiz"])
      expect((await data("get_drill", { lesson })).lessons).toContain(
        "https://cogore.com/lessons/kv-cache-memory",
      );
    expect((await data("get_drill")).prompt).toBeTruthy();
    expect(await refusal("get_drill", { drill: "nope" })).toContain("kv-cache-size");
    expect(await refusal("get_drill", { lesson: "nope" })).toContain("has no drill");
  });
  it("check_answer accepts the exact answer of every drill and explains a miss", async () => {
    await Promise.all(
      drills.map(async ({ id }) => {
        const { question } = await data("get_drill", { drill: id });
        const seed = Number.parseInt(question.split(".")[1], 36);
        const { answer, unit, steps } = drills.find((drill) => drill.id === id)?.generate(seed) ?? {
          answer: Number.NaN,
          unit: "",
          steps: [],
        };
        const right = await data("check_answer", { question, answer: `${answer} ${unit}`.trim() });
        expect(right.result, id).toBe("right");
        expect(right.hint).toBeUndefined();
        expect(right.workedSolution).toEqual(steps);
        const far = await data("check_answer", { question, answer: String(answer * 20) });
        expect([far.result, far.hint], id).toEqual(["wrong", "20 times too high."]);
        const close = await data("check_answer", { question, answer: answer / 2 });
        expect([close.result, close.hint], id).toEqual(["close", "2 times too low."]);
        const sign = await data("check_answer", { question, answer: String(-answer) });
        expect(sign.hint).toBe("The sign is wrong.");
      }),
    );
  });
  it("check_answer says what it can read", async () => {
    const { question } = await data("get_drill", { drill: "kv-cache-size" });
    expect(await refusal("check_answer", { question, answer: "a lot" })).toContain("12.5 GB");
    expect(await refusal("check_answer", { question, answer: "3 days" })).toContain("in GB");
    for (const bad of ["kv-cache-size", "nope.1", "kv-cache-size.zzzzzzz", "x"])
      expect(await refusal("check_answer", { question: bad, answer: "1" })).toContain(
        "from get_drill",
      );
  });
});
