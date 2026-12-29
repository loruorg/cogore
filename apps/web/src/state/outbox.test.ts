import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { ApiTypes } from "../lib/api";

const state = vi.hoisted(() => ({
  held: false,
  entries: new Map<string, unknown>(),
  receipts: new Map<string, string>(),
  commit: Promise.resolve(),
  get: vi.fn(),
  post: vi.fn(),
  lock: vi.fn(),
}));
vi.mock("../lib/api", () => ({
  api: { GET: state.get, POST: state.post },
  mutation: {},
  result: (response: { data: unknown }) => response.data,
}));
vi.mock("./signin-completion", () => ({
  completionIsHeld: async () => state.held,
  withSignInLock: (action: () => Promise<unknown>) => state.lock(action),
}));
vi.mock("./local", () => ({
  localDB: async () => ({
    transaction: () => ({
      objectStore: (name: string) =>
        name === "uploadReceipts"
          ? {
              get: async (key: string) => state.receipts.get(key),
              put: async (value: string, key: string) => {
                state.receipts.set(key, value);
              },
            }
          : {
              put: async (value: { id: string }) => {
                state.entries.set(value.id, value);
              },
            },
      done: state.commit,
    }),
    getAll: async () => [...state.entries.values()],
    delete: async (_store: string, key: string) => {
      state.entries.delete(key);
    },
    put: async (store: string, value: { id: string } | string, key?: string) => {
      if (store === "uploadReceipts") state.receipts.set(key ?? "", value as string);
      else state.entries.set((value as { id: string }).id, value);
    },
  }),
  practiceNoteKey: (id: string) => `practice:${id}`,
}));
const body = { levelRef: "signal-01" } as ApiTypes["RunRequest"];
function requiredId(value: string | null) {
  if (!value) throw new Error("The run was not queued.");
  return value;
}
let documentEvents: EventTarget & { hidden: boolean };
const settle = async () => {
  await vi.dynamicImportSettled();
  for (let index = 0; index < 20; index++) await Promise.resolve();
};
beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  documentEvents = Object.assign(new EventTarget(), { hidden: false });
  vi.stubGlobal("document", documentEvents);
  vi.stubGlobal("window", new EventTarget());
  vi.stubGlobal("navigator", { onLine: true });
  state.held = false;
  state.entries.clear();
  state.receipts.clear();
  state.commit = Promise.resolve();
  state.get.mockReset().mockResolvedValue({ response: { ok: true }, data: { id: "current" } });
  state.post.mockReset().mockResolvedValue({ response: { ok: true } });
  state.lock.mockReset().mockImplementation((action: () => Promise<unknown>) => action());
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("commits an offline run before resolving and defers automatic upload until online", async () => {
  let commit!: () => void;
  state.commit = new Promise<void>((resolve) => {
    commit = resolve;
  });
  const backgroundSync = vi.fn(async () => {});
  vi.stubGlobal("navigator", {
    onLine: false,
    serviceWorker: { ready: Promise.resolve({ sync: { register: backgroundSync } }) },
  });
  const { queueRun } = await import("./outbox");
  const changed = vi.fn();
  documentEvents.addEventListener("cogore:outbox", changed);
  let queued = false;
  const pending = queueRun("current", body, "attempt").then((value) => {
    queued = true;
    return value;
  });
  await settle();
  expect(queued).toBe(false);
  expect(changed).not.toHaveBeenCalled();
  expect(state.get).not.toHaveBeenCalled();
  commit();
  const id = requiredId(await pending);
  expect(state.entries.has(id)).toBe(true);
  expect(changed).toHaveBeenCalledOnce();
  await vi.runAllTimersAsync();
  await settle();
  expect(state.post).not.toHaveBeenCalled();
  expect(backgroundSync).not.toHaveBeenCalled();
  Object.assign(navigator, { onLine: true });
  window.dispatchEvent(new Event("online"));
  await vi.runAllTimersAsync();
  await settle();
  expect(state.get).toHaveBeenCalledOnce();
  expect(backgroundSync).toHaveBeenCalledExactlyOnceWith("cogore-runs");
  expect(state.post).toHaveBeenCalledWith(
    "/v1/runs",
    expect.objectContaining({ headers: { "Idempotency-Key": id }, body }),
  );
  expect(state.entries.size).toBe(0);
});

it("an explicit Sync uploads only the fresh account's runs", async () => {
  const { queueRun, flushOutbox } = await import("./outbox");
  await settle();
  const mine = requiredId(await queueRun("current", body, "mine"));
  const other = requiredId(await queueRun("other", body, "other"));
  expect(await flushOutbox()).toBe(true);
  expect(state.post).toHaveBeenCalledOnce();
  expect(state.entries.has(mine)).toBe(false);
  expect(state.entries.has(other)).toBe(true);
});

it("online recovery starts uploads, but a pending sign-in choice still blocks them", async () => {
  Object.assign(navigator, { onLine: false });
  const { queueRun, flushOutbox } = await import("./outbox");
  const id = requiredId(await queueRun("current", body, "attempt"));
  state.held = true;
  Object.assign(navigator, { onLine: true });
  window.dispatchEvent(new Event("online"));
  await vi.runAllTimersAsync();
  await settle();
  expect(state.get).not.toHaveBeenCalled();
  expect(state.entries.has(id)).toBe(true);
  state.held = false;
  expect(await flushOutbox()).toBe(true);
  expect(state.entries.size).toBe(0);
});

it("startup and later online recovery retain the same queue and receipt", async () => {
  state.post.mockRejectedValueOnce(new Error("Connection lost"));
  const { queueRun, flushOutbox } = await import("./outbox");
  await settle();
  // An empty queue at startup sends no account request (LAND-08).
  expect(state.lock).toHaveBeenCalledOnce();
  expect(state.get).not.toHaveBeenCalled();
  const id = requiredId(await queueRun("current", body, "attempt"));
  await settle();
  expect(state.entries.has(id)).toBe(true);
  expect(await queueRun("current", body, "attempt")).toBe(id);
  window.dispatchEvent(new Event("online"));
  await settle();
  await flushOutbox();
  expect(state.entries.size).toBe(0);
  expect(state.receipts.size).toBe(1);
});

it("two startup owners share one initial flush and a later queue still flushes", async () => {
  const uploader = await import("./outbox-upload");
  uploader.startOutbox();
  await settle();
  uploader.startOutbox();
  await settle();
  // One shared flush. The queue is empty, so it sends no account request.
  expect(state.lock).toHaveBeenCalledOnce();
  expect(state.get).not.toHaveBeenCalled();
  const { queueRun } = await import("./outbox");
  await vi.runAllTimersAsync();
  await settle();
  expect(state.get).not.toHaveBeenCalled();
  await queueRun("current", body, "later");
  await vi.runAllTimersAsync();
  await settle();
  expect(state.get).toHaveBeenCalledOnce();
  expect(state.post).toHaveBeenCalledOnce();
});

it("a late Daily upload keeps the practice reason for the play report (RET-15)", async () => {
  state.post.mockResolvedValue({ response: { ok: true }, data: { practiceReason: "day_ended" } });
  const { queueRun, flushOutbox } = await import("./outbox");
  await settle();
  const id = requiredId(await queueRun("current", body, "late"));
  expect(await flushOutbox()).toBe(true);
  expect(state.entries.size).toBe(0);
  expect(state.receipts.get(`practice:${id}`)).toBe("day_ended");
});

it("an on-time upload stores no practice reason", async () => {
  state.post.mockResolvedValue({ response: { ok: true }, data: { practiceReason: null } });
  const { queueRun, flushOutbox } = await import("./outbox");
  await settle();
  const id = requiredId(await queueRun("current", body, "on-time"));
  expect(await flushOutbox()).toBe(true);
  expect(state.receipts.has(`practice:${id}`)).toBe(false);
});
