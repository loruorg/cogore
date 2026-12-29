import { createHash } from "node:crypto";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  cacheBundle,
  cachedBundle,
  checkedBytes,
  checkRegistry,
  HISTORY_CACHE,
  historyResponse,
} from "./cache";
import type { HistoryEntry, HistoryRegistry, Resource } from "./types";

const origin = "https://history.test",
  id = "a".repeat(64),
  key = "b".repeat(64);
const bytes = new TextEncoder().encode("verified module bytes");
const descriptor = (value: Uint8Array): Resource => ({
  bytes: value.length,
  sha256: createHash("sha256").update(value).digest("hex"),
  mime: "text/javascript",
});
const entry: HistoryEntry = {
  key,
  runtimeId: id,
  prefix: `/history/work-queue-v1/${id}/`,
  worker: "worker.mjs",
  core: "core.json",
  identity: {
    modelVersion: "work-queue/1",
    contentVersion: "old",
    simVersion: "1.1.0",
    catalogVersion: "1",
    priceVersions: ["old"],
    coreSha256: key,
    moduleHashes: {},
  },
  resources: Object.fromEntries(
    ["worker.mjs", "engine.mjs", "core.json", "lab.wasm"].map((file) => [file, descriptor(bytes)]),
  ),
  locales: {},
};
const registry: HistoryRegistry = { schema: 1, version: "c".repeat(64), entries: [entry] };
const entries = new Map<string, () => Response>();
const url = (file: string) => origin + entry.prefix + file;
const store = {
  match: async (request: Request | string) =>
    entries.get(typeof request === "string" ? request : request.url)?.(),
  delete: async (request: Request | string) =>
    entries.delete(typeof request === "string" ? request : request.url),
  put: async (request: Request | string, response: Response) => {
    const data = await response.arrayBuffer(),
      headers = response.headers;
    entries.set(
      typeof request === "string" ? request : request.url,
      () => new Response(data.slice(0), { headers }),
    );
  },
};
beforeEach(() => {
  entries.clear();
  vi.stubGlobal("caches", {
    open: async (name: string) => {
      expect(name).toBe(HISTORY_CACHE);
      return store;
    },
  });
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(bytes)),
  );
});
afterEach(() => vi.unstubAllGlobals());
const installed = async () => {
  await cacheBundle(entry, origin);
  expect(await cachedBundle(entry, origin)).toBe(true);
};

test("All resources must verify before any executable bundle marker exists", async () => {
  await installed();
  expect(fetch).toHaveBeenCalledTimes(4);
  for (const call of vi.mocked(fetch).mock.calls) {
    expect(call[1]).toMatchObject({ credentials: "omit", redirect: "error", cache: "no-store" });
  }
  const reply = await historyResponse(new Request(url("worker.mjs")), registry, origin);
  expect(reply.status).toBe(200);
  expect(new Uint8Array(await reply.arrayBuffer())).toEqual(bytes);
  expect(fetch).toHaveBeenCalledTimes(4);
});
test("Unknown, mixed and duplicate identities cannot select a runtime", async () => {
  expect(() =>
    checkRegistry({
      ...registry,
      entries: [
        entry,
        {
          ...entry,
          key: "d".repeat(64),
          runtimeId: "e".repeat(64),
          prefix: `/history/work-queue-v1/${"e".repeat(64)}/`,
        },
      ],
    }),
  ).toThrow();
  expect(() =>
    checkRegistry({ ...registry, entries: [{ ...entry, prefix: "https://outside.test/" }] }),
  ).toThrow();
  expect(
    (
      await historyResponse(
        new Request(`${origin}/history/work-queue-v1/unknown/worker.mjs`),
        registry,
        origin,
      )
    ).status,
  ).toBe(404);
});
test("Tiny chunks use the exact descriptor-sized output; oversized and short bodies fail", async () => {
  const data = new Uint8Array(4096).fill(7);
  let sent = 0;
  const response = new Response(
    new ReadableStream({
      pull(controller) {
        if (sent === data.length) controller.close();
        else {
          controller.enqueue(data.slice(sent, sent + 1));
          sent++;
        }
      },
    }),
  );
  expect(await checkedBytes(response, descriptor(data))).toEqual(data);
  expect(sent).toBe(4096);
  let canceled = false,
    read = 0;
  const oversized = new Response(
    new ReadableStream(
      {
        pull(controller) {
          read++;
          controller.enqueue(new Uint8Array([7]));
        },
        cancel() {
          canceled = true;
        },
      },
      { highWaterMark: 0 },
    ),
  );
  await expect(checkedBytes(oversized, descriptor(new Uint8Array(4).fill(7)))).rejects.toThrow(
    "history.invalid",
  );
  expect(read).toBe(5);
  expect(canceled).toBe(true);
  await expect(
    checkedBytes(new Response(new Uint8Array(3)), descriptor(new Uint8Array(4))),
  ).rejects.toThrow();
});
test("A poisoned ready marker is read for at most65 one-byte chunks and removed", async () => {
  await installed();
  let read = 0,
    canceled = false;
  entries.set(
    url(".ready"),
    () =>
      new Response(
        new ReadableStream(
          {
            pull(controller) {
              read++;
              controller.enqueue(new Uint8Array([97]));
            },
            cancel() {
              canceled = true;
            },
          },
          { highWaterMark: 0 },
        ),
      ),
  );
  expect(await cachedBundle(entry, origin)).toBe(false);
  expect(read).toBe(65);
  expect(canceled).toBe(true);
  expect(entries.has(url(".ready"))).toBe(false);
});
test("Partial, corrupt, wrong-length and mixed resources remove execution authority", async () => {
  for (const change of ["missing", "wrong-hash", "long", "mixed"]) {
    await installed();
    if (change === "missing") entries.delete(url("lab.wasm"));
    else
      entries.set(
        url("lab.wasm"),
        () =>
          new Response(
            change === "long"
              ? new Uint8Array(bytes.length + 1)
              : new Uint8Array(bytes.length).fill(3),
          ),
      );
    expect(await cachedBundle(entry, origin)).toBe(false);
    expect(entries.has(url(".ready"))).toBe(false);
    expect((await historyResponse(new Request(url("worker.mjs")), registry, origin)).status).toBe(
      503,
    );
  }
});
test("A corrupt module is never returned and no network import fallback occurs", async () => {
  await installed();
  vi.mocked(fetch).mockClear();
  entries.set(url("engine.mjs"), () => new Response(new Uint8Array(bytes.length).fill(0)));
  expect((await historyResponse(new Request(url("engine.mjs")), registry, origin)).status).toBe(
    503,
  );
  expect(fetch).not.toHaveBeenCalled();
  expect(entries.has(url(".ready"))).toBe(false);
});
test("A failed install cannot publish a partial executable bundle", async () => {
  let call = 0;
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => (++call === 3 ? new Response("changed") : new Response(bytes))),
  );
  await expect(cacheBundle(entry, origin)).rejects.toThrow();
  expect(entries.size).toBe(0);
});
