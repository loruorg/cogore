import { describe, expect, it, vi } from "vitest";
import { cachedWasmFetch, LAZY_WASM_CACHE } from "./wasm-cache";

function memory() {
  const entries = new Map<string, Response>();
  const names: string[] = [];
  const cache = {
    match: vi.fn(async (url: string) => entries.get(url)?.clone()),
    put: vi.fn(async (url: string, response: Response) => void entries.set(url, response)),
  };
  const storage = {
    open: vi.fn(async (name: string) => {
      names.push(name);
      return cache;
    }),
  } as unknown as CacheStorage;
  return { entries, names, storage };
}
const origin = "https://cogore.com";
const labs = `${origin}/_astro/cogore_sim_labs_wasm_bg-Bw_K4-8.wasm`;

describe("lazy simulator WASM cache", () => {
  it("keeps the ext and labs WASM after one network read and reads them offline", async () => {
    const m = memory();
    let online = true;
    const network = vi.fn(async () => {
      if (!online) throw new TypeError("Offline");
      return new Response(new Uint8Array([0, 97, 115, 109]), {
        headers: { "Content-Type": "application/wasm" },
      });
    });
    const read = cachedWasmFetch(network as typeof fetch, m.storage, origin);
    expect((await read(labs)).ok).toBe(true);
    online = false;
    const offline = await read(labs);
    expect(new Uint8Array(await offline.arrayBuffer())).toEqual(new Uint8Array([0, 97, 115, 109]));
    expect(offline.headers.get("Content-Type")).toBe("application/wasm");
    expect(network).toHaveBeenCalledOnce();
    expect(new Set(m.names)).toEqual(new Set([LAZY_WASM_CACHE]));
  });
  it("leaves other requests to the network", async () => {
    const m = memory();
    const network = vi.fn(async () => new Response("x"));
    const read = cachedWasmFetch(network as typeof fetch, m.storage, origin);
    for (const url of [
      `${origin}/_astro/cogore_sim_wasm_bg-abc.wasm`,
      `${origin}/packs/path/modules/0123456789abcdef/cogore_sim_wasm_bg.wasm`,
      "https://other.example/_astro/cogore_sim_ext_wasm_bg-abc.wasm",
    ])
      await read(url);
    await read(labs, { method: "POST" });
    expect(network).toHaveBeenCalledTimes(4);
    expect(m.names).toEqual([]);
  });
  it("does not keep a failed response", async () => {
    const m = memory();
    const read = cachedWasmFetch(
      (async () => new Response(null, { status: 404 })) as typeof fetch,
      m.storage,
      origin,
    );
    expect((await read(labs)).status).toBe(404);
    expect(m.entries.size).toBe(0);
  });
});
