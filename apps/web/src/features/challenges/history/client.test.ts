import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createHistoryClient, downloadHistory, historyAvailable } from "./client";
import { historyRegistry } from "./registry.generated";
import type { SavedHistory } from "./types";

const mock = vi.hoisted(() => ({
  owner: vi.fn(),
  record: vi.fn(),
  stop: vi.fn(),
  listen: vi.fn(),
}));
vi.mock("./store", () => ({
  historyOwnerLock: async (_owner: unknown, action: () => Promise<unknown>) => {
    await mock.owner();
    return action();
  },
  readHistoryRecord: mock.record,
}));
vi.mock("../../../state/signin-completion", () => ({ listenForCompletion: mock.listen }));
const entry = historyRegistry.entries[0];
const saved: SavedHistory = {
  key: "saved",
  ownerId: null,
  attemptId: "attempt",
  contentVersion: entry.identity.contentVersion,
  simVersion: entry.identity.simVersion,
  historical: true,
  progress: { immutable: "saved bytes" },
  stages: [],
  final: null,
};
interface Message {
  id: number;
  type: string;
  input: { ownerGeneration: string; token?: string };
}
class FakeWorker {
  static all: FakeWorker[] = [];
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onerror: (() => void) | null = null;
  terminated = false;
  requests: Message[] = [];
  hold = false;
  failure: string | null = null;
  constructor(
    readonly url: URL,
    readonly options: WorkerOptions,
  ) {
    FakeWorker.all.push(this);
  }
  postMessage(message: Message) {
    this.requests.push(message);
    if (this.hold) return;
    queueMicrotask(() => this.respond(message));
  }
  respond(message: Message, override?: unknown) {
    this.onmessage?.({
      data:
        override ??
        (this.failure
          ? { id: message.id, ok: false, error: this.failure }
          : {
              id: message.id,
              ok: true,
              value: {
                token: message.input.token ?? "token",
                ownerGeneration: message.input.ownerGeneration,
                view: { result: { modelVersion: "work-queue/1" } },
              },
            }),
    });
  }
  terminate() {
    this.terminated = true;
  }
}
let changed: () => void = () => {},
  support = true,
  available = true;
const listeners = new Map<string, () => void>();
const service = {
  controller: {
    postMessage(message: { version: string; action: string }, ports: MessagePort[]) {
      ports[0]?.postMessage({
        ok: true,
        value: {
          version: message.version,
          ready: message.action === "support" ? support : available,
        },
      });
    },
  },
  addEventListener: (name: string, fn: () => void) => listeners.set(name, fn),
  removeEventListener: (name: string) => listeners.delete(name),
};
beforeEach(() => {
  FakeWorker.all = [];
  mock.owner.mockReset().mockResolvedValue(undefined);
  mock.record.mockReset().mockResolvedValue(saved);
  mock.stop.mockReset();
  mock.listen.mockReset().mockImplementation((fn) => {
    changed = fn;
    return mock.stop;
  });
  listeners.clear();
  support = true;
  available = true;
  vi.stubGlobal("navigator", { serviceWorker: service });
  vi.stubGlobal("location", { origin: "https://history.test" });
  vi.stubGlobal("Worker", FakeWorker);
});
afterEach(() => vi.unstubAllGlobals());
function required<T>(value: T | undefined): T {
  if (value === undefined) throw Error("Missing test worker request.");
  return value;
}
const latest = () => required(FakeWorker.all.at(-1));
test("Only the compiled route opens, after support and cached-resource checks", async () => {
  const client = createHistoryClient(null);
  try {
    const opened = await client.open(saved, 1);
    expect(latest().url.href).toBe(`https://history.test${entry.prefix}${entry.worker}`);
    expect(latest().options.type).toBe("module");
    expect(opened.token).toBe("token");
    expect(await client.command("step", 1)).toMatchObject({ token: "token" });
    expect(saved.progress).toEqual({ immutable: "saved bytes" });
  } finally {
    client.dispose();
  }
});
test("An unsupported controller or unavailable archive never creates a worker", async () => {
  for (const state of ["support", "available"]) {
    support = state !== "support";
    available = state !== "available";
    const client = createHistoryClient(null);
    await expect(client.open(saved, 1)).rejects.toThrow("history.unavailable");
    client.dispose();
  }
  expect(FakeWorker.all).toHaveLength(0);
});
test("Rejected command and invalid reply fields terminate the old worker and token", async () => {
  for (const mode of ["reject", "fields"]) {
    const client = createHistoryClient(null);
    await client.open(saved, 1);
    const worker = latest();
    if (mode === "reject") worker.failure = "history.invalid";
    else
      worker.respond = (message) =>
        worker.onmessage?.({
          data: {
            id: message.id,
            ok: true,
            value: {
              token: "changed",
              ownerGeneration: message.input.ownerGeneration,
              view: { result: { modelVersion: "work-queue/1" } },
            },
          },
        });
    await expect(client.command("step", 0)).rejects.toThrow("history.invalid");
    expect(worker.terminated).toBe(true);
    await expect(client.command("step", 1)).rejects.toThrow("history.changed");
    client.dispose();
  }
});
test("Late errors and replies from an old worker cannot clear a newer session", async () => {
  const client = createHistoryClient(null);
  try {
    await client.open(saved, 1);
    const old = latest();
    await client.open(saved, 1);
    const current = latest();
    expect(old.terminated).toBe(true);
    old.onerror?.();
    old.respond(required(old.requests[0]));
    expect(current.terminated).toBe(false);
    await expect(client.command("step", 1)).resolves.toMatchObject({ token: "token" });
  } finally {
    client.dispose();
  }
});
test("Owner or controller changes reject a held reply and terminate the worker", async () => {
  for (const trigger of [() => changed(), () => listeners.get("controllerchange")?.()]) {
    const client = createHistoryClient(null);
    await client.open(saved, 1);
    const worker = latest();
    worker.hold = true;
    const pending = client.command("step", 1);
    const rejected = expect(pending).rejects.toThrow("history.changed");
    await vi.waitFor(() => expect(worker.requests.length).toBe(2));
    trigger();
    worker.respond(required(worker.requests[1]));
    await rejected;
    expect(worker.terminated).toBe(true);
    client.dispose();
  }
});
test("Durable owner change after a worker reply prevents publishing that reply", async () => {
  const client = createHistoryClient(null);
  await client.open(saved, 1);
  mock.owner.mockResolvedValueOnce(undefined).mockRejectedValueOnce(Error("history.changed"));
  await expect(client.command("step", 1)).rejects.toThrow("history.changed");
  expect(latest().terminated).toBe(true);
  client.dispose();
});
test("Changed saved bytes and disposed clients cannot open a session", async () => {
  const client = createHistoryClient(null);
  mock.record.mockResolvedValueOnce({ ...saved, progress: { different: true } });
  await expect(client.open(saved, 1)).rejects.toThrow("history.changed");
  expect(FakeWorker.all).toHaveLength(0);
  client.dispose();
  await expect(client.open(saved, 1)).rejects.toThrow("history.changed");
  expect(mock.stop).toHaveBeenCalledOnce();
  expect(listeners.size).toBe(0);
});
test("Control requests honor cancellation and exact controller identity", async () => {
  const canceled = new AbortController();
  canceled.abort();
  await expect(downloadHistory(entry, canceled.signal)).rejects.toThrow();
  expect(await historyAvailable(entry, new AbortController().signal)).toBe(true);
});
