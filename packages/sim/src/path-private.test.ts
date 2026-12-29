import { createHash } from "node:crypto";
import { describe, expect, it, vi } from "vitest";
import {
  browserPathAssetStore,
  cachedPathAssetStore,
  createPathPackLoader,
  PATH_ASSET_CACHE,
} from "./path-assets";
import { createPrivatePathClient } from "./path-client";
import type {
  PathBuild,
  PathModuleAssets,
  PathNativeHost,
  PathPrivateWorker,
} from "./path-private-types";
import { createPrivatePathWorker } from "./path-worker";

function present<T>(value: T | undefined): T {
  if (value === undefined) throw new Error("The test value is missing.");
  return value;
}
const bytes = (value: string) => new TextEncoder().encode(value);
const encode = (value: unknown) => bytes(JSON.stringify(value));
const hash = (value: Uint8Array) => createHash("sha256").update(value).digest("hex");
const host = (): PathNativeHost & { run_for_grade(level: string, request: string): string } => ({
  select_level: vi.fn(),
  open: vi.fn(() => '{"session":"p1_1"}'),
  grade: vi.fn(() => '{"schema":1,"report":{"pass":true}}'),
  run: vi.fn(() => '{"kind":"path"}'),
  run_for_grade: vi.fn(() => '{"kind":"path"}'),
  command: vi.fn((raw) => raw),
  free: vi.fn(),
});
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((ok, no) => {
    resolve = ok;
    reject = no;
  });
  return { promise, resolve, reject };
}
function fixture() {
  const files = new Map<string, Uint8Array>([
    [
      "core.json",
      bytes(
        '{"original":"source","altitudeMm":1000000000000.00001,"source":{"schema":1,"schema":1}}',
      ),
    ],
    ["physics.json", encode({})],
    ["parts.json", encode({})],
    ["map.json", encode({})],
    ["policies.json", encode({})],
    ["modules/core.js", bytes("export const file=new URL('core.wasm',import.meta.url)")],
    ["modules/core.wasm", new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0])],
    ["modules/labs.js", bytes("export const file=new URL('labs.wasm',import.meta.url)")],
    ["modules/labs.wasm", new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0])],
  ]);
  const asset = (path: string) => ({
    path,
    bytes: present(files.get(path)).length,
    sha256: hash(present(files.get(path))),
  });
  const modules: PathModuleAssets = {
    coreJs: asset("modules/core.js"),
    coreWasm: asset("modules/core.wasm"),
    labsJs: asset("modules/labs.js"),
    labsWasm: asset("modules/labs.wasm"),
  };
  const resource = {
    schema: 1,
    capability: "path-v1",
    contentVersion: "test.1",
    simVersion: "1.1.0",
    core: asset("core.json"),
    catalogVersion: "parts.1",
    physics: asset("physics.json"),
    partsExtension: asset("parts.json"),
    partMap: asset("map.json"),
    boardPolicies: asset("policies.json"),
    modules,
  };
  let captured:
    | {
        authority: string;
        manifest: Uint8Array;
        index: string;
        payload: Uint8Array;
        generation: number;
      }
    | undefined;
  const native = host(),
    version = vi.fn(() => "1.1.0");
  const core = {
    default: vi.fn(async () => ({ memory: new WebAssembly.Memory({ initial: 1 }) })),
    sim_version: version,
  };
  const labs = {
    ...core,
    default: vi.fn(async () => ({ memory: new WebAssembly.Memory({ initial: 1 }) })),
    WasmPathHost: function WasmPathHost(
      authority: string,
      manifest: Uint8Array,
      index: string,
      payload: Uint8Array,
      generation: number,
    ) {
      captured = { authority, manifest, index, payload, generation };
      return native;
    } as unknown as new (
      authority: string,
      manifest: Uint8Array,
      index: string,
      payload: Uint8Array,
      generation: number,
    ) => ReturnType<typeof host>,
  };
  const build: PathBuild = {
    baseUrl: "https://local.invalid/packs/",
    manifest: asset("core.json"),
    modules,
    coreImport: vi.fn(async () => core),
    labsImport: vi.fn(async () => labs),
  };
  function rebind() {
    files.set("path.json", encode(resource));
    files.set(
      "manifest.json",
      encode({
        schema: 1,
        contentVersion: "test.1",
        simVersion: "1.1.0",
        core: asset("core.json"),
        locales: {},
        path: asset("path.json"),
      }),
    );
    build.manifest = asset("manifest.json");
  }
  rebind();
  const read = vi.fn(async (url: string) => {
    const path = new URL(url).pathname.slice("/packs/".length);
    const value = files.get(path);
    if (!value) throw new Error("Missing asset.");
    return value.slice();
  });
  return {
    files,
    asset,
    resource,
    build,
    native,
    core,
    labs,
    read,
    rebind,
    captured: () => captured,
  };
}

describe("private Path resource loader", () => {
  it("keeps original core bytes and supplies only the build module authority", async () => {
    const f = fixture();
    const get = createPathPackLoader(f.build, { read: f.read });
    const approved = structuredClone(f.build.modules);
    f.build.modules.labsWasm.sha256 = "f".repeat(64);
    expect(typeof (await get(7, new AbortController().signal)).run).toBe("function");
    const captured = present(f.captured());
    expect(JSON.parse(captured.authority).modules).toEqual(approved);
    expect(captured.generation).toBe(7);
    const index = JSON.parse(captured.index) as {
      assets: { path: string; start: number; bytes: number }[];
    };
    const core = present(index.assets.find((row) => row.path === "core.json"));
    expect(captured.payload.slice(core.start, core.start + core.bytes)).toEqual(
      f.files.get("core.json"),
    );
    expect(f.labs.default).toHaveBeenCalledWith({
      module_or_path: f.files.get("modules/labs.wasm"),
    });
  });
  it("rejects each changed asset before a native host or module import", async () => {
    for (const name of [
      "manifest.json",
      "path.json",
      "core.json",
      "physics.json",
      "parts.json",
      "map.json",
      "policies.json",
      "modules/core.js",
      "modules/core.wasm",
      "modules/labs.js",
      "modules/labs.wasm",
    ]) {
      const f = fixture();
      const changed = present(f.files.get(name));
      changed[0] = (changed[0] ?? 0) ^ 1;
      await expect(
        createPathPackLoader(f.build, { read: f.read })(1, new AbortController().signal),
      ).rejects.toThrow("identity");
      expect(f.build.coreImport).not.toHaveBeenCalled();
      expect(f.captured()).toBeUndefined();
    }
  });
  it("rejects replacement modules, duplicate resource fields and escaping paths", async () => {
    for (const mutate of [
      (f: ReturnType<typeof fixture>) => {
        f.resource.modules = {
          ...f.resource.modules,
          labsJs: { ...f.resource.modules.labsJs, sha256: "0".repeat(64) },
        };
        f.rebind();
      },
      (f: ReturnType<typeof fixture>) => {
        f.resource.physics = { ...f.resource.physics, path: "../physics.json" };
        f.rebind();
      },
      (f: ReturnType<typeof fixture>) => {
        f.rebind();
        const text = new TextDecoder().decode(f.files.get("path.json"));
        f.files.set("path.json", bytes(text.replace("{", '{"schema":1,')));
        const m = JSON.parse(new TextDecoder().decode(f.files.get("manifest.json")));
        m.path = f.asset("path.json");
        f.files.set("manifest.json", encode(m));
        f.build.manifest = f.asset("manifest.json");
      },
    ]) {
      const f = fixture();
      mutate(f);
      await expect(
        createPathPackLoader(f.build, { read: f.read })(1, new AbortController().signal),
      ).rejects.toThrow();
      expect(f.captured()).toBeUndefined();
    }
  });
  it("rejects a stale module version and a later valid load can retry", async () => {
    const f = fixture();
    const get = createPathPackLoader(f.build, { read: f.read });
    f.core.sim_version.mockReturnValueOnce("old");
    await expect(get(1, new AbortController().signal)).rejects.toThrow("version");
    expect(typeof (await get(2, new AbortController().signal)).run).toBe("function");
  });
  it("stops after an asynchronous read when its generation closes", async () => {
    const f = fixture(),
      controller = new AbortController(),
      waiting = deferred<Uint8Array>();
    const read = vi.fn(() => waiting.promise);
    const pending = createPathPackLoader(f.build, { read })(1, controller.signal);
    controller.abort();
    waiting.resolve(present(f.files.get("manifest.json")));
    await expect(pending).rejects.toThrow("replaced");
    expect(read).toHaveBeenCalledTimes(1);
    expect(f.captured()).toBeUndefined();
  });
  it("cancels a streaming asset as soon as its byte limit is exceeded", async () => {
    const cancel = vi.fn();
    const body = new ReadableStream<Uint8Array>({
      start(c) {
        c.enqueue(bytes("123"));
        c.enqueue(bytes("456"));
      },
      cancel,
    });
    const fetcher = vi.fn(async () => new Response(body));
    await expect(
      browserPathAssetStore(fetcher as typeof fetch).read(
        "https://local.invalid/x",
        4,
        new AbortController().signal,
      ),
    ).rejects.toThrow("byte limit");
    expect(cancel).toHaveBeenCalledOnce();
    expect(fetcher).toHaveBeenCalledWith(
      "https://local.invalid/x",
      expect.objectContaining({ redirect: "error", credentials: "same-origin" }),
    );
  });
});

describe("private Path worker and client", () => {
  it("replaces a pending load, frees its late host and rejects its queued command", async () => {
    const a = deferred<PathNativeHost>(),
      b = deferred<PathNativeHost>();
    let count = 0;
    const api = createPrivatePathWorker(() => (++count === 1 ? a.promise : b.promise));
    const first = api.load("first");
    const command = api.open('{"board":{}}', "main");
    const second = api.load("second");
    const stale = host(),
      current = host();
    a.resolve(stale);
    b.resolve(current);
    await expect(first).rejects.toThrow("generation");
    await expect(command).rejects.toThrow("generation");
    await second;
    expect(stale.free).toHaveBeenCalledOnce();
    expect(current.select_level).toHaveBeenCalledWith("second");
    expect(current.open).not.toHaveBeenCalled();
    await api.open('{"board":{}}', "main");
    expect(current.open).toHaveBeenCalledWith("second", '{"board":{}}', "main");
    api.dispose();
    await vi.waitFor(() => expect(current.free).toHaveBeenCalledOnce());
  });
  it("frees a host only after its last call ends, also when that call leads to a dispose", async () => {
    const native = host();
    let inCall = false,
      freedInCall = false;
    const api = createPrivatePathWorker(async () => native);
    vi.mocked(native.free).mockImplementation(() => {
      if (inCall) freedInCall = true;
    });
    vi.mocked(native.grade).mockImplementation(() => {
      inCall = true;
      // A dispose that starts inside the native call (a page leaves during a grade).
      api.dispose();
      inCall = false;
      return '{"schema":1,"report":{"pass":true}}';
    });
    await api.load("level");
    // The disposed worker publishes no result of that call.
    await expect(api.grade("{}", "null")).rejects.toThrow("closed");
    await vi.waitFor(() => expect(native.free).toHaveBeenCalledOnce());
    expect(freedInCall).toBe(false);
  });
  it("frees the old host after its queued calls when a new level loads", async () => {
    const first = host(),
      second = host();
    const order: string[] = [];
    vi.mocked(first.run).mockImplementation(() => {
      order.push("run");
      return '{"kind":"path"}';
    });
    vi.mocked(first.free).mockImplementation(() => {
      order.push("free");
    });
    let count = 0;
    const api = createPrivatePathWorker(async () => (++count === 1 ? first : second));
    await api.load("first");
    const run = api.run("{}", "summary");
    const next = api.load("second");
    await expect(run).rejects.toThrow("generation");
    await next;
    await vi.waitFor(() => expect(first.free).toHaveBeenCalledOnce());
    // The queued run was refused by its closed generation; the free came after it.
    expect(order).toEqual(["free"]);
    expect(second.select_level).toHaveBeenCalledWith("second");
    api.dispose();
    await vi.waitFor(() => expect(second.free).toHaveBeenCalledOnce());
  });
  it("serializes commands, preserves raw player tokens and recovers after a native error", async () => {
    const native = host(),
      api = createPrivatePathWorker(async () => native);
    await api.load("level");
    const original =
      '{ "board": {"parts":[]}, "selection":{"controls":[]},"seed":"18446744073709551615" }';
    await api.open(original, "main");
    expect(native.open).toHaveBeenLastCalledWith("level", original, "main");
    vi.mocked(native.command).mockImplementationOnce(() => {
      throw new Error("typed native error");
    });
    const first = api.command('{"kind":"step","session":"p1_1","maxEvents":1}');
    const second = api.command('{"kind":"scrub","session":"p1_1","cursor":0}');
    await expect(first).rejects.toThrow("native error");
    await expect(second).resolves.toContain("scrub");
    expect(native.command).toHaveBeenCalledTimes(2);
    api.dispose();
  });
  it("rejects command authority injection, repeated keys and rounded step counts before native calls", async () => {
    const native = host(),
      api = createPrivatePathWorker(async () => native);
    await api.load("level");
    for (const raw of [
      '{"kind":"open","session":"p1_1","input":{"source":{}}}',
      '{"kind":"step","session":"p1_1","maxEvents":1,"manifest":{}}',
      '{"kind":"step","session":"p1_1","maxEvents":1,"maxEvents":2}',
      '{"kind":"step","session":"p1_1","maxEvents":1.000000000000001}',
      '{"kind":"scrub","session":"p1_1","cursor":-0}',
      '{"kind":"restore","session":"p1_1","state":{}}',
    ])
      await expect(api.command(raw)).rejects.toThrow();
    expect(native.command).not.toHaveBeenCalled();
    api.dispose();
  });
  it("clears a failed level load and accepts a later valid load", async () => {
    const invalid = host();
    vi.mocked(invalid.select_level).mockImplementation(() => {
      throw new Error("Unknown Path level.");
    });
    const valid = host(),
      load = vi.fn().mockResolvedValueOnce(invalid).mockResolvedValueOnce(valid);
    const api = createPrivatePathWorker(load);
    await expect(api.load("missing")).rejects.toThrow("Unknown");
    expect(invalid.free).toHaveBeenCalledOnce();
    await expect(api.open("{}", "main")).rejects.toThrow("Load");
    await api.load("known");
    await api.run("{}", "summary");
    expect(valid.run).toHaveBeenCalledWith("known", "{}", "summary");
    api.dispose();
  });
  it("rejects pending client calls on disposal and makes no later remote call", async () => {
    const waiting = deferred<void>();
    const api: PathPrivateWorker = {
      checkBoard: vi.fn(async () => "{}"),
      load: vi.fn(() => waiting.promise),
      open: vi.fn(async () => "{}"),
      run: vi.fn(async () => "{}"),
      grade: vi.fn(async () => "{}"),
      command: vi.fn(async () => "{}"),
      dispose: vi.fn(),
    };
    const terminate = vi.fn(),
      client = createPrivatePathClient({ api, terminate });
    const pending = client.load("level");
    await Promise.resolve();
    client.dispose();
    await expect(pending).rejects.toThrow("disposed");
    waiting.resolve();
    await expect(client.run("{}", "full")).rejects.toThrow("disposed");
    expect(api.run).not.toHaveBeenCalled();
    expect(terminate).toHaveBeenCalledOnce();
    client.dispose();
    expect(terminate).toHaveBeenCalledOnce();
  });
});

function memoryCache() {
  const entries = new Map<string, Response>(),
    names: string[] = [];
  const cache = {
    match: vi.fn(async (url: string) => entries.get(url)?.clone()),
    put: vi.fn(async (url: string, response: Response) => {
      entries.set(url, response.clone());
    }),
    delete: vi.fn(async (url: string) => entries.delete(url)),
  };
  return {
    entries,
    names,
    cache,
    storage: {
      open: vi.fn(async (name: string) => {
        names.push(name);
        return cache;
      }),
    } as unknown as CacheStorage,
  };
}
it("uses only checked exact-version cached assets offline and removes corrupt cached bytes", async () => {
  const f = fixture(),
    memory = memoryCache();
  let online = true;
  const network = vi.fn(async (input: RequestInfo | URL) => {
    if (!online) throw new Error("Offline");
    return new Response(await f.read(String(input)));
  });
  const store = cachedPathAssetStore(network as typeof fetch, memory.storage);
  const get = createPathPackLoader(f.build, store);
  await get(1, new AbortController().signal);
  const reads = network.mock.calls.length;
  online = false;
  await get(2, new AbortController().signal);
  expect(network).toHaveBeenCalledTimes(reads);
  expect(new Set(memory.names)).toEqual(new Set([PATH_ASSET_CACHE]));
  const url = "https://local.invalid/packs/physics.json";
  memory.entries.set(url, new Response("[]"));
  await expect(get(3, new AbortController().signal)).rejects.toThrow("identity");
  expect(memory.entries.has(url)).toBe(false);
  online = true;
  await get(4, new AbortController().signal);
  expect(network).toHaveBeenCalledTimes(reads + 1);
});
function sharedModules(f: ReturnType<typeof fixture>, version: string) {
  const names = [
    ["coreJs", "core.js"],
    ["coreWasm", "core.wasm"],
    ["labsJs", "labs.js"],
    ["labsWasm", "labs.wasm"],
  ] as const;
  for (const [slot, name] of names) {
    const old = f.resource.modules[slot].path;
    const next = `path/modules/0123456789abcdef/${name}`;
    f.files.set(next, present(f.files.get(old)));
    f.files.delete(old);
    f.resource.modules[slot] = f.asset(next);
  }
  f.build.baseUrl = `https://local.invalid/packs/path/${version}/`;
  f.rebind();
  // Pack files are under the pack folder; shared modules are under the content root.
  return async (input: RequestInfo | URL) => {
    const path = new URL(String(input)).pathname;
    const name = path.startsWith("/packs/path/modules/")
      ? path.slice("/packs/".length)
      : path.slice(`/packs/path/${version}/`.length);
    const value = f.files.get(name);
    return value ? new Response(value.slice()) : new Response(null, { status: 404 });
  };
}
it("reads one shared module pair once for two packs, from the content root", async () => {
  const memory = memoryCache(),
    first = fixture(),
    second = fixture();
  const urls: string[] = [];
  const serve = [sharedModules(first, "test.a"), sharedModules(second, "test.b")];
  const network = vi.fn(async (input: RequestInfo | URL) => {
    urls.push(String(input));
    for (const read of serve) {
      const response = await read(input);
      if (response.ok) return response;
    }
    return new Response(null, { status: 404 });
  });
  for (const [index, f] of [first, second].entries()) {
    const store = cachedPathAssetStore(network as typeof fetch, memory.storage);
    await createPathPackLoader(f.build, store)(index + 1, new AbortController().signal);
    const payload = JSON.parse(present(f.captured()).index) as { assets: { path: string }[] };
    expect(payload.assets.map((row) => row.path)).toContain(
      "path/modules/0123456789abcdef/labs.wasm",
    );
  }
  const modules = urls.filter((url) => url.includes("/packs/path/modules/"));
  expect(modules.sort()).toEqual(
    ["core.js", "core.wasm", "labs.js", "labs.wasm"].map(
      (name) => `https://local.invalid/packs/path/modules/0123456789abcdef/${name}`,
    ),
  );
  expect(urls.filter((url) => url.includes("/packs/path/test.b/")).length).toBeGreaterThan(0);
  expect(new Set(memory.names)).toEqual(new Set([PATH_ASSET_CACHE]));
});
it("refuses a shared module when the pack folder is not under path/", async () => {
  const f = fixture();
  sharedModules(f, "test.c");
  f.build.baseUrl = "https://local.invalid/packs/";
  const store = browserPathAssetStore((async (input: RequestInfo | URL) => {
    const value = f.files.get(new URL(String(input)).pathname.slice("/packs/".length));
    return value ? new Response(value.slice()) : new Response(null, { status: 404 });
  }) as typeof fetch);
  await expect(
    createPathPackLoader(f.build, store)(1, new AbortController().signal),
  ).rejects.toThrow("pack folder under path/");
});
it("does not continue module loading after an awaited initialization is replaced", async () => {
  const f = fixture(),
    started = deferred<void>(),
    finish = deferred<{ memory: WebAssembly.Memory }>(),
    controller = new AbortController();
  f.core.default.mockImplementation(async () => {
    started.resolve();
    return finish.promise;
  });
  const pending = createPathPackLoader(f.build, { read: f.read })(1, controller.signal);
  await started.promise;
  controller.abort();
  finish.resolve({ memory: new WebAssembly.Memory({ initial: 1 }) });
  await expect(pending).rejects.toThrow("replaced");
  expect(f.build.labsImport).not.toHaveBeenCalled();
  expect(f.captured()).toBeUndefined();
});
it("cancels an asset with an oversized declared body before reading it", async () => {
  const cancel = vi.fn(),
    body = new ReadableStream<Uint8Array>({ cancel });
  await expect(
    browserPathAssetStore(
      vi.fn(async () => new Response(body, { headers: { "content-length": "9" } })) as typeof fetch,
    ).read("https://local.invalid/x", 4, new AbortController().signal),
  ).rejects.toThrow("byte limit");
  expect(cancel).toHaveBeenCalledOnce();
});

it("binds grade calls to the selected level and keeps raw answer bytes", async () => {
  const native = host();
  const worker = createPrivatePathWorker(async () => native);
  await expect(worker.grade("{}", "null")).rejects.toThrow("Load a checked Path level first.");
  await worker.load("private-path");
  const answer = '{"type":"estimate","value":12.0,"unit":"µs"}';
  await expect(worker.grade('{"board":{}}', answer)).resolves.toContain('"pass":true');
  expect(native.grade).toHaveBeenCalledWith("private-path", '{"board":{}}', answer);
  await expect(worker.grade("{}", "\ud800")).rejects.toThrow("Invalid Unicode input.");
  await expect(worker.grade("{}", "a".repeat(2 * 1024 * 1024 + 1))).rejects.toThrow("byte limit");
  expect(native.grade).toHaveBeenCalledTimes(1);
  worker.dispose();
  await expect(worker.grade("{}", "null")).rejects.toThrow("closed");
});

it("cancels queued grades on load and permits the next grade after native rejection", async () => {
  const a = host(),
    b = host();
  let call = 0;
  const worker = createPrivatePathWorker(async () => (++call === 1 ? a : b));
  await worker.load("first");
  const pending = worker.grade("{}", "null");
  const loading = worker.load("second");
  await expect(pending).rejects.toThrow("closed");
  await loading;
  expect(a.grade).not.toHaveBeenCalled();
  vi.mocked(b.grade).mockImplementationOnce(() => {
    throw new Error("bad answer");
  });
  await expect(worker.grade("{}", "null")).rejects.toThrow("bad answer");
  await expect(worker.grade("{}", "null")).resolves.toContain('"pass":true');
  expect(b.grade).toHaveBeenLastCalledWith("second", "{}", "null");
});

function gradeFixture() {
  const f = fixture();
  f.files.set("modules/grade.js", bytes("export const file=new URL('grade.wasm',import.meta.url)"));
  f.files.set("modules/grade.wasm", new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
  f.build.modules.grade = { js: f.asset("modules/grade.js"), wasm: f.asset("modules/grade.wasm") };
  let execute: ((request: string) => string) | undefined;
  let selected: { level: string; generation: number } | undefined;
  const grade = vi.fn((level: string, generation: number, request: string, _answer: string) => {
    if (level !== selected?.level || generation !== selected.generation)
      throw new Error("Foreign grade host.");
    return present(execute)(request);
  });
  const free = vi.fn();
  f.build.gradeImport = vi.fn(async () => ({
    ...f.core,
    WasmPathGradeHost: function WasmPathGradeHost(
      _authority: string,
      _manifest: Uint8Array,
      _index: string,
      _payload: Uint8Array,
      generation: number,
      level: string,
      callback: (request: string) => string,
    ) {
      execute = callback;
      selected = { level, generation };
      return { grade, free };
    } as unknown as import("./path-private-types").PathGradeModule["WasmPathGradeHost"],
  }));
  f.rebind();
  return { ...f, grade, gradeFree: free, execute: () => present(execute) };
}

describe("split Path grade authority", () => {
  it("keeps old packs runnable and rejects grade without its optional assets", async () => {
    const f = fixture();
    Reflect.deleteProperty(f.native, "run_for_grade");
    const host = await createPathPackLoader(f.build, { read: f.read })(
      1,
      new AbortController().signal,
    );
    host.select_level("level-a");
    expect(host.run("level-a", "request", "summary")).toBe('{"kind":"path"}');
    expect(() => host.grade("level-a", "request", "null")).toThrow("no grade module");
    expect(f.native.grade).not.toHaveBeenCalled();
    host.free();
    host.free();
    expect(f.native.free).toHaveBeenCalledOnce();
  });
  it("captures its checked executor and import before properties can be replaced", async () => {
    const f = gradeFixture();
    const loader = createPathPackLoader(f.build, { read: f.read });
    f.build.gradeImport = vi.fn(async () => {
      throw new Error("Replaced import.");
    });
    const host = await loader(5, new AbortController().signal);
    const originalRun = f.native.run_for_grade;
    f.native.run_for_grade = vi.fn(() => "forged result");
    host.select_level("level-a");
    expect(host.grade("level-a", "checked request", "null")).toBe('{"kind":"path"}');
    expect(originalRun).toHaveBeenCalledWith("level-a", "checked request");
    expect(f.native.run_for_grade).not.toHaveBeenCalled();
    expect(() => host.grade("foreign", "checked request", "null")).toThrow("level differs");
    expect(f.grade).toHaveBeenCalledTimes(1);
    expect(Object.isFrozen(host)).toBe(true);
    host.free();
    host.free();
    expect(f.gradeFree).toHaveBeenCalledOnce();
    expect(f.native.free).toHaveBeenCalledOnce();
  });
  it("rejects old callbacks after abort or disposal", async () => {
    for (const abort of [false, true]) {
      const f = gradeFixture();
      const controller = new AbortController();
      const host = await createPathPackLoader(f.build, { read: f.read })(8, controller.signal);
      host.select_level("level-a");
      const execute = f.execute();
      if (abort) controller.abort();
      else host.free();
      expect(() => execute("request")).toThrow();
      expect(() => host.grade("level-a", "request", "null")).toThrow();
      expect(f.native.run_for_grade).not.toHaveBeenCalled();
      host.free();
    }
  });
  it("rejects both changed grade assets before import", async () => {
    for (const name of ["modules/grade.js", "modules/grade.wasm"]) {
      const f = gradeFixture();
      const data = present(f.files.get(name));
      data[0] = (data[0] ?? 0) ^ 1;
      await expect(
        createPathPackLoader(f.build, { read: f.read })(1, new AbortController().signal),
      ).rejects.toThrow("identity");
      expect(f.build.coreImport).not.toHaveBeenCalled();
      expect(f.build.gradeImport).not.toHaveBeenCalled();
    }
  });
  it("rejects null, missing imports, duplicate paths and combined budget overflow", () => {
    for (let mode = 0; mode < 4; mode++) {
      const f = gradeFixture();
      if (mode === 0) (f.build.modules as unknown as { grade: null }).grade = null;
      if (mode === 1) delete f.build.gradeImport;
      if (mode === 2) present(f.build.modules.grade).js.path = f.build.modules.coreJs.path;
      if (mode === 3) {
        for (const row of [
          f.build.modules.coreJs,
          f.build.modules.coreWasm,
          f.build.modules.labsJs,
          f.build.modules.labsWasm,
          present(f.build.modules.grade).js,
          present(f.build.modules.grade).wasm,
        ])
          row.bytes = 2 * 1024 * 1024;
      }
      expect(() => createPathPackLoader(f.build, { read: f.read })).toThrow();
    }
  });
});
