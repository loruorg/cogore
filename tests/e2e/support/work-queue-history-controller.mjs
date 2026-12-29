// Local fixture only. All control actions and served bytes come from fixed build inputs.
import { createHash, randomBytes, timingSafeEqual } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdir, opendir, readFile, realpath, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import path from "node:path";
import { startWorkQueueHistoryBackend, workQueueOrigin } from "./work-queue-history-backend.mjs";

const sha = (value) => createHash("sha256").update(value).digest("hex");
const sorted = (value) =>
  JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : item,
  );
const type = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".webmanifest": "application/manifest+json",
  ".txt": "text/plain; charset=utf-8",
  ".xml": "application/xml; charset=utf-8",
};
export async function snapshotHistoryShell(directory) {
  const root = await realpath(directory),
    files = new Map(),
    descriptors = {};
  let count = 0,
    totalBytes = 0;
  const visit = async (dir, depth = 0) => {
    if (depth > 24) throw Error("Shell path is too deep.");
    for await (const entry of await opendir(dir)) {
      if (++count > 20000 || entry.isSymbolicLink())
        throw Error("Shell has too many entries or a symbolic link.");
      const file = path.join(dir, entry.name);
      if (entry.isDirectory()) await visit(file, depth + 1);
      else {
        if (!entry.isFile()) throw Error("Shell has a non-file entry.");
        const size = (await stat(file)).size;
        totalBytes += size;
        // The full site with every Path pack and page image is about 0.7 GB.
        if (size > 16 * 1024 * 1024 || totalBytes > 1024 * 1024 * 1024)
          throw Error("Shell exceeds the fixture byte bound.");
        const bytes = await readFile(file);
        if (bytes.length !== size) throw Error("Shell changed during read.");
        const name = path.relative(root, file).split(path.sep).join("/");
        files.set(name, bytes);
        descriptors[name] = { bytes: size, sha256: sha(bytes) };
      }
    }
  };
  await visit(root);
  if (!files.has("sw.js") || !files.has("c/work-queue.html"))
    throw Error("Shell lacks its actual SW or challenge page.");
  return { root, files, descriptors, sha256: sha(sorted(descriptors)), totalBytes };
}
async function resolveOutput(directory) {
  try {
    return await realpath(directory);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return path.join(await resolveOutput(path.dirname(directory)), path.basename(directory));
  }
}
async function checkedFile(file, expected) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  if (hash.digest("hex") !== expected) throw Error("A pinned API input changed.");
}
// The UI message catalogs are about 200 to 300 KB each; other fixture metadata is small.
const MESSAGES_BOUND = 1024 * 1024;
async function checkedJson(file, expected, bound = 65536) {
  const size = (await stat(file)).size;
  if (size > bound) throw Error("Fixture metadata exceeds its byte bound.");
  const bytes = await readFile(file);
  if (sha(bytes) !== expected) throw Error("A pinned fixture metadata file changed.");
  return JSON.parse(bytes.toString("utf8"));
}
async function closeServer(server) {
  if (!server?.listening) return;
  await new Promise((resolve, reject) => {
    server.close((error) => (error ? reject(error) : resolve()));
    server.closeAllConnections();
  });
}
const actions = new Set([
  "reset-v1",
  "switch-v2",
  "switch-v2-without-history",
  "bump-v2-sw",
  "origin-disconnect",
  "origin-connect",
]);
/** Dependencies replace process setup only in lifecycle tests. Real product runs use the default. */
export async function startHistoryController(options, dependencies = {}) {
  const site = workQueueOrigin(options.siteUrl),
    api = workQueueOrigin(options.apiUrl),
    local = await realpath(".local");
  const output = await resolveOutput(path.resolve(options.outputDirectory));
  if (!output.startsWith(local + path.sep))
    throw Error("Controller state must stay in workspace .local.");
  await mkdir(output, { recursive: true, mode: 0o700 });
  if ((await realpath(output)) !== output) throw Error("Controller output path redirects.");
  const archive = await checkedJson(
    path.join(options.archiveDirectory, "bundle.json"),
    options.archiveDescriptorSha256,
  );
  const registry = await checkedJson(options.registryFile, options.registrySha256);
  if (
    registry.schema !== 1 ||
    registry.entries?.length !== 1 ||
    registry.entries[0].key !== archive.bundleId
  )
    throw Error("The closed archive registry does not match.");
  await checkedJson(options.v1MessagesFile, options.v1MessagesSha256, MESSAGES_BOUND);
  for (const locale of ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"])
    await checkedJson(
      path.join(options.historyMessagesDirectory, `${locale}.json`),
      options.historyMessagesSha256[locale],
      MESSAGES_BOUND,
    );
  const modes = {};
  for (const name of ["v1", "v2", "empty", "replacement"]) {
    const input = options.modes[name];
    if (!input) throw Error("Four fixed shells are required.");
    const shell = await snapshotHistoryShell(input.shell);
    if (shell.sha256 !== input.shellSha256) throw Error("A pinned shell changed.");
    const modeRegistry =
      name === "v1"
        ? { schema: 1, version: sha("[]"), entries: [] }
        : await checkedJson(input.registryFile, input.registrySha256);
    if (modeRegistry.schema !== 1 || !Array.isArray(modeRegistry.entries))
      throw Error("Invalid compiled fixture registry.");
    if (name === "empty" && modeRegistry.entries.length !== 0)
      throw Error("Empty shell contains a history registry.");
    if (["v2", "replacement"].includes(name) && sorted(modeRegistry) !== sorted(registry))
      throw Error("A V2 shell has a different history registry.");
    modes[name] = {
      ...input,
      shell,
      registry: modeRegistry,
      registrySha256: name === "v1" ? sha(sorted(modeRegistry)) : input.registrySha256,
    };
  }
  if (sha(modes.v2.shell.files.get("sw.js")) === sha(modes.replacement.shell.files.get("sw.js")))
    throw Error("Replacement SW bytes did not change.");
  for (const name of ["v2", "replacement"])
    for (const entry of registry.entries)
      for (const [file, descriptor] of Object.entries(entry.resources)) {
        const bytes = modes[name].shell.files.get(entry.prefix.slice(1) + file);
        if (!bytes || bytes.length !== descriptor.bytes || sha(bytes) !== descriptor.sha256)
          throw Error("A shell lacks exact closed history resources.");
      }
  const token = randomBytes(32).toString("base64url"),
    expectedToken = Buffer.from(`Bearer ${token}`),
    start = dependencies.startBackend ?? startWorkQueueHistoryBackend;
  let selected = "v1",
    backend,
    disconnected = true,
    stopped = false,
    generation = 0,
    sequence = Promise.resolve(),
    closing,
    queued = 0;
  const proof = {
    schema: 1,
    scope:
      "Owned local V1-to-V2 product controller. Lifecycle tests do not claim native product results.",
    inputs: {
      archiveDescriptorSha256: options.archiveDescriptorSha256,
      registrySha256: options.registrySha256,
      v1MessagesSha256: options.v1MessagesSha256,
      historyMessagesSha256: options.historyMessagesSha256,
      modes: Object.fromEntries(
        Object.entries(modes).map(([name, value]) => [
          name,
          {
            binarySha256: value.binarySha256,
            manifestSha256: value.manifestSha256,
            shellSha256: value.shellSha256,
            registrySha256: value.registrySha256,
            assets: value.shell.descriptors,
          },
        ]),
      ),
    },
    actions: [],
    batches: [],
    origin: [],
    failures: [],
  };
  const record = () =>
    writeFile(path.join(output, "controller-proof.json"), `${JSON.stringify(proof, null, 2)}\n`, {
      mode: 0o600,
    });
  const serial = (action) => {
    const result = sequence.then(action);
    sequence = result.catch(() => {});
    return result;
  };
  const immutable = async () => {
    for (const name of Object.keys(modes)) {
      if ((await snapshotHistoryShell(modes[name].shell.root)).sha256 !== modes[name].shellSha256)
        throw Error("A fixed shell changed.");
      if (name !== "v1") await checkedJson(modes[name].registryFile, modes[name].registrySha256);
    }
    await checkedJson(options.registryFile, options.registrySha256);
    await checkedJson(
      path.join(options.archiveDirectory, "bundle.json"),
      options.archiveDescriptorSha256,
    );
    await checkedJson(options.v1MessagesFile, options.v1MessagesSha256, MESSAGES_BOUND);
    for (const [locale, hash] of Object.entries(options.historyMessagesSha256))
      await checkedJson(
        path.join(options.historyMessagesDirectory, `${locale}.json`),
        hash,
        MESSAGES_BOUND,
      );
    for (const name of ["v1", "v2"]) {
      await checkedFile(modes[name].binary, modes[name].binarySha256);
      await checkedFile(modes[name].manifest, modes[name].manifestSha256);
    }
  };
  await immutable();
  async function closeBackend() {
    if (!backend) return;
    const owned = backend;
    backend = undefined;
    const state = await owned.close();
    proof.batches.push(state);
    if (state.failures?.length || !state.databaseAbsent || !state.redisEmpty)
      throw Error("Private backend cleanup was incomplete.");
  }
  const staticServer = createServer((request, response) => {
    const event = { path: "", mode: selected, disconnected, bytes: 0 };
    if (proof.origin.length >= 50000) {
      request.socket.destroy();
      return;
    }
    try {
      const url = new URL(request.url, site);
      event.path = url.pathname;
      proof.origin.push(event);
      if (disconnected || stopped) {
        request.socket.destroy();
        return;
      }
      if (!["GET", "HEAD"].includes(request.method)) {
        response.writeHead(405).end();
        return;
      }
      const decoded = decodeURIComponent(url.pathname);
      if (
        decoded.includes("\\") ||
        decoded.includes("\0") ||
        decoded.split("/").some((value) => value === "..")
      ) {
        response.writeHead(404).end();
        return;
      }
      if (/^\/[A-Za-z0-9_-]+(?:\/[A-Za-z0-9_-]+)*\/+$/u.test(decoded)) {
        response.writeHead(308, { location: decoded.replace(/\/+$/, "") + url.search }).end();
        return;
      }
      const key = decoded.replace(/^\//, ""),
        files = modes[selected].shell.files;
      const file = [key, `${key}.html`, `${key.replace(/\/$/, "")}/index.html`, "index.html"].find(
        (candidate, index) => files.has(candidate) && (index !== 3 || decoded === "/"),
      );
      const data = file && files.get(file);
      if (!data) {
        response.writeHead(404).end();
        return;
      }
      response.writeHead(200, {
        "Content-Type": type[path.extname(file)] ?? "application/octet-stream",
        "Cache-Control": "no-store",
        "Service-Worker-Allowed": "/",
      });
      event.bytes = request.method === "HEAD" ? 0 : data.length;
      response.end(request.method === "HEAD" ? undefined : data);
    } catch {
      if (!response.headersSent) response.writeHead(400);
      response.end();
    }
  });
  async function action(name) {
    if (stopped) throw Error("Controller is stopped.");
    if (!actions.has(name)) throw Error("Unknown controller action.");
    if (name === "origin-disconnect") {
      disconnected = true;
      staticServer.closeAllConnections();
    } else if (name === "origin-connect") {
      if (!backend) throw Error("There is no ready backend.");
      disconnected = false;
    } else {
      await immutable();
      if (name === "reset-v1") {
        disconnected = true;
        staticServer.closeAllConnections();
        await closeBackend();
        selected = "v1";
        backend = await start({
          ...options,
          siteUrl: site,
          apiUrl: api,
          outputDirectory: path.join(output, `batch-${generation + 1}`),
          modes: { v1: options.modes.v1, v2: options.modes.v2 },
        });
      } else {
        if (!backend) throw Error("Reset the owned V1 batch first.");
        if (selected === "v1") await backend.switch();
        selected =
          name === "switch-v2-without-history"
            ? "empty"
            : name === "bump-v2-sw"
              ? "replacement"
              : "v2";
      }
      disconnected = false;
    }
    if (backend?.state.state !== "ready") throw Error("The owned API is not ready.");
    generation++;
    const binary = selected === "v1" ? options.modes.v1 : options.modes.v2;
    const result = {
      action: name,
      ready: true,
      state: disconnected ? "origin-disconnected" : "running",
      modelVersion: selected === "v1" ? "work-queue/1" : "work-queue/2",
      generation,
      registryVersion: modes[selected].registry.version,
      proof: {
        binarySha256: binary.binarySha256,
        packSha256: binary.manifestSha256,
        shellSha256: modes[selected].shellSha256,
        archiveDescriptorSha256: options.archiveDescriptorSha256,
        registrySha256: modes[selected].registrySha256,
      },
    };
    proof.actions.push(result);
    await record();
    return result;
  }
  const controlServer = createServer(async (request, response) => {
    const given = Buffer.from(request.headers.authorization ?? "");
    if (
      request.method !== "POST" ||
      request.url !== "/__history/control" ||
      given.length !== expectedToken.length ||
      !timingSafeEqual(given, expectedToken)
    ) {
      response.writeHead(403).end();
      return;
    }
    if (queued >= 4) {
      response.writeHead(429).end();
      return;
    }
    queued++;
    try {
      let input;
      try {
        let length = 0;
        const buffer = Buffer.alloc(512);
        for await (const chunk of request) {
          if (length + chunk.length > buffer.length) throw Error("Control body is too large.");
          buffer.set(chunk, length);
          length += chunk.length;
        }
        input = JSON.parse(buffer.subarray(0, length).toString("utf8"));
        if (!input || Object.keys(input).join(",") !== "action" || !actions.has(input.action))
          throw Error("Invalid control action.");
      } catch {
        response
          .writeHead(400, { "Content-Type": "application/json" })
          .end(JSON.stringify({ ready: false, state: "unchanged" }));
        return;
      }
      const result = await serial(() => action(input.action));
      response
        .writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" })
        .end(JSON.stringify(result));
    } catch (error) {
      proof.failures.push({ step: "control", message: error.message });
      stopped = true;
      disconnected = true;
      staticServer.closeAllConnections();
      try {
        await serial(closeBackend);
      } catch (cleanup) {
        proof.failures.push({ step: "cleanup", message: cleanup.message });
      }
      try {
        await record();
      } catch (writeError) {
        proof.failures.push({ step: "record", message: writeError.message });
      }
      response
        .writeHead(500, { "Content-Type": "application/json" })
        .end(JSON.stringify({ ready: false, state: "stopped" }));
    } finally {
      queued--;
    }
  });
  try {
    await new Promise((resolve, reject) => {
      staticServer.once("error", reject);
      staticServer.listen(Number(new URL(site).port), "127.0.0.1", resolve);
    });
    await new Promise((resolve, reject) => {
      controlServer.once("error", reject);
      controlServer.listen(0, "127.0.0.1", resolve);
    });
  } catch (error) {
    await closeServer(staticServer);
    await closeServer(controlServer);
    throw error;
  }
  const controlUrl = `http://127.0.0.1:${controlServer.address().port}/__history/control`;
  const metadata = {
    schema: 1,
    site,
    api,
    controlUrl,
    archiveDirectory: options.archiveDirectory,
    archiveDescriptorSha256: options.archiveDescriptorSha256,
    registryFile: options.registryFile,
    registrySha256: options.registrySha256,
    v1MessagesFile: options.v1MessagesFile,
    v1MessagesSha256: options.v1MessagesSha256,
    historyMessagesDirectory: options.historyMessagesDirectory,
    historyMessagesSha256: options.historyMessagesSha256,
  };
  const metadataFile = path.join(output, "metadata.json");
  try {
    await writeFile(metadataFile, `${JSON.stringify(metadata, null, 2)}\n`, { mode: 0o600 });
  } catch (error) {
    await Promise.allSettled([closeServer(staticServer), closeServer(controlServer)]);
    throw error;
  }
  function close() {
    closing ??= (async () => {
      stopped = true;
      disconnected = true;
      const failures = [];
      try {
        await closeServer(controlServer);
      } catch (e) {
        failures.push(e.message);
      }
      try {
        await sequence;
        await closeBackend();
      } catch (e) {
        failures.push(e.message);
      }
      try {
        await closeServer(staticServer);
      } catch (e) {
        failures.push(e.message);
      }
      proof.closed = true;
      proof.failures.push(...failures.map((message) => ({ step: "close", message })));
      await record();
      return {
        closed: true,
        failures: [...proof.failures],
        proofFile: path.join(output, "controller-proof.json"),
      };
    })();
    return closing;
  }
  return { metadataFile, controlUrl, token, metadata, proof, verify: immutable, close };
}
