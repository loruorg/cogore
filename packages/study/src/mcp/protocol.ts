/**
 * The Model Context Protocol over HTTP, for a server that has only tools and keeps nothing between
 * two requests. Two generations of the protocol share the address. A new client sends its version
 * in `_meta` of each request. An older one opens with `initialize`.
 */

export type Json = Record<string, unknown>;

export interface Tool {
  name: string;
  title: string;
  /** For the model: what the tool gives and when to call it. */
  description: string;
  /** The JSON Schema of each argument. */
  properties: Record<string, Json>;
  required?: readonly string[];
  /** A text goes to the model as it is, an object as JSON. */
  run(args: Json): Promise<string | Json> | string | Json;
}

export interface Server {
  info: { name: string; title: string; version: string; websiteUrl: string; icons: Json[] };
  /** What a model must know before it calls a tool. */
  instructions: string;
  tools: readonly Tool[];
  /** The page that explains the server to a person. */
  setupUrl: string;
}

/** A mistake of the caller. The text tells the model what to send in its place. */
export class ToolError extends Error {}

const STATELESS = "2026-07-28";
const HANDSHAKE = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"] as const;
const VERSIONS: readonly string[] = [STATELESS, ...HANDSHAKE];
const META = "io.modelcontextprotocol";

const MAX_BYTES = 64 * 1024;
const MAX_BATCH = 20;
const LIST_CACHE = { ttlMs: 3_600_000, cacheScope: "public" };

const PARSE_ERROR = -32700;
const INVALID_REQUEST = -32600;
const METHOD_NOT_FOUND = -32601;
const INVALID_PARAMS = -32602;
const HEADER_MISMATCH = -32020;
const UNSUPPORTED_VERSION = -32022;

const isObject = (value: unknown): value is Json =>
  typeof value === "object" && value !== null && !Array.isArray(value);

interface Problem {
  code: number;
  message: string;
  data?: Json;
}
interface Answer {
  status: number;
  body: Json;
}

const unsupported = (requested: string): Problem => ({
  code: UNSUPPORTED_VERSION,
  message: `Unsupported protocol version. Use one of: ${VERSIONS.join(", ")}.`,
  data: { supported: VERSIONS, requested },
});

/** A header that is not plain ASCII comes as `=?base64?...?=`. */
function headerText(value: string | null): string | null {
  const encoded = value?.match(/^=\?base64\?([A-Za-z0-9+/=]*)\?=$/)?.[1];
  if (encoded === undefined) return value;
  try {
    return new TextDecoder().decode(Uint8Array.from(atob(encoded), (char) => char.charCodeAt(0)));
  } catch {
    return null;
  }
}

/** What is wrong with a request that carries its version, or nothing. Its headers repeat the body. */
function statelessProblem(method: string, params: Json, headers: Headers): Problem | undefined {
  const meta = isObject(params._meta) ? params._meta : {};
  const version = meta[`${META}/protocolVersion`];
  if (typeof version !== "string")
    return {
      code: INVALID_PARAMS,
      message: `params._meta needs "${META}/protocolVersion", for example "${STATELESS}".`,
    };
  if (version !== STATELESS) return unsupported(version);
  if (!isObject(meta[`${META}/clientCapabilities`]))
    return {
      code: INVALID_PARAMS,
      message: `params._meta needs "${META}/clientCapabilities", an object that can be empty.`,
    };
  const repeated: [string, unknown][] = [
    ["MCP-Protocol-Version", version],
    ["Mcp-Method", method],
  ];
  if (method === "tools/call") repeated.push(["Mcp-Name", params.name]);
  const wrong = repeated.find(([name, value]) => headerText(headers.get(name)) !== value);
  return wrong
    ? {
        code: HEADER_MISMATCH,
        message: `The ${wrong[0]} header is missing or does not match the body.`,
      }
    : undefined;
}

const listed = ({ name, title, description, properties, required }: Tool): Json => ({
  name,
  title,
  description,
  inputSchema: {
    type: "object",
    properties,
    ...(required ? { required } : {}),
    additionalProperties: false,
  },
  annotations: { title, readOnlyHint: true, destructiveHint: false, openWorldHint: false },
});

async function call(tool: Tool, args: Json, server: Server): Promise<Json> {
  const failed = (text: string) => ({ content: [{ type: "text", text }], isError: true });
  try {
    const known = Object.keys(tool.properties);
    const unknown = Object.keys(args).filter((name) => !known.includes(name));
    if (unknown.length)
      throw new ToolError(
        `${tool.name} has no argument "${unknown.join('", "')}". It takes: ${known.join(", ")}.`,
      );
    const missing = (tool.required ?? []).filter((name) => args[name] === undefined);
    if (missing.length) throw new ToolError(`${tool.name} needs ${missing.join(" and ")}.`);
    const result = await tool.run(args);
    return typeof result === "string"
      ? { content: [{ type: "text", text: result }], isError: false }
      : {
          content: [{ type: "text", text: JSON.stringify(result) }],
          structuredContent: result,
          isError: false,
        };
  } catch (error) {
    if (error instanceof ToolError) return failed(error.message);
    console.error(`mcp ${tool.name}: ${error instanceof Error ? error.message : "failed"}`);
    return failed(
      `${server.info.title} could not read its content. Try again in a minute, or open ${server.info.websiteUrl}.`,
    );
  }
}

/** The answer to one message, or nothing for a notification. */
async function reply(
  server: Server,
  message: unknown,
  headers: Headers,
): Promise<Answer | undefined> {
  const failed = (id: unknown, { code, message: text, data }: Problem, status = 200): Answer => ({
    status,
    body: { jsonrpc: "2.0", id: id ?? null, error: { code, message: text, ...(data && { data }) } },
  });
  const malformed: Problem = {
    code: INVALID_REQUEST,
    message: "Send a JSON-RPC 2.0 object with a method, for example tools/list.",
  };
  if (!isObject(message)) return failed(null, malformed, 400);
  const { id, method } = message;
  if (id === undefined || (method === undefined && ("result" in message || "error" in message)))
    return undefined;
  if (typeof method !== "string") return failed(id, malformed, 400);

  const params = isObject(message.params) ? message.params : {};
  const spoken = headers.get("MCP-Protocol-Version");
  if (spoken && !VERSIONS.includes(spoken) && method !== "initialize")
    return failed(id, unsupported(spoken), 400);
  const stateless =
    spoken === STATELESS ||
    (isObject(params._meta) && params._meta[`${META}/protocolVersion`] !== undefined);
  if (stateless) {
    const problem = statelessProblem(method, params, headers);
    if (problem) return failed(id, problem, 400);
  }
  const done = (result: Json): Answer => ({
    status: 200,
    body: {
      jsonrpc: "2.0",
      id,
      result: stateless
        ? { ...result, resultType: "complete", _meta: { [`${META}/serverInfo`]: server.info } }
        : result,
    },
  });

  switch (method) {
    case "initialize": {
      const asked = HANDSHAKE.find((version) => version === params.protocolVersion);
      return done({
        protocolVersion: asked ?? HANDSHAKE[0],
        capabilities: { tools: {} },
        serverInfo: server.info,
        instructions: server.instructions,
      });
    }
    case "server/discover":
      return done({
        supportedVersions: VERSIONS,
        capabilities: { tools: {} },
        instructions: server.instructions,
        ...LIST_CACHE,
      });
    case "ping":
      return done({});
    case "tools/list":
      return done({ tools: server.tools.map(listed), ...(stateless ? LIST_CACHE : {}) });
    case "tools/call": {
      const tool = server.tools.find(({ name }) => name === params.name);
      if (!tool)
        return failed(id, {
          code: INVALID_PARAMS,
          message: `There is no tool "${String(params.name)}". The tools are: ${server.tools.map(({ name }) => name).join(", ")}.`,
        });
      const args = params.arguments ?? {};
      if (!isObject(args))
        return failed(id, { code: INVALID_PARAMS, message: "arguments must be an object." });
      return done(await call(tool, args, server));
    }
    default:
      // An older client takes a 404 for a server that is gone.
      return failed(
        id,
        {
          code: METHOD_NOT_FOUND,
          message: `There is no method ${method}. This server has only tools: call tools/list, then tools/call.`,
        },
        stateless ? 404 : 200,
      );
  }
}

const HEADERS = {
  "access-control-allow-origin": "*",
  "cache-control": "no-store",
  "x-content-type-options": "nosniff",
};
const json = (status: number, body: unknown, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { ...HEADERS, "content-type": "application/json", ...headers },
  });
const refuse = (status: number, code: number, message: string, headers?: Record<string, string>) =>
  json(status, { jsonrpc: "2.0", id: null, error: { code, message } }, headers);

/**
 * Answers each request to the address of the server. The content is public and there are no
 * cookies or accounts, so a page of any site may call it.
 */
export async function serve(request: Request, server: Server): Promise<Response> {
  if (request.method === "OPTIONS")
    return new Response(null, {
      status: 204,
      headers: {
        ...HEADERS,
        "access-control-allow-methods": "POST, OPTIONS",
        "access-control-allow-headers":
          "accept, authorization, content-type, last-event-id, mcp-method, mcp-name, mcp-protocol-version, mcp-session-id",
        "access-control-max-age": "86400",
      },
    });
  if (request.method !== "POST") {
    if (request.method === "GET" && request.headers.get("accept")?.includes("text/html"))
      return new Response(null, {
        status: 302,
        headers: { location: server.setupUrl, "cache-control": "no-store" },
      });
    return refuse(
      405,
      INVALID_REQUEST,
      `Send a POST with a JSON-RPC 2.0 message. Setup: ${server.setupUrl}`,
      { allow: "POST, OPTIONS" },
    );
  }
  const tooLong = () =>
    refuse(413, INVALID_REQUEST, `A message has ${MAX_BYTES / 1024} KB at most.`);
  if (Number(request.headers.get("content-length") ?? 0) > MAX_BYTES) return tooLong();
  const body = await request.text();
  if (body.length > MAX_BYTES) return tooLong();
  let message: unknown;
  try {
    message = JSON.parse(body);
  } catch {
    return refuse(
      400,
      PARSE_ERROR,
      'The body is not JSON. Send a JSON-RPC 2.0 message, for example {"jsonrpc":"2.0","id":1,"method":"tools/list"}.',
    );
  }
  const accepted = () => new Response(null, { status: 202, headers: HEADERS });
  if (!Array.isArray(message)) {
    const answer = await reply(server, message, request.headers);
    return answer ? json(answer.status, answer.body) : accepted();
  }
  if (!message.length || message.length > MAX_BATCH)
    return refuse(400, INVALID_REQUEST, `Send 1 to ${MAX_BATCH} messages in a batch.`);
  const answers = await Promise.all(message.map((one) => reply(server, one, request.headers)));
  const bodies = answers.flatMap((answer) => (answer ? [answer.body] : []));
  return bodies.length ? json(200, bodies) : accepted();
}
