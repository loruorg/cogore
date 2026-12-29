import type { PackAsset } from "@cogore/schema";
import { parseLabIntegerJson } from "@cogore/schema";
import type {
  PathAssetStore,
  PathBuild,
  PathGradeNativeHost,
  PathModuleAssets,
  PathNativeHost,
  PathResources,
} from "./path-private-types";

const META = 64 * 1024;
const RESOURCE = 2 * 1024 * 1024;
const CORE = 32 * 1024 * 1024;
const POLICIES = 8 * 1024 * 1024;
const SLOTS = ["coreJs", "coreWasm", "labsJs", "labsWasm"] as const;
/**
 * A module path with this prefix names a shared module pair (path/modules/<key>/). It is
 * relative to the content root, two folders above the pack folder <root>/path/<version>/,
 * so every pack with the same module bytes reads one URL. Other paths are pack files.
 */
const SHARED_MODULES = "path/modules/";
/** One runtime cache for all Path files. Each URL is immutable: versioned or content keyed. */
export const PATH_ASSET_CACHE = "cogore-path-v1";
const decoder = new TextDecoder("utf-8", { fatal: true });
function fail(message: string): never {
  throw new Error(message);
}
function object(value: unknown, keys: readonly string[]): Record<string, unknown> {
  if (
    !value ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    Object.keys(value).sort().join(",") !== [...keys].sort().join(",")
  )
    fail("The Path resource object has missing or extra fields.");
  return value as Record<string, unknown>;
}
function text(value: unknown): string {
  if (typeof value !== "string" || value.length === 0 || value.length > 128)
    fail("The Path resource label is invalid.");
  return value;
}
function asset(value: unknown, max: number): PackAsset {
  const row = object(value, ["path", "bytes", "sha256"]);
  if (
    typeof row.path !== "string" ||
    !/^[A-Za-z0-9_./-]{1,512}$/.test(row.path) ||
    row.path.split("/").some((part) => !part || part === "." || part === "..") ||
    typeof row.sha256 !== "string" ||
    !/^[a-f0-9]{64}$/.test(row.sha256) ||
    typeof row.bytes !== "number" ||
    !Number.isSafeInteger(row.bytes) ||
    row.bytes < 1 ||
    row.bytes > max
  )
    fail("The Path asset descriptor is invalid.");
  return Object.freeze({ path: row.path, bytes: row.bytes, sha256: row.sha256 });
}
function modules(value: unknown): PathModuleAssets {
  const hasGrade = !!value && typeof value === "object" && Object.hasOwn(value, "grade");
  const row = object(value, hasGrade ? [...SLOTS, "grade"] : SLOTS);
  const output = Object.fromEntries(
    SLOTS.map((slot) => [slot, asset(row[slot], RESOURCE)]),
  ) as unknown as PathModuleAssets;
  if (hasGrade) {
    const grade = object(row.grade, ["js", "wasm"]);
    output.grade = Object.freeze({
      js: asset(grade.js, RESOURCE),
      wasm: asset(grade.wasm, RESOURCE),
    });
    if (!output.grade.js.path.endsWith(".js") || !output.grade.wasm.path.endsWith(".wasm"))
      fail("The Path grade module file type differs.");
  }
  const rows = [
    ...SLOTS.map((slot) => output[slot]),
    ...(output.grade ? [output.grade.js, output.grade.wasm] : []),
  ];
  if (rows.reduce((total, row) => total + row.bytes, 0) > 8 * 1024 * 1024)
    fail("The Path module closure exceeds 8 MiB.");
  if (new Set(rows.map((row) => row.path)).size !== rows.length)
    fail("Path module paths must be distinct.");
  for (const slot of SLOTS)
    if (!output[slot].path.endsWith(slot.endsWith("Js") ? ".js" : ".wasm"))
      fail("The Path module file type differs.");
  return Object.freeze(output);
}
function same(a: PackAsset, b: PackAsset): boolean {
  return a.path === b.path && a.bytes === b.bytes && a.sha256 === b.sha256;
}
async function hash(bytes: Uint8Array): Promise<string> {
  const result = await crypto.subtle.digest("SHA-256", Uint8Array.from(bytes).buffer);
  return [...new Uint8Array(result)].map((n) => n.toString(16).padStart(2, "0")).join("");
}
function current(signal: AbortSignal): void {
  if (signal.aborted) fail("The Path load was replaced.");
}
function metadata(bytes: Uint8Array): unknown {
  if (bytes.byteLength > META) fail("Path metadata exceeds its byte limit.");
  return parseLabIntegerJson(decoder.decode(bytes), 256);
}

/** The registry is supplied by the worker build. No worker message reaches these arguments. */
export function createPathPackLoader(build: PathBuild, store: PathAssetStore) {
  const configured = new URL(build.baseUrl);
  // Packs are served by the same site. The build host in the registry only fixes the path,
  // so a build made on one host still works on the host that serves it.
  const base =
    typeof location !== "undefined" && /^https?:$/.test(location.protocol)
      ? new URL(configured.pathname, location.origin)
      : configured;
  if (
    !["https:", "http:"].includes(base.protocol) ||
    base.search ||
    base.hash ||
    !base.pathname.endsWith("/")
  )
    fail("The configured Path content root is invalid.");
  const contentRoot = /\/path\/[A-Za-z0-9][A-Za-z0-9._-]*\/$/.test(base.pathname)
    ? new URL("../../", base)
    : undefined;
  const urlOf = (row: PackAsset): string => {
    if (!row.path.startsWith(SHARED_MODULES)) return new URL(row.path, base).href;
    if (!contentRoot) fail("A shared Path module needs a pack folder under path/.");
    return new URL(row.path, contentRoot).href;
  };
  const manifestAsset = asset(build.manifest, META);
  const approvedModules = modules(build.modules);
  const importCore = build.coreImport,
    importLabs = build.labsImport,
    importGrade = build.gradeImport;
  if (!!approvedModules.grade !== (typeof importGrade === "function"))
    fail("The grade module import differs from its build authority.");
  async function read(row: PackAsset, max: number, signal: AbortSignal): Promise<Uint8Array> {
    current(signal);
    const checked = asset(row, max);
    const url = urlOf(checked);
    const bytes = await store.read(url, checked.bytes, signal);
    current(signal);
    if (
      !(bytes instanceof Uint8Array) ||
      bytes.byteLength !== checked.bytes ||
      (await hash(bytes)) !== checked.sha256
    ) {
      await store.invalidate?.(url);
      current(signal);
      fail("Path asset bytes differ from their build identity.");
    }
    current(signal);
    await store.commit?.(url, bytes);
    current(signal);
    return bytes;
  }
  return async (generation: number, signal: AbortSignal): Promise<PathNativeHost> => {
    if (!Number.isInteger(generation) || generation < 1 || generation > 0xffff_ffff)
      fail("The Path generation is invalid.");
    const manifestBytes = await read(manifestAsset, META, signal);
    const manifest = object(metadata(manifestBytes), [
      "schema",
      "contentVersion",
      "simVersion",
      "core",
      "locales",
      "path",
    ]);
    if (manifest.schema !== 1) fail("The Path manifest schema differs.");
    const contentVersion = text(manifest.contentVersion),
      simVersion = text(manifest.simVersion);
    const core = asset(manifest.core, CORE),
      path = asset(manifest.path, META);
    const resourceBytes = await read(path, META, signal);
    const raw = object(metadata(resourceBytes), [
      "schema",
      "capability",
      "contentVersion",
      "simVersion",
      "core",
      "catalogVersion",
      "physics",
      "partsExtension",
      "partMap",
      "boardPolicies",
      "modules",
    ]);
    if (
      raw.schema !== 1 ||
      raw.capability !== "path-v1" ||
      raw.contentVersion !== contentVersion ||
      raw.simVersion !== simVersion ||
      !same(asset(raw.core, CORE), core)
    )
      fail("The Path resource identity differs from the manifest.");
    text(raw.catalogVersion);
    const selected = modules(raw.modules);
    for (const slot of SLOTS)
      if (!same(approvedModules[slot], selected[slot]))
        fail("The Path modules differ from the build registry.");
    if (
      !!approvedModules.grade !== !!selected.grade ||
      (approvedModules.grade &&
        selected.grade &&
        (!same(approvedModules.grade.js, selected.grade.js) ||
          !same(approvedModules.grade.wasm, selected.grade.wasm)))
    )
      fail("The Path grade module differs from the build registry.");
    const resource: PathResources = {
      schema: 1,
      capability: "path-v1",
      contentVersion,
      simVersion,
      core,
      catalogVersion: text(raw.catalogVersion),
      physics: asset(raw.physics, RESOURCE),
      partsExtension: asset(raw.partsExtension, RESOURCE),
      partMap: asset(raw.partMap, RESOURCE),
      boardPolicies: asset(raw.boardPolicies, POLICIES),
      modules: selected,
    };
    const rows: [PackAsset, number][] = [
      [path, META],
      [core, CORE],
      [resource.physics, RESOURCE],
      [resource.partsExtension, RESOURCE],
      [resource.partMap, RESOURCE],
      [resource.boardPolicies, POLICIES],
      ...SLOTS.map((slot): [PackAsset, number] => [selected[slot], RESOURCE]),
      ...(selected.grade
        ? ([
            [selected.grade.js, RESOURCE],
            [selected.grade.wasm, RESOURCE],
          ] as [PackAsset, number][])
        : []),
    ];
    if (new Set([manifestAsset.path, ...rows.map(([row]) => row.path)]).size !== rows.length + 1)
      fail("Path resource paths must be distinct.");
    const files = new Map<string, Uint8Array>([[path.path, resourceBytes]]);
    const requiredBytes = (name: string): Uint8Array => {
      const value = files.get(name);
      if (!value) fail("A checked Path asset is missing.");
      return value;
    };
    // Bound each read before allocation. Keep raw core bytes out of JSON.parse.
    for (const [row, limit] of rows.slice(1)) files.set(row.path, await read(row, limit, signal));
    const coreModule = await importCore();
    current(signal);
    const coreMemory = await coreModule.default({
      module_or_path: requiredBytes(selected.coreWasm.path),
    });
    current(signal);
    const labModule = await importLabs();
    current(signal);
    const labMemory = await labModule.default({
      module_or_path: requiredBytes(selected.labsWasm.path),
    });
    current(signal);
    if (
      coreModule.sim_version() !== simVersion ||
      labModule.sim_version() !== simVersion ||
      typeof labModule.WasmPathHost !== "function" ||
      !(coreMemory.memory instanceof WebAssembly.Memory) ||
      !(labMemory.memory instanceof WebAssembly.Memory)
    )
      fail("The Path module capability or version differs.");
    const gradeModule = importGrade ? await importGrade() : undefined;
    current(signal);
    if (gradeModule && selected.grade) {
      const gradeMemory = await gradeModule.default({
        module_or_path: requiredBytes(selected.grade.wasm.path),
      });
      current(signal);
      if (
        gradeModule.sim_version() !== simVersion ||
        typeof gradeModule.WasmPathGradeHost !== "function" ||
        !(gradeMemory.memory instanceof WebAssembly.Memory)
      )
        fail("The grade module capability or version differs.");
    }
    // Capture the checked constructor before any host or player call can run.
    const GradeHost = gradeModule?.WasmPathGradeHost;
    let length = 0;
    const entries = [...files].map(([path, bytes]) => {
      const row = { path, start: length, bytes: bytes.byteLength };
      length += bytes.byteLength;
      return row;
    });
    let payload = new Uint8Array(length);
    for (const row of entries) payload.set(requiredBytes(row.path), row.start);
    const authority = JSON.stringify({
      manifestSha256: manifestAsset.sha256,
      modules: approvedModules,
    });
    const index = JSON.stringify({ schema: 1, assets: entries });
    const host = new labModule.WasmPathHost(authority, manifestBytes, index, payload, generation);
    if (signal.aborted) {
      host.free();
      current(signal);
    }
    let closed = false;
    let gradeHost: PathGradeNativeHost | undefined;
    let selectedLevel: string | undefined;
    // Capture each checked engine method once. A later property replacement
    // cannot replace the private execution function retained by the grade host.
    const engineSelect = host.select_level.bind(host);
    const engineRun = host.run.bind(host);
    const engineGradeRun = host.run_for_grade?.bind(host);
    const engineOpen = host.open.bind(host);
    const engineCommand = host.command.bind(host);
    const engineFree = host.free.bind(host);
    const live = () => {
      current(signal);
      if (closed) fail("The Path host is closed.");
    };
    return Object.freeze({
      select_level(level: string) {
        live();
        if (selectedLevel !== undefined) fail("The Path level is already fixed for this host.");
        engineSelect(level);
        selectedLevel = level;
        if (GradeHost) {
          try {
            if (!engineGradeRun) fail("The checked engine has no grade execution entry.");
            gradeHost = new GradeHost(
              authority,
              manifestBytes,
              index,
              payload,
              generation,
              level,
              (checkedRequest) => {
                live();
                if (selectedLevel !== level) fail("The grade level differs from this host.");
                return engineGradeRun(level, checkedRequest);
              },
            );
          } catch (error) {
            closed = true;
            engineFree();
            throw error;
          }
        }
        payload = new Uint8Array();
      },
      open(level: string, request: string, pathSet: string) {
        live();
        return engineOpen(level, request, pathSet);
      },
      run(level: string, request: string, detail: "full" | "summary") {
        live();
        return engineRun(level, request, detail);
      },
      check_board(level: string, board: string) {
        live();
        if (!gradeHost?.check_board) fail("This checked pack has no board check entry.");
        if (level !== selectedLevel) fail("The board level differs from this host.");
        return gradeHost.check_board(level, generation, board);
      },
      grade(level: string, request: string, answer: string) {
        live();
        if (!gradeHost) fail("This checked pack has no grade module.");
        if (level !== selectedLevel) fail("The grade level differs from this host.");
        return gradeHost.grade(level, generation, request, answer);
      },
      command(raw: string) {
        live();
        return engineCommand(raw);
      },
      free() {
        if (closed) return;
        closed = true;
        try {
          gradeHost?.free();
        } finally {
          engineFree();
        }
        gradeHost = undefined;
      },
    });
  };
}

/** A bounded, exact-version HTTP reader. A service worker may serve its checked cached response. */
export function browserPathAssetStore(fetcher: typeof fetch = fetch): PathAssetStore {
  return {
    async read(url, limit, signal) {
      const response = await fetcher(url, {
        signal,
        redirect: "error",
        credentials: "same-origin",
        cache: "no-cache",
      });
      if (!response.ok || !response.body) fail("The required Path asset is unavailable.");
      const declared = response.headers.get("content-length");
      if (declared !== null && (!/^(0|[1-9][0-9]*)$/.test(declared) || Number(declared) > limit)) {
        await response.body.cancel();
        fail("The Path asset exceeds its byte limit.");
      }
      const reader = response.body.getReader(),
        chunks: Uint8Array[] = [];
      let length = 0;
      try {
        for (;;) {
          const next = await reader.read();
          current(signal);
          if (next.done) break;
          length += next.value.byteLength;
          if (length > limit) fail("The Path asset exceeds its byte limit.");
          chunks.push(next.value);
        }
      } catch (error) {
        await reader.cancel().catch(() => undefined);
        throw error;
      } finally {
        reader.releaseLock();
      }
      const bytes = new Uint8Array(length);
      let at = 0;
      for (const chunk of chunks) {
        bytes.set(chunk, at);
        at += chunk.byteLength;
      }
      return bytes;
    },
  };
}

/**
 * The runtime Path cache: one cache for all builds, keyed by exact URL. Pack URLs carry the
 * pack version and shared module URLs carry their content key, so each module is stored
 * once. The loader checks every read against its build digest; there is no fallback to
 * another version. The service worker removes files that the current build does not use.
 */
export function cachedPathAssetStore(
  fetcher: typeof fetch = fetch,
  storage: CacheStorage = caches,
): PathAssetStore {
  const network = browserPathAssetStore(fetcher);
  return {
    async read(url, limit, signal) {
      current(signal);
      const cache = await storage.open(PATH_ASSET_CACHE);
      current(signal);
      const cached = await cache.match(url);
      current(signal);
      if (!cached) return network.read(url, limit, signal);
      const reader = browserPathAssetStore(async () => cached.clone());
      try {
        return await reader.read(url, limit, signal);
      } catch (error) {
        await cache.delete(url);
        throw error;
      }
    },
    async commit(url, bytes) {
      const cache = await storage.open(PATH_ASSET_CACHE);
      if (await cache.match(url)) return;
      await cache.put(url, new Response(Uint8Array.from(bytes).buffer));
    },
    async invalidate(url) {
      const cache = await storage.open(PATH_ASSET_CACHE);
      await cache.delete(url);
    },
  };
}
