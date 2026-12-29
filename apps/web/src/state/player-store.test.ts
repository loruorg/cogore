import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { ApiTypes } from "../lib/api";

const state = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  choice: vi.fn(),
  policy: vi.fn(),
  settings: vi.fn(),
  queue: vi.fn(),
  kept: [] as { attemptId: string; run: unknown }[],
  entries: new Map<string, unknown>(),
}));
vi.mock("./outbox", () => ({ queueRun: state.queue }));
vi.mock("../lib/api", () => ({
  api: { GET: state.get, POST: state.post },
  mutation: {},
  result: (response: { data: unknown }) => response.data,
}));
vi.mock("./local", () => ({
  setGuestClaimPolicy: state.policy,
  writeSettings: state.settings,
  keptGuestRuns: async () => state.kept,
  localDB: async () => ({
    get: async (_store: string, key: string) => state.entries.get(key),
    put: async (_store: string, value: unknown, key: string) => state.entries.set(key, value),
    delete: async (_store: string, key: string) => state.entries.delete(key),
    getAll: async () => [],
  }),
}));
vi.mock("./challenge-identity", () => ({ recordChallengeChoiceLocked: state.choice }));
beforeEach(() => {
  vi.resetModules();
  state.entries.clear();
  state.get.mockReset();
  state.post.mockReset();
  state.choice.mockReset();
  state.policy.mockReset();
  state.settings.mockReset();
  vi.stubGlobal("document", new EventTarget());
  const stored = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => stored.set(key, value),
    removeItem: (key: string) => stored.delete(key),
  });
  vi.stubGlobal("navigator", {
    locks: { request: (_name: string, action: () => unknown) => action() },
  });
});
afterEach(() => vi.unstubAllGlobals());

it("the plain store and React entry share one in-flight account load and one state", async () => {
  const core = await import("./player-store");
  const facade = await import("./player");
  expect(facade.getPlayer).toBe(core.getPlayer);
  expect(facade.loadPlayer).toBe(core.loadPlayer);
  expect(facade.setPlayer).toBe(core.setPlayer);
  const first = vi.fn(),
    second = vi.fn();
  const stop = core.subscribePlayer(first);
  core.subscribePlayer(second);
  const player = { id: "one", handle: "one" } as ApiTypes["User"];
  // This browser signed in before, so the local marker is there.
  state.entries.set("account", "one");
  let resolve!: (value: unknown) => void;
  state.get.mockImplementation(
    () =>
      new Promise((ready) => {
        resolve = ready;
      }),
  );
  const a = core.loadPlayer(),
    b = facade.loadPlayer();
  await vi.waitFor(() => expect(state.get).toHaveBeenCalledOnce());
  expect(core.getPlayer()).toBeNull();
  resolve({ response: { status: 200 }, data: player });
  await Promise.all([a, b]);
  expect(core.getPlayer()).toBe(player);
  expect(facade.getPlayer()).toBe(player);
  expect(state.entries.get("account")).toBe("one");
  expect(first).toHaveBeenCalledOnce();
  expect(second).toHaveBeenCalledOnce();
  stop();
  facade.setPlayer(null);
  expect(core.getPlayer()).toBeNull();
  expect(first).toHaveBeenCalledOnce();
  expect(second).toHaveBeenCalledTimes(2);
});

it("a guest with no signed-in marker makes no account request (LAND-08)", async () => {
  const core = await import("./player-store");
  await core.loadPlayer();
  expect(state.get).not.toHaveBeenCalled();
  expect(core.getPlayer()).toBeNull();
  expect(state.entries.has("account")).toBe(false);
});

it("a signed-in marker in localStorage alone loads the account and a 401 clears both", async () => {
  const core = await import("./player-store");
  localStorage.setItem("cogore:signed-in", "copied");
  state.get.mockResolvedValueOnce({ response: { status: 200 }, data: { id: "copied" } });
  await core.loadPlayer();
  expect(state.get).toHaveBeenCalledOnce();
  expect(core.getPlayer()?.id).toBe("copied");
  expect(state.entries.get("account")).toBe("copied");
  state.get.mockResolvedValueOnce({ response: { status: 401 } });
  await core.loadPlayer();
  expect(core.getPlayer()).toBeNull();
  expect(localStorage.getItem("cogore:signed-in")).toBeNull();
  expect(state.entries.has("account")).toBe(false);
});

it("a durable sign-in hold clears the shared account before any account request", async () => {
  const core = await import("./player-store");
  const facade = await import("./player");
  facade.setPlayer({ id: "old" } as ApiTypes["User"]);
  const changed = vi.fn();
  core.subscribePlayer(changed);
  await core.holdSignInCompletion();
  expect(core.signInCompletionSnapshot()).toBe(true);
  expect(facade.getPlayer()).toBeNull();
  expect(changed).toHaveBeenCalledOnce();
  await facade.loadPlayer();
  expect(state.get).not.toHaveBeenCalled();
  expect(facade.getPlayer()).toBeNull();
  expect(state.entries.has("signin-completion")).toBe(true);
});

it("an expired session clears the shared account and durable owner", async () => {
  const core = await import("./player-store");
  state.entries.set("account", "expired");
  core.setPlayer({ id: "expired" } as ApiTypes["User"]);
  state.get.mockResolvedValue({ response: { status: 401 } });
  await core.loadPlayer();
  expect(core.getPlayer()).toBeNull();
  expect(state.entries.has("account")).toBe(false);
});

it("failed challenge consent keeps the completion hold and never starts a campaign claim", async () => {
  const core = await import("./player-store");
  const user = { id: "owner" } as ApiTypes["User"];
  await core.holdSignInCompletion();
  state.get.mockResolvedValue({ data: user });
  state.choice.mockRejectedValueOnce(new Error("storage unavailable"));
  await expect(core.finishSignIn(user, true)).rejects.toThrow("storage unavailable");
  expect(state.choice).toHaveBeenCalledExactlyOnceWith("owner", true);
  expect(state.entries.has("signin-completion")).toBe(true);
  expect(core.signInCompletionSnapshot()).toBe(true);
  expect(core.getPlayer()).toBeNull();
  expect(state.post).not.toHaveBeenCalled();
  expect(state.settings).not.toHaveBeenCalled();
});

it("device-only challenge consent is durable before the completion hold is released", async () => {
  const core = await import("./player-store");
  const user = { id: "owner" } as ApiTypes["User"];
  await core.holdSignInCompletion();
  state.get.mockResolvedValue({ data: user });
  state.choice.mockImplementation(async () => {
    expect(state.entries.has("signin-completion")).toBe(true);
    expect(core.getPlayer()).toBeNull();
  });
  await core.finishSignIn(user, false);
  expect(state.choice).toHaveBeenCalledExactlyOnceWith("owner", false);
  expect(state.entries.has("signin-completion")).toBe(false);
  expect(state.entries.get("account")).toBe("owner");
  expect(core.getPlayer()).toBe(user);
  expect(state.post).not.toHaveBeenCalled();
  await core.finishSignIn(user, true);
  expect(state.choice).toHaveBeenCalledOnce();
});

it("a kept guest win is queued for the account only when this sign-in keeps progress", async () => {
  const core = await import("./player-store");
  const user = { id: "owner" } as ApiTypes["User"];
  state.kept = [{ attemptId: "a1", run: { levelRef: "signal-01" } }];
  state.get.mockResolvedValue({ data: user });
  state.post.mockResolvedValue({ data: {} });
  state.queue.mockReset();
  await core.holdSignInCompletion();
  await core.finishSignIn(user, false);
  expect(state.queue).not.toHaveBeenCalled();
  await core.holdSignInCompletion();
  await core.finishSignIn(user, true);
  expect(state.queue).toHaveBeenCalledExactlyOnceWith("owner", { levelRef: "signal-01" }, "a1");
  // A second call without a held completion (another tab finished) uploads nothing.
  await core.finishSignIn(user, true);
  expect(state.queue).toHaveBeenCalledOnce();
  state.kept = [];
});
